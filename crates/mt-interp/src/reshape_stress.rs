//! **Layouts that change at every moment** (§28.3; slices WS-LY3 and WS-LY5): a test build, never
//! shipped (`--features reshape-stress`, `manytalk`'s takes the heap verifier along).
//!
//! A program names its variables and never their slots, so it must not notice when they change their
//! places. With `MANYTALK_RESHAPE_STRESS=n` in the environment every n-th quantum of the session begins
//! with the event of a changed layout ([`crate::reshaping`]). It picks a few classes at random from
//! the seed `n` and puts the variables that each declares into another **order**, mostly with a
//! **hidden variable** among them, which holds `nil` and is no one's, or takes that away again. The
//! classes below follow. What the event does is the real thing: the stop, the walk, the room, other
//! numbers in the code, the visit of every root, the copy, the epochs. A forgotten holder of a slot
//! number, a shifted indexed part or another length then show as a failing test. `_MODE=order` or
//! `=size` does one of the two alone.
//!
//! # What a program is told
//!
//! The class objects keep the names in their declared order, without the hidden one, and the order in
//! the instances is kept here ([`Stress`]). So whatever takes a number from a program, or from a
//! compiler of the image, counts the declared variables, and the runtime finds the slot
//! ([`Interpreter::slot_of_number`]). Where code is compiled, assembled or read back, or a class is
//! defined, every class has its declared order for the length of the operation
//! ([`Interpreter::without_hidden_variables`]); the next event changes the new code with the rest.
//!
//! A class that the runtime protects or knows by name is never picked, nor one above it
//! ([`Interpreter::picks`]): its layout can't change in a shipped build either.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use mt_authority::precedence::Mark;
use mt_core::layout::{class_object, well_known_classes};
use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
use mt_core::rng::Xorshift64Star;
use mt_core::{Branch, ClassIndex, Format, Oop};
use mt_heap::Heap;
use mt_process::Process;

use crate::reshaping::{LayoutRequest, Layouts};
use crate::runtime::rt_slot;
use crate::{Interpreter, VmError};

/// The hidden variable's name, which no source can write.
const HIDDEN: &str = "(hidden)";

/// Kernel classes whose slots the runtime numbers and that its own tables don't name: the facilities
/// of class-side variables, which the host builds in their shipped size (`mt_boot::declared`), and the
/// receiver of the string primitives.
const KNOWN_BY_SLOT: [&str; 4] = [
    "DynamicBinding",
    "ProcessLocal",
    "StringBuilder",
    "WriteOnce",
];

/// How many classes an event changes, at most.
const PICKED: usize = 24;

/// The own slots of a class's instances: in each the number of a variable among those that the class
/// declares, `None` for the hidden one.
type Order = Vec<Option<u32>>;

/// The state of the stress, one for the session.
#[derive(Debug)]
pub(crate) struct Stress {
    /// The classes whose instances don't have the variables in their declared order. Written in the
    /// stop alone.
    orders: Mutex<BTreeMap<ClassIndex, Order>>,
    /// In a control run, which changes nothing: the classes that would have another order. An operation
    /// that needs the declared one makes its events for them too, so a control run has about as many events as
    /// the run that it is compared with.
    would_have: Mutex<BTreeSet<ClassIndex>>,
    /// How many operations are under way that need the declared order: until they are done no class
    /// loses it.
    paused: AtomicUsize,
    /// The epoch of the last real change, which a change compares ([`LayoutRequest`]).
    real_epoch: AtomicU64,
    /// How many of the code epochs are the stress's own. What a program is told leaves them out, or
    /// whoever watches the code of others would take each event for a change by a stranger.
    own_epochs: AtomicU64,
    quanta: AtomicU64,
    rng: Mutex<Xorshift64Star>,
    /// Events, classes that got another order and classes that got their own back, instances that were
    /// copied, code objects that were renumbered.
    done: [AtomicU64; 5],
}

/// Every how many quanta, from the environment; 0 for never.
fn every() -> u64 {
    static EVERY: OnceLock<u64> = OnceLock::new();
    *EVERY.get_or_init(|| {
        let n = std::env::var("MANYTALK_RESHAPE_STRESS").ok();
        n.and_then(|n| n.parse().ok()).unwrap_or(0)
    })
}

