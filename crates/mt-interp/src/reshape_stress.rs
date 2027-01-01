//! **Layouts that change at every moment** (§28.3; slice WS-LY3): a test build, never shipped
//! (`--features reshape-stress`, `manytalk`'s takes the heap verifier along).
//!
//! No variable of a program moves when a class gets another one behind it, so a program must not
//! notice. With `MANYTALK_RESHAPE_STRESS=n` in the environment every n-th quantum of the session
//! begins with the event of a changed layout ([`crate::reshaping`]), which gives a few classes, picked
//! at random from the seed `n`, a **hidden variable** behind their own or takes it from them again. It
//! holds `nil`, has no name and is no one's: `instVarAt:` doesn't reach it. What the event does is the
//! real thing: the stop, the walk, the room, the visit of every root, the copy, the epochs. Shifted
//! indexed parts, other lengths, a forgotten holder of a slot number then show as a failing test.
//!
//! A class that the runtime protects or knows by name is never picked ([`Interpreter::picks`]): its
//! layout can't change in a shipped build either. A class below doesn't inherit the hidden variable.

use std::collections::{BTreeSet, HashSet};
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

/// The facilities of class-side variables, which the host builds in their shipped size
/// (`mt_boot::declared`): kernel classes that the runtime's own tables don't name.
const BUILT_BY_THE_HOST: [&str; 3] = ["DynamicBinding", "ProcessLocal", "WriteOnce"];

/// How many classes an event changes, at most.
const PICKED: usize = 24;

/// The state of the stress, one for the session.
#[derive(Debug)]
pub(crate) struct Stress {
    /// The classes that have a hidden variable. Written in the stop alone.
    hidden: Mutex<BTreeSet<ClassIndex>>,
    /// How many real changes are under way: until they are done no class gets a hidden variable.
    paused: AtomicUsize,
    /// The epoch of the last real change, which a change compares ([`LayoutRequest`]).
    real_epoch: AtomicU64,
    /// How many of the code epochs are the stress's own. What a program is told leaves them out, or
    /// whoever watches the code of others would take each event for a change by a stranger.
    own_epochs: AtomicU64,
    quanta: AtomicU64,
    rng: Mutex<Xorshift64Star>,
    /// Events, classes that got a variable and classes that lost it, instances that were copied.
    done: [AtomicU64; 4],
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

/// As long as it lives no class gets a hidden variable.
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
            hidden: Mutex::default(),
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

    /// Notes what the event has done, in its stop.
    pub(crate) fn note(&self, plan: &ReshapePlan, instances: u64, asked: bool) {
        let mut hidden = lock(&self.hidden);
        let is_hidden = |vars: &[Var]| vars.last().is_some_and(|var| &*var.name == HIDDEN);
        for map in plan.maps() {
            if is_hidden(map.new_vars()) {
                hidden.insert(map.class());
                self.done[1].fetch_add(1, Ordering::Relaxed);
            } else if is_hidden(map.old_vars()) {
                hidden.remove(&map.class());
                self.done[2].fetch_add(1, Ordering::Relaxed);
            }
        }
        if !asked {
            self.done[0].fetch_add(1, Ordering::Relaxed);
        }
        self.done[3].fetch_add(instances, Ordering::Relaxed);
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

    /// How many hidden variables an instance of `class` has.
    pub(crate) fn hidden_in(&self, class: ClassIndex) -> usize {
        usize::from(lock(&self.hidden).contains(&class))
    }
}

impl Interpreter {
    /// The change in whose stop this is called is one that somebody asked for.
    pub(crate) fn note_real_epoch(&self) {
        let epoch = self.told_code_epoch();
        self.world.stress.real_epoch.store(epoch, Ordering::Release);
    }

    /// How many hidden variables `oop` has.
    pub(crate) fn hidden_slots(&self, heap: &Heap, oop: Oop) -> usize {
        let class = heap.class_index_of(oop);
        class.map_or(0, |class| self.world.stress.hidden_in(class))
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
            .and_then(|picks| self.toggle(heap, process, &|_, _| picks.clone()));
        result.expect("the layout stress");
    }

