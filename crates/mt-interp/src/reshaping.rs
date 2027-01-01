//! **The event of a changed class layout** (§28.3; slice WS-LY3; ADR-021's amendment, ADR-019's):
//! the named instance variables of ordinary identity classes change while instances of them exist,
//! and every instance of the class and of the classes below it has the new layout from one event
//! on, wherever it lies.
//!
//! The event is one world stop in which no worker is inside an operation
//! ([`mt_heap::Heap::stop_world_clean`]). It asks no instance and no owner. What it needs is made
//! before, and the last thing that can refuse it is the test of the heap's room: a change is carried
//! out whole or not at all.
//!
//! # The steps
//!
//! 1. **Before the stop** ([`Interpreter::reshape`]): the plan ([`mt_core::reshape`]) for every
//!    class at or below a changed one, by the class table, which has the classes too that no name is
//!    bound to; what the change may not do is refused here. Then what has to be allocated: the
//!    answer, the lists of names, the new methods, larger dictionaries. Nothing is allocated once the
//!    event has happened: a failure then would hide it from the caller.
//! 2. **In the stop**: whatever changed while this worker waited for it is found, and the preparation
//!    made again. The walk counts the instances, and the room is tested.
//! 3. **The stores**: methods, names, formats, class records.
//! 4. **Every root is visited** with the plan open: undo logs and the grants over named variables
//!    take their new numbers (`mt_process::UndoEntry`, `mt_authority`'s coverages).
//! 5. **The collection whose copy reshapes the instances.** It is left out where the walk found
//!    none, but never under `--low-latency`, where no walk sees the process-local young space.
//! 6. Every cached verdict on authority goes stale, and the code epoch advances, which discards every
//!    attempt before its next instruction (`Interpreter::poll_layout`).
//!
//! # What it takes today
//!
//! Variables added behind the others, and a new name in the same place: a change that moves no slot
//! number. Anything else would move the numbers in compiled code, which `crate::renumbering` can do
//! and the event doesn't ask for yet (slice WS-LY5). So a class whose subclass has variables of its
//! own gets none either.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::Ordering;

use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::{LayoutChange, PlanError, ReshapePlan, SlotMap, Var};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag};
use mt_heap::{AllocRequest, Heap, Roots, SharedHeap};
use mt_process::Process;

use crate::placeholders::global_names;
use crate::primitives::{MethodGroup, PreparedUpdate};
use crate::runtime::{rt_bytes, rt_slot, small};
use crate::{Interpreter, VmError};

/// A change of class layouts.
#[derive(Clone, Debug, Default)]
pub(crate) struct LayoutRequest {
    /// The changed classes, each once, with the names of its own variables after the change.
    pub(crate) classes: Vec<(ClassIndex, Vec<String>)>,
    /// The variables that get another name: the class that declares it, the name before and the
    /// name after.
    pub(crate) renamed: Vec<(ClassIndex, String, String)>,
    /// The layout epoch under which the change was made up ([`Interpreter::layout_epoch`]).
    pub(crate) epoch: u64,
    /// Whether nothing is to be changed: what can refuse the change is asked, and the instances
    /// are counted.
    pub(crate) check: bool,
}

/// What the event did to one class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReshapedClass {
    pub(crate) class: ClassIndex,
    /// Its instances that are alive, as the copy met them. Where only a check was asked for, those
    /// that the walk found: some that nothing reaches any more among them, and none of the young
    /// space (`--low-latency`).
    pub(crate) instances: u64,
    /// Its methods and blocks with new slot numbers.
    pub(crate) renumbered: usize,
}

/// What the event did to the classes, and the image's answer of it.
#[derive(Clone, Debug)]
pub(crate) struct Reshaped {
    /// What became of each class at or below a changed one.
    pub(crate) classes: Vec<ReshapedClass>,
    /// Where in the scratch the Array `{ aClass. instances. renumbered }` of each of them lies, whose
    /// places nobody has filled; `None` for a caller that wanted none.
    answer: Option<usize>,
}