/// What an event does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    /// It changes layouts.
    Layouts,
    /// It discards every open attempt, as a change does, and changes nothing.
    Discard,
    /// It advances the code epoch, as any saved method does, and changes nothing.
    Epoch,
}

fn what() -> What {
    static WHAT: OnceLock<What> = OnceLock::new();
    *WHAT.get_or_init(|| {
        let control = std::env::var("MANYTALK_RESHAPE_STRESS_CONTROL");
        match control.as_deref() {
            Ok("discard") => What::Discard,
            Ok("epoch") => What::Epoch,
            Ok(other) => panic!("MANYTALK_RESHAPE_STRESS_CONTROL: discard or epoch, not {other}"),
            Err(_) => What::Layouts,
        }
    })
}

/// Which changes of a layout the events make: `(order, size)`.
fn mode() -> (bool, bool) {
    static MODE: OnceLock<(bool, bool)> = OnceLock::new();
    *MODE.get_or_init(
        || match std::env::var("MANYTALK_RESHAPE_STRESS_MODE").as_deref() {
            Ok("order") => (true, false),
            Ok("size") => (false, true),
            Ok(other) => panic!("MANYTALK_RESHAPE_STRESS_MODE: order or size, not {other}"),
            Err(_) => (true, true),
        },
    )
}

/// As long as it lives every class keeps its declared order.
pub(crate) struct Quiet(Arc<Stress>);

impl Drop for Quiet {
    fn drop(&mut self) {
        self.0.paused.fetch_sub(1, Ordering::AcqRel);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `class` and every class above it.
fn line(heap: &Heap, class: ClassIndex) -> impl Iterator<Item = ClassIndex> + '_ {
    let above = |class: &ClassIndex| heap.classes().get(*class)?.superclass;
    std::iter::successors(Some(class), above)
}

impl Stress {
    pub(crate) fn new() -> Stress {
        Stress {
            orders: Mutex::default(),
            would_have: Mutex::default(),
            paused: AtomicUsize::new(0),
            real_epoch: AtomicU64::new(0),
            own_epochs: AtomicU64::new(0),
            quanta: AtomicU64::new(0),
            rng: Mutex::new(Xorshift64Star::new(every())),
            done: Default::default(),
        }
    }

    /// The epoch of the last change that somebody asked for.
    pub(crate) fn real_epoch(&self) -> u64 {
        self.real_epoch.load(Ordering::Acquire)
    }

    /// Notes what the event has done, in its stop: for each class of the plan the order of the
    /// variables that it declares, by its maps and the `names` that it has then.
    pub(crate) fn note(
        &self,
        plan: &ReshapePlan,
        names: &dyn Fn(ClassIndex) -> Vec<String>,
        instances: u64,
        renumbered: usize,
        asked: bool,
    ) {
        let mut orders = lock(&self.orders);
        for map in plan.maps() {
            let class = map.class();
            let names = names(class);
            let own = map.new_vars().iter().filter(|var| var.declarer == class);
            let order: Order = own
                .map(|var| names.iter().position(|name| **name == *var.name))
                .map(|number| number.map(|number| number as u32))
                .collect();
            if order.iter().copied().eq((0..names.len() as u32).map(Some)) {
                let had = orders.remove(&class).is_some();
                self.done[2].fetch_add(u64::from(had), Ordering::Relaxed);
            } else if orders.insert(class, order.clone()) != Some(order) {
                self.done[1].fetch_add(1, Ordering::Relaxed);
            }
        }
        if !asked {
            self.done[0].fetch_add(1, Ordering::Relaxed);
        }
        self.done[3].fetch_add(instances, Ordering::Relaxed);
        self.done[4].fetch_add(renumbered as u64, Ordering::Relaxed);
    }

    /// How many of the code epochs are the stress's.
    pub(crate) fn own_epochs(&self) -> u64 {
        self.own_epochs.load(Ordering::Acquire)
    }

    /// One more code epoch, in the stop of the event that made it.
    pub(crate) fn count_epoch(&self, asked: bool) {
        self.own_epochs
            .fetch_add(u64::from(!asked), Ordering::AcqRel);
    }

    /// The order in which `class`'s instances have its own variables, where it isn't the declared one.
    pub(crate) fn order_of(&self, class: ClassIndex) -> Option<Order> {
        lock(&self.orders).get(&class).cloned()
    }

