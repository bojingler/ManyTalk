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
//!    bytecodes of the code whose slot numbers change ([`crate::renumbering`]), the answer, the lists
//!    of names, the new methods, larger dictionaries. Nothing is allocated once the event has
//!    happened: a failure then would hide it from the caller.
//! 2. **In the stop**: whatever changed while this worker waited for it is found, and the preparation
//!    made again. The walk counts the instances, finds the code of the affected classes that no
//!    dictionary leads to — methods that only a program or an activation holds, doits, their blocks —,
//!    for which the preparation is made again too, and the descriptors of footprints over named
//!    variables. Then the room is tested.
//! 3. **The stores**: methods, bytecodes, names, formats, class records.
//! 4. **Every root is visited** with the plan open: undo logs and the grants over named variables
//!    take their new numbers (`mt_process::UndoEntry`, `mt_authority`'s coverages), and each frame
//!    the new bytecodes of its code. All machine code is dropped.
//! 5. **The collection whose copy reshapes the instances.** It is left out where the walk found
//!    none, but never under `--low-latency`, where no walk sees the process-local young space.
//! 6. The code epoch advances, which discards every attempt before its next instruction
//!    (`Interpreter::poll_layout`).
//!
//! The cached verdicts on authority stay. A process keeps one about a tag alone, and only while no range is
//! lent in it (`AuthorityTables::verdict_at`; the test `range_grants_are_checked_per_slot_and_never_cached`).
//! The event gives parts of lent ranges other numbers. It lends nothing, returns nothing and changes no tag.
//!
//! # Which change it takes
//!
//! Every one of the named instance variables: added and removed, in another order, under another name,
//! moved between a class and its superclass. Two things the change has to say, for the event neither
//! guesses nor leaves anything broken:
//!
//! - **Whether a variable got another name.** A change that takes one from a class and gives it
//!   another says which of them are one ([`LayoutRequest::renamed`], an empty list where none are), or
//!   it is refused: the contents would be lost without a word (D274).
//! - **The methods that used what is removed.** A method of a class that a name is bound to and that
//!   uses a removed variable refuses the change, unless the change brings it anew. What nobody can
//!   edit refuses nothing: an activation, a block, a method that only a program holds, a class without
//!   a name. Their code goes on with the other variables, and an access to the removed one signals
//!   `FieldRemoved` (F-34.3-595).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
#[cfg(feature = "reshape-stress")]
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_bytecode::layout::method;
use mt_core::layout::{class_object, export_projection, well_known_classes};
use mt_core::reshape::{LayoutChange, PlanError, ReshapePlan, SlotMap, To, Var};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag};
use mt_heap::{AllocRequest, Heap, Roots, SharedHeap};
use mt_process::Process;

use crate::placeholders::{footprint_descriptor_object as fd, global_names};
use crate::primitives::{MethodGroup, PreparedUpdate};
use crate::renumbering::{CodeReader, Unprepared, moving};
use crate::runtime::{rt_bytes, rt_slot, small};
use crate::{Interpreter, VmError};

/// A change of class layouts.
#[derive(Clone, Debug, Default)]
pub(crate) struct LayoutRequest {
    /// The changed classes, each once, with the names of its own variables after the change.
    pub(crate) classes: Vec<(ClassIndex, Vec<String>)>,
    /// The variables that get another name: the class that declares it, the name before and the
    /// name after. `None` where the change doesn't say whether there are any.
    pub(crate) renamed: Option<Vec<(ClassIndex, String, String)>>,
    /// The layout epoch under which the change was made up ([`Interpreter::layout_epoch`]).
    pub(crate) epoch: u64,
    /// Whether nothing is to be changed: what can refuse the change is asked, but for the methods that
    /// use what it removes (`methodsUsingInstanceVariables` names those), and the instances are
    /// counted, and how many hold something in each variable that they would lose.
    pub(crate) check: bool,
    /// How many instances at most may hold something in each variable that the one changed class loses, in
    /// the order of its variables: what somebody was told before who said that it may go. More of them
    /// refuse the change. `None` where nobody was asked.
    pub(crate) agreed: Option<Vec<u64>>,
    /// For the tests of old code: the methods that use what is removed stay as they are, and their
    /// accesses signal.
    pub(crate) keeps_uses: bool,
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
    /// For a check: how many instances of each of them hold something other than `nil` in each variable that
    /// they would lose, in the order of its numbers.
    held: Vec<Vec<u64>>,
    /// Where in the scratch the Array `{ aClass. instances. renumbered }` of each of them lies, whose
    /// places nobody has filled; `None` for a caller that wanted none.
    answer: Option<usize>,
    /// What it went through, for the tests.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    counts: Changed,
}

/// What the event went through, beside what became of the classes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    /// The code objects of the classes in whose code a number could change.
    pub code: usize,
    /// Those of them that got new bytecodes.
    pub renumbered: usize,
    /// Those with new bytecodes that lie in the frozen region.
    pub frozen: usize,
    /// The code that no dictionary led to.
    pub elsewhere: usize,
    /// The instances.
    pub instances: usize,
}