/// Why a change was not carried out. Nothing has changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReshapeRefusal {
    /// The change itself is none that the event performs: what, and why.
    Change(String),
    /// Another change of a layout, or of a class whose header changes too, came between: the caller's
    /// picture of the classes is out of date.
    Stale,
    /// The heap has no room for the copy: what is missing.
    Room(String),
}

impl ReshapeRefusal {
    fn change(text: impl Into<String>) -> ReshapeRefusal {
        ReshapeRefusal::Change(text.into())
    }
}

/// Answers with `Ok(Err(refusal))` out of a function whose error is the interpreter's.
macro_rules! refuse {
    ($($text:tt)*) => {
        return Ok(Err(ReshapeRefusal::change(format!($($text)*))))
    };
}

/// The classes of protected runtime objects, of blocks and of contexts (§28.2; §28.3's table), by
/// their places among the well-known classes. No layout of such a class, or of one below it,
/// changes: the runtime reads and writes their instances by slot number. Those that are value
/// classes, and the kernel's other classes, are refused for that.
const PROTECTED: [usize; 28] = [
    well_known_classes::BLOCK_CLOSURE,
    well_known_classes::CONTEXT,
    well_known_classes::COMPILED_METHOD,
    well_known_classes::COMPILED_BLOCK,
    well_known_classes::SAFE_CALLABLE,
    well_known_classes::CAPTURE_MANIFEST,
    well_known_classes::METACLASS,
    well_known_classes::CLASS,
    well_known_classes::VALUE_DESCRIPTOR,
    well_known_classes::PROCESS,
    well_known_classes::FUTURE,
    well_known_classes::TASK,
    well_known_classes::CANCELLATION_CAPABILITY,
    well_known_classes::TASK_SCOPE,
    well_known_classes::CHILD_AUTHORITY,
    well_known_classes::OWNED_REGION,
    well_known_classes::SHARED_REGION,
    well_known_classes::SHARED_STORAGE,
    well_known_classes::SHARED_STORAGE_CONTROL,
    well_known_classes::SHARED_REFERENCE,
    well_known_classes::BORROW_LEASE,
    well_known_classes::ALLOCATION_LEASE,
    well_known_classes::TRANSFER_UNIT,
    well_known_classes::TRANSFER_RECEIVER,
    well_known_classes::ACTOR_REFERENCE,
    well_known_classes::ACTOR_CONTROL,
    well_known_classes::ACTOR_MESSAGE,
    well_known_classes::LIVE_OFFER,
];

/// The same, of the classes that the runtime knows by their names.
const PROTECTED_BY_NAME: [&str; 5] = [
    "Behavior",
    global_names::FOOTPRINT_DESCRIPTOR,
    global_names::REGION_CONTROL,
    global_names::REGION_DESCRIPTOR,
    global_names::ALLOCATION_DOMAIN,
];

/// The names that no variable can have.
const RESERVED: [&str; 6] = ["self", "super", "thisContext", "nil", "true", "false"];

/// Whether `name` can be a variable's.
fn is_variable_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !RESERVED.contains(&name)
}

/// Whether a class of the package `name` is the kernel's, whose layouts the runtime and the running
/// services rely on: `PackageManager class >> isKernelPackage:`'s rule. Stricter than §28.3's table,
/// which performs the change of every ordinary identity class.
fn is_kernel_package(name: &str) -> bool {
    name.starts_with("Kernel-") || name == "System" || name == "SUnit"
}

/// Who makes an event's plan. Reads only: it is asked in the stop too.
pub(crate) type PlanOf<'a> =
    dyn Fn(&Interpreter, &Heap) -> Result<Result<ReshapePlan, ReshapeRefusal>, VmError> + 'a;

/// Layouts by class, each made once.
pub(crate) struct Layouts<'a> {
    /// Each changed class's own variables after the change; none for the layouts before it.
    changed: &'a HashMap<ClassIndex, &'a [String]>,
    made: HashMap<ClassIndex, Rc<[Var]>>,
}