    /// The classes that have another order than the declared one, or in a control run would have it.
    fn reordered(&self) -> Vec<ClassIndex> {
        if what() == What::Layouts {
            lock(&self.orders).keys().copied().collect()
        } else {
            lock(&self.would_have).iter().copied().collect()
        }
    }

    /// Notes what an event with `picks` would have done, in a control run.
    fn note_what_would_be(&self, picks: &HashMap<ClassIndex, Option<Order>>) {
        let paused = self.paused.load(Ordering::Acquire) > 0;
        let mut would_have = lock(&self.would_have);
        for (class, order) in picks {
            match order {
                Some(_) if paused => {}
                Some(order) if !(0..).map(Some).take(order.len()).eq(order.iter().copied()) => {
                    would_have.insert(*class);
                }
                _ => {
                    would_have.remove(class);
                }
            }
        }
    }
}

/// `own`, the variables that `class` declares, as its instances have them.
pub(crate) fn in_order(
    class: ClassIndex,
    own: Vec<Var>,
    order: Option<&[Option<u32>]>,
) -> Vec<Var> {
    let Some(order) = order else { return own };
    let var = |number: &Option<u32>| {
        number.map_or_else(
            // A name of its own for each class: two lost ones and one that is new, all of one name, would be
            // paired in one class and not in the class below.
            || Var::new(class, format!("{HIDDEN} {}", class.get())),
            |number| own[number as usize].clone(),
        )
    };
    order.iter().map(var).collect()
}

impl Interpreter {
    /// The change in whose stop this is called is one that somebody asked for.
    pub(crate) fn note_real_epoch(&self) {
        let epoch = self.told_code_epoch();
        self.world.stress.real_epoch.store(epoch, Ordering::Release);
    }

    /// How many hidden variables the instances of `class` have.
    pub(crate) fn hidden_slots(&self, heap: &Heap, class: ClassIndex) -> usize {
        let orders = lock(&self.world.stress.orders);
        if orders.is_empty() {
            return 0;
        }
        let orders = line(heap, class).filter_map(|class| orders.get(&class));
        orders.flatten().filter(|number| number.is_none()).count()
    }

    /// The named slot of the instances of `class` that has the variable with the number `number`, which
    /// counts the declared ones, inherited first.
    pub(crate) fn slot_in_order(&self, heap: &Heap, class: ClassIndex, number: usize) -> usize {
        let orders = lock(&self.world.stress.orders);
        if orders.is_empty() {
            return number;
        }
        for class in line(heap, class) {
            let Some(record) = heap.classes().get(class) else {
                break;
            };
            let above = record
                .superclass
                .and_then(|class| heap.classes().get(class));
            let first = above.map_or(0, |record| record.instance_size as usize);
            let hidden = |class| -> usize {
                let orders = line(heap, class).filter_map(|class| orders.get(&class));
                orders.flatten().filter(|number| number.is_none()).count()
            };
            let declared_above = first - record.superclass.map_or(0, hidden);
            if number >= declared_above {
                let own = (number - declared_above) as u32;
                let place = match orders.get(&class) {
                    Some(order) => order.iter().position(|number| *number == Some(own)),
                    None => Some(own as usize),
                };
                return first + place.expect("a declared variable has a slot");
            }
        }
        number
    }

    /// The class whose instances `oop`, a class object, a method or a block, is about.
    pub(crate) fn class_of_code_or_scope(&self, heap: &Heap, oop: Oop) -> Option<ClassIndex> {
        let code = oop.is_reference().then(|| self.code_class(heap, oop));
        code.flatten()
            .or_else(|| self.recorded_behavior_index(heap, oop))
    }

    /// Every class has its declared order until the answer is dropped, where one in the line of `class`
    /// has another now, or `class` is `None`. A GC point then.
    pub(crate) fn in_declared_order(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        class: Option<ClassIndex>,
    ) -> Option<Quiet> {
        let other = {
            let orders = self.world.stress.reordered();
            match class {
                Some(class) => line(heap, class).any(|class| orders.contains(&class)),
                None => !orders.is_empty(),
            }
        };
        other.then(|| self.without_hidden_variables(heap, process))
    }