/// Why a change was not carried out. Nothing has changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReshapeRefusal {
    /// The change itself is none that the event performs: what, and why.
    Change(String),
    /// Methods use a variable that the change removes, and it doesn't bring them anew: which, as
    /// `(class, selector, variables)`.
    Uses(Vec<(ClassIndex, String, Vec<String>)>),
    /// More instances hold something in a variable that goes than the change says.
    Held,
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

    /// The refusal for an error that came while a change was prepared. An error would end the process that
    /// asks, and a host's with the whole program; the change alone fails instead.
    pub(crate) fn unprepared(error: &VmError) -> ReshapeRefusal {
        let text = format!("the change can't be prepared, and nothing has changed: {error}");
        match error {
            VmError::Allocation(_) | VmError::AllocFault(_) => ReshapeRefusal::Room(text),
            _ => ReshapeRefusal::Change(text),
        }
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
pub(crate) fn is_kernel_package(name: &str) -> bool {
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
        let own = self.declared_variables(heap, class)?;
        #[cfg(feature = "reshape-stress")]
        let own = {
            let order = self.world.stress.order_of(class);
            crate::reshape_stress::in_order(class, own, order.as_deref())
        };
        Ok(own)
    }

    /// The variables that `class` declares, in the order of its header, which is that of its slots but
    /// under the layout stress of a test build.
    pub(crate) fn declared_variables(
        &self,
        heap: &Heap,
        class: ClassIndex,
    ) -> Result<Vec<Var>, VmError> {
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

    /// The number, counted from 0 over the names (`allInstanceVariableNames`), of the variable `name` of
    /// the instances of `class`; where two classes of its line have one of that name, as they may where
    /// no name is bound to the class, `number` where it is one of them, else the nearest's, which its
    /// own methods mean.
    fn number_of_variable(
        &self,
        heap: &Heap,
        class: ClassIndex,
        name: &[u8],
        number: Option<usize>,
    ) -> Option<usize> {
        let mut at = Some(class);
        let mut end = self.declared_size(heap, class);
        let mut nearest = None;
        while let Some(class) = at {
            let record = heap.classes().get(class)?;
            let names = rt_slot(
                heap,
                record.class_object,
                class_object::INSTANCE_VARIABLE_NAMES,
            )
            .ok()?;
            if names.is_reference() && names != self.nil {
                let own = heap.len(names);
                let is_it = |k: usize| rt_bytes(heap, heap.slot(names, k)).is_ok_and(|n| n == name);
                let first = end.checked_sub(own)?;
                let numbered = number.and_then(|number| number.checked_sub(first));
                if let Some(k) = numbered.filter(|&k| k < own && is_it(k)) {
                    return Some(first + k);
                }
                if nearest.is_none() {
                    nearest = (0..own).find(|&k| is_it(k)).map(|k| first + k);
                }
                if nearest.is_some() && number.is_none() {
                    return nearest;
                }
                end = first;
            }
            at = record.superclass;
        }
        nearest
    }

    /// The named slot that holds the variable `name` of the instances of `class`, `number` what its
    /// caller knows it by, if anything, which decides between two of one name.
    pub fn slot_of_variable(
        &self,
        heap: &Heap,
        class: ClassIndex,
        name: &[u8],
        number: Option<usize>,
    ) -> Option<usize> {
        let number = self.number_of_variable(heap, class, name, number)?;
        Some(self.slot_of_number(heap, class, number))
    }

    /// The named slot of the instances of `class` that has the variable with the number `number`, counted
    /// from 0 over the names: the same one, but under the layout stress of a test build.
    #[inline]
    pub fn slot_of_number(&self, heap: &Heap, class: ClassIndex, number: usize) -> usize {
        #[cfg(feature = "reshape-stress")]
        let number = self.slot_in_order(heap, class, number);
        let _ = (heap, class);
        number
    }

    /// How many named variables the instances of `class` have by their names: as many as slots, but for
    /// the hidden ones of the layout stress.
    pub(crate) fn declared_size(&self, heap: &Heap, class: ClassIndex) -> usize {
        let record = heap.classes().get(class);
        let size = record.map_or(0, |record| record.instance_size as usize);
        #[cfg(feature = "reshape-stress")]
        let size = size - self.hidden_slots(heap, class);
        size
    }

    /// Why `class`'s own variable `was` can't be called `is` in `request`, whose changed classes have the
    /// variables `after`. Nothing that a change says of a name is passed over, and no variable takes
    /// over the name of another one that the change doesn't speak of, for that one's contents would be lost.
    fn mistake_in_renaming(
        &self,
        heap: &Heap,
        after: &HashMap<ClassIndex, &[String]>,
        request: &LayoutRequest,
        class: ClassIndex,
        was: &str,
        is: &str,
    ) -> Result<Option<String>, VmError> {
        let name = self.name_of(heap, class);
        let Some(own) = after.get(&class) else {
            return Ok(Some(format!(
                "#renamed names {was} of {name}, and #classes doesn't change {name}"
            )));
        };
        let before = self.declared_variables(heap, class)?;
        let had = |name: &str| before.iter().any(|var| *var.name == *name);
        if !had(was) {
            return Ok(Some(format!(
                "{name} itself has no variable {was} that could get another name"
            )));
        }
        if !own.iter().any(|name| name == is) {
            return Ok(Some(format!(
                "{name} gets no variable {is}, the new name of {was}"
            )));
        }
        if was == is {
            return Ok(Some(format!("{name}: {was} -> {is} is no other name")));
        }
        let mut renamed = request.renamed.iter().flatten();
        if had(is) && !renamed.any(|(of, old, _)| *of == class && old == is) {
            return Ok(Some(format!(
                "{name} has a variable {is} already, whose contents would be lost if {was} got its name"
            )));
        }
        Ok(None)
    }

    /// The names of the variables of the instances of `class`, as the class objects hold them, in the
    /// order of their numbers.
    pub(crate) fn names_of_variables(&self, heap: &Heap, class: ClassIndex) -> Vec<Oop> {
        let record = |class| heap.classes().get(class);
        let line = std::iter::successors(record(class), |below| below.superclass.and_then(record));
        let mut lists: Vec<Oop> = line
            .filter_map(|record| {
                rt_slot(
                    heap,
                    record.class_object,
                    class_object::INSTANCE_VARIABLE_NAMES,
                )
                .ok()
            })
            .filter(|names| names.is_reference() && *names != self.nil)
            .collect();
        lists.reverse();
        let names = |list: Oop| (0..heap.len(list)).map(move |k| heap.slot(list, k));
        lists.into_iter().flat_map(names).collect()
    }

    /// The name of a variable that the change `map` takes away or calls something else and that the export
    /// projection of its class names.
    fn lost_to_the_projection(
        &self,
        heap: &Heap,
        map: &SlotMap,
    ) -> Result<Option<String>, VmError> {
        let class = heap.classes().get(map.class());
        let class = class.expect("a class of the table").class_object;
        let projection = rt_slot(heap, class, class_object::EXPORT_PROJECTION)?;
        let wanted = self.well_known_class(well_known_classes::EXPORT_PROJECTION);
        if wanted.is_none() || heap.class_index_of(projection) != wanted {
            return Ok(None);
        }
        let fields = rt_slot(heap, projection, export_projection::FIELDS)?;
        for k in 0..heap.len(fields) {
            let name = rt_slot(heap, rt_slot(heap, fields, k)?, 0)?;
            let name = String::from_utf8_lossy(rt_bytes(heap, name)?);
            let has = |vars: &[Var]| vars.iter().any(|var| *var.name == *name);
            if has(map.old_vars()) && !has(map.new_vars()) {
                return Ok(Some(name.into_owned()));
            }
        }
        Ok(None)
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
    pub(crate) fn at_or_below(heap: &SharedHeap, changed: &HashSet<ClassIndex>) -> Vec<ClassIndex> {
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
                "{name} is a value class, whose representation does not change: define a new version of it"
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
                "objects that the runtime protects"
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
        for (class, was, is) in request.renamed.iter().flatten() {
            if let Some(mistake) =
                self.mistake_in_renaming(heap, &after, request, *class, was, is)?
            {
                refuse!("{mistake}");
            }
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
            let renamed = request.renamed.iter().flatten();
            let renamed = renamed.filter_map(|(declarer, was, is)| {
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
                    "{} has an escape schema, which accounts for the variables that it has and does not change: define a new version of it",
                    self.name_of(heap, class)
                );
            }
            if asks && let Some(name) = self.lost_to_the_projection(heap, &map)? {
                refuse!(
                    "the export projection of {} names {name}: define a new version whose projection doesn't",
                    self.name_of(heap, class)
                );
            }
            maps.push(map);
        }
        if request.renamed.is_none()
            && let Some((class, lost, got)) = unsaid(&maps, &after)
        {
            refuse!(
                "{} loses the variable {lost} and gets {got}, and the change doesn't say whether that is the same one: #renamed names each variable that got another name, and is empty where none did",
                self.name_of(heap, class)
            );
        }
        Ok(ReshapePlan::new(maps, heap.classes().len(), epoch)
            .map_err(|error| self.refusal_of(heap, &error)))
    }

    /// A plan's error with the classes' names.
    fn refusal_of(&self, heap: &Heap, error: &PlanError) -> ReshapeRefusal {
        ReshapeRefusal::change(error.sentence(|class| self.name_of(heap, class)))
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
    ) -> Result<Oop, ReshapeRefusal> {
        debug_assert!(
            process.txn.is_none(),
            "§28.3: no change of code in an attempt"
        );
        let mark = self.scratch.len();
        let plan = |interp: &Interpreter, heap: &Heap| interp.plan_of(heap, request);
        let result = self.reshape_prepared(heap, process, &plan, request, groups, updates, true);
        let result = match result {
            Ok(Ok(done)) => Ok(self.filled(heap, &done)),
            Ok(Err(refusal)) => Err(refusal),
            // Every error comes before the event.
            Err(error) => Err(ReshapeRefusal::unprepared(&error)),
        };
        self.scratch.truncate(mark);
        result
    }

    /// The image's answer, filled: the change has happened, so nothing here can fail or allocates.
    fn filled(&self, heap: &Heap, done: &Reshaped) -> Oop {
        let answer = done.answer.expect("an answer was asked for");
        let answer = self.scratch[answer];
        for (k, each) in done.classes.iter().enumerate() {
            let counts = [each.instances as i64, each.renumbered as i64].map(small);
            let entry = heap.slot(answer, k);
            for (slot, value) in counts.into_iter().enumerate() {
                heap.set_slot(entry, 1 + slot, value);
            }
            if let Some(held) = done.held.get(k) {
                let counts = heap.slot(entry, 3);
                for (slot, &holders) in held.iter().enumerate() {
                    heap.set_slot(counts, slot, small(holders as i64));
                }
            }
        }
        answer
    }

    /// The Arrays of an answer about the classes of `plan` onto the scratch, the whole one at the place
    /// answered. A check's entries have one Array more, for what `held` counts.
    fn push_answer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        plan: &ReshapePlan,
        held: Option<&Held>,
    ) -> Result<usize, VmError> {
        let at = self.scratch.len();
        let answer = self.new_array(heap, process, plan.maps().len())?;
        self.scratch.push(answer);
        for k in 0..plan.maps().len() {
            let entry = self.new_array(heap, process, if held.is_some() { 4 } else { 3 })?;
            heap.set_slot(self.scratch[at], k, entry);
            let class = self.class_object(heap, plan.maps()[k].class())?;
            heap.set_slot(entry, 0, class);
            if let Some(held) = held {
                let counts = self.new_array(heap, process, held.lost[k].len())?;
                heap.set_slot(heap.slot(self.scratch[at], k), 3, counts);
            }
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
        // How much code lies in the scratch from `mark` on: all that the last stop found, where some of it nobody
        // had prepared. All of it, or what was prepared for that stop would be missing in the next one, and so by
        // turns for ever. In the scratch, which is traced: a turn may come between whose plan moves no number and
        // which uses none of it, and there are collections in every turn.
        let mut elsewhere = 0;
        // From the second time on the others wait at the gate while this is prepared, or they could put it
        // out of date again and again. So it has an end: whatever makes a stop vain but the one collection
        // was done by another worker since the stop before, and with the gate held each of them ends the
        // operation that it is in and begins no other, unless the gate is opened for a step. What a stop
        // finds is kept for the next ones, so nothing makes two of them vain. The collection takes a second
        // turn: what it finds is no more than what was found before, but other code may have come meanwhile.
        let mut gate: Option<mt_heap::HeldGate> = None;
        let mut turn = 0;
        loop {
            self.scratch.truncate(mark + elsewhere);
            turn += 1;
            if turn > 1 {
                let gate = gate.get_or_insert_with(|| heap.hold_the_gate());
                gate.send_the_others(heap);
                if cfg!(any(debug_assertions, feature = "reshape-stress")) {
                    // A test without other workers makes one change in their place.
                    let others = gate.operations_of_others(heap).max(1);
                    let most = 2 + 2 * u64::from(collected) + others;
                    assert!(
                        turn <= most,
                        "the event of a changed layout goes round for ever"
                    );
                }
            }
            let layouts = self.layout_epoch();
            let mut plan = match plan_of(self, heap)? {
                Ok(plan) => plan,
                Err(refusal) => return Ok(Err(refusal)),
            };
            if let Some(refusal) = self.refuse_uses(heap, &plan, request, groups)? {
                return Ok(Err(refusal));
            }
            let code = if plan.moves_numbers() {
                let mut code = self.code_of(heap, &plan);
                code.extend_from_slice(&self.scratch[mark..mark + elsewhere]);
                match self.prepare_code(heap, process, &plan, code)? {
                    Ok(code) => Some(code),
                    // The walk finds code too that nothing reaches any more, as it does instances.
                    Err(_) if !collected => {
                        heap.collect(&mut [process, self]);
                        collected = true;
                        continue;
                    }
                    Err(Unprepared::Names(class)) => {
                        refuse!(
                            "older code of {} uses more than 256 variables that are removed or stand behind the 256th place then. \
                             Let go of the blocks and end the processes that still have such code, save the methods that use these \
                             variables again, or put new variables behind the others; then make the change again",
                            self.name_of(heap, class)
                        )
                    }
                    Err(Unprepared::Numbers(method)) => {
                        refuse!(
                            "the compiled code of {method} doesn't fit the variables that its class has: save this method again, \
                             or let go of what still holds its code, then make the change again"
                        )
                    }
                }
            } else {
                None
            };
            let counts = request.check || request.agreed.is_some();
            let held = counts.then(|| Held::of(&plan));
            let asked = held.as_ref().filter(|_| request.check);
            let answers = answers
                .then(|| self.push_answer(heap, process, &plan, asked))
                .transpose()?;
            let names = self.scratch.len();
            for (_, own) in &request.classes {
                self.push_names(heap, process, own)?;
            }
            for group in groups.iter_mut() {
                group.prepare(self, heap, process)?;
            }
            let mut stop = self.stop_world_clean(heap, process);
            if self.layout_epoch() != layouts {
                // Another event came between: what was prepared has the numbers from before it. Whether
                // the request is out of date with it, its plan says.
                continue;
            }
            if !plan.still_holds(stop.classes().len(), self.code_epoch()) {
                // Code changed meanwhile. That alone is no reason to begin anew, or a worker that
                // installs one method after the other would hold this change up as long as it goes on.
                // A method that came meanwhile is found by the walk.
                plan = match plan_of(self, &stop)? {
                    Ok(now) if now.maps() == plan.maps() => now,
                    Ok(_) => continue,
                    Err(refusal) => return Ok(Err(refusal)),
                };
                if let Some(refusal) = self.refuse_uses(&stop, &plan, request, groups)? {
                    return Ok(Err(refusal));
                }
            }
            if !updates.iter().all(|update| update.still_holds(self, &stop)) {
                return Ok(Err(ReshapeRefusal::Stale));
            }
            if !groups.iter().all(|group| group.fits(self, &stop)) {
                continue;
            }
            let looks = Looks {
                code: self.code_reader(),
                descriptor: self.global_class(&stop, global_names::FOOTPRINT_DESCRIPTOR),
                plan: &plan,
            };
            let nil = self.nil;
            let count = |heap: &SharedHeap, oop| {
                held.iter()
                    .for_each(|held| held.count(&plan, heap, oop, nil))
            };
            let mut walked = if code.is_some() {
                stop.walk(&plan, &|heap, oop| {
                    count(heap, oop);
                    looks.wants(heap, oop)
                })
            } else if held.is_some() {
                stop.walk(&plan, &|heap, oop| {
                    count(heap, oop);
                    false
                })
            } else {
                stop.walk(&plan, &|_, _| false)
            };
            // Somebody is asked whether those contents may go: then about objects that are alive, and about
            // those of the young space too, which the walk doesn't see. Where the answer is there, the walk
            // alone says that no more would go, for it counts too many, never too few.
            if let Some(held) = &held {
                let agreed = request.agreed.as_deref().filter(|_| !request.check);
                let more = agreed.is_some_and(|agreed| held.exceeds(agreed));
                let young = stop.low_latency();
                let again = if agreed.is_some() {
                    more || young && held.asks(young)
                } else {
                    held.asks(young)
                };
                if again && !collected {
                    drop(stop);
                    heap.collect(&mut [process, self]);
                    collected = true;
                    continue;
                }
                if more {
                    return Ok(Err(ReshapeRefusal::Held));
                }
            }
            let mut counts = Changed::default();
            let mut descriptors = Vec::new();
            if let Some(code) = &code {
                let found = std::mem::take(&mut walked.wanted);
                let is_code = |oop: &Oop| looks.is_code(&stop, *oop);
                let (mut found, others): (Vec<Oop>, Vec<Oop>) =
                    found.into_iter().partition(is_code);
                descriptors = others;
                // A frozen method is found from its class, but for one that was replaced there.
                if stop.region_code_was_replaced() {
                    found.extend(stop.walk_region(&|heap, oop| looks.is_code(heap, oop)));
                }
                // The methods that come with the change, or with another one, are not among it: they have no
                // class yet.
                if code.misses_any_of(self, &found) {
                    self.scratch.truncate(mark);
                    self.scratch.extend_from_slice(&found);
                    elsewhere = found.len();
                    continue;
                }
                counts = code.counts(self, &stop, &plan);
            }
            let copies = plan.reshapes() && (!walked.instances.is_empty() || stop.low_latency());
            let beside = self.words_of_the_announcement(&stop, request, groups, updates.len());
            let room = if copies {
                stop.room_for(&plan, &walked, beside).map(Some)
            } else {
                stop.room_beside(&walked, beside).map(|()| None)
            };
            let room = match room {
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
                    return Ok(Err(ReshapeRefusal::Room(if copies {
                        format!(
                            "the instances of {} can't get their new layout: {short}",
                            self.names_of_classes(&stop, request)
                        )
                    } else {
                        format!("there is no room to tell of the change: {short}")
                    })));
                }
            };
            let mut instances = walked.instances;
            let renumbered = code.as_ref().map(|code| code.by_class());
            let renumbered = renumbered.unwrap_or_default();
            if let Some(held) = held.filter(|_| request.check) {
                let mut answer = answer(&plan, instances, &renumbered, counts, answers);
                answer.held = held.counts();
                return Ok(Ok(answer));
            }

            // From here on nothing is refused and nothing is allocated. A panic ends the process.
            for group in groups.iter() {
                group.install(self, &stop);
            }
            for update in updates {
                update.install(self, &stop);
            }
            if let Some(code) = &code {
                self.store_code(&mut stop, code);
            }
            self.move_descriptors(&stop, &plan, &descriptors, request);
            let record_of = |heap: &Heap, class| {
                let record = heap.classes().get(class);
                record.expect("the plan was made by the class table")
            };
            for (k, (class, _)) in request.classes.iter().enumerate() {
                let class = record_of(&stop, *class).class_object;
                let names = self.scratch[names + k];
                stop.set_slot(class, class_object::INSTANCE_VARIABLE_NAMES, names);
            }
            // All of it is stored. The code among it that nothing else holds dies with this collection,
            // or each event would find the code of all those before. The answer alone stays.
            let answers = answers.map(|at| self.scratch[at]);
            self.scratch.truncate(mark);
            let answers = answers.map(|answer| {
                self.scratch.push(answer);
                mark
            });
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
            if code.is_some() {
                self.drop_compiled(&mut stop);
            }
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            if let Some(room) = room {
                instances = stop.collect_with(&mut roots, &plan, room);
            } else {
                #[cfg(feature = "reshape-stress")]
                stop.verify_slots();
            }
            self.bump_code_epoch();
            #[cfg(feature = "reshape-stress")]
            let asked = !(request.classes.is_empty() && groups.is_empty() && updates.is_empty());
            #[cfg(feature = "reshape-stress")]
            let discards = {
                self.world.stress.count_epoch(asked);
                // What somebody asked for discards what it discards in a shipped build.
                !asked && self.stress_discards_alone()
            };
            #[cfg(not(feature = "reshape-stress"))]
            let discards = false;
            if !plan.maps().is_empty() || discards {
                let epoch = self.code_epoch();
                self.world.layout_epoch.store(epoch, Ordering::Release);
                #[cfg(feature = "reshape-stress")]
                {
                    let instances = instances.iter().map(|(_, n)| n).sum();
                    let renumbered = counts.renumbered;
                    let names = |class| {
                        let vars = self.declared_variables(&stop, class);
                        let vars = vars.expect("a class of the plan").into_iter();
                        vars.map(|var| var.name.into_string()).collect()
                    };
                    let stress = Arc::clone(&self.world.stress);
                    stress.note(&plan, &names, instances, renumbered, asked);
                    if asked {
                        self.note_real_epoch();
                    }
                    self.trace_event(&stop, &plan, instances, asked);
                }
            }
            drop(stop);
            return Ok(Ok(answer(&plan, instances, &renumbered, counts, answers)));
        }
    }

    /// The words that the event leaves free for its asker, who tells others of it: whoever allocates
    /// after the event may fail, and then a class has changed and nobody hears of it. Everything that can
    /// be read before is read before (`Behavior class >> primReshape:`). What is left are the change records,
    /// which name the new methods, and what `PackageManager` keeps of them.
    ///
    /// **That is bounded by the change itself**: one record for each class, one for each method, and in this one the
    /// earlier source with the names that the method used. As measured on 2027-01-01, telling of 1000 new methods
    /// allocates 1140 words for each, 140 of which live on, and of 100 replaced ones 8 times the earlier source, of
    /// which 3 live on. A collection in between frees the rest; so the numbers here are well above what
    /// lives, and the garbage of a small change goes without one. An asker that does more than that after
    /// the event has to add to them.
    fn words_of_the_announcement(
        &self,
        heap: &Heap,
        request: &LayoutRequest,
        groups: &[MethodGroup],
        updates: usize,
    ) -> usize {
        /// What doesn't depend on the change: 256 KiB.
        const ANY: usize = 32 << 10;
        const A_RECORD: usize = 512;
        const COPIES: usize = 6;
        // A source, and the literals of the code, of its blocks too: each may be a name.
        let of_method = |method: Oop| {
            let mut code = Vec::new();
            self.push_with_blocks(heap, method, &mut code);
            let literals = |&code: &Oop| heap.len(code) - method::LITERALS_START;
            let source = heap.slot(method, method::SOURCE);
            let source = rt_bytes(heap, source).map_or(0, |source| source.len().div_ceil(8));
            source + code.iter().map(literals).sum::<usize>()
        };
        let mut words = ANY + A_RECORD * (request.classes.len() + updates);
        for group in groups {
            for method in group.methods(self) {
                words += A_RECORD + COPIES * of_method(method);
            }
            let replaced = group.replaced(self, heap);
            words += COPIES * replaced.into_iter().map(of_method).sum::<usize>();
        }
        words
    }

    /// Why `plan` can't be carried out with the methods that there are: those of classes that
    /// somebody can edit which use a removed variable and that `groups` don't bring anew (§28.3,
    /// D274's third answer).
    fn refuse_uses(
        &self,
        heap: &Heap,
        plan: &ReshapePlan,
        request: &LayoutRequest,
        groups: &[MethodGroup],
    ) -> Result<Option<ReshapeRefusal>, VmError> {
        if request.keeps_uses || request.check {
            return Ok(None);
        }
        let brought: HashSet<(u64, u64)> = groups
            .iter()
            .flat_map(|group| group.selectors(self, heap))
            .map(|(class, selector)| (class.raw(), selector.raw()))
            .collect();
        let is_brought = |class, selector: Oop| {
            let class = heap.classes().get(class).map(|record| record.class_object);
            class.is_some_and(|class| brought.contains(&(class.raw(), selector.raw())))
        };
        let is_bound = |class| self.is_bound(heap, class);
        let uses = self.uses_of_removed(heap, plan, &is_bound, &is_brought)?;
        Ok((!uses.is_empty()).then_some(ReshapeRefusal::Uses(uses)))
    }

    /// Gives the descriptors `found` of temporary footprints over named variables (§4.23.4) the
    /// numbers that these have after `plan`, and their records in the authority tables too. One over
    /// a removed variable keeps its number, and its footprint is invalid from then on.
    fn move_descriptors(
        &self,
        stop: &Heap,
        plan: &ReshapePlan,
        found: &[Oop],
        request: &LayoutRequest,
    ) {
        if found.is_empty() {
            return;
        }
        let mut tables = self.authority.write();
        for &descriptor in found {
            let target = stop.slot(descriptor, fd::PLACEHOLDER_TARGET);
            let Some(map) = stop
                .class_index_of(target)
                .and_then(|class| plan.map(class))
            else {
                continue;
            };
            let number = |slot| stop.slot(descriptor, slot).small_integer_value();
            let id = number(fd::PLACEHOLDER_FOOTPRINT_ID).and_then(|id| u64::try_from(id).ok());
            let Some(id) = id else {
                continue;
            };
            let now = |slot| match map.named(slot) {
                To::At(now) => Some(now),
                To::Gone => None,
            };
            tables.move_temporary(mt_authority::FootprintId(id), &now);
            // What the program reads is the variable's number, which the layout stress's own events
            // leave alone: they change no class that a request names.
            let first =
                number(fd::PLACEHOLDER_FIRST).and_then(|first| u32::try_from(first - 1).ok());
            if !request.classes.is_empty()
                && let Some(now) = first.filter(|first| *first < map.old_named()).and_then(now)
            {
                stop.set_slot(descriptor, fd::PLACEHOLDER_FIRST, small(i64::from(now) + 1));
            }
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

/// What became of each class of `plan`, of which there are `instances` and as many code objects with
/// new numbers as `renumbered` says, `answer` the place of the image's Array in the scratch.
fn answer(
    plan: &ReshapePlan,
    instances: Vec<(ClassIndex, u64)>,
    renumbered: &HashMap<ClassIndex, usize>,
    counts: Changed,
    answer: Option<usize>,
) -> Reshaped {
    let instances: HashMap<ClassIndex, u64> = instances.into_iter().collect();
    let classes = plan.maps().iter().map(|map| ReshapedClass {
        class: map.class(),
        instances: instances.get(&map.class()).copied().unwrap_or(0),
        renumbered: renumbered.get(&map.class()).copied().unwrap_or(0),
    });
    Reshaped {
        classes: classes.collect(),
        held: Vec::new(),
        answer,
        counts: Changed {
            instances: instances.values().sum::<u64>() as usize,
            ..counts
        },
    }
}

/// How many instances of each class of a plan hold something other than `nil` in the variables that they
/// would lose, which a check counts, on several threads at once.
struct Held {
    /// For each class of the plan the numbers of those variables, each with its count.
    lost: Vec<Vec<(usize, AtomicU64)>>,
}

impl Held {
    fn of(plan: &ReshapePlan) -> Held {
        let lost = |map: &SlotMap| {
            let gone = (0..map.old_named()).filter(|slot| map.named(*slot) == To::Gone);
            gone.map(|slot| (slot as usize, AtomicU64::new(0)))
                .collect()
        };
        Held {
            lost: plan.maps().iter().map(lost).collect(),
        }
    }

    /// One more object that the walk met under `plan`, whose classes are those that this was made with.
    fn count(&self, plan: &ReshapePlan, heap: &SharedHeap, oop: Oop, nil: Oop) {
        let Some(at) = plan.position(heap.class_index(oop)) else {
            return;
        };
        if self.lost[at].is_empty() || heap.is_remote(oop) {
            return;
        }
        for (slot, holders) in &self.lost[at] {
            if heap.slot(oop, *slot) != nil {
                holders.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Whether the counts need a collection before them: something is held that perhaps nothing reaches, or
    /// objects of a young space may lose a variable too.
    fn asks(&self, young_space: bool) -> bool {
        let held = |(_, holders): &(usize, AtomicU64)| holders.load(Ordering::Relaxed) > 0;
        self.lost
            .iter()
            .flatten()
            .any(|lost| young_space || held(lost))
    }

    /// Whether more instances, of all classes together, hold something in one of the variables than `agreed`
    /// has for it.
    fn exceeds(&self, agreed: &[u64]) -> bool {
        let most = self.lost.iter().map(Vec::len).max().unwrap_or(0);
        (0..most).any(|k| {
            let holders = self.lost.iter().filter_map(|lost| lost.get(k));
            let holders = holders.map(|(_, holders)| holders.load(Ordering::Relaxed));
            holders.sum::<u64>() > agreed.get(k).copied().unwrap_or(0)
        })
    }

    fn counts(&self) -> Vec<Vec<u64>> {
        let counts = |lost: &Vec<(usize, AtomicU64)>| {
            let count = |(_, holders): &(usize, AtomicU64)| holders.load(Ordering::Relaxed);
            lost.iter().map(count).collect()
        };
        self.lost.iter().map(counts).collect()
    }
}

/// What the event's walk looks for where slot numbers change, on several threads at once.
struct Looks<'a> {
    code: CodeReader,
    descriptor: Option<ClassIndex>,
    plan: &'a ReshapePlan,
}

impl Looks<'_> {
    /// Code of a class whose numbers change.
    fn is_code(&self, heap: &SharedHeap, oop: Oop) -> bool {
        let class = self.code.class_of(heap, oop);
        class.is_some_and(|class| moving(self.plan, class).is_some())
    }

    fn wants(&self, heap: &SharedHeap, oop: Oop) -> bool {
        // The descriptor of a temporary footprint alone has a target. What covers indexed slots, which
        // are counted from the first of them, says so by its record (`AuthorityTables::move_temporary`).
        (Some(heap.class_index(oop)) == self.descriptor && heap.tag(oop) == Tag::VALUE)
            || self.is_code(heap, oop)
    }
}

/// A class of `maps` whose instances lose a variable and get another one, of which the change of
/// `changed` doesn't say whether they are one: the class and the names of both.
fn unsaid<'a>(
    maps: &'a [SlotMap],
    changed: &HashMap<ClassIndex, &[String]>,
) -> Option<(ClassIndex, &'a str, &'a str)> {
    let changed = maps.iter().filter(|map| changed.contains_key(&map.class()));
    changed.into_iter().find_map(|map| {
        let gone = (0..map.old_named()).find(|slot| map.named(*slot) == To::Gone)?;
        let added = map.from().iter().position(Option::is_none)?;
        let (lost, got) = (&map.old_vars()[gone as usize], &map.new_vars()[added]);
        Some((map.class(), &*lost.name, &*got.name))
    })
}

/// Two variables of one name.
fn same_name(layout: &[Var]) -> Option<(&Var, &Var)> {
    let mut seen: HashMap<&str, &Var> = HashMap::with_capacity(layout.len());
    layout
        .iter()
        .find_map(|var| Some((seen.insert(&var.name, var)?, var)))
}

/// Debug builds, for the tests: the event without the primitive that asks for it.
#[cfg(debug_assertions)]
pub mod by_hand {
    pub use super::Changed;
    use super::*;

    /// What the event does to the epochs, with no layout changed: every attempt that is open now
    /// runs no further instruction.
    pub fn move_layout_epoch(interp: &mut Interpreter) {
        interp.bump_code_epoch();
        let epoch = interp.code_epoch();
        interp.world.layout_epoch.store(epoch, Ordering::Release);
    }

    /// Gives each class of `own` these variables of its own, `renamed` saying which got another name.
    /// A method that uses a removed variable doesn't refuse the change: its access signals. The text
    /// of a refusal otherwise.
    pub fn change(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        own: Vec<(ClassIndex, Vec<String>)>,
        renamed: Vec<(ClassIndex, String, String)>,
    ) -> Result<Result<Changed, String>, VmError> {
        change_with_pauses(interp, heap, process, own, renamed, &|| false)
    }

    /// [`change`] whose plan is of no class whenever `pauses` says so, as it is asked for each plan: as an event
    /// of the layout stress is while an operation needs the declared order.
    pub fn change_with_pauses(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        own: Vec<(ClassIndex, Vec<String>)>,
        renamed: Vec<(ClassIndex, String, String)>,
        pauses: &dyn Fn() -> bool,
    ) -> Result<Result<Changed, String>, VmError> {
        let request = LayoutRequest {
            classes: own,
            renamed: Some(renamed),
            epoch: interp.asked_layout_epoch(),
            check: false,
            agreed: None,
            keeps_uses: true,
        };
        let nothing = LayoutRequest {
            epoch: request.epoch,
            ..LayoutRequest::default()
        };
        let mark = interp.scratch.len();
        let plan = |interp: &Interpreter, heap: &Heap| {
            interp.plan_of(heap, if pauses() { &nothing } else { &request })
        };
        let done = interp.reshape_prepared(heap, process, &plan, &request, &mut [], &[], false);
        interp.scratch.truncate(mark);
        Ok(match done? {
            Ok(done) => Ok(done.counts),
            Err(refusal) => Err(format!("{refusal:?}")),
        })
    }

    /// The class `name`, by the class table alone.
    fn class_named(heap: &Heap, name: &str) -> ClassIndex {
        let mut classes = heap.classes().iter();
        let is_it = |oop: Oop| oop.is_reference() && heap.bytes(oop) == name.as_bytes();
        classes
            .find(|(_, record)| is_it(record.name_symbol))
            .unwrap()
            .0
    }

    /// The class `name`, its superclass and its whole layout, as they are now.
    pub fn layout(heap: &Heap, name: &str) -> (ClassIndex, Option<ClassIndex>, Vec<Var>) {
        let class = class_named(heap, name);
        let mut line = vec![class];
        while let Some(above) = heap.classes().get(line[line.len() - 1]).unwrap().superclass {
            line.push(above);
        }
        let mut vars = Vec::new();
        for class in line.iter().rev() {
            let object = heap.classes().get(*class).unwrap().class_object;
            let names = heap.slot(object, class_object::INSTANCE_VARIABLE_NAMES);
            if names != heap.nil() {
                for k in 0..heap.len(names) {
                    let name = String::from_utf8_lossy(heap.bytes(heap.slot(names, k)));
                    vars.push(Var::new(*class, name.as_ref()));
                }
            }
        }
        (class, line.get(1).copied(), vars)
    }

    /// The variables that the code compiled for `name` goes to by an entry, free entries left out:
    /// what each was called, and what it is called in each class that has it, as `name of
    /// declarer`.
    pub fn entries(interp: &Interpreter, heap: &Heap, name: &str) -> Vec<Vec<String>> {
        let name_of = |class: ClassIndex| {
            let name = heap.classes().get(class).unwrap().name_symbol;
            String::from_utf8_lossy(heap.bytes(name)).into_owned()
        };
        let text = |var: &Var| format!("{} of {}", var.name, name_of(var.declarer));
        let class = class_named(heap, name);
        let entries = interp.world.variable_lists.entries_of(class).into_iter();
        let texts = entries.map(|(called, places)| {
            let places = places.into_iter().map(|(class, slot)| {
                let (_, _, layout) = layout(heap, &name_of(class));
                text(&layout[slot as usize])
            });
            std::iter::once(text(&called)).chain(places).collect()
        });
        texts.collect()
    }
}