impl<'a> Layouts<'a> {
    /// None made yet.
    pub(crate) fn new(changed: &'a HashMap<ClassIndex, &'a [String]>) -> Layouts<'a> {
        Layouts {
            changed,
            made: HashMap::new(),
        }
    }

    /// The whole layout of `class`, inherited variables first.
    pub(crate) fn of(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        class: ClassIndex,
    ) -> Result<Rc<[Var]>, VmError> {
        // The line up to the first class whose layout is made already.
        let mut line = Vec::new();
        let mut at = Some(class);
        let mut vars: Vec<Var> = Vec::new();
        while let Some(class) = at {
            if let Some(made) = self.made.get(&class) {
                vars = made.to_vec();
                break;
            }
            line.push(class);
            at = heap
                .classes()
                .get(class)
                .and_then(|record| record.superclass);
        }
        for class in line.into_iter().rev() {
            match self.changed.get(&class) {
                Some(own) => vars.extend(own.iter().map(|name| Var::new(class, name.as_str()))),
                None => vars.extend(interp.own_variables(heap, class)?),
            }
            self.made.insert(class, vars.as_slice().into());
        }
        Ok(Rc::clone(&self.made[&class]))
    }
}

impl Interpreter {
    /// The variables that `class` declares, in slot order.
    fn own_variables(&self, heap: &Heap, class: ClassIndex) -> Result<Vec<Var>, VmError> {
        let object = self.class_object(heap, class)?;
        let names = rt_slot(heap, object, class_object::INSTANCE_VARIABLE_NAMES)?;
        if !names.is_reference() || names == self.nil {
            return Ok(Vec::new());
        }
        (0..heap.len(names))
            .map(|k| {
                let name = rt_bytes(heap, rt_slot(heap, names, k)?)?;
                Ok(Var::new(class, String::from_utf8_lossy(name)))
            })
            .collect()
    }

    /// What `class` is called, for a text.
    pub(crate) fn name_of(&self, heap: &Heap, class: ClassIndex) -> String {
        heap.classes()
            .get(class)
            .and_then(|record| rt_bytes(heap, record.name_symbol).ok())
            .map_or_else(
                || "?".into(),
                |name| String::from_utf8_lossy(name).into_owned(),
            )
    }

    /// Whether a name of `Smalltalk` is bound to `class`: only then can somebody edit it, and only
    /// then can it refuse a change of a class above it.
    fn is_bound(&self, heap: &Heap, class: ClassIndex) -> bool {
        let Some(record) = heap.classes().get(class) else {
            return false;
        };
        rt_bytes(heap, record.name_symbol).is_ok_and(|name| {
            self.global(heap, &String::from_utf8_lossy(name)) == Some(record.class_object)
        })
    }

    /// Every class at or below one of `changed`, by the class table, which has the classes too that
    /// no list of subclasses names: one whose definition was abandoned, one that was removed, a
    /// retired version.
    fn at_or_below(heap: &SharedHeap, changed: &HashSet<ClassIndex>) -> Vec<ClassIndex> {
        let classes = heap.classes();
        let mut known: HashMap<ClassIndex, bool> = HashMap::new();
        let mut line = Vec::new();
        for (class, _) in classes.iter() {
            let mut at = Some(class);
            let is_below = loop {
                let Some(class) = at else { break false };
                if changed.contains(&class) {
                    break true;
                }
                if let Some(&known) = known.get(&class) {
                    break known;
                }
                line.push(class);
                at = classes.get(class).and_then(|record| record.superclass);
            };
            known.extend(line.drain(..).map(|class| (class, is_below)));
            known.insert(class, is_below);
        }
        let mut found: Vec<ClassIndex> = known
            .into_iter()
            .filter_map(|(class, is_below)| is_below.then_some(class))
            .collect();
        found.sort_unstable();
        found
    }