    /// Takes every hidden variable away and lets none come until the answer is dropped: a change that
    /// somebody asked for finds the layouts that its caller knows. A GC point.
    pub(crate) fn without_hidden_variables(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Quiet {
        let quiet = Quiet(Arc::clone(&self.world.stress));
        quiet.0.paused.fetch_add(1, Ordering::AcqRel);
        // One event after the other: a plan names no class together with one above it.
        while !lock(&self.world.stress.hidden).is_empty() {
            let hidden = |interp: &Interpreter, heap: &Heap| {
                let hidden = lock(&interp.world.stress.hidden);
                let is_top = |class: &ClassIndex| {
                    !line(heap, *class)
                        .skip(1)
                        .any(|above| hidden.contains(&above))
                };
                hidden.iter().copied().filter(is_top).collect()
            };
            let cleared = self.toggle(heap, process, &hidden);
            cleared.expect("the layout stress");
        }
        quiet
    }

    /// Whether the events are to discard every attempt, as a change does, and change no layout
    /// (`MANYTALK_RESHAPE_STRESS_CONTROL=discard`; `epoch` only advances the code epoch): the control
    /// runs. What fails there too fails because attempts are discarded, and not because of a layout.
    pub(crate) fn stress_discards_alone(&self) -> bool {
        every() > 0 && what() == What::Discard
    }

    /// The event for the classes that `classes` names when it is asked, which it is in the stop too:
    /// each gets a hidden variable, or loses the one it has.
    fn toggle(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        classes: &dyn Fn(&Interpreter, &Heap) -> Vec<ClassIndex>,
    ) -> Result<(), VmError> {
        let request = LayoutRequest::default();
        let plan = |interp: &Interpreter, heap: &Heap| {
            let paused = interp.world.stress.paused.load(Ordering::Acquire) > 0;
            let none = std::collections::HashMap::new();
            let mut layouts = Layouts::new(&none);
            let mut maps = Vec::new();
            for class in classes(interp, heap) {
                let had = interp.world.stress.hidden_in(class) > 0;
                if paused && !had {
                    continue;
                }
                let record = heap.classes().get(class).expect("a picked class");
                let names = layouts.of(interp, heap, class)?;
                let with = names.iter().cloned().chain([Var::new(class, HIDDEN)]);
                let (names, with) = (names.to_vec(), with.collect());
                let (old, new) = if had { (with, names) } else { (names, with) };
                assert_eq!(old.len(), record.instance_size as usize, "{class:?}");
                let map = SlotMap::of(LayoutChange {
                    class,
                    superclass: record.superclass,
                    ephemeron: record.format == Format::Ephemeron,
                    old,
                    new,
                    renamed: Vec::new(),
                });
                maps.push(map.expect("one more variable, or one less"));
            }
            let plan = ReshapePlan::new(maps, heap.classes().len(), interp.code_epoch());
            Ok(Ok(plan.expect("no class of the plan is below another")))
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

    /// Classes for an event, at most [`PICKED`], none of them above or below another: ordinary
    /// identity classes that the runtime neither protects nor knows by name.
    fn picks(&self, heap: &Heap) -> Result<Vec<ClassIndex>, VmError> {
        if what() != What::Layouts {
            return Ok(Vec::new());
        }
        let known: HashSet<ClassIndex> = (0..well_known_classes::NAMES.len())
            .filter_map(|k| self.well_known_class(k))
            .chain(self.kernel_classes())
            .collect();
        let all: Vec<ClassIndex> = heap.classes().iter().map(|(class, _)| class).collect();
        let mut picks: Vec<ClassIndex> = Vec::new();
        for _ in 0..PICKED {
            let at = lock(&self.world.stress.rng).next_below(all.len() as u64);
            let class = all[at as usize];
            if line(heap, class).any(|above| picks.contains(&above))
                || picks
                    .iter()
                    .any(|&pick| line(heap, pick).any(|above| above == class))
                || known.contains(&class)
                || !self.may_hide(heap, class)?
            {
                continue;
            }
            picks.push(class);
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
            && !BUILT_BY_THE_HOST.contains(&self.name_of(heap, class).as_str())
            && self.refuse_kind(heap, class)?.is_ok())
    }
}

/// At the end of a process that was under stress: what the stress did, so that a run that did nothing
/// doesn't pass for one.
impl Drop for Stress {
    fn drop(&mut self) {
        let [events, got, lost, copied] = self.done.each_ref().map(|n| n.load(Ordering::Relaxed));
        if events > 0 && std::env::var_os("MANYTALK_RESHAPE_STRESS_REPORT").is_some() {
            eprintln!(
                "layout stress: {events} events, {got} variables added, {lost} taken away, {copied} instances"
            );
        }
    }
}
