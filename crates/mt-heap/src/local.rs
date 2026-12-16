//! The process-local young space's store-side half (ADR-037 C.3, F.3; the administrator's decisions
//! D193 and D195; slice WS-Y2): the store site's post-write half, the forms it takes, the running
//! domain's field and the out-of-line path's entry. Nothing allocates locally yet: space 3 stays
//! empty until slice WS-Y3 carves its chunks, so the out-of-line path has nothing to find.
//!
//! # The predicate (C.3)
//!
//! A store of a reference into a heap slot escapes its value when **the value is a plain local
//! object of the running domain and the holder is not**. Inline, after the store's checks and
//! before the physical store (the escape's bits come before the store that publishes the
//! reference, ADR-037's amendment of ADR-015):
//!
//! - **(i)** the value's bits outside space 3, `base + 3·SPACE_STRIDE` (A.4, ADR-033 G.2) → done:
//!   one subtraction, a shift and a compare with a branch, ADR-033 B.3's form. An immediate whose
//!   bits fall in the range goes on; the out-of-line path tests `is_reference` first.
//! - **(ii)** the holder in space 3, its chunk's entry (this domain, L) → done: a load and a
//!   compare. It needs space 3's chunk table, which WS-Y3 builds with the space's reservation and
//!   its chunks' sizes (A.2, A.4); in this slice (ii) is the out-of-line path's first step, which
//!   nothing reaches.
//! - **Out of line** ([`SharedHeap::local_store_slow`], cold, never inlined; ADR-033 B.4's
//!   may-nots: no allocation, safepoint, lock a collection's leader can hold, Smalltalk or unwind):
//!   an immediate → done; no object of space 3 at the value's address → done (in this slice, every
//!   time: space 3's top is 0); from WS-Y3 on, the value escaped or not this domain's → done, the
//!   holder a plain object of this domain → done, else the walk (C.2).
//!
//! # The forms (F.3, D195 (3); ADR-030 J.4)
//!
//! Not engaged, the space costs nothing: the switch `--low-latency` is a mode specialisation, not a
//! test per store. Each store path names its form by a type ([`StoreForm`]):
//!
//! - [`Unengaged`]: no post-write half — the interpreter's off twins (`Plain`'s and the other
//!   modes' that need no twin), whose instructions are main's;
//! - [`Engaged`]: the predicate, unconditionally — `Plain`'s on twin, chosen once per dispatch
//!   where the mode is chosen (`mt_interp`'s `Interpreter::run_for`);
//! - [`ByFlag`]: one test of the heap's switch ([`HeapConfig::low_latency`], a field of the heap's
//!   configuration), then the predicate — every other store: the primitives', the runtime's and
//!   the facilities' bookkeeping (the stores [`SharedHeap::set_slot`], `set_slot_seqcst` and
//!   `compare_exchange_slot` make), off the interpreter's step, exec and send loop.
//!
//! The JIT emits the same predicate inline under the switch and today's store without it
//! (`mt_jit`'s `emit_ref_store`), its slow path the interpreter's on twin.
//!
//! [`HeapConfig::low_latency`]: crate::HeapConfig::low_latency

use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::Oop;

use crate::space::{SPACE_SHIFT, SPACE_STRIDE};
use crate::{Heap, SharedHeap};

/// Space 3's place among the four spaces `locate`'s mask tells apart (ADR-037 A.4; ADR-033 A.2's
/// numbering, G.2): the local spaces' chunks at `base + 3·SPACE_STRIDE`, empty until slice WS-Y3.
pub const LOCAL_SPACE: usize = 3;

/// How a store path forms the store site's post-write half (ADR-037 F.3; D195 (3)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LocalForm {
    /// No post-write half: the instructions of a store without the space.
    Off,
    /// C.3's predicate at every store.
    On,
    /// One test of the heap's switch, then the predicate where it is on.
    Flag,
}

/// A store path's form of the post-write half, as a type (ADR-037 F.3; ADR-030 J.4 (a)): the
/// interpreter's modes name theirs (`mt_interp`'s `Mode::Store`), so that the off twins compile it
/// away and the on twin pays no test of the switch.
pub trait StoreForm: 'static {
    /// The form.
    const LOCAL: LocalForm;
}

/// [`LocalForm::Off`]: the off twins' stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Unengaged;

impl StoreForm for Unengaged {
    const LOCAL: LocalForm = LocalForm::Off;
}

/// [`LocalForm::On`]: the on twin's stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Engaged;

impl StoreForm for Engaged {
    const LOCAL: LocalForm = LocalForm::On;
}

/// [`LocalForm::Flag`]: every other store, the switch tested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ByFlag;

impl StoreForm for ByFlag {
    const LOCAL: LocalForm = LocalForm::Flag;
}

/// An allocation domain's number (ADR-037 A.1: a process, or an actor across its turns), as the
/// running domain's field and space 3's chunk table name it: 0 is none, which no chunk names.
/// Domains are slice WS-Y3's: until then every worker runs [`DomainId::NONE`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DomainId(u32);