    /// Whether the layout of `class` may change at all, whatever the change is (§28.3's table, what it
    /// says of the class; and the kernel's packages).
    fn refuse_class(
        &self,
        heap: &Heap,
        class: ClassIndex,
    ) -> Result<Result<(), ReshapeRefusal>, VmError> {
        if let Err(refusal) = self.refuse_kind(heap, class)? {
            return Ok(Err(refusal));
        }
        let object = self.class_object(heap, class)?;
        let package = rt_slot(heap, object, class_object::PACKAGE)?;
        if let Ok(package) = rt_bytes(heap, package)
            && is_kernel_package(&String::from_utf8_lossy(package))
        {
            refuse!(
                "{} belongs to the kernel package {}, whose layouts the runtime relies on",
                self.name_of(heap, class),
                String::from_utf8_lossy(package)
            );
        }
        Ok(Ok(()))
    }

    /// What §28.3's table says of `class`.
    pub(crate) fn refuse_kind(
        &self,
        heap: &Heap,
        class: ClassIndex,
    ) -> Result<Result<(), ReshapeRefusal>, VmError> {
        let Some(record) = heap.classes().get(class) else {
            return Err(VmError::Layout("class record"));
        };
        let name = self.name_of(heap, class);
        if record.branch == Branch::Value || record.descriptor.is_some() {
            refuse!(
                "{name} is a value class, whose representation does not change (§28.3): define a new version of it"
            );
        }
        match record.format {
            Format::Pointers | Format::Ephemeron => {}
            Format::Weak | Format::Bytes | Format::Words | Format::CompiledCode => {
                refuse!("the instances of {name} have no named variables")
            }
        }
        // Up the line, `class` itself included.
        let protected = |class: ClassIndex| {
            PROTECTED
                .iter()
                .any(|&known| self.well_known_class(known) == Some(class))
                || PROTECTED_BY_NAME
                    .iter()
                    .any(|name| self.global_class(heap, name) == Some(class))
        };
        let remote = self.well_known_class(well_known_classes::REMOTE_OBJECT);
        let mut at = Some(class);
        while let Some(above) = at {
            let what = if protected(above) {
                "objects that the runtime protects (§28.2, §28.3)"
            } else if Some(above) == remote {
                "remote objects, whose homes and replicas would hold different layouts"
            } else {
                at = heap
                    .classes()
                    .get(above)
                    .and_then(|record| record.superclass);
                continue;
            };
            let above = self.name_of(heap, above);
            refuse!(
                "the instances of {name}, a kind of {above}, are {what}: no variable of theirs is added or removed"
            );
        }
        Ok(Ok(()))
    }

    /// The plan of `request` by the classes as they are, or why there is none. Reads only, so that it
    /// can be made again in a stop.
    pub(crate) fn plan_of(
        &self,
        heap: &Heap,
        request: &LayoutRequest,
    ) -> Result<Result<ReshapePlan, ReshapeRefusal>, VmError> {
        if request.epoch != self.asked_layout_epoch() {
            return Ok(Err(ReshapeRefusal::Stale));
        }
        let epoch = self.code_epoch();
        for (class, own) in &request.classes {
            if let Err(refusal) = self.refuse_class(heap, *class)? {
                return Ok(Err(refusal));
            }
            if let Some(bad) = own.iter().find(|name| !is_variable_name(name)) {
                refuse!(
                    "{}: {bad:?} is no name of an instance variable",
                    self.name_of(heap, *class)
                );
            }
        }
        let after: HashMap<ClassIndex, &[String]> = request
            .classes
            .iter()
            .map(|(class, own)| (*class, own.as_slice()))
            .collect();
        if after.len() < request.classes.len() {
            refuse!("a class is changed twice in one change");
        }
        let before = HashMap::new();
        let [mut old, mut new] = [&before, &after].map(Layouts::new);
        let schema = self.global_class(heap, "ExceptionEscapeSchema");
        let mut maps = Vec::new();
        for class in Self::at_or_below(heap, &after.keys().copied().collect()) {
            let Some(record) = heap.classes().get(class) else {
                continue;
            };
            let [old, new] = [old.of(self, heap, class)?, new.of(self, heap, class)?];
            if old.len() != record.instance_size as usize {
                refuse!(
                    "{} has {} named slots and {} names for them",
                    self.name_of(heap, class),
                    record.instance_size,
                    old.len()
                );
            }
            // A class that nobody can edit refuses nothing: two of its variables may have one name.
            let asks = after.contains_key(&class) || self.is_bound(heap, class);
            if asks && let Some((first, second)) = same_name(&new) {
                refuse!(
                    "{} would have two variables {}, one of {} and one of {}",
                    self.name_of(heap, class),
                    first.name,
                    self.name_of(heap, first.declarer),
                    self.name_of(heap, second.declarer)
                );
            }
            let renamed = request.renamed.iter().filter_map(|(declarer, was, is)| {
                let (was, is) = (Var::new(*declarer, &**was), Var::new(*declarer, &**is));
                (old.contains(&was) || new.contains(&is)).then_some((was, is))
            });
            let map = SlotMap::of(LayoutChange {
                class,
                superclass: record.superclass,
                ephemeron: record.format == Format::Ephemeron,
                renamed: renamed.collect(),
                old: old.to_vec(),
                new: new.to_vec(),
            });
            let map = match map {
                Ok(map) => map,
                Err(error) => return Ok(Err(self.refusal_of(heap, &error))),
            };
            let descriptor = rt_slot(heap, record.class_object, class_object::DESCRIPTOR)?;
            if asks
                && map.old_vars() != map.new_vars()
                && schema.is_some()
                && heap.class_index_of(descriptor) == schema
            {
                refuse!(
                    "{} has an escape schema, which accounts for the variables that it has and does not change (§19.11.12): define a new version of it",
                    self.name_of(heap, class)
                );
            }
            if map.moves_numbers() {
                refuse!(
                    "{}: variables are only added behind all others today, where no class below has variables of its own",
                    self.name_of(heap, class)
                );
            }
            maps.push(map);
        }
        Ok(ReshapePlan::new(maps, heap.classes().len(), epoch)
            .map_err(|error| self.refusal_of(heap, &error)))
    }