    /// At the beginning of a quantum: the event, if it is due.
    #[inline]
    pub(crate) fn stress_layouts(&mut self, heap: &mut Heap, process: &mut Process) {
        let every = every();
        let stress = &self.world.stress;
        if every == 0 || stress.quanta.fetch_add(1, Ordering::Relaxed) % every != every - 1 {
            return;
        }
        // §16.8.2: as every change of code, where changes keep discarding a transaction.
        if self.authority.precedence().holds_back(Mark::CODE) {
            return;
        }
        let result = self
            .picks(heap)
            .and_then(|picks| self.give_orders(heap, process, &picks));
        result.expect("the layout stress");
    }

    /// Gives every class its declared order back, and lets none lose it until the answer is dropped: a
    /// change that somebody asked for finds the layouts that its caller knows. A GC point.
    pub(crate) fn without_hidden_variables(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Quiet {
        let quiet = Quiet(Arc::clone(&self.world.stress));
        quiet.0.paused.fetch_add(1, Ordering::AcqRel);
        loop {
            let orders = self.world.stress.reordered();
            if orders.is_empty() {
                break;
            }
            let declared = orders.into_iter().map(|class| (class, None)).collect();
            let cleared = self.give_orders(heap, process, &declared);
            cleared.expect("the layout stress");
        }
        quiet
    }

    /// Whether the events are to discard every attempt, as a change does, and change no layout
    /// (`MANYTALK_RESHAPE_STRESS_CONTROL=discard`; `epoch` only advances the code epoch): the control
    /// runs, with about as many events. What fails there too fails because attempts are discarded, and not because of
    /// a layout.
    pub(crate) fn stress_discards_alone(&self) -> bool {
        every() > 0 && what() == What::Discard
    }

    /// The event that gives each class of `orders` this order of its own variables, `None` for the
    /// declared one.
    fn give_orders(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        orders: &HashMap<ClassIndex, Option<Order>>,
    ) -> Result<(), VmError> {
        let request = LayoutRequest {
            renamed: Some(Vec::new()),
            ..LayoutRequest::default()
        };
        let changes = what() == What::Layouts;
        if !changes {
            self.world.stress.note_what_would_be(orders);
        }
        let plan = |interp: &Interpreter, heap: &Heap| {
            let paused = interp.world.stress.paused.load(Ordering::Acquire) > 0;
            let mut own = HashMap::new();
            // Another worker may have changed what a class declares since the orders were made.
            let fits = |order: &Order, vars: &[Var]| {
                let declared = order.iter().flatten().count();
                declared == vars.len()
            };
            for (&class, order) in orders
                .iter()
                .filter(|(_, order)| changes && (!paused || order.is_none()))
            {
                let vars = interp.declared_variables(heap, class)?;
                if order.as_ref().is_some_and(|order| !fits(order, &vars)) {
                    continue;
                }
                let vars = in_order(class, vars, order.as_deref());
                let names = vars.into_iter().map(|var| var.name.into_string());
                own.insert(class, names.collect::<Vec<String>>());
            }
            let after: HashMap<ClassIndex, &[String]> =
                own.iter().map(|(class, own)| (*class, &**own)).collect();
            let before = HashMap::new();
            let [mut old, mut new] = [&before, &after].map(Layouts::new);
            let mut maps = Vec::new();
            for class in Self::at_or_below(heap, &after.keys().copied().collect()) {
                let record = heap.classes().get(class).expect("a class of the table");
                let [old, new] = [old.of(interp, heap, class)?, new.of(interp, heap, class)?];
                assert_eq!(old.len(), record.instance_size as usize, "{class:?}");
                let map = SlotMap::of(LayoutChange {
                    class,
                    superclass: record.superclass,
                    ephemeron: record.format == Format::Ephemeron,
                    old: old.to_vec(),
                    new: new.to_vec(),
                    renamed: Vec::new(),
                });
                maps.push(map.expect("the same variables, a hidden one more or less"));
            }
            let plan = ReshapePlan::new(maps, heap.classes().len(), interp.code_epoch());
            Ok(Ok(plan.expect("every class below a picked one")))
        };
        let mark = self.scratch.len();
        let result = self.reshape_prepared(heap, process, &plan, &request, &mut [], &[], false);
        self.scratch.truncate(mark);
        match result? {
            Ok(_) => Ok(()),
            // A full heap is no reason to fail: the program goes on with the layouts it has.
            Err(crate::reshaping::ReshapeRefusal::Room(_)) => Ok(()),
            Err(refusal) => panic!("{refusal:?}"),
        }
    }

    /// With `MANYTALK_RESHAPE_STRESS_REPORT=all`: a line for each event, the classes with their numbers
    /// (the heap verifier names a class by its number) and their sizes before and after.
    pub(crate) fn trace_event(&self, heap: &Heap, plan: &ReshapePlan, instances: u64, asked: bool) {
        static ALL: OnceLock<bool> = OnceLock::new();
        let all =
            || std::env::var("MANYTALK_RESHAPE_STRESS_REPORT").is_ok_and(|what| what == "all");
        if !*ALL.get_or_init(all) {
            return;
        }
        let maps = plan.maps().iter();
        let changes: Vec<String> = maps
            .map(|map| {
                let (name, number) = (self.name_of(heap, map.class()), map.class().get());
                format!("{name} ({number}) {}>{}", map.old_named(), map.new_named())
            })
            .collect();
        let who = if asked { "asked" } else { "stress" };
        eprintln!(
            "layouts, {who}, {instances} instances: {}",
            changes.join(", ")
        );
    }

    /// Classes for an event, at most [`PICKED`], each with a random order of its own variables:
    /// ordinary identity classes that the runtime neither protects nor knows by name, nor any class
    /// below them.
    fn picks(&self, heap: &Heap) -> Result<HashMap<ClassIndex, Option<Order>>, VmError> {
        let mut picks = HashMap::new();
        let known: HashSet<ClassIndex> = (0..well_known_classes::NAMES.len())
            .filter_map(|k| self.well_known_class(k))
            .chain(self.kernel_classes())
            .collect();
        // Who stands above a class that keeps its layout keeps its own.
        let (mut all, mut kept) = (Vec::new(), HashSet::new());
        for (class, _) in heap.classes().iter() {
            all.push(class);
            if known.contains(&class) || !self.may_hide(heap, class)? {
                kept.extend(line(heap, class));
            }
        }
        let (orders, sizes) = mode();
        for _ in 0..PICKED {
            let mut rng = lock(&self.world.stress.rng);
            let class = all[rng.next_below(all.len() as u64) as usize];
            if kept.contains(&class) {
                continue;
            }
            let declared = self.declared_variables(heap, class)?.len() as u32;
            let mut order: Order = (0..declared).map(Some).collect();
            if orders {
                for k in (1..order.len()).rev() {
                    order.swap(k, rng.next_below(k as u64 + 1) as usize);
                }
            }
            if sizes && rng.next_below(3) > 0 {
                let at = rng.next_below(order.len() as u64 + 1) as usize;
                order.insert(at, None);
            }
            picks.insert(class, Some(order));
        }
        Ok(picks)
    }

    fn may_hide(&self, heap: &Heap, class: ClassIndex) -> Result<bool, VmError> {
        let Some(record) = heap.classes().get(class) else {
            return Ok(false);
        };
        let object = record.class_object;
        if record.branch != Branch::Identity
            || record.format != Format::Pointers
            || !object.is_reference()
        {
            return Ok(false);
        }
        let is_nil = |oop: Oop| !oop.is_reference() || oop == self.nil();
        // A metaclass's instance is a class object, and an escape schema accounts for every slot.
        Ok(is_nil(rt_slot(heap, object, class_object::THIS_CLASS)?)
            && is_nil(rt_slot(heap, object, class_object::DESCRIPTOR)?)
            && !KNOWN_BY_SLOT.contains(&self.name_of(heap, class).as_str())
            && self.refuse_kind(heap, class)?.is_ok())
    }
}

/// At the end of a process that was under stress: what the stress did, so that a run that did nothing
/// doesn't pass for one.
impl Drop for Stress {
    fn drop(&mut self) {
        let [events, got, lost, copied, renumbered] =
            self.done.each_ref().map(|n| n.load(Ordering::Relaxed));
        if events > 0 && std::env::var_os("MANYTALK_RESHAPE_STRESS_REPORT").is_some() {
            eprintln!(
                "layout stress: {events} events, {got} orders given, {lost} taken back, {copied} instances, {renumbered} code objects renumbered"
            );
        }
    }
}