impl DomainId {
    /// No domain: a worker outside a quantum, or any worker before WS-Y3 gives processes domains.
    pub const NONE: DomainId = DomainId(0);

    /// The domain numbered `n`; `None` for 0, which is [`DomainId::NONE`].
    pub const fn new(n: u32) -> Option<DomainId> {
        if n == 0 { None } else { Some(DomainId(n)) }
    }

    /// The number, 0 for none.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// The out-of-line path's entries in this process (ADR-037 C.3), counted on the cold path alone:
/// what a test reads to see the predicate engaged, and WS-Y3's escapes beside them.
static SLOW_PATHS: AtomicU64 = AtomicU64::new(0);

/// The out-of-line path's entries in this process so far, counted on the cold path alone.
pub fn local_slow_paths() -> u64 {
    SLOW_PATHS.load(Ordering::Relaxed)
}

impl SharedHeap {
    /// Whether the session engaged the local space (`--low-latency`; ADR-037 F.3, D193 (4)):
    /// [`HeapConfig::low_latency`](crate::HeapConfig::low_latency), fixed when the heap was made.
    /// The test of [`ByFlag`]'s stores and of `run_for`'s choice of the on twin.
    #[inline(always)]
    pub fn low_latency(&self) -> bool {
        self.config.low_latency
    }

    /// The store site's post-write half in form `F` (ADR-037 C.3; the module's documentation): the
    /// store of `value` into `holder` by a worker running `domain`, before the physical store.
    #[inline(always)]
    pub(crate) fn local_half<F: StoreForm>(&self, holder: Oop, value: Oop, domain: DomainId) {
        let engaged = match F::LOCAL {
            LocalForm::Off => false,
            LocalForm::On => true,
            LocalForm::Flag => self.config.low_latency,
        };
        // C.3 (i): the value's bits outside space 3 → done.
        if engaged && self.in_local_space(value) {
            self.local_store_slow(holder, value, domain);
        }
    }

    /// C.3 (i): whether `value`'s bits lie in space 3's stride, `base + 3·SPACE_STRIDE` and the
    /// stride above it — one subtraction, a shift and a compare; an immediate may answer `true`.
    #[inline(always)]
    fn in_local_space(&self, value: Oop) -> bool {
        value.raw().wrapping_sub(self.spaces[0].base) >> SPACE_SHIFT == LOCAL_SPACE as u64
    }

    /// The out-of-line path (ADR-037 C.3; ADR-033 B.4's may-nots: it allocates nothing, reaches no
    /// safepoint, takes no lock, calls no Smalltalk and does not unwind): an immediate whose bits
    /// fall in space 3's stride returns; so does a reference above space 3's top, where no object
    /// lies — every reference in this slice, since space 3 stays empty until WS-Y3 carves its
    /// chunks. WS-Y3 continues it here: (ii) the holder a plain object of `domain` → done; the
    /// value escaped or not this domain's (an F chunk, another domain's escaped object) → done;
    /// the holder a plain object of the value's domain in an LX chunk → done; else the walk, which
    /// sets the escaped bits of the value and of every plain local object it reaches (C.2).
    #[cold]
    #[inline(never)]
    fn local_store_slow(&self, holder: Oop, value: Oop, domain: DomainId) {
        SLOW_PATHS.fetch_add(1, Ordering::Relaxed);
        if !value.is_reference() {
            return;
        }
        let word = ((value.raw() - self.spaces[0].base) & (SPACE_STRIDE - 1)) >> 3;
        if word as usize >= self.spaces[LOCAL_SPACE].top() {
            return;
        }
        // Unreachable before WS-Y3: space 3's top is 0. Its chunk table, (ii) and the walk come
        // with the chunks.
        let _ = (holder, domain);
    }
}

impl Heap {
    /// The running domain (ADR-037 C.3's last bullet): the field of the worker's state that the
    /// predicate's (ii) compares a holder's chunk with, set at a quantum's start for the whole
    /// quantum, primitives and settlement included. [`DomainId::NONE`] until slice WS-Y3 gives
    /// processes their domains and attaches them where a quantum starts (H, the scheduler).
    #[inline(always)]
    pub fn running_domain(&self) -> DomainId {
        self.running_domain
    }

    /// Sets the running domain for the quantum that starts (ADR-037 C.3, H; slice WS-Y3's to call).
    #[inline]
    pub fn set_running_domain(&mut self, domain: DomainId) {
        self.running_domain = domain;
    }