    /// A plan's error with the classes' names.
    fn refusal_of(&self, heap: &Heap, error: &PlanError) -> ReshapeRefusal {
        let class = match error {
            PlanError::TooMany { class, .. }
            | PlanError::Twice { class, .. }
            | PlanError::Unknown { class, .. }
            | PlanError::StatedTwice { class, .. }
            | PlanError::KeyMoved { class }
            | PlanError::ClassTwice { class }
            | PlanError::NoSuchClass { class }
            | PlanError::NotBelow { class, .. }
            | PlanError::Apart { class, .. } => *class,
        };
        ReshapeRefusal::change(format!("{}: {error}", self.name_of(heap, class)))
    }

    /// Carries `request` out with the methods `groups`, which lie compiled for the new layout in the
    /// scratch, and answers `{ aClass. instances. renumbered }` for each class at or below a changed
    /// one; or changes nothing and says why. A GC point. Outside every transaction.
    pub(crate) fn reshape(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: &LayoutRequest,
        groups: &mut [MethodGroup],
        updates: &[PreparedUpdate],
    ) -> Result<Result<Oop, ReshapeRefusal>, VmError> {
        debug_assert!(
            process.txn.is_none(),
            "§28.3: no change of code in an attempt"
        );
        let mark = self.scratch.len();
        let plan = |interp: &Interpreter, heap: &Heap| interp.plan_of(heap, request);
        let result = self.reshape_prepared(heap, process, &plan, request, groups, updates, true);
        let result = match result {
            Ok(Ok(done)) => self.filled(heap, &done).map(Ok),
            Ok(Err(refusal)) => Ok(Err(refusal)),
            Err(error) => Err(error),
        };
        self.scratch.truncate(mark);
        result
    }

    /// The image's answer, filled. Allocates nothing.
    fn filled(&self, heap: &Heap, done: &Reshaped) -> Result<Oop, VmError> {
        let answer = done.answer.ok_or(VmError::Layout("an answer prepared"))?;
        let answer = self.scratch[answer];
        for (k, each) in done.classes.iter().enumerate() {
            let class = self.class_object(heap, each.class)?;
            let counts = [each.instances as i64, each.renumbered as i64].map(small);
            let entry = heap.slot(answer, k);
            for (slot, value) in [class, counts[0], counts[1]].into_iter().enumerate() {
                heap.set_slot(entry, slot, value);
            }
        }
        Ok(answer)
    }