    /// Writes oop slot `index` of `oop` as [`SharedHeap::set_slot`] does, the store site's
    /// post-write half in form `F` (ADR-037 F.3): [`Unengaged`] is the store without the space,
    /// instruction for instruction; [`Engaged`] C.3's predicate with this worker's running
    /// domain; [`ByFlag`] [`SharedHeap::set_slot`]'s own form, the switch tested, its out-of-line
    /// path given no domain.
    #[inline(always)]
    pub fn set_slot_as<F: StoreForm>(&self, oop: Oop, index: usize, value: Oop) {
        // The running domain for the on twin's stores alone: a `ByFlag` store's out-of-line path
        // decides by the chunks' owners (C.3), so that its fast path loads nothing more.
        let domain = match F::LOCAL {
            LocalForm::On => self.running_domain,
            LocalForm::Off | LocalForm::Flag => DomainId::NONE,
        };
        self.shared.set_slot_in::<F>(oop, index, value, domain);
    }
}

// ADR-037 C.3, F.3 (slice WS-Y2): the forms of the post-write half and the predicate's inline
// test (i). The out-of-line path's entries are a process-wide count, so the tests run one at a
// time.
#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use mt_core::{Branch, ClassIndex, Format, Oop};

    use super::*;
    use crate::{AllocRequest, ClassRecord, HeapConfig, RootSet, SPACE_STRIDE};

    static SERIAL: Mutex<()> = Mutex::new(());

    fn heap(low_latency: bool) -> (Heap, Oop) {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 16,
            max_words: 1 << 20,
            low_latency,
            ..HeapConfig::default()
        });
        let class: ClassIndex = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let w = heap.worker();
        let holder = heap
            .alloc(w, &mut RootSet::new(), AllocRequest::pointers(class, 4))
            .unwrap();
        (heap, holder)
    }

    /// The SmallInteger whose bits lie at space 3's base plus one: an immediate (i) cannot tell
    /// from a reference into space 3.
    fn in_space_3(heap: &Heap) -> Oop {
        let raw = heap.spaces[0].base + LOCAL_SPACE as u64 * SPACE_STRIDE + 1;
        let value = Oop::small_integer((raw >> 1) as i64).unwrap();
        assert_eq!(value.raw(), raw);
        value
    }

    /// The out-of-line path's entries while `f` runs.
    fn entries(f: impl FnOnce()) -> u64 {
        let before = local_slow_paths();
        f();
        local_slow_paths() - before
    }

    #[test]
    fn each_form_tests_as_its_switch_says() {
        let _serial = SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for engaged in [false, true] {
            let (heap, holder) = heap(engaged);
            assert_eq!(heap.low_latency(), engaged);
            let value = in_space_3(&heap);
            // Unengaged: never, whatever the switch says — the store without the space.
            assert_eq!(
                entries(|| heap.set_slot_as::<Unengaged>(holder, 0, value)),
                0
            );
            // Engaged: always, with no test of the switch — `Plain`'s on twin.
            assert_eq!(entries(|| heap.set_slot_as::<Engaged>(holder, 1, value)), 1);
            // ByFlag: as the switch says, for every physical store.
            let flag = u64::from(engaged);
            assert_eq!(
                entries(|| heap.set_slot_as::<ByFlag>(holder, 2, value)),
                flag
            );
            assert_eq!(entries(|| heap.set_slot(holder, 3, value)), flag);
            assert_eq!(entries(|| heap.set_slot_seqcst(holder, 3, value)), flag);
            let old = heap.slot(holder, 3);
            assert_eq!(
                entries(|| assert!(heap.compare_exchange_slot(holder, 3, old, value).is_ok())),
                flag
            );
            // Every store stored, whatever its form.
            for i in 0..4 {
                assert_eq!(heap.slot(holder, i), value);
            }
        }
    }

    /// C.3 (i): a reference — the semispace's, the holder itself —, `nil`'s null word and an
    /// immediate outside space 3's stride pass inline; the stride's bounds are exact.
    #[test]
    fn the_inline_test_passes_everything_outside_space_3() {
        let _serial = SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (heap, holder) = heap(true);
        let base = heap.spaces[0].base + LOCAL_SPACE as u64 * SPACE_STRIDE;
        let small = |raw: u64| Oop::small_integer((raw >> 1) as i64).unwrap();
        for value in [
            holder,
            Oop::NULL,
            Oop::small_integer(42).unwrap(),
            small(base - 1),
            small(base + SPACE_STRIDE + 1),
        ] {
            assert_eq!(
                entries(|| heap.set_slot_as::<Engaged>(holder, 0, value)),
                0,
                "{value:?}"
            );
        }
        for value in [small(base + 1), small(base + SPACE_STRIDE - 1)] {
            assert_eq!(
                entries(|| heap.set_slot_as::<Engaged>(holder, 0, value)),
                1,
                "{value:?}"
            );
        }
        assert_eq!(heap.running_domain(), DomainId::NONE);
    }

    #[test]
    fn a_domain_is_never_none_by_number() {
        assert_eq!(DomainId::new(0), None);
        assert_eq!(DomainId::new(7).map(DomainId::get), Some(7));
        assert_eq!(DomainId::default(), DomainId::NONE);
    }
}