    /// The Arrays of an answer about `classes` classes onto the scratch, the whole one at the place
    /// answered.
    fn push_answer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        classes: usize,
    ) -> Result<usize, VmError> {
        let at = self.scratch.len();
        let answer = self.new_array(heap, process, classes)?;
        self.scratch.push(answer);
        for k in 0..classes {
            let entry = self.new_array(heap, process, 3)?;
            heap.set_slot(self.scratch[at], k, entry);
        }
        Ok(at)
    }

    /// The event, with the plan that `plan_of` makes by the classes as they are: outside the stop, and
    /// in it where something has changed meanwhile. With `answers` the Arrays for the image's answer are
    /// made too.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reshape_prepared(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        plan_of: &PlanOf<'_>,
        request: &LayoutRequest,
        groups: &mut [MethodGroup],
        updates: &[PreparedUpdate],
        answers: bool,
    ) -> Result<Result<Reshaped, ReshapeRefusal>, VmError> {
        let mark = self.scratch.len();
        let mut collected = false;
        // From the second time on the others wait while this is prepared, or they could put it out of
        // date again and again.
        let mut gate = None;
        let mut again = false;
        loop {
            self.scratch.truncate(mark);
            if std::mem::replace(&mut again, true) {
                gate.get_or_insert_with(|| heap.hold_the_gate());
            }
            let mut plan = match plan_of(self, heap)? {
                Ok(plan) => plan,
                Err(refusal) => return Ok(Err(refusal)),
            };
            let answers = answers
                .then(|| self.push_answer(heap, process, plan.maps().len()))
                .transpose()?;
            let names = self.scratch.len();
            for (_, own) in &request.classes {
                self.push_names(heap, process, own)?;
            }
            for group in groups.iter_mut() {
                group.prepare(self, heap, process)?;
            }
            process.authority.flush();
            let mut stop = self.stop_world_clean(heap, process);
            if !plan.still_holds(stop.classes().len(), self.code_epoch()) {
                // Code changed meanwhile. That alone is no reason to begin anew, or a worker that
                // installs one method after the other would hold this change up as long as it goes on.
                plan = match plan_of(self, &stop)? {
                    Ok(now) if now.maps() == plan.maps() => now,
                    Ok(_) => continue,
                    Err(refusal) => return Ok(Err(refusal)),
                };
            }
            if !updates.iter().all(|update| update.still_holds(self, &stop)) {
                return Ok(Err(ReshapeRefusal::Stale));
            }
            if !groups.iter().all(|group| group.fits(self, &stop)) {
                continue;
            }
            let walked = stop.walk(&plan, &|_, _| false);
            let copies = plan.reshapes() && (!walked.instances.is_empty() || stop.low_latency());
            let room = match copies.then(|| stop.room_for(&plan, &walked)).transpose() {
                Ok(room) => room,
                // The walk counted what nothing reaches any more, and the heap may hold more of that
                // than is missing.
                Err(_) if !collected => {
                    drop(stop);
                    heap.collect(&mut [process, self]);
                    collected = true;
                    continue;
                }
                Err(short) => {
                    return Ok(Err(ReshapeRefusal::Room(format!(
                        "the instances of {} can't get their new layout: {short}",
                        self.names_of_classes(&stop, request)
                    ))));
                }
            };
            let mut instances = walked.instances;
            if request.check {
                return Ok(Ok(answer(&plan, instances, answers)));
            }

            // From here on nothing is refused and nothing is allocated. A panic ends the process.
            for group in groups.iter() {
                group.install(self, &stop);
            }
            for update in updates {
                update.install(self, &stop);
            }
            let record_of = |heap: &Heap, class| {
                let record = heap.classes().get(class);
                record.expect("the plan was made by the class table")
            };
            for (k, (class, _)) in request.classes.iter().enumerate() {
                let class = record_of(&stop, *class).class_object;
                let names = self.scratch[names + k];
                stop.set_slot(class, class_object::INSTANCE_VARIABLE_NAMES, names);
            }
            for map in plan.maps() {
                let mut record = record_of(&stop, map.class());
                record.instance_size = map.new_named();
                let format = class_object::encode(record.format, map.new_named());
                stop.set_slot(record.class_object, class_object::FORMAT, small(format));
                let set = stop.classes_mut().set(map.class(), record);
                set.expect("the class has a record");
            }
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            if plan.reshapes() {
                stop.visit_with(&mut roots, &plan);
            }
            if let Some(room) = room {
                instances = stop.collect_with(&mut roots, &plan, room);
            } else {
                #[cfg(feature = "reshape-stress")]
                stop.verify_slots();
            }
            self.flush_every_cache_in_round();
            self.bump_code_epoch();
            #[cfg(feature = "reshape-stress")]
            let asked = !(request.classes.is_empty() && groups.is_empty() && updates.is_empty());
            #[cfg(feature = "reshape-stress")]
            let discards = {
                self.world.stress.count_epoch(asked);
                self.stress_discards_alone()
            };
            #[cfg(not(feature = "reshape-stress"))]
            let discards = false;
            if !plan.maps().is_empty() || discards {
                let epoch = self.code_epoch();
                self.world.layout_epoch.store(epoch, Ordering::Release);
                #[cfg(feature = "reshape-stress")]
                {
                    let instances = instances.iter().map(|(_, n)| n).sum();
                    self.world.stress.note(&plan, instances, asked);
                    if asked {
                        self.note_real_epoch();
                    }
                    self.trace_event(&stop, &plan, instances, asked);
                }
            }
            drop(stop);
            process.authority.flush();
            return Ok(Ok(answer(&plan, instances, answers)));
        }
    }

    /// [`stop_world`](Self::stop_world) with no worker inside an operation
    /// ([`Heap::stop_world_clean`]).
    fn stop_world_clean<'h>(
        &mut self,
        heap: &'h mut Heap,
        process: &mut Process,
    ) -> mt_heap::WorldStop<'h> {
        crate::primitives::before_code_stop(self, heap, process);
        let mut roots: [&mut dyn Roots; 2] = [process, self];
        heap.stop_world_clean(&mut roots)
    }

    /// The Array of the Symbols `names`, as a class object holds it, onto the scratch.
    fn push_names(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        names: &[String],
    ) -> Result<(), VmError> {
        let array = self.require_class(well_known_classes::ARRAY)?;
        let request = AllocRequest::pointers(array, names.len()).with_tag(Tag::RUNTIME);
        let array = self.alloc(heap, process, request)?;
        let at = self.scratch.len();
        self.scratch.push(array);
        for (k, name) in names.iter().enumerate() {
            let name = self.intern(heap, process, name.as_bytes())?;
            heap.set_slot(self.scratch[at], k, name);
        }
        Ok(())
    }

    fn names_of_classes(&self, heap: &Heap, request: &LayoutRequest) -> String {
        let names = request.classes.iter();
        let names: Vec<String> = names.map(|(class, _)| self.name_of(heap, *class)).collect();
        names.join(", ")
    }
}

/// What became of each class of `plan`, of which there are `instances`, `answer` the place of the
/// image's Array in the scratch.
fn answer(
    plan: &ReshapePlan,
    instances: Vec<(ClassIndex, u64)>,
    answer: Option<usize>,
) -> Reshaped {
    let instances: HashMap<ClassIndex, u64> = instances.into_iter().collect();
    let classes = plan.maps().iter().map(|map| ReshapedClass {
        class: map.class(),
        instances: instances.get(&map.class()).copied().unwrap_or(0),
        renumbered: 0,
    });
    Reshaped {
        classes: classes.collect(),
        answer,
    }
}

/// Two variables of one name.
fn same_name(layout: &[Var]) -> Option<(&Var, &Var)> {
    let mut seen: HashMap<&str, &Var> = HashMap::with_capacity(layout.len());
    layout
        .iter()
        .find_map(|var| Some((seen.insert(&var.name, var)?, var)))
}
