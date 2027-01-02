//! The access barrier (ADR-002): the only path from interpreter code to the physical heap
//! accessors.
//!
//! Every function here is total: wrong formats and out-of-range indices are reported as
//! [`AccessFault::NoSuchSlot`] instead of panicking, so reflection primitives can turn them
//! into `SubscriptOutOfBounds` failures without a pre-check.
//!
//! **Generic over the access mode** since slice M5.0 (ADR-019 A.5, C.1): the slot, byte and word
//! accessors take the mode as their first argument — `mode::Plain` in ordinary execution, an
//! attempt's mode inside a transaction (WS-T1.1) — and, once the dispatch has admitted the
//! access, hand the mode what it must see: the owned write about to happen
//! ([`AccessMode::write_owned`], before the store) and every read and write of a region-0 slot
//! ([`AccessMode::read_shared`], [`AccessMode::write_shared`], the store validated first) and of a
//! region-0 byte or word object's 64-bit unit ([`AccessMode::read_shared_unit`],
//! [`AccessMode::write_shared_unit`]; D.1's units). With `Plain` the owned-write hook is empty and
//! a region-0 location runs the versioned protocol over its orec (slice WS-T2.2; D.2, D.7). The
//! callers that hold a binding name its `VALUE` to the mode as the location under the binding's
//! own orec ([`read_binding`], [`write_binding`], [`read_binding_trusted`]). Owned regions' bytes
//! and words are read plainly, as before, and their writes go through `write_owned`; since WS-A9.4
//! a shared region's slots and units go to the mode as region 0's do (J.3).
//!
//! **Owned reads are told to the mode** for TESSERA (ADR-T01 F row H14; ADR-019 C.12 as
//! amended; slice tessera-hood-readset): before every load of a read the dispatch admits as owned
//! — [`read_slot`], [`read_byte`], [`read_word`], [`read_bytes`] — and for a whole-object read
//! [`resolve_object_in`] admits as owned, the barrier calls [`AccessMode::read_owned`] with the
//! object's tag; a primitive that reads an object it authorized a write of says so through
//! [`read_owned_trusted`]. `Plain`'s hook is empty and compiles away; an attempt's records the
//! object while its code asked (`Transaction recordReads`), and its refusal is the read's fault.
//!
//! **Transaction-local exclusions wait** (ADR-019 F.3, A.5; §4.16.6; slice WS-A9.3): when the slow
//! path finds that only another attempt's transaction-local grant refuses an otherwise authorized
//! access, it answers [`AccessFault::Coordinate`], which the dispatch hands a bytecode as
//! [`Denied::Wait`] — the instruction parks under a `ReExecute` frame and executes again when the
//! grant has returned — and the primitives' accessors ([`read_slot_resolving`],
//! [`write_slot_resolving`], [`resolve`], [`resolve_object`]) hand on as the fault, on which a
//! primitive parks through its `Resend` frame. Neither is cached, as no refusal is.
//!
//! **The trusted accessors bypass the mode, under ADR-019 C.11's rule** (slice WS-T1.4; §16.3,
//! §16.7.2, §17.2, §3.4). Inside a transaction's attempt they may touch only objects the attempt
//! allocated — which a discard takes away, so they need no undo entry — and runtime bookkeeping
//! that §16.7.2 keeps out of snapshot data: scheduler, ledger and table state, the symbol table
//! under its lock, a handle's outcome slots (which only settlement writes), per-process state the
//! entry checkpoint restores (C.4), objects the runtime allocates outside the attempt's chunks to
//! outlive it (C.6). Every write of application storage older than the attempt goes through the
//! mode instead — [`AccessMode::write_owned`] before the store (undo), or
//! [`AccessMode::write_shared`] (redo) — and so does every read of a shared location, outside an
//! attempt as well, through [`read_shared_slot_trusted`] (a `var` binding's `VALUE` through
//! [`read_binding_trusted`], WS-T2.2): `Plain`'s versioned read (D.2) never
//! observes a commit in part (§3.4), and an attempt's read sees its own redo (§16.3). In debug
//! builds the trusted writes ([`write_slot_trusted`], [`write_byte_trusted`],
//! [`write_word_trusted`], [`publish_slot_once_trusted`]) panic on a store, inside an attempt,
//! into an object outside the attempt's chunks; a bookkeeping store says what it is with
//! [`write_bookkeeping_slot_trusted`], which is exempt, its reason beside the call.

use std::borrow::Cow;

use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{Format, Oop, Tag};
use mt_heap::{ByFlag, Heap, StoreForm, TrustedSlot};

use crate::boundary::{self, Mode, Recipient, Violation};
use crate::context::{Access, AuthorityContext, SuspendedAccess};
use crate::grant_versions::Ground;
use crate::grants::{Awaited, SlotProbe, Verdict};
use crate::mode::{AccessMode, ModeFault};
use crate::precedence::Mark;
use crate::shared_tables::SharedTables;
use crate::tm::{Decided, Location, VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};

#[cfg(feature = "barrier-stats")]
use stats::{Counter, Outcome, count, pick};

/// Runs its statements in the `barrier-stats` measuring build only ([`stats`]; ADR-021 E.4 a):
/// the default build compiles none of them.
macro_rules! stat {
    ($($body:tt)*) => {
        #[cfg(feature = "barrier-stats")]
        {
            $($body)*
        }
    };
}

/// Runs its statements in the `level0-bound` measuring build only ([`crate::bound`]; ADR-029
/// A.2): the default build compiles none of them.
macro_rules! bound {
    ($($body:tt)*) => {
        #[cfg(feature = "level0-bound")]
        {
            $($body)*
        }
    };
}

/// A token proving that the caller is a trusted runtime path (a primitive implementation or
/// the interpreter reading its own structures). Application-level accesses never hold one, so
/// a `Tag::RUNTIME` object is unreachable from bytecodes and reflection.
///
/// The accessors that take the token skip the ownership check, so their use follows one rule
/// (ADR-002, the note on primitives in its ADR-017 amendment). A primitive that receives
/// application storage reads and writes it through the barrier: [`read_slot_resolving`],
/// [`write_slot_resolving`], [`read_bytes`], or [`resolve`] for the object's tag and the
/// operation before a bulk access.
/// It does so under the calling process's authority and before its first effect. Application
/// storage is anything but a runtime-protected object or a completed value, whether it is the
/// receiver, an argument, or an object reached through them (§4.4). The trusted accessors serve
/// runtime-protected objects and completed values, storage the primitive has just allocated,
/// and storage it has authorized that way for the same access. Receiving an object is never
/// authority to touch its contents (§4.1).
///
/// The token skips the mode as well as the authority, so inside a transaction's attempt its
/// writes follow ADR-019 C.11 (the module documentation): only an object the attempt allocated,
/// or runtime bookkeeping through [`write_bookkeeping_slot_trusted`]; application storage older
/// than the attempt is written through the mode, and a shared location is read through
/// [`read_shared_slot_trusted`] (a `var` binding's `VALUE` through [`read_binding_trusted`]) in
/// every mode. Debug builds check the rule for every trusted write.
#[derive(Clone, Copy, Debug)]
pub struct Trusted(());

impl Trusted {
    /// Constructs the token. Only primitive implementations and the interpreter's runtime
    /// paths (method lookup, closure and context handling) may call this; it is never derived
    /// from a Smalltalk-visible argument.
    pub const fn primitive() -> Trusted {
        Trusted(())
    }
}

/// Why an access was refused (§4.11.4 `OwnershipError`, the immutability rule of §1.3 and
/// ADR-004, and the physical slot check).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessFault {
    /// Missing authority: a runtime-protected object, another owner's region, an unknown tag.
    Ownership,
    /// A write to a completed value or other read-only storage.
    Immutable,
    /// No such slot: an immediate receiver, a wrong format or an index out of bounds.
    NoSuchSlot,
    /// A store into shared storage (region 0) of a value that may not be shared (§4.9, §7;
    /// ADR-011 E.3): the corpus signals `BoundaryViolation`; nothing was stored.
    Boundary(Violation),
    /// Authority present but suspended by a live ordinary grant (§4.11.3–4.11.4, §4.15.6;
    /// ADR-019 I.1): the access would be admitted were the live ordinary grants that exclude the
    /// context removed — the owner's or a holder's alias into a footprint lent exclusively to
    /// another holder, the owner's alias into another holder's fresh storage, a write under a
    /// read-only grant, an access to a `SharedStorage` a grant suspends. The interpreter signals
    /// `AccessSuspended`, a subclass of `OwnershipError` that every `OwnershipError` handler
    /// receives (F-34.3-215). Declared by slice M5.0; since WS-A9.1 the slow path classifies
    /// every refusal of the grant table by the rule (`AuthorityTables::verdict_at`, the `grants`
    /// module documentation), and `AuthorityTables::shared_access` answers it for every refusal.
    Suspended,
    /// The access is refused inside a transaction's attempt before effect (§16.6; ADR-019 H.1's
    /// staged limitations, R): the interpreter signals `TransactionEffectError` with this text,
    /// which names the limitation. Only an attempt's mode answers it — since WS-T2.2 for a runtime
    /// store into region 0 on the program's behalf that cannot be buffered (the string builder's
    /// buffer, a `Context` of the boot process; round 1 refused every region-0 write, R) — so
    /// ordinary execution never meets it.
    TransactionEffect(&'static str),
    /// The attempt the access belongs to must retry (§16.3, §16.5; ADR-019 B.6, B.9): its mode
    /// answered a [`ModeFault::Conflict`] — a read that could not be made consistent (D.3). It is
    /// internal conflict recovery, never an application exception: the interpreter's
    /// `raise_fault` turns it into the attempt's retry (`Interpreter::retry_attempt` with
    /// `RetryWait::None`, slice WS-T1.2), never into a re-execution of the access, which would
    /// re-read the same inconsistent view, and never into a signal. Only an attempt's mode
    /// answers it — since WS-T2.2 for a read of a region-0 slot, binding or unit too —, so
    /// ordinary execution never meets it.
    Conflict(crate::tm::Conflict),
    /// The verdict `Coordinate(lease)` of ADR-019 F.3 (A.5; §4.16.6; slice WS-A9.3): the access
    /// is *otherwise authorized* — it would be admitted were the transaction-local grants of other
    /// attempts removed — and only such a grant, `lease`, excludes it. No refusal: the external
    /// execution waits for the grant's return and executes the access again from its start,
    /// revalidating everything (§4.16.6, "Revalidation after suspension"); another attempt
    /// retries and waits at its retry point (§4.16.6 option 3). The barrier answers it to a
    /// bytecode as [`Denied::Wait`], which parks the instruction under a `ReExecute` frame; a
    /// primitive meets it through the `*_resolving` accessors, `resolve` and `resolve_object`
    /// and parks through its `Resend` frame (`mt_interp::primitives::fault`). An independent
    /// reason refuses first: missing authority, a live ordinary grant's suspension, an immutable
    /// object — so the classification never turns a `Coordinate` into `OwnershipError`,
    /// `AccessSuspended` or `BorrowConflict` (§4.16.6: "must not misclassify a temporary
    /// transaction-local exclusion").
    ///
    /// Inside a waiting-access selection (§4.14.5) it is also the verdict of an access to an object of a shared
    /// region that the ordinary grant `lease` suspends: that waits for the grant in the same way, in the order
    /// of its slot.
    Coordinate(mt_core::LeaseIdx),
    /// A candidate's access meets a grant of a position that precedes it in its transaction's
    /// logical order (ADR-020 J.3, D.3; D35, question 10; slice WS-F4.2): the verdict — whatever
    /// it is — must not reach the candidate's evaluation, which E_i's authority, the grant
    /// returned, would decide otherwise. No refusal and no witness entry: the candidate waits for
    /// its turn (`WaitReason::Turn`) and executes the access again after its promotion, under the
    /// authority then applicable. Only an attempt's mode answers it
    /// ([`crate::AccessMode::awaits_turn`]), for a family member running as a candidate; the
    /// barrier answers it to a bytecode as [`Denied::Turn`], which parks the instruction under a
    /// `ReExecute` frame, and a primitive meets it through `resolve` and `resolve_object` and
    /// parks through its `Resend` frame. Never signalled, never cached.
    Turn,
    /// A speculative attempt's guard (ADR-022 B.1, C.4; §30.1; slice M8.0): the barrier's form of
    /// [`ModeFault::Guard`] — a guarded mode's access ([`AccessMode::GUARDED`]) to anything but a
    /// completed value's or read-only identity object's read and the attempt's own allocations.
    /// Never signalled and never cached: the helper that meets it ends the attempt as dropped,
    /// discarding its chunks, and the continuation re-executes the send inline (C.7). Only a
    /// guarded mode's dispatch answers it (the barrier's `dispatch_guarded`) and the hooks of
    /// such a mode: the `Speculative` mode of `mt-interp`, whose drop slice WS-L1.1 built.
    Guard,
    /// The barrier's form of [`ModeFault::HeldBack`] (§16.8.2; [`crate::precedence`]): the write is
    /// authorized, and waits for the end of a pause that a transaction has. As with
    /// [`Coordinate`](Self::Coordinate) a bytecode parks under a `ReExecute` frame
    /// ([`Denied::HeldBack`]) and a primitive under its `Resend` frame. Never signalled, never
    /// cached.
    HeldBack(Mark),
}

/// The outcome of a barrier miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// The slow path admitted the tag into the cache; re-execute the access (it will hit).
    Retry,
    /// The access is refused.
    Fault(AccessFault),
    /// The access waits for the return of the grant `lease`. Inside a waiting-access selection that is an
    /// ordinary one over an object of a shared region (§4.14.5; [`AuthorityContext::suspended`] says what
    /// waits). Otherwise only another attempt's transaction-local grant excludes the access (ADR-019 F.3,
    /// A.5; §4.16.6; slice WS-A9.3): the verdict [`AccessFault::Coordinate`] of the slow path. The
    /// bytecode loop parks the instruction — its `pc` left at it — under a `NativeKind::ReExecute`
    /// frame on the lease's wait (`WaitReason::Access`, a managed wait and a cancellation point),
    /// and the frame executes the instruction again when the process is woken; inside an attempt
    /// the attempt retries and waits at its retry point instead. Never cached, as no refusal is.
    Wait(mt_core::LeaseIdx),
    /// A candidate's access meets a grant of a position preceding it (ADR-020 J.3; slice
    /// WS-F4.2): the verdict [`AccessFault::Turn`] of the slow path. The bytecode loop parks the
    /// instruction — its `pc` left at it — under a `NativeKind::ReExecute` frame waiting for the
    /// candidate's turn, and the frame executes the instruction again once the member is woken,
    /// promoted or still a candidate. Never cached.
    Turn,
    /// The write waits for the end of a transaction's pause ([`AccessFault::HeldBack`]; §16.8.2):
    /// parked as [`Wait`](Self::Wait) is. Never cached.
    HeldBack(Mark),
}

#[inline]
fn slot_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop).holds_oops() && index < heap.len(oop)
}

#[inline]
fn byte_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Bytes && index < heap.len(oop)
}

#[inline]
fn word_ok(heap: &Heap, oop: Oop, index: usize) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Words && index < heap.len(oop)
}

/// What `ask` answers, which asks for an access and waits for nothing: to an object in order to describe it (§19.11.5:
/// "access is judged when the failure is described"), or to an exception of the process, which no loan covers (§4.14.5
/// "Execution-bound objects"). Builds with debug assertions have nothing of it begin again.
#[inline]
pub fn judged_at_once<T>(ask: impl FnOnce() -> T) -> T {
    #[cfg(debug_assertions)]
    return asked_again::judged_at_once(ask);
    #[cfg(not(debug_assertions))]
    ask()
}

/// The grant that an allocation of the program's into a shared region is told to wait for where accesses are made to
/// begin again (`MANYTALK_ACCESS_ASKS`, builds with debug assertions): one that has returned already, so that
/// whoever allocates does it again from its start. `None` in every other build.
#[inline(always)]
pub fn growth_asks_again() -> Option<mt_core::LeaseIdx> {
    #[cfg(debug_assertions)]
    return asked_again::growth();
    #[cfg(not(debug_assertions))]
    None
}

/// **Accesses that are made to begin again** (builds with debug assertions; `MANYTALK_ACCESS_ASKS=N`): about one in `N`,
/// outside transactions, is told to wait for a grant that has returned already. So whoever made it, a bytecode or a
/// primitive, makes it again from its start, at every place where a wait for a grant may begin, and nothing may come of it.
/// What a primitive has stored before is judged as it asks (`mt_heap::issued_again`).
///
/// No more than what can happen: a loan appears where the workers stop, so an object that was admitted stays so until this
/// one may have stopped. A range can be lent, so each indexed slot is asked about by itself.
///
/// What is [`judged_at_once`] never begins again. An allocation into a shared region does ([`growth_asks_again`]), which
/// waits for a grant over the whole region in the same way.
#[cfg(debug_assertions)]
mod asked_again {
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;

    use mt_core::{LeaseIdx, Oop};

    use super::At;
    use crate::context::Access;

    /// What this thread has asked about.
    struct Asked {
        /// The state of its random numbers.
        random: u64,
        /// How many accesses it lets pass before the next one begins again.
        pass: u64,
        /// The same for allocations.
        pass_growth: u64,
        /// [`mt_heap::Heap::possible_stops`] when it began to note what was admitted.
        stops: u64,
        /// The objects admitted since, each with the slot that was asked about, if it was an indexed one.
        admitted: Vec<(Oop, Option<u32>, Access)>,
    }

    thread_local! {
        static ASKED: RefCell<Asked> = const {
            RefCell::new(Asked {
                random: 0x9e37_79b9_7f4a_7c15,
                pass: 0,
                pass_growth: 0,
                stops: 0,
                admitted: Vec::new(),
            })
        };
    }

    thread_local! {
        static AT_ONCE: Cell<bool> = const { Cell::new(false) };
    }

    /// What `read` answers, of which nothing begins again.
    pub(super) fn judged_at_once<T>(read: impl FnOnce() -> T) -> T {
        let before = AT_ONCE.replace(true);
        let answer = read();
        AT_ONCE.set(before);
        answer
    }

    /// Nobody's grant.
    const RETURNED: LeaseIdx = LeaseIdx::new(u32::MAX, u32::MAX);

    /// About one access in how many begins again; 0 for none.
    fn one_in() -> u64 {
        static ONE_IN: OnceLock<u64> = OnceLock::new();
        *ONE_IN.get_or_init(|| {
            (std::env::var("MANYTALK_ACCESS_ASKS").ok())
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
        })
    }

    impl Asked {
        /// How many pass after one that begins again. What makes many of them has to come to its end, so now and
        /// then a great many pass.
        fn next_pass(&mut self, one_in: u64) -> u64 {
            self.random ^= self.random << 13;
            self.random ^= self.random >> 7;
            self.random ^= self.random << 17;
            match self.random % 8 {
                0 => 2_000_000,
                _ => (self.random >> 8) % (2 * one_in),
            }
        }
    }

    /// The grant that the allocation waits for, if it is one of those.
    pub(super) fn growth() -> Option<LeaseIdx> {
        let one_in = one_in();
        if one_in == 0 || AT_ONCE.get() {
            return None;
        }
        ASKED.with_borrow_mut(|asked| {
            if asked.pass_growth > 0 {
                asked.pass_growth -= 1;
                return None;
            }
            asked.pass_growth = asked.next_pass(one_in);
            Some(RETURNED)
        })
    }

    /// The grant that the access waits for, if it is one of those.
    pub(super) fn now(at: At<'_>, op: Access) -> Option<LeaseIdx> {
        let one_in = one_in();
        if one_in == 0 || !at.oop.is_reference() || AT_ONCE.get() {
            return None;
        }
        ASKED.with_borrow_mut(|asked| {
            let stops = at.heap.possible_stops();
            if std::mem::replace(&mut asked.stops, stops) != stops {
                asked.admitted.clear();
                if !mt_core::no_alloc::is_active() {
                    asked.admitted.reserve(64);
                }
            }
            let indexed = at.index.is_some() && at.probe().first < crate::fresh::NAMED_SLOTS;
            let slot = indexed.then(|| at.probe().first);
            let passed = (asked.admitted.iter()).any(|&(oop, of, for_op)| {
                oop == at.oop
                    && (of.is_none() || of == slot)
                    && (for_op == op || for_op == Access::Write)
            });
            if passed {
                return None;
            }
            if asked.pass > 0 {
                asked.pass -= 1;
                if asked.admitted.len() < asked.admitted.capacity() {
                    asked.admitted.push((at.oop, slot, op));
                }
                return None;
            }
            asked.pass = asked.next_pass(one_in);
            Some(RETURNED)
        })
    }
}

/// What the slow path may need of an access besides its tag (ADR-018 B.4 steps 4–5): the object
/// and the slots it touches — for a subdivision with live range grants — and the reference a slot
/// write stores, which a write under a lease validates. Read only on a miss.
#[derive(Clone, Copy)]
struct At<'h> {
    heap: &'h Heap,
    /// The object accessed.
    oop: Oop,
    /// The physical slot, byte or word index, or `None` for the whole object.
    index: Option<usize>,
    /// The reference a slot write stores (`None` for reads and for bytes and words).
    value: Option<Oop>,
}

impl At<'_> {
    /// The slots touched, as the range verdict reads them: logical indexed slots, the named
    /// slots of a pointer object apart (ranges never cover them).
    fn probe(self) -> SlotProbe {
        let heap = self.heap;
        let fixed = if heap.format(self.oop).holds_oops() {
            heap.class_index_of(self.oop)
                .and_then(|c| heap.classes().get(c))
                .map_or(0, |r| r.instance_size as usize)
        } else {
            0
        };
        let len = heap.len(self.oop);
        let (first, count, named) = match self.index {
            // A named slot k is range slot NAMED_SLOTS + k: only a temporary footprint over named
            // slots covers it (ADR-018 C.7; WS-A8), every indexed range stays below.
            Some(i) if i < fixed => (crate::fresh::NAMED_SLOTS as usize + i, 1, false),
            Some(i) => (i - fixed, 1, false),
            None => (0, len.saturating_sub(fixed), fixed > 0),
        };
        SlotProbe {
            target: self.oop,
            hash: heap.ident_hash(self.oop),
            first: u32::try_from(first).unwrap_or(u32::MAX),
            len: u32::try_from(count).unwrap_or(u32::MAX),
            named,
        }
    }
}

/// How the dispatch admitted an access (ADR-002; ADR-019 J.3): what the accessor does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admit {
    /// Owner-only storage, a lease's, or a completed value's read: a plain access, an owned
    /// write told to the mode first ([`AccessMode::write_owned`]).
    Owned,
    /// A shared location (§3.4.1): a slot or 64-bit unit of a region-0 object (D.7) or of an
    /// object of a shared region of ordinary objects (J.3). The mode performs it
    /// ([`AccessMode::read_shared`], [`AccessMode::write_shared`] and their unit forms), a
    /// stored reference validated for repeated sharing first (J.4).
    Shared,
}

/// A read the barrier admitted, for the census (ADR-029 A.2; `level0-bound` only).
#[cfg(feature = "level0-bound")]
#[inline]
fn bound_read(heap: &Heap, tables: &SharedTables, ctx: &AuthorityContext, oop: Oop) {
    crate::bound::note(heap, tables, Some(ctx), oop, crate::bound::Event::Read);
}

/// A store the barrier admitted, for the census (ADR-029 A.2; `level0-bound` only).
#[cfg(feature = "level0-bound")]
#[inline]
fn bound_write(heap: &Heap, tables: &SharedTables, ctx: &AuthorityContext, oop: Oop) {
    crate::bound::note(heap, tables, Some(ctx), oop, crate::bound::Event::Write);
}

/// The dispatch of ADR-002 on the H1 tag for an application-level access. `Ok(admit)` means the
/// physical access may proceed now, plainly or as a shared access ([`Admit`]);
/// `Err(Denied::Retry)` means the cache was refilled and the caller must re-execute;
/// `Err(Denied::Fault(_))` is a refusal. Three verdicts are never cached (ADR-018 B.4; ADR-019
/// J.6): a write under a lease, whose stored value the slow path validates, any access to a
/// subdivision with live range grants, decided for its object and slots, and any access to a
/// shared region's subdivision a live grant covers; for those the slow path answers `Ok` for
/// this one access. `at` describes the access for them (`None`: a check by tag alone, which they
/// refuse).
///
/// The order (ADR-019 J.3): the reserved tags, region 0's constant test, then the read or write
/// set; a shared region's tag never enters those two, so its access misses them and reaches
/// [`dispatch_miss`], which probes the third set, `cache_sh`, before the slow path. An owned
/// access that hits pays nothing more than before. `mode` reaches only the miss path, which hands
/// it the verdict it takes ([`AccessMode::record_verdict`]; ADR-020 D.3).
///
/// Before all of it the mode's [`AccessMode::GUARDED`] const (ADR-022 C.4; slice M8.0): a
/// speculative attempt's access takes [`dispatch_guarded`] and never reaches the region-0 branch,
/// the probe, the miss path or the caches. The test is a constant, which the compiler removes
/// from the two unguarded instantiations — `Plain`'s and the attempt's —, so the release's
/// dispatch is unchanged for them (measured on the `Plain` loop at M8.0 and at every merge of
/// WS-L).
#[inline]
fn dispatch<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Result<Admit, Denied> {
    if M::GUARDED {
        return dispatch_guarded(mode, tag, op, at);
    }
    #[cfg(debug_assertions)]
    if !mode.places_refusals()
        && let Some(lease) = at.and_then(|at| asked_again::now(at, op))
    {
        return Err(Denied::Wait(lease));
    }
    if tag == Tag::VALUE {
        stat!(count(pick(op, Counter::ValueRead, Counter::ValueWrite)));
        return match op {
            Access::Read => Ok(Admit::Owned),
            Access::Write => Err(Denied::Fault(AccessFault::Immutable)),
        };
    }
    if tag == Tag::RUNTIME {
        stat!(count(Counter::Runtime));
        return Err(Denied::Fault(AccessFault::Ownership));
    }
    if tag.0 == IMAGE_SHARED_TAG {
        // Region 0 (ADR-011 E.3; ADR-019 D.7): every execution reads and writes it, each access
        // a shared one under its orec; a write is boundary validated by the caller before the
        // mode writes (shared storage, §3.3–3.4).
        stat!(count(pick(op, Counter::Region0Read, Counter::Region0Write)));
        return Ok(Admit::Shared);
    }
    stat!(count(pick(op, Counter::ProbeRead, Counter::ProbeWrite)));
    if ctx.permits(tag, op) {
        stat!(count(pick(op, Counter::HitRead, Counter::HitWrite)));
        return Ok(Admit::Owned);
    }
    dispatch_miss(mode, tables, ctx, tag, op, at)
}

/// The dispatch of a guarded mode (ADR-022 C.4, B.2; ADR-015 §1's plain-load row as amended;
/// slices M8.0 and WS-L1.1): a speculative attempt reads completed values and read-only identity
/// objects (`Tag::VALUE`) plainly — a write of one is the `Immutable` fault it is everywhere —,
/// reads and writes its own allocations in place — an object inside `Attempt.chunks`, the range
/// test the mode answers ([`AccessMode::guarded_owns`]; an access checked by tag alone, `at`
/// `None`, has no object to test and is refused) — and answers [`AccessFault::Guard`] for every
/// other tag: `Tag::RUNTIME`, region 0, every subdivision tag, the owner's own included. Neither
/// the region-0 branch, the probe, the miss path nor the caches are reached, so the shell's
/// caches stay empty and no verdict is recorded. Out of line: the guarded path is never a fast
/// path, and only the guarded mode instantiates it.
#[cold]
#[inline(never)]
fn dispatch_guarded<M: AccessMode>(
    mode: &mut M,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Result<Admit, Denied> {
    if tag == Tag::VALUE {
        return match op {
            Access::Read => Ok(Admit::Owned),
            Access::Write => Err(Denied::Fault(AccessFault::Immutable)),
        };
    }
    // A runtime-protected object the attempt allocated — a `Context` it materialised, a
    // `SafeCallable` — is protected inside the attempt as outside it, where the access faults
    // (`OwnershipError`): tested before the range test, so the attempt never computes what the
    // inline send would not.
    if tag != Tag::RUNTIME
        && let Some(at) = at
        && mode.guarded_owns(at.heap, at.oop)
    {
        return Ok(Admit::Owned);
    }
    Err(Denied::Fault(AccessFault::Guard))
}

/// The miss path of [`dispatch`] (ADR-019 J.3), out of line so that the owned fast path keeps
/// its size: a hit in the third set, `cache_sh`, admits a shared region's access — two failed
/// probes, the shared epoch's compare (J.6: a set filled before the last install round over a
/// shared region is emptied first), one hit —; anything else takes the slow path.
#[cold]
#[inline(never)]
fn dispatch_miss<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Result<Admit, Denied> {
    ctx.sync_shared(tables.shared_epoch());
    if ctx.permits_shared(tag) {
        stat!(count(pick(
            op,
            Counter::SharedHitRead,
            Counter::SharedHitWrite
        )));
        return Ok(Admit::Shared);
    }
    #[cfg(feature = "barrier-stats")]
    let probe = stats::probe(ctx, tag, op);
    let miss = barrier_miss(mode, tables, ctx, tag, op, at);
    stat!(stats::missed(
        probe,
        match miss {
            // A refill of the read or write set; otherwise the third set's.
            Miss::Retry if ctx.permits(tag, op) => Outcome::Refilled,
            Miss::Retry => Outcome::SharedRefilled,
            Miss::Proceed | Miss::ProceedShared => Outcome::Uncached,
            Miss::Fault(_) => Outcome::Refused,
        }
    ));
    match miss {
        Miss::Retry => Err(Denied::Retry),
        Miss::Proceed => Ok(Admit::Owned),
        Miss::ProceedShared => Ok(Admit::Shared),
        // ADR-019 F.3 (WS-A9.3): only another attempt's transaction-local grant excludes it.
        Miss::Fault(AccessFault::Coordinate(lease)) => Err(Denied::Wait(lease)),
        // ADR-020 J.3 (slice WS-F4.2): a candidate meeting a preceding position's grant.
        Miss::Fault(AccessFault::Turn) => Err(Denied::Turn),
        Miss::Fault(fault) => Err(Denied::Fault(fault)),
    }
}

/// The answer of the slow path.
enum Miss {
    /// The verdict was cached; re-execute the access (it will hit).
    Retry,
    /// Admitted for this one access, not cached (a write under a lease, its stored value
    /// validated; an access decided per object and slot).
    Proceed,
    /// A shared region's object a live grant covers, admitted for this one access as a shared
    /// one, not cached (ADR-019 J.6).
    ProceedShared,
    /// Refused.
    Fault(AccessFault),
}

/// How a primitive may perform a bulk access [`resolve_object`] admitted (ADR-018 B.4 steps 4–5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Every access of the requested kind is admitted as is (ownership, a read under a lease, a
    /// value, region 0 — whose stores the primitive validates as before).
    Plain,
    /// A write under a lease into storage of this domain: every reference the primitive stores
    /// must first pass `boundary::validate(.., Recipient::Owner(domain), ..)`; immediates and
    /// reference-free values pass at once, and bytes and words store no reference.
    ValidateStores(crate::tables::Domain),
    /// An object of a shared region of ordinary objects (§4.14.5; ADR-019 J.3): every slot is a
    /// shared location, so the primitive reads and writes the object slot by slot through the
    /// mode (`AccessMode::read_shared`, `write_shared`), never in bulk, and every reference it
    /// stores must first pass `Recipient::Shared` (J.4). Declared by slice M5.0; answered since
    /// WS-A9.4, which audited the callers of [`resolve_object`].
    Shared,
}

/// The shared branch of the barrier for writes (ADR-011 E.3): a value stored into a region-0
/// object — a global binding, a class-side slot, a slot of a `#globals` instance — must be
/// admissible for repeated sharing (§4.9: a globally accessible binding must not expose an
/// exclusively owned reference). Immediates and shared objects pass without a walk.
#[inline]
pub fn shared_store_check(
    tables: &SharedTables,
    heap: &Heap,
    value: Oop,
) -> Result<(), AccessFault> {
    boundary::validate(
        heap,
        tables,
        value,
        Recipient::Shared,
        Mode::RepeatedSharing,
    )
    .verdict
    .map_err(AccessFault::Boundary)
}

/// The verdict entry of an access the slow path decided (ADR-020 D.3): about the subdivision's tag
/// for a verdict decided by tag — the ones the caches keep: an owner's, a lease's read, a shared
/// region's openness —, about the accessed object's slots for one decided per access or refused
/// (`VerdictSubject::Slots`, the physical slot, or the whole object for a bulk access); the
/// operation, the verdict — admitted, or the fault — and its decider.
fn access_entry(
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
    decided: Decided<Result<Verdict, AccessFault>>,
) -> VerdictEntry {
    let by_tag = matches!(
        decided.verdict,
        Ok(Verdict::Owner | Verdict::Shared { cached: true })
    ) || (op == Access::Read && matches!(decided.verdict, Ok(Verdict::Lease(_))));
    let subject = match at {
        Some(at) if !by_tag => slots_of(at),
        _ => VerdictSubject::Tag(tag),
    };
    VerdictEntry {
        subject,
        op: match op {
            Access::Read => VerdictOp::Read,
            Access::Write => VerdictOp::Write,
        },
        verdict: match decided.verdict {
            Ok(_) => VerdictOutcome::Admitted,
            Err(fault) => VerdictOutcome::Fault(fault),
        },
        decider: decided.decider,
    }
}

/// The slots an access touches as a verdict entry's subject (ADR-020 D.3): the physical slot,
/// or the whole object.
fn slots_of(at: At<'_>) -> VerdictSubject {
    let (first, len) = match at.index {
        Some(index) => (index, 1),
        None => (0, at.heap.len(at.oop)),
    };
    VerdictSubject::Slots {
        object: at.oop,
        first: u32::try_from(first).unwrap_or(u32::MAX),
        len: u32::try_from(len).unwrap_or(u32::MAX),
    }
}

/// Whether a verdict admits an access to owner-only storage (§3.4.1): by ownership, by a lease or
/// per slot; not a refusal, and not a shared region's object, whose slots are shared locations.
fn takes_owner_only(verdict: &Result<Verdict, AccessFault>) -> bool {
    matches!(
        verdict,
        Ok(Verdict::Owner | Verdict::Lease(_) | Verdict::RangeChecked(_))
    )
}

/// A verdict of the slow path, and what a refusal that has to be placed rests on ([`decide`]).
type Placed<'h> = (
    Decided<Result<Verdict, AccessFault>>,
    Option<(&'h Heap, Ground)>,
);

/// The slow path's verdict, and for a refusal in a mode that places its refusals
/// ([`AccessMode::places_refusals`]: a transaction's attempt) what it rests on, taken under one lock
/// of the tables. A check by tag alone holds no heap and answers none: no primitive of an attempt
/// makes one ([`resolve_in`]).
///
/// Inside a waiting-access selection (§4.14.5) an access to an object of a shared region that an ordinary
/// grant suspends waits for that grant as it waits for another transaction's anywhere
/// ([`AccessFault::Coordinate`]). So everybody who reads or writes a slot has it wait already, and makes it
/// again from its start. It is refused all the same where the process or a structured ancestor holds the
/// grant, and where a check by tag alone names no object.
#[inline(always)]
fn decide<'h, M: AccessMode>(
    mode: &M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'h>>,
) -> Placed<'h> {
    loop {
        let placed = decide_now(mode, tables, ctx, tag, op, at);
        if ctx.awaits.is_none() || placed.0.verdict != Err(AccessFault::Suspended) {
            return placed;
        }
        match at.map(|at| awaited_grant(tables, ctx, tag, op, at.probe())) {
            Some(Awaited::Grant { lease, .. }) => {
                let waits = Err(AccessFault::Coordinate(lease));
                return (Decided::new(waits, crate::tm::Decider::External), None);
            }
            // What suspended the access has returned since: it is decided anew.
            Some(Awaited::Nothing) => {}
            Some(Awaited::AtOnce) | None => return placed,
        }
    }
}

/// [`decide`] by the live grants alone.
#[inline(always)]
fn decide_now<'h, M: AccessMode>(
    mode: &M,
    tables: &SharedTables,
    ctx: &AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'h>>,
) -> Placed<'h> {
    if mode.places_refusals()
        && let Some(at) = at
    {
        let (decided, ground) =
            tables.verdict_with_ground(at.heap, ctx, tag, op, || Some(at.probe()));
        let refused = decided.verdict.is_err();
        return (decided, refused.then_some((at.heap, ground)));
    }
    let decided = tables.verdict_at(ctx, tag, op, || at.map(At::probe));
    (decided, None)
}

/// The grant for which an access to the slots `probe`, which one suspends, waits inside the process's
/// waiting-access selection ([`AuthorityTables::awaited`](crate::AuthorityTables::awaited)). The context keeps
/// what the wait is for, until the access is made to wait.
#[cold]
#[inline(never)]
fn awaited_grant(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    probe: SlotProbe,
) -> Awaited {
    let Some(ancestry) = ctx.awaits.clone() else {
        return Awaited::AtOnce;
    };
    let awaited = tables.read().awaited(ctx, tag, op, &probe, &ancestry);
    if let Awaited::Grant { lease, slot } = awaited {
        ctx.suspended = Some(SuspendedAccess {
            lease,
            object: probe.target,
            hash: probe.hash,
            tag,
            slot,
            op,
        });
    }
    awaited
}

/// The slow path: one cold out-of-line call that refills the per-operation set and reports
/// `Retry`, admits one uncached access (a write under a lease after validating what it stores,
/// an access to range-granted storage after deciding it per slot), or a self-contained denial.
/// Kept out of line so the fast path spills nothing. Every verdict it takes — the access's, and
/// a write's validation under a lease (ADR-018 B.4 step 5) — goes to `mode` with its decider
/// ([`AccessMode::record_verdict`]; ADR-020 D.3: "the barrier's slow path on a miss, at a
/// refill and for every verdict it never caches"), which an attempt's mode records in a closed
/// child's witness and `Plain` ignores. An admission over owner-only storage passes
/// [`AccessMode::takes_authority`] before the tag is cached or the access made (§3.4.1; ADR-019
/// C.2): an attempt takes authority an event of another execution gave back only under a view
/// that contains the event.
#[cold]
#[inline(never)]
fn barrier_miss<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
    at: Option<At<'_>>,
) -> Miss {
    let (decided, ground) = decide(mode, tables, ctx, tag, op, at);
    // ADR-020 J.3 (slice WS-F4.2): a verdict a preceding position's grant decides never reaches a
    // candidate's evaluation, nor its witness: the candidate waits for its turn.
    if mode.awaits_turn(decided.decider) {
        return Miss::Fault(AccessFault::Turn);
    }
    mode.record_verdict(access_entry(tag, op, at, decided));
    if takes_owner_only(&decided.verdict)
        && let Err(conflict) = mode.takes_authority(tables, at.map(|at| at.heap), tag, op)
    {
        return Miss::Fault(AccessFault::Conflict(conflict));
    }
    if let Some((heap, ground)) = ground
        && let Err(conflict) = mode.refused_on(tables, heap, &ground)
    {
        return Miss::Fault(AccessFault::Conflict(conflict));
    }
    match decided.verdict {
        Ok(Verdict::Owner) => {
            ctx.admit(tag, op);
            Miss::Retry
        }
        Ok(Verdict::Lease(_)) if op == Access::Read => {
            ctx.admit(tag, Access::Read);
            Miss::Retry
        }
        // ADR-019 J.3: a shared region's tag only ever enters the third set; while a grant
        // covers its subdivision the access is decided here each time (J.6).
        Ok(Verdict::Shared { cached: true }) => {
            ctx.admit_shared(tag);
            Miss::Retry
        }
        Ok(Verdict::Shared { cached: false }) => Miss::ProceedShared,
        Ok(verdict) => {
            // B.4 step 5: what a lease installs belongs to the destination's graph.
            if op == Access::Write
                && let Some(domain) = verdict.lease_domain()
                && let Some(
                    at @ At {
                        heap,
                        value: Some(value),
                        ..
                    },
                ) = at
            {
                let checked = boundary::validate_store_into(heap, tables, value, domain, tag);
                if mode.awaits_turn(checked.decider) {
                    return Miss::Fault(AccessFault::Turn);
                }
                mode.record_verdict(VerdictEntry {
                    subject: slots_of(at),
                    op: VerdictOp::Boundary(Recipient::Owner(domain)),
                    verdict: match checked.verdict {
                        Ok(()) => VerdictOutcome::Admitted,
                        Err(violation) => VerdictOutcome::Boundary(violation),
                    },
                    decider: checked.decider,
                });
                if let Err(violation) = checked.verdict {
                    return Miss::Fault(AccessFault::Boundary(violation));
                }
            }
            Miss::Proceed
        }
        Err(fault) => Miss::Fault(fault),
    }
}

/// Runs the slow path for `tag` and `op` inline (for primitives, which are not dispatch-bound):
/// `Ok` after a refill, or the fault. A check by tag alone cannot honour what a bulk write under
/// a lease must do per stored reference (ADR-018 B.4 step 5), nor decide for storage with live
/// range grants (step 4), so both refuse here — the first with `OwnershipError`, the second
/// classified as every refusal of the grant table is (ADR-019 I.1: the owner's is
/// `AccessSuspended`): primitives that hold the object use [`resolve_object`]. A write to a
/// shared region's object (ADR-019 J.3, J.4), whose stores are validated per reference and made
/// per slot through the mode, refuses here for the same reason. In ordinary execution's mode:
/// [`resolve_in`] hands the verdict of a miss to an attempt's mode (ADR-020 D.3).
pub fn resolve(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
) -> Result<(), AccessFault> {
    resolve_in(&mut crate::mode::Plain, tables, ctx, tag, op)
}

/// [`resolve`] in `mode`, which receives the verdict the slow path takes on a miss
/// ([`AccessMode::record_verdict`]; ADR-020 D.3): a primitive of a closed child resolves through
/// its attempt's mode, so its verdicts reach the child's witness.
pub fn resolve_in<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    tag: Tag,
    op: Access,
) -> Result<(), AccessFault> {
    match dispatch(mode, tables, ctx, tag, op, None) {
        Ok(_) if op == Access::Write && !ctx.permits(tag, op) && is_dynamic(tag) => {
            Err(AccessFault::Ownership)
        }
        Ok(_) | Err(Denied::Retry) => Ok(()),
        Err(Denied::Fault(f)) => Err(f),
        Err(Denied::Wait(lease)) => Err(AccessFault::Coordinate(lease)),
        Err(Denied::Turn) => Err(AccessFault::Turn),
        Err(Denied::HeldBack(mark)) => Err(AccessFault::HeldBack(mark)),
    }
}

/// Whether `tag` names a run-time subdivision (neither reserved nor region 0).
fn is_dynamic(tag: Tag) -> bool {
    tag != Tag::VALUE && tag != Tag::RUNTIME && tag.0 != IMAGE_SHARED_TAG
}

/// [`resolve`] for a bulk access of the whole of `oop` by a primitive (ADR-018 B.4, range-aware):
/// the access is decided for the object — every slot of it when its subdivision has live range
/// grants, so it is admitted only when the whole object is —, and a write under a lease answers
/// [`Resolution::ValidateStores`], which the primitive honours for every reference it stores. An
/// immediate answers [`Resolution::Plain`] (it has no storage to protect).
///
/// An object of a shared region of ordinary objects answers [`Resolution::Shared`] (ADR-019 J.3):
/// its slots are shared locations, which the primitive reads and writes per slot (or per 64-bit
/// unit) through the mode — `Plain`'s versioned protocol, an attempt's view —, never in bulk, and
/// every reference it stores into one passes `Recipient::Shared` first (J.4). A region-0 object
/// answers [`Resolution::Plain`] as before — its slots are shared locations too, which a
/// primitive tells by [`shares`] (the boot process's exceptions take their own path through
/// `begin_signal`) —, so a primitive that reads or writes the slots of whatever it resolved asks
/// [`shares`] once per object and goes through the mode when it answers `true` (the audit of
/// J.3 and C.11). In ordinary execution's mode: [`resolve_object_in`] hands the verdict of a
/// miss to an attempt's mode (ADR-020 D.3).
pub fn resolve_object(
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    op: Access,
) -> Result<Resolution, AccessFault> {
    resolve_object_in(&mut crate::mode::Plain, tables, ctx, heap, oop, op)
}

/// [`resolve_object`] in `mode`, which receives the verdict the slow path takes on a miss
/// ([`AccessMode::record_verdict`]; ADR-020 D.3): a primitive of a closed child resolves through
/// its attempt's mode, so its verdicts reach the child's witness. As at every access's miss, an
/// admission passes [`AccessMode::takes_authority`] first: a bulk access whose attempt cannot take
/// the authority under one consistent view answers [`AccessFault::Conflict`], the attempt's retry.
pub fn resolve_object_in<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    op: Access,
) -> Result<Resolution, AccessFault> {
    if !oop.is_reference() {
        return Ok(Resolution::Plain);
    }
    let tag = heap.tag(oop);
    // ADR-022 C.4 (slice WS-L1.1): a guarded mode decides by the object — a tag-1 read, the
    // attempt's own allocation — and never reaches the tables.
    if M::GUARDED {
        let at = At {
            heap,
            oop,
            index: None,
            value: None,
        };
        return match dispatch_guarded(mode, tag, op, Some(at)) {
            Ok(_) => Ok(Resolution::Plain),
            Err(Denied::Fault(f)) => Err(f),
            Err(_) => Err(AccessFault::Guard),
        };
    }
    // ADR-029 A.2 (`level0-bound`): a bulk access of the whole object, reported whatever the
    // verdict (a refusal signals, which sets `g` on every activation anyway).
    bound!(match op {
        Access::Read => bound_read(heap, tables, ctx, oop),
        Access::Write => bound_write(heap, tables, ctx, oop),
    });
    #[cfg(debug_assertions)]
    if !mode.places_refusals() {
        let whole = At {
            heap,
            oop,
            index: None,
            value: None,
        };
        if let Some(lease) = asked_again::now(whole, op) {
            return Err(AccessFault::Coordinate(lease));
        }
    }
    if !is_dynamic(tag) || ctx.permits(tag, op) {
        return match dispatch(mode, tables, ctx, tag, op, None) {
            // TESSERA, ADR-T01 H14 (ADR-019 C.12 as amended): a whole-object read of owned
            // storage is told to the mode, which records the object in an attempt that asked.
            Ok(Admit::Owned) if op == Access::Read => {
                mode.read_owned(heap, tag, oop).map_err(fault_of)?;
                Ok(Resolution::Plain)
            }
            Ok(_) | Err(Denied::Retry) => Ok(Resolution::Plain),
            Err(Denied::Fault(f)) => Err(f),
            Err(Denied::Wait(lease)) => Err(AccessFault::Coordinate(lease)),
            Err(Denied::Turn) => Err(AccessFault::Turn),
            Err(Denied::HeldBack(mark)) => Err(AccessFault::HeldBack(mark)),
        };
    }
    // ADR-019 J.3: a shared region's tag the context cached since the last install round over a
    // shared region (J.6).
    stat!(count(pick(op, Counter::ProbeRead, Counter::ProbeWrite)));
    ctx.sync_shared(tables.shared_epoch());
    if ctx.permits_shared(tag) {
        stat!(count(pick(
            op,
            Counter::SharedHitRead,
            Counter::SharedHitWrite
        )));
        heap.note_admitted(oop, op == Access::Write);
        return Ok(Resolution::Shared);
    }
    #[cfg(feature = "barrier-stats")]
    let probe = stats::probe(ctx, tag, op);
    let at = At {
        heap,
        oop,
        index: None,
        value: None,
    };
    let (decided, ground) = decide(mode, tables, ctx, tag, op, Some(at));
    if mode.awaits_turn(decided.decider) {
        stat!(stats::missed(probe, Outcome::Refused));
        return Err(AccessFault::Turn);
    }
    mode.record_verdict(access_entry(tag, op, Some(at), decided));
    stat!(if decided.verdict.is_err() {
        stats::missed(probe, Outcome::Refused);
    });
    if takes_owner_only(&decided.verdict)
        && let Err(conflict) = mode.takes_authority(tables, Some(heap), tag, op)
    {
        stat!(stats::missed(probe, Outcome::Refused));
        return Err(AccessFault::Conflict(conflict));
    }
    if let Some((heap, ground)) = ground {
        mode.refused_on(tables, heap, &ground)
            .map_err(AccessFault::Conflict)?;
    }
    let verdict = decided.verdict?;
    // TESSERA, ADR-T01 H14 (ADR-019 C.12 as amended): an owned read the slow path admitted — the
    // owner's, a lease's, a range verdict's — is told to the mode before anything is cached.
    if op == Access::Read && !matches!(verdict, Verdict::Shared { .. }) {
        mode.read_owned(heap, tag, oop).map_err(fault_of)?;
    }
    match verdict {
        Verdict::Owner => ctx.admit(tag, op),
        Verdict::Lease(_) if op == Access::Read => ctx.admit(tag, Access::Read),
        Verdict::Shared { cached: true } => ctx.admit_shared(tag),
        Verdict::Lease(_) | Verdict::RangeChecked(_) | Verdict::Shared { cached: false } => {}
    }
    stat!(stats::missed(
        probe,
        match verdict {
            Verdict::Owner => Outcome::Refilled,
            Verdict::Lease(_) if op == Access::Read => Outcome::Refilled,
            Verdict::Shared { cached: true } => Outcome::SharedRefilled,
            Verdict::Lease(_) | Verdict::RangeChecked(_) | Verdict::Shared { cached: false } => {
                Outcome::Uncached
            }
        }
    ));
    Ok(match (verdict, op, verdict.lease_domain()) {
        (Verdict::Shared { .. }, _, _) => {
            heap.note_admitted(oop, op == Access::Write);
            Resolution::Shared
        }
        (_, Access::Write, Some(domain)) => Resolution::ValidateStores(domain),
        _ => Resolution::Plain,
    })
}

/// Whether the slots of `oop` are **shared locations** (§3.4.1; ADR-019 D.7, J.3): `oop` is an
/// object of region 0 or of a shared region of ordinary objects, whose every slot, byte and word
/// is read and written through the mode — `Plain`'s versioned protocol over its orec, an
/// attempt's view —, never by a plain load or store. One header load and a constant test for
/// region 0; for any other tag one atomic load while no shared region lives, the tables' read
/// lock otherwise ([`SharedTables::is_shared_tag`]). A primitive that resolved an object asks it
/// once and reads or writes every slot accordingly ([`read_shared_location_trusted`]); an
/// immediate answers `false`.
#[inline]
pub fn shares(tables: &SharedTables, heap: &Heap, oop: Oop) -> bool {
    oop.is_reference() && tables.is_shared_tag(heap.tag(oop))
}

/// Builds with debug assertions: a trusted access to an object of a shared region of ordinary objects
/// goes by a verdict that this worker has taken since it might have stopped last ([`resolve_object_in`],
/// `Heap::note_admitted`). A loan over the region appears in a stop, so an older verdict says nothing
/// (ADR-018's amendment "what a verdict rests on once the lock is released", point 2). Inside a
/// transaction as well: an attempt records the state of the grants with its read, so it would take a
/// loan that began since the verdict for one that had stood all along, and commit. Region 0 is never
/// lent.
#[inline]
#[cfg_attr(debug_assertions, track_caller)]
pub fn check_admitted(tables: &SharedTables, heap: &Heap, oop: Oop, op: Access) {
    if cfg!(debug_assertions)
        && oop.is_reference()
        && heap.tag(oop).0 != mt_core::layout::IMAGE_SHARED_TAG
        && shares(tables, heap, oop)
        && !heap.is_admitted(oop, op == Access::Write)
    {
        access_without_a_verdict(op);
    }
}

/// The panic of [`check_admitted`].
#[cold]
#[inline(never)]
#[cfg_attr(debug_assertions, track_caller)]
fn access_without_a_verdict(op: Access) -> ! {
    panic!(
        "a {op:?} of a shared region's object by a verdict older than a point at which this worker may have stopped: ask again first (ADR-018, what a verdict rests on)"
    );
}

/// Validates `value` for a store under `resolution` into an object tagged `target` (ADR-018
/// B.4 step 5): nothing to do for [`Resolution::Plain`]; `Recipient::Owner(domain)` for
/// [`Resolution::ValidateStores`], marking the default allocation leases an admitted reference
/// escapes from (A9.1, `boundary::validate_store_into`).
pub fn validate_store(
    tables: &SharedTables,
    heap: &Heap,
    resolution: Resolution,
    target: Tag,
    value: Oop,
) -> Result<(), AccessFault> {
    match resolution {
        Resolution::Plain => Ok(()),
        Resolution::ValidateStores(domain) => {
            boundary::validate_store_into(heap, tables, value, domain, target)
                .verdict
                .map_err(AccessFault::Boundary)
        }
        // ADR-019 J.4: a store into a shared region's object is validated for repeated sharing.
        Resolution::Shared => shared_store_check(tables, heap, value),
    }
}

/// The barrier's outcome for a mode's refusal (ADR-019 A.5). `Plain` refuses a region-0 access
/// only for an orec that is no state word (`ModeFault::Cell`, answered as `NoSuchSlot`), which no
/// sound image produces; a hold is waited for (D.6). A conflict is the attempt's retry
/// ([`AccessFault::Conflict`], which the interpreter's `raise_fault` turns into
/// `Interpreter::retry_attempt`; ADR-019 B.6, slice WS-T1.2), never [`Denied::Retry`]: that
/// re-executes the instruction, as an authority refill needs, and would re-read the same
/// inconsistent view. Since WS-T2.2 a read of a region-0 slot, binding or unit inside an attempt
/// may conflict, as a cell's does.
#[inline]
fn denied(fault: ModeFault) -> Denied {
    match fault {
        ModeFault::Access(f) => Denied::Fault(f),
        // A cell is no slot: the barrier never names one.
        ModeFault::Cell(_) => Denied::Fault(AccessFault::NoSuchSlot),
        ModeFault::Conflict(conflict) => Denied::Fault(AccessFault::Conflict(conflict)),
        // ADR-022 C.4 (slices M8.0, WS-L1.1): a speculative attempt's guard, answered by the
        // hooks of the `Speculative` mode.
        ModeFault::Guard => Denied::Fault(AccessFault::Guard),
        ModeFault::HeldBack(mark) => Denied::HeldBack(mark),
    }
}

/// Reads oop slot `index` of `oop` with the authority of `ctx` in `mode` (bytecode fast path).
/// A slot of a region-0 object or of a shared region's object is a shared location the mode
/// reads (ADR-019 D.2, D.7, J.3); any other admitted slot is a plain load in every mode.
#[inline]
pub fn read_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, Denied> {
    if !slot_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let tag = heap.tag(oop);
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    match dispatch(mode, tables, ctx, tag, Access::Read, Some(at))? {
        Admit::Owned => {
            bound!(bound_read(heap, tables, ctx, oop));
            // TESSERA, ADR-T01 H14 (ADR-019 C.12 as amended): an attempt that records its owned
            // reads notes the object; `Plain`'s hook is empty.
            mode.read_owned(heap, tag, oop).map_err(denied)?;
            Ok(heap.slot(oop, index))
        }
        // Shared storage (`var` class variables, class-side cells, `#globals` instances, a shared
        // region's objects): with `Plain` the versioned read under the slot's stripe, one
        // linearizable event (§3.3–3.4; D.2), inside an attempt its view (D.3).
        Admit::Shared => {
            bound!(bound_read(heap, tables, ctx, oop));
            read_shared_slot(mode, tables, heap, oop, index)
        }
    }
}

/// The shared read of [`read_slot`], out of line: the owned load stays the size it was.
#[inline(never)]
fn read_shared_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, Denied> {
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    mode.read_shared(tables, heap, location).map_err(denied)
}

/// Writes oop slot `index` of `oop` with the authority of `ctx` in `mode` (bytecode fast path).
/// A slot of a region-0 object or of a shared region's object is a shared location: the value
/// is validated for repeated sharing, then the mode writes it (ADR-019 D.2, D.4, J.4); any other
/// admitted slot is told to the mode as an owned write about to happen (C.2) and stored.
///
/// The owned store's post-write half is [`ByFlag`]'s (ADR-037 F.3): the primitives' and the
/// runtime's form. The interpreter's twins write through [`write_slot_as`] in their mode's form.
#[inline(always)]
pub fn write_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), Denied> {
    write_slot_as::<M, ByFlag>(mode, tables, ctx, heap, oop, index, value)
}

/// [`write_slot`] with the owned store's post-write half in form `F` (ADR-037 C.3, F.3; the
/// administrator's decision D195 (3); slice WS-Y2): the interpreter's `StoreReceiverVariable` and
/// `StoreGlobal` in their mode's form — `Unengaged` in the off twins, the store without the
/// space, `Engaged` in `Plain`'s on twin.
#[inline]
pub fn write_slot_as<M: AccessMode, F: StoreForm>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), Denied> {
    if !slot_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let tag = heap.tag(oop);
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: Some(value),
    };
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    match dispatch(mode, tables, ctx, tag, Access::Write, Some(at))? {
        Admit::Owned => {
            bound!(bound_write(heap, tables, ctx, oop));
            mode.write_owned(tables, heap, location).map_err(denied)?;
            heap.set_slot_as::<F>(oop, index, value);
            Ok(())
        }
        Admit::Shared => {
            bound!(bound_write(heap, tables, ctx, oop));
            write_shared_slot(mode, tables, heap, location, value)
        }
    }
}

/// The shared write of [`write_slot`], out of line: the value validated for repeated sharing
/// before the slot changes (ADR-011 E.3, ADR-019 J.4; `BoundaryViolation` before effect, inside
/// an attempt as outside), then written through the mode (D.2, D.4).
#[inline(never)]
fn write_shared_slot<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    value: Oop,
) -> Result<(), Denied> {
    shared_store_check(tables, heap, value).map_err(Denied::Fault)?;
    mode.write_shared(tables, heap, location, value)
        .map_err(denied)
}

/// Whether `binding` is a `var` binding of layout version 7: a region-0 binding object whose
/// `VALUE` carries the inline `OREC` (ADR-019 D.1's fallback).
#[inline]
fn is_var_binding(heap: &Heap, binding: Oop) -> bool {
    // One header load: a sealed binding — every one a booted image's methods name but the `var`
    // class variables — leaves here. The versioned protocol checks the binding's layout itself
    // (`global_binding::SLOT_COUNT` slots, the OREC last) and answers `NoSuchSlot` without it.
    binding.is_reference() && heap.tag(binding).0 == IMAGE_SHARED_TAG
}

/// Reads the `VALUE` of the binding `binding` with the authority of `ctx` in `mode`
/// (`pushGlobal`; ADR-019 D.1, D.7): a `var` binding — region 0 — is the shared location
/// [`Location::Binding`], whose orec is the binding's own `OREC`, read through the mode (`Plain`'s
/// versioned read, an attempt's view); any other binding — a sealed one, read-only — is
/// [`read_slot`]'s, a plain load. The caller knows it holds a binding (a method's binding
/// literal), which no inspection of the object could tell: a binding is an `Array` of three
/// slots like others in region 0 (WS-T2.2).
#[inline]
pub fn read_binding<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    binding: Oop,
) -> Result<Oop, Denied> {
    let index = mt_core::layout::global_binding::VALUE;
    if !binding.is_reference() {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    // [`read_slot`] with the tag loaded once, first: a `var` binding leaves for its versioned
    // read, and a sealed one — every binding a booted image's methods name but the `var` class
    // variables — pays what `read_slot` pays (the physical check, the dispatch, the load).
    let tag = heap.tag(binding);
    if tag.0 == IMAGE_SHARED_TAG {
        return read_var_binding(mode, tables, heap, binding);
    }
    if !slot_ok(heap, binding, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop: binding,
        index: Some(index),
        value: None,
    };
    match dispatch(mode, tables, ctx, tag, Access::Read, Some(at))? {
        Admit::Owned => Ok(heap.slot(binding, index)),
        // No binding lives in a shared region of ordinary objects; were one to, its `VALUE`
        // would be a striped shared location like any other slot there (ADR-019 J.3).
        Admit::Shared => read_shared_slot(mode, tables, heap, binding, index),
    }
}

/// [`read_binding`]'s `var` binding, out of line: the sealed bindings a booted image's methods
/// name keep `pushGlobal` the size it was, and a `var` binding pays one call beside its versioned
/// read.
#[inline(never)]
fn read_var_binding<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    binding: Oop,
) -> Result<Oop, Denied> {
    bound!(crate::bound::note(
        heap,
        tables,
        None,
        binding,
        crate::bound::Event::Read
    ));
    mode.read_shared(tables, heap, Location::Binding { binding })
        .map_err(denied)
}

/// Writes `value` into the `VALUE` of the binding `binding` with the authority of `ctx` in
/// `mode` (`storeGlobal`; ADR-019 D.1, D.2, D.4, D.7): a `var` binding takes the value after its
/// validation for repeated sharing (ADR-011 E.3, §4.9), through the mode over its own `OREC`
/// ([`Location::Binding`]); any other binding is [`write_slot`]'s — a sealed one refuses with
/// [`AccessFault::Immutable`] (ADR-014). See [`read_binding`].
#[inline(always)]
pub fn write_binding<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    binding: Oop,
    value: Oop,
) -> Result<(), Denied> {
    write_binding_as::<M, ByFlag>(mode, tables, ctx, heap, binding, value)
}

/// [`write_binding`] with a sealed binding's store in form `F` ([`write_slot_as`]; ADR-037 F.3).
#[inline]
pub fn write_binding_as<M: AccessMode, F: StoreForm>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    binding: Oop,
    value: Oop,
) -> Result<(), Denied> {
    if is_var_binding(heap, binding) {
        return write_var_binding(mode, tables, heap, binding, value);
    }
    write_slot_as::<M, F>(
        mode,
        tables,
        ctx,
        heap,
        binding,
        mt_core::layout::global_binding::VALUE,
        value,
    )
}

/// [`write_binding`]'s `var` binding, out of line as [`read_var_binding`]'s read: the value
/// validated for repeated sharing, then written through the mode.
#[inline(never)]
fn write_var_binding<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    binding: Oop,
    value: Oop,
) -> Result<(), Denied> {
    bound!(crate::bound::note(
        heap,
        tables,
        None,
        binding,
        crate::bound::Event::Write
    ));
    shared_store_check(tables, heap, value).map_err(Denied::Fault)?;
    mode.write_shared(tables, heap, Location::Binding { binding }, value)
        .map_err(denied)
}

/// A trusted read of the `VALUE` of the binding `binding` in `mode` (`Smalltalk at:`, the
/// runtime's own reads of globals by name; ADR-019 C.11, D.1, D.7): a `var` binding through the
/// mode over its own `OREC`, as [`read_binding`]; a sealed one — immutable, untracked (C.9) — a
/// plain load. No ownership check: every execution may read a global binding. A conflict reaches
/// the caller as [`AccessFault::Conflict`], which the interpreter turns into the attempt's retry.
#[inline]
pub fn read_binding_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    binding: Oop,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    if is_var_binding(heap, binding) {
        return mode
            .read_shared(tables, heap, Location::Binding { binding })
            .map_err(fault_of);
    }
    read_slot_trusted(
        heap,
        binding,
        mt_core::layout::global_binding::VALUE,
        Trusted(()),
    )
}

/// A mode's refusal as the fault of a trusted access (no refill applies there); a wait for
/// another attempt's transaction-local grant is `AccessFault::Coordinate` (ADR-019 F.3, A.5).
fn fault_of(fault: ModeFault) -> AccessFault {
    match denied(fault) {
        Denied::Fault(f) => f,
        Denied::Retry => AccessFault::Ownership,
        Denied::Wait(lease) => AccessFault::Coordinate(lease),
        Denied::Turn => AccessFault::Turn,
        Denied::HeldBack(mark) => AccessFault::HeldBack(mark),
    }
}

/// [`read_slot`] for primitives: a miss is resolved inline instead of being reported.
pub fn read_slot_resolving<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, AccessFault> {
    match read_slot(mode, tables, ctx, heap, oop, index) {
        Ok(v) => Ok(v),
        Err(Denied::Retry) => {
            read_slot(mode, tables, ctx, heap, oop, index).map_err(fault_after_refill)
        }
        Err(Denied::Fault(f)) => Err(f),
        Err(Denied::Wait(lease)) => Err(AccessFault::Coordinate(lease)),
        Err(Denied::Turn) => Err(AccessFault::Turn),
        Err(Denied::HeldBack(mark)) => Err(AccessFault::HeldBack(mark)),
    }
}

/// [`write_slot`] for primitives: a miss is resolved inline instead of being reported. The
/// store's post-write half is [`ByFlag`]'s (ADR-037 F.3); [`write_slot_resolving_as`] names
/// another.
#[inline(always)]
pub fn write_slot_resolving<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    write_slot_resolving_as::<M, ByFlag>(mode, tables, ctx, heap, oop, index, value)
}

/// [`write_slot_resolving`] with the store's post-write half in form `F` (ADR-037 C.3, F.3;
/// slice WS-Y2): the primitives that store on hot loops in their mode's form (`Mode::Store`), so
/// that their off form tests nothing and `Plain`'s on twin's tests the predicate (ADR-030 J.4
/// (a)).
pub fn write_slot_resolving_as<M: AccessMode, F: StoreForm>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), AccessFault> {
    match write_slot_as::<M, F>(mode, tables, ctx, heap, oop, index, value) {
        Ok(()) => Ok(()),
        Err(Denied::Retry) => write_slot_as::<M, F>(mode, tables, ctx, heap, oop, index, value)
            .map_err(fault_after_refill),
        Err(Denied::Fault(f)) => Err(f),
        Err(Denied::Wait(lease)) => Err(AccessFault::Coordinate(lease)),
        Err(Denied::Turn) => Err(AccessFault::Turn),
        Err(Denied::HeldBack(mark)) => Err(AccessFault::HeldBack(mark)),
    }
}

fn fault_after_refill(d: Denied) -> AccessFault {
    match d {
        // A second miss right after a refill cannot happen for one tag; treat it as a denial
        // rather than looping.
        Denied::Retry => AccessFault::Ownership,
        Denied::Fault(f) => f,
        // ADR-019 F.3: a transaction-local grant installed in between; the primitive parks.
        Denied::Wait(lease) => AccessFault::Coordinate(lease),
        // ADR-020 J.3: a candidate meeting a preceding position's grant; the primitive parks.
        Denied::Turn => AccessFault::Turn,
        Denied::HeldBack(mark) => AccessFault::HeldBack(mark),
    }
}

/// The shift of byte `index` within its 64-bit unit (little-endian, D.1).
#[inline]
const fn byte_shift(index: usize) -> u32 {
    8 * (index % 8) as u32
}

/// Reads byte `index` of a byte object with the authority of `ctx` in `mode`: a plain load,
/// but for a region-0 object or a shared region's, whose byte is read from its 64-bit unit
/// through the mode (ADR-019 D.1, D.2, D.7, J.3: shared byte objects stripe by their units).
pub fn read_byte<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u8, Denied> {
    if !byte_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    let tag = heap.tag(oop);
    match dispatch(mode, tables, ctx, tag, Access::Read, Some(at))? {
        Admit::Owned => {
            bound!(bound_read(heap, tables, ctx, oop));
            mode.read_owned(heap, tag, oop).map_err(denied)?;
            Ok(heap.byte(oop, index))
        }
        Admit::Shared => {
            bound!(bound_read(heap, tables, ctx, oop));
            let unit = mode
                .read_shared_unit(tables, heap, Location::byte_unit(oop, index))
                .map_err(denied)?;
            Ok((unit >> byte_shift(index)) as u8)
        }
    }
}

/// Writes byte `index` of a byte object with the authority of `ctx` in `mode`: the mode is told
/// that the byte's 64-bit unit is about to change (ADR-019 C.2, D.1), then the byte is stored; a
/// region-0 or shared region's object's byte is written into its unit through the mode's shared
/// write instead (D.1, D.2, D.4, D.7, J.3).
pub fn write_byte<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
) -> Result<(), Denied> {
    if !byte_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    let tag = heap.tag(oop);
    let location = Location::byte_unit(oop, index);
    match dispatch(mode, tables, ctx, tag, Access::Write, Some(at))? {
        Admit::Owned => {
            bound!(bound_write(heap, tables, ctx, oop));
            mode.write_owned(tables, heap, location).map_err(denied)?;
            heap.set_byte(oop, index, value);
            Ok(())
        }
        Admit::Shared => {
            bound!(bound_write(heap, tables, ctx, oop));
            let shift = byte_shift(index);
            mode.write_shared_unit(
                tables,
                heap,
                location,
                0xFF << shift,
                u64::from(value) << shift,
            )
            .map_err(denied)
        }
    }
}

/// Reads word `index` of a word object with the authority of `ctx` in `mode`: a plain load, but
/// for a region-0 or shared region's object, whose word is its unit, read through the mode
/// (ADR-019 D.1, D.2, D.7, J.3).
pub fn read_word<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<u64, Denied> {
    if !word_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    let tag = heap.tag(oop);
    match dispatch(mode, tables, ctx, tag, Access::Read, Some(at))? {
        Admit::Owned => {
            bound!(bound_read(heap, tables, ctx, oop));
            mode.read_owned(heap, tag, oop).map_err(denied)?;
            Ok(heap.word(oop, index))
        }
        Admit::Shared => {
            bound!(bound_read(heap, tables, ctx, oop));
            let location = Location::Slot {
                object: oop,
                slot: index,
            };
            mode.read_shared_unit(tables, heap, location)
                .map_err(denied)
        }
    }
}

/// Writes word `index` of a word object with the authority of `ctx` in `mode`: the mode is told
/// that the word is about to change (ADR-019 C.2), then it is stored; a region-0 or shared
/// region's object's word is written through the mode's shared write instead (D.1, D.2, D.4,
/// D.7, J.3).
pub fn write_word<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u64,
) -> Result<(), Denied> {
    if !word_ok(heap, oop, index) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: Some(index),
        value: None,
    };
    let tag = heap.tag(oop);
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    match dispatch(mode, tables, ctx, tag, Access::Write, Some(at))? {
        Admit::Owned => {
            bound!(bound_write(heap, tables, ctx, oop));
            mode.write_owned(tables, heap, location).map_err(denied)?;
            heap.set_word(oop, index, value);
            Ok(())
        }
        Admit::Shared => {
            bound!(bound_write(heap, tables, ctx, oop));
            mode.write_shared_unit(tables, heap, location, u64::MAX, value)
                .map_err(denied)
        }
    }
}

/// The whole byte content of a byte object with the authority of `ctx` in `mode` (string
/// primitives): borrowed from the heap for owner-only storage and completed values; for a
/// region-0 or shared region's object — whose 64-bit units are shared locations (ADR-019 D.1,
/// D.7, J.3; the audit of bulk reads, C.11) — read unit by unit through the mode into a copy,
/// each unit one shared access (§4.14.5: "each read ... by a primitive is one shared access"):
/// `Plain`'s versioned reads, an attempt's view with a read-set entry per unit.
pub fn read_bytes<'h, M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    ctx: &mut AuthorityContext,
    heap: &'h Heap,
    oop: Oop,
) -> Result<Cow<'h, [u8]>, Denied> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(Denied::Fault(AccessFault::NoSuchSlot));
    }
    let at = At {
        heap,
        oop,
        index: None,
        value: None,
    };
    let tag = heap.tag(oop);
    match dispatch(mode, tables, ctx, tag, Access::Read, Some(at))? {
        Admit::Owned => {
            bound!(bound_read(heap, tables, ctx, oop));
            mode.read_owned(heap, tag, oop).map_err(denied)?;
            // The bytes as Smalltalk sees them, a `basicResize:`d buffer's up to its logical size,
            // in one locate (RV-PF6's finding 3 and its re-check; D205). No shared object is
            // resized — `basicResize:` refuses region 0 and the shared regions, the image loader a
            // RESIZED region-0 object, and the heap asserts it where the bit is set —, so the
            // shared read below reads every byte.
            Ok(Cow::Borrowed(heap.logical_bytes(oop)))
        }
        Admit::Shared => {
            bound!(bound_read(heap, tables, ctx, oop));
            shared_bytes(mode, tables, heap, oop)
                .map(Cow::Owned)
                .map_err(denied)
        }
    }
}

/// The bytes of the shared byte object `oop`, read unit by unit through the mode (ADR-019 D.1,
/// J.3): each 64-bit unit one shared access, its bytes in order (little-endian), the bytes past
/// the object's end dropped.
fn shared_bytes<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
) -> Result<Vec<u8>, ModeFault> {
    let len = heap.len(oop);
    let mut bytes = Vec::with_capacity(len);
    for unit in 0..len.div_ceil(8) {
        let word = mode.read_shared_unit(
            tables,
            heap,
            Location::Slot {
                object: oop,
                slot: unit,
            },
        )?;
        let take = (len - unit * 8).min(8);
        bytes.extend_from_slice(&word.to_le_bytes()[..take]);
    }
    Ok(bytes)
}

/// Tells `mode` of a trusted read of `oop`'s contents as owned storage (TESSERA, ADR-T01 H14;
/// ADR-019 C.12 as amended; slice tessera-hood-readset): for a primitive that reads an object
/// with the trusted loads after the barrier admitted a **write** of it as owned (a receiver
/// copied within itself, `byteBufferReplaceFrom`), so that the attempt's owned reads see the
/// read the write authorization covered. [`AccessMode::read_owned`] with the object's tag; an
/// immediate is nothing. `Plain`'s hook is empty. A refusal is the read's fault, before effect.
#[inline]
pub fn read_owned_trusted<M: AccessMode>(
    mode: &mut M,
    heap: &Heap,
    oop: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !oop.is_reference() {
        return Ok(());
    }
    mode.read_owned(heap, heap.tag(oop), oop).map_err(fault_of)
}

/// Trusted read of oop slot `index`: no ownership check (the runtime reads its own
/// structures), only the physical slot check. Application storage only after the barrier
/// admitted the read ([`Trusted`]). A plain load in every mode, which is what the attempt's mode
/// does for every location but a shared one (ADR-019 C.1, C.11): runtime-protected objects,
/// completed values, sealed bindings and code metadata (untracked, C.9; code changes are B.10's),
/// owner-only storage and the attempt's own allocations. A slot that may be a shared location —
/// a region-0 object's — is read with [`read_shared_slot_trusted`], a `var` binding's `VALUE`
/// with [`read_binding_trusted`].
///
/// One locate and one header read ([`mt_heap::SharedHeap::slot_checked`]; slice WS-PF6, round
/// PF's C1): `slot_ok`'s checks and the load located the object three times, about a fifth of
/// the reference suite's CPU. The checks are `slot_ok`'s, which the barrier's own reads keep.
#[inline]
pub fn read_slot_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    heap.slot_checked(oop, index).ok_or(AccessFault::NoSuchSlot)
}

/// A trusted read of oop slot `index` of `oop` in `mode`, for a slot that may be a **shared
/// location** (ADR-019 C.11; §3.4, §16.3, §3.4.1): a slot of a region-0 object — a `#globals`
/// instance's, an object's the boot process allocated, an exception's the boot process left — or
/// of a shared region's object (§4.14.5; J.3) is read through the mode's
/// [`AccessMode::read_shared`] under its stripe (D.1, D.7), so that outside an attempt `Plain`'s
/// versioned read (D.2) never observes a commit in part (§3.4) and inside one the attempt's read
/// sees its own redo and joins its view (D.3); any other slot is [`read_slot_trusted`]'s plain
/// load. No ownership check: the caller reads on the runtime's behalf what every execution may
/// read, or what the barrier admitted. A binding's `VALUE` is read with
/// [`read_binding_trusted`], whose orec is the binding's own. Whether the object [`shares`] is
/// asked at every call; a primitive reading many slots of one object asks once and calls
/// [`read_shared_location_trusted`] or [`read_slot_trusted`].
///
/// A conflict reaches the caller as [`AccessFault::Conflict`], which the interpreter turns into
/// the attempt's retry.
#[inline]
#[cfg_attr(debug_assertions, track_caller)]
pub fn read_shared_slot_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    // The checks, [`shares`]' tag and the plain load in one locate (slice WS-PF6).
    match heap.slot_checked_unless(oop, index, |tag| tables.is_shared_tag(tag)) {
        TrustedSlot::Loaded(value) => Ok(value),
        TrustedSlot::Shared => {
            read_shared_location_trusted(mode, tables, heap, oop, index, Trusted(()))
        }
        TrustedSlot::NoSuchSlot => Err(AccessFault::NoSuchSlot),
    }
}

/// A trusted read of oop slot `index` of `oop`, an object whose slots the caller knows to be
/// shared locations ([`shares`]; ADR-019 J.3, C.11): through the mode's
/// [`AccessMode::read_shared`] — `Plain`'s versioned read, an attempt's view —, one shared access.
/// A conflict reaches the caller as [`AccessFault::Conflict`].
#[inline]
#[cfg_attr(debug_assertions, track_caller)]
pub fn read_shared_location_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    check_admitted(tables, heap, oop, Access::Read);
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    mode.read_shared(tables, heap, location).map_err(fault_of)
}

/// A trusted read of the 64-bit unit `unit` of a byte or word object (ADR-019 D.1, C.11, J.3):
/// through the mode's [`AccessMode::read_shared_unit`] when the object [`shares`] — a region-0
/// object or a shared region's, one shared access —, a plain load of the unit otherwise. The
/// bytes of a byte object are the unit's, little-endian, those past its end zero.
#[cfg_attr(debug_assertions, track_caller)]
pub fn read_unit_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    unit: usize,
    _: Trusted,
) -> Result<u64, AccessFault> {
    if !oop.is_reference() || heap.units(oop).is_none_or(|units| unit >= units) {
        return Err(AccessFault::NoSuchSlot);
    }
    let location = Location::Slot {
        object: oop,
        slot: unit,
    };
    if shares(tables, heap, oop) {
        check_admitted(tables, heap, oop, Access::Read);
        return mode
            .read_shared_unit(tables, heap, location)
            .map_err(fault_of);
    }
    Ok(heap.unit_seqcst(oop, unit))
}

/// A trusted write of oop slot `index` of `oop`, an object whose slots are shared locations
/// ([`shares`]; ADR-019 J.3, J.4, C.11), on the program's behalf by a primitive that resolved it
/// for writing: `value` validated for repeated sharing before the slot changes
/// (`BoundaryViolation`, inside an attempt as outside), then written through the mode's
/// [`AccessMode::write_shared`] — `Plain`'s versioned write, an attempt's redo entry (or in place
/// for an object the attempt allocated, J.7).
#[cfg_attr(debug_assertions, track_caller)]
pub fn write_shared_slot_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    check_admitted(tables, heap, oop, Access::Write);
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    write_shared_slot(mode, tables, heap, location, value).map_err(|d| match d {
        Denied::Fault(f) => f,
        Denied::Retry => AccessFault::Ownership,
        Denied::Wait(lease) => AccessFault::Coordinate(lease),
        Denied::Turn => AccessFault::Turn,
        Denied::HeldBack(mark) => AccessFault::HeldBack(mark),
    })
}

/// A trusted write of byte `index` of `oop`, a byte object whose units are shared locations
/// ([`shares`]; ADR-019 D.1, J.3, C.11), on the program's behalf by a primitive that resolved it
/// for writing (the string builder's appends): the byte written into its 64-bit unit through the
/// mode's [`AccessMode::write_shared_unit`], the unit's other bytes kept — `Plain`'s versioned
/// write, an attempt's redo entry of the whole unit. A completed value refuses.
#[cfg_attr(debug_assertions, track_caller)]
pub fn write_shared_byte_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
    value: u8,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !byte_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    check_admitted(tables, heap, oop, Access::Write);
    let shift = byte_shift(index);
    mode.write_shared_unit(
        tables,
        heap,
        Location::byte_unit(oop, index),
        0xFF << shift,
        u64::from(value) << shift,
    )
    .map_err(fault_of)
}

/// Whether the shared writes an attempt buffered may still be published under the authority of
/// `ctx` (§4.15.6: "It must not publish a write using authority that ceased to be valid";
/// ADR-019 D.5 step 1, J.6): every slot or 64-bit unit of a shared region's object among
/// `writes` — `(location, unit)`, `unit` for a byte or word object's unit — is admitted for a
/// write by the barrier's slow path now, as when the attempt buffered it. A grant over a shared
/// region accepted since — an exclusive grant to another holder, any read-only grant — suspends
/// such a write, and the commit fails as authority changed; the holder of a covering lease
/// commits its own writes. Stripes have no `Granted` state to stop a write (D.3), so a commit
/// asks this in its step before it locks anything: a grant over a shared region is installed only
/// inside a quiescence round (J.6), which cannot fall inside the step, so the answer holds until
/// the write-back. Region 0 is never lent; a `SharedStorage` cell's lock checks its `STATE`.
/// While no shared region lives, one atomic load; otherwise the tables' read lock once. A unit is
/// decided for its whole object, conservatively, under live range grants.
pub fn shared_writes_admitted(
    tables: &SharedTables,
    ctx: &AuthorityContext,
    heap: &Heap,
    writes: impl IntoIterator<Item = (Location, bool)>,
) -> bool {
    if !tables.has_shared_regions() {
        return true;
    }
    let t = tables.read();
    for (location, unit) in writes {
        let Location::Slot { object, slot } = location else {
            continue;
        };
        let tag = heap.tag(object);
        if t.shared_region_of_tag(tag).is_none() {
            continue;
        }
        let at = At {
            heap,
            oop: object,
            index: (!unit).then_some(slot),
            value: None,
        };
        if t.verdict_at(ctx, tag, Access::Write, || Some(at.probe()))
            .verdict
            .is_err()
        {
            return false;
        }
    }
    true
}

/// The bytes of a byte object for a trusted bulk read (ADR-019 C.11, J.3): borrowed from the
/// heap, or — when the object [`shares`], a region-0 object or a shared region's — read unit by
/// unit through the mode into a copy, each unit one shared access ([`read_bytes`]'s rule).
#[cfg_attr(debug_assertions, track_caller)]
pub fn bytes_in_trusted<'h, M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &'h Heap,
    oop: Oop,
    _: Trusted,
) -> Result<Cow<'h, [u8]>, AccessFault> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(AccessFault::NoSuchSlot);
    }
    if shares(tables, heap, oop) {
        check_admitted(tables, heap, oop, Access::Read);
        return shared_bytes(mode, tables, heap, oop)
            .map(Cow::Owned)
            .map_err(fault_of);
    }
    Ok(Cow::Borrowed(heap.bytes(oop)))
}

/// ADR-019 C.11's rule for a trusted write, checked in debug builds: inside an attempt — the
/// worker `heap` allocates for has one attached (`Heap::current_attempt`, B.8) — the target must
/// be an object the attempt allocated (`Heap::attempt_of`, a locked lookup of the chunk table,
/// which a release build never makes). Anything else is application storage older than the
/// attempt, which only the mode may write (undo or redo, C.2, D.4), or bookkeeping, which says so
/// with [`write_bookkeeping_slot_trusted`]: a trusted store outside the chunks would survive an
/// abort's discard as a tentative value, or leave a reference into the discarded chunks behind
/// (§17.2, §19.5), so the store panics where it is made instead.
#[inline]
fn check_trusted_store(heap: &Heap, oop: Oop) {
    if cfg!(debug_assertions)
        && let Some(attempt) = heap.current_attempt(heap.worker())
        && heap.attempt_of(oop) != Some(attempt)
    {
        trusted_store_outside_the_attempt(oop, attempt);
    }
}

/// The panic of [`check_trusted_store`]. It may fire inside a `NoAllocZone` (a settlement, a
/// rollback), so it leaves the zone before the panic machinery allocates.
#[cold]
#[inline(never)]
fn trusted_store_outside_the_attempt(oop: Oop, attempt: mt_core::AttemptId) -> ! {
    mt_core::no_alloc::disarm();
    panic!(
        "a trusted store into {oop:?}, an object outside the chunks of {attempt:?}, inside that attempt: application storage older than the attempt is written through the mode (write_owned or write_shared), runtime bookkeeping through write_bookkeeping_slot_trusted (ADR-019 C.11)"
    );
}

/// Trusted write of oop slot `index`: a completed value still refuses
/// ([`AccessFault::Immutable`], §1.3); everything else is written, without the ownership check,
/// without the region-0 store validation and without the mode. Application storage only after the
/// barrier admitted the write ([`Trusted`]), and inside a transaction's attempt only into an
/// object the attempt allocated (ADR-019 C.11): debug builds panic on any other target while an
/// attempt is attached to the worker. A store into runtime bookkeeping is
/// [`write_bookkeeping_slot_trusted`]; a store into older application storage goes through the
/// mode.
///
/// The store's post-write half is [`ByFlag`]'s (ADR-037 F.3); [`write_slot_trusted_as`] names
/// another.
#[inline(always)]
pub fn write_slot_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    t: Trusted,
) -> Result<(), AccessFault> {
    write_slot_trusted_as::<ByFlag>(heap, oop, index, value, t)
}

/// [`write_slot_trusted`] with the store's post-write half in form `F` (ADR-037 C.3, F.3; slice
/// WS-Y2): the interpreter's own stores in its mode's form — a materialised frame's temporary, a
/// new closure's slots —, and `Unengaged` where the value is an immediate (C.5: a store of an
/// immediate escapes nothing).
#[inline]
pub fn write_slot_trusted_as<F: StoreForm>(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    check_trusted_store(heap, oop);
    heap.set_slot_as::<F>(oop, index, value);
    Ok(())
}

/// A trusted store into **owner-only storage through the mode** (ADR-019 C.2, C.3, C.11): the
/// runtime writes, on the program's behalf, storage the program could write itself — a slot of an
/// older frame's `Context` (`StoreOuterTemporary`, `contextTempAt:put:`), an exception's
/// `signalContext` (§17.4) — so `mode` is told first ([`AccessMode::write_owned`]): inside an
/// attempt the slot's old contents join the undo log unless the attempt allocated the object, and
/// a location the mode refuses (a region-0 object, whose in-place store no redo entry can stand
/// for, `AccessFault::TransactionEffect`) is left unchanged. With `Plain` the hook is empty and this is [`write_slot_trusted`]'s store. The
/// caller authorized the write (the barrier, or the object being the runtime's); a completed
/// value refuses. The store's post-write half is [`ByFlag`]'s (ADR-037 F.3);
/// [`write_owned_slot_trusted_as`] names another.
#[inline(always)]
pub fn write_owned_slot_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    t: Trusted,
) -> Result<(), AccessFault> {
    write_owned_slot_trusted_as::<M, ByFlag>(mode, tables, heap, oop, index, value, t)
}

/// [`write_owned_slot_trusted`] with the store's post-write half in form `F` (ADR-037 C.3, F.3;
/// slice WS-Y2): the interpreter's `StoreOuterTemporary` in its mode's form.
#[inline]
pub fn write_owned_slot_trusted_as<M: AccessMode, F: StoreForm>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    let location = Location::Slot {
        object: oop,
        slot: index,
    };
    mode.write_owned(tables, heap, location).map_err(fault_of)?;
    heap.set_slot_as::<F>(oop, index, value);
    Ok(())
}

/// [`write_owned_slot_trusted`] for byte `index` of a byte object (ADR-019 C.2, C.11): `mode` is
/// told that the byte's 64-bit unit is about to change ([`Location::byte_unit`]; inside an
/// attempt the unit's old contents join the undo log, once while its filter remembers it), then
/// the byte is stored — the string builder's appends into a buffer older than the attempt. A
/// buffer that is a shared location (a region-0 or shared region's byte object) is no owner-only
/// storage: the string builder writes its units through the mode's shared write instead
/// (J.3), and an attempt's mode refuses one here before effect.
#[inline]
pub fn write_owned_byte_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !byte_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    mode.write_owned(tables, heap, Location::byte_unit(oop, index))
        .map_err(fault_of)?;
    heap.set_byte(oop, index, value);
    Ok(())
}

/// [`write_owned_byte_trusted`] for the bytes `index .. index + bytes.len()` of a byte object at
/// once (ADR-019 C.2, C.11; ADR-T01 F row H11, slice tessera-hood-bytes): `mode`
/// is told of every 64-bit unit the range touches — inside an attempt each unit's old contents
/// join the undo log, once, unless the attempt allocated the object, the entry a byte store makes
/// ([`Location::byte_unit`]), so the log's record is unchanged and a range of `n` bytes logs at
/// most `n / 8 + 2` units — and of all of them **before the first store**, so that a unit the
/// mode refuses (broader Level 0's full logs, a speculative attempt's guard) leaves the object as
/// it was. Then each unit is written by one read-modify-write of its word
/// (`Heap::update_unit_seqcst`), the bytes of an edge unit outside the range kept, as
/// `Heap::set_byte` keeps a neighbour's. `ByteBuffer >> replaceFrom:to:with:startingAt:`'s
/// primitive (`byteBufferReplaceFrom`).
///
/// The caller authorized the write through the barrier ([`resolve_object`] for `Write`) and found
/// that [`shares`] answers `false` for the object: a region-0 or shared region's byte object is
/// written unit by unit through the mode's shared write ([`write_shared_byte_trusted`]), never in
/// place. A completed value refuses (`Immutable`), a range past the object's end or another format
/// answers `NoSuchSlot`, both before the mode is told anything; an empty range writes nothing.
pub fn write_owned_bytes_trusted<M: AccessMode>(
    mode: &mut M,
    tables: &SharedTables,
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    bytes: &[u8],
    _: Trusted,
) -> Result<(), AccessFault> {
    let end = index
        .checked_add(bytes.len())
        .ok_or(AccessFault::NoSuchSlot)?;
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes && end <= heap.len(oop)) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    if bytes.is_empty() {
        return Ok(());
    }
    let units = index / 8..end.div_ceil(8);
    for unit in units.clone() {
        let location = Location::Slot {
            object: oop,
            slot: unit,
        };
        mode.write_owned(tables, heap, location).map_err(fault_of)?;
    }
    for unit in units {
        // The unit's bytes `first .. last` are the range's: the whole unit inside it, a part of
        // it at either end.
        let first = (unit * 8).max(index);
        let last = (unit * 8 + 8).min(end);
        let at = first % 8;
        let mut word = [0u8; 8];
        word[at..at + (last - first)].copy_from_slice(&bytes[first - index..last - index]);
        let mask = if last - first == 8 {
            u64::MAX
        } else {
            ((1u64 << (8 * (last - first))) - 1) << byte_shift(first)
        };
        heap.update_unit_seqcst(oop, unit, mask, u64::from_le_bytes(word));
    }
    Ok(())
}

/// [`write_slot_trusted`] for a store into **runtime bookkeeping** (ADR-019 C.11; §16.7.2:
/// "runtime authority, cancellation requests, and lifecycle bookkeeping are not ordinary snapshot
/// data"), which inside a transaction's attempt is neither undo-logged nor buffered and survives a
/// rollback by design: scheduler, ledger and table state, the symbol table under its lock, a
/// handle's outcome slots (only settlement writes them), per-process state the entry checkpoint
/// restores wholesale (C.4), and objects the runtime allocated outside the attempt's chunks so
/// that they outlive it (C.6: an older frame's `Context`, an interned Symbol, the reserved
/// failure, an export's description). Exempt from the debug check; the caller states its reason
/// beside the call. Never for application storage older than an attempt, which the mode writes.
/// The store's post-write half is [`ByFlag`]'s (ADR-037 F.3);
/// [`write_bookkeeping_slot_trusted_as`] names another.
#[inline(always)]
pub fn write_bookkeeping_slot_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    t: Trusted,
) -> Result<(), AccessFault> {
    write_bookkeeping_slot_trusted_as::<ByFlag>(heap, oop, index, value, t)
}

/// [`write_bookkeeping_slot_trusted`] with the store's post-write half in form `F` (ADR-037 C.3,
/// F.3; slice WS-Y2): a frame's `Context` materialised by the interpreter in its mode's form.
#[inline]
pub fn write_bookkeeping_slot_trusted_as<F: StoreForm>(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    heap.set_slot_as::<F>(oop, index, value);
    Ok(())
}

/// Trusted publish-once of oop slot `index`: when the slot still holds `expected` it becomes
/// `value` in one sequentially consistent compare-exchange, otherwise it keeps what another
/// worker published first. Answers the slot's value afterwards — `value`, or the winner's —
/// so concurrent publishers of a lazily materialised object agree on one identity (ADR-011
/// A.2). A completed value refuses like [`write_slot_trusted`], and ADR-019 C.11's debug check
/// applies as there.
pub fn publish_slot_once_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    expected: Oop,
    value: Oop,
    _: Trusted,
) -> Result<Oop, AccessFault> {
    if !slot_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    check_trusted_store(heap, oop);
    Ok(heap
        .compare_exchange_slot(oop, index, expected, value)
        .map_or_else(|winner| winner, |_| value))
}

/// Trusted byte read: a plain load in every mode and region, for runtime-protected objects,
/// completed values and owner-only storage. A byte of a shared object — a region-0 object's or a
/// shared region's — is read through the mode with [`read_unit_trusted`], a whole one with
/// [`bytes_in_trusted`] (ADR-019 J.3, C.11).
pub fn read_byte_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<u8, AccessFault> {
    // [`byte_ok`] and the load in one locate (slice WS-PF6).
    heap.byte_checked(oop, index).ok_or(AccessFault::NoSuchSlot)
}

/// Trusted byte write (completed values refuse), under ADR-019 C.11's rule as
/// [`write_slot_trusted`]: inside an attempt only into an object the attempt allocated, which
/// debug builds check.
pub fn write_byte_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u8,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !byte_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    check_trusted_store(heap, oop);
    heap.set_byte(oop, index, value);
    Ok(())
}

/// Trusted word read (a plain load, as [`read_byte_trusted`]).
pub fn read_word_trusted(
    heap: &Heap,
    oop: Oop,
    index: usize,
    _: Trusted,
) -> Result<u64, AccessFault> {
    // [`word_ok`] and the load in one locate (slice WS-PF6).
    heap.word_checked(oop, index).ok_or(AccessFault::NoSuchSlot)
}

/// Trusted word write (completed values refuse), under ADR-019 C.11's rule as
/// [`write_slot_trusted`].
pub fn write_word_trusted(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: u64,
    _: Trusted,
) -> Result<(), AccessFault> {
    if !word_ok(heap, oop, index) {
        return Err(AccessFault::NoSuchSlot);
    }
    if heap.tag(oop) == Tag::VALUE {
        return Err(AccessFault::Immutable);
    }
    check_trusted_store(heap, oop);
    heap.set_word(oop, index, value);
    Ok(())
}

/// Trusted read of the whole byte content of a byte object (symbol names, bytecodes).
/// Application storage only after the barrier admitted the read ([`Trusted`]); a plain read in
/// every mode, as [`read_byte_trusted`].
pub fn bytes_trusted(heap: &Heap, oop: Oop, _: Trusted) -> Result<&[u8], AccessFault> {
    // The check and the view in one locate (slice WS-PF6).
    heap.bytes_checked(oop).ok_or(AccessFault::NoSuchSlot)
}

/// The `barrier-stats` feature's counters (ADR-021 E.4 a; slice WS-P1.2): a **measuring build,
/// never shipped**, that counts the dispatch's protected accesses and the slow path's entries by
/// cause, so that the placement of the per-process caches (ADR-002's open question:
/// direct-mapped by `tag & 15`) is decided by a measured collision rate. The default build
/// compiles none of it; `scripts/check.sh` lints it once with the feature on, so it does not
/// rot.
///
/// **What is counted.** Every application-level access the dispatch decides
/// ([`dispatch`], and [`resolve_object_in`]'s own miss path): by its tag a completed value's read
/// (or an immutable write), a runtime-protected object's refusal, a region-0 location; every other
/// tag **probes** the read or write set, and a probe either hits or misses. A miss is classified
/// by the state the probe met, read before the slow path refills the way, and by what the slow
/// path answered:
///
/// - refilled into the read or write set (an owner's verdict, a lease's read): the tag's **first
///   use** since the context was created, its first use **after a flush** (a park, a safepoint, a
///   grant's acceptance or return, a lease's return: the runtime's way of carrying a verdict
///   change to the caches), or a **collision** — the tag was admitted at its way since the last
///   flush and another tag that maps to the same `tag & 15` evicted it; the misses whose way held
///   another tag are counted apart (*occupied*: a collision, or a first use into a taken way);
/// - the third set's (`cache_sh`) hit, or its refill, for a shared region's tag;
/// - a verdict the slow path never caches (a write under a lease, a subdivision with live range
///   grants, a shared region a grant covers), admitted for this access alone;
/// - a refusal (with the waits for a transaction-local grant and for a candidate's turn).
///
/// A context remembers, per way of each set, the last [`HISTORY`] distinct tags it admitted
/// there since its last flush ([`CacheHistory`]); a tag a way forgot is counted
/// ([`Counter::Forgotten`]) and a later miss of it is a first use or after a flush, not a
/// collision, so the collision count is exact while that counter stays 0.
///
/// **The counters** are rows of relaxed atomics, one row per thread that counted (up to
/// [`THREADS`]; beyond, threads share rows), summed by [`totals`]. **The report**:
/// [`report_from_env`], which `manytalk`'s `main` calls as its command returns, writes one line
/// `barrier-stats: <the command line> key=value …` — to standard error when
/// `MANYTALK_BARRIER_STATS` is `1` or `stderr`, appended to the file it names otherwise, nothing
/// when it is unset (`docs/maintain/development.md`).
#[cfg(feature = "barrier-stats")]
pub mod stats {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use mt_core::Tag;

    use crate::context::{Access, AuthorityContext, CACHE_WAYS, EMPTY};

    /// Distinct tags a context remembers per way of each set since its last flush.
    pub const HISTORY: usize = 8;

    /// Rows of counters: threads beyond this many share rows (their counts stay right; only
    /// their relaxed adds may meet another thread's).
    pub const THREADS: usize = 256;

    /// What a context remembers of its own admissions to classify a later miss: per way of the
    /// read and write sets, the last [`HISTORY`] distinct tags admitted there since the last
    /// flush, and whether the context was ever flushed. Part of [`AuthorityContext`] only in the
    /// measuring build; it never takes part in the context's equality.
    #[derive(Clone, Debug)]
    pub struct CacheHistory {
        flushed: bool,
        rd: [[u32; HISTORY]; CACHE_WAYS],
        wr: [[u32; HISTORY]; CACHE_WAYS],
        next_rd: [u8; CACHE_WAYS],
        next_wr: [u8; CACHE_WAYS],
    }

    impl Default for CacheHistory {
        fn default() -> CacheHistory {
            CacheHistory {
                flushed: false,
                rd: [[EMPTY; HISTORY]; CACHE_WAYS],
                wr: [[EMPTY; HISTORY]; CACHE_WAYS],
                next_rd: [0; CACHE_WAYS],
                next_wr: [0; CACHE_WAYS],
            }
        }
    }

    impl PartialEq for CacheHistory {
        /// Always equal: the history is the measurement's, not the context's.
        fn eq(&self, _: &CacheHistory) -> bool {
            true
        }
    }

    impl Eq for CacheHistory {}

    impl CacheHistory {
        /// `tag` was admitted for `op` (a write admits the read set too, as
        /// [`AuthorityContext::admit`] does).
        pub(crate) fn admitted(&mut self, tag: Tag, op: Access) {
            let way = (tag.0 as usize) & (CACHE_WAYS - 1);
            remember(&mut self.rd[way], &mut self.next_rd[way], tag.0);
            if op == Access::Write {
                remember(&mut self.wr[way], &mut self.next_wr[way], tag.0);
            }
        }

        /// The context's caches were flushed: nothing is remembered since.
        pub(crate) fn flushed(&mut self) {
            *self = CacheHistory {
                flushed: true,
                ..CacheHistory::default()
            };
            count(Counter::Flushes);
        }
    }

    fn remember(history: &mut [u32; HISTORY], next: &mut u8, tag: u32) {
        if history.contains(&tag) {
            return;
        }
        let slot = *next as usize % HISTORY;
        if history[slot] != EMPTY {
            count(Counter::Forgotten);
        }
        history[slot] = tag;
        *next = next.wrapping_add(1);
    }

    /// The counters, by their index in a row.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Counter {
        /// A read of tag-1 storage (a completed value, a read-only literal), admitted by its tag.
        ValueRead,
        /// A write of tag-1 storage, refused by its tag (`ImmutableError`).
        ValueWrite,
        /// An access to a runtime-protected object, refused by its tag.
        Runtime,
        /// A read of a region-0 location, a shared access by its tag.
        Region0Read,
        /// A write of a region-0 location.
        Region0Write,
        /// A probe of the read set.
        ProbeRead,
        /// A probe of the write set.
        ProbeWrite,
        /// A probe of the read set that hit.
        HitRead,
        /// A probe of the write set that hit.
        HitWrite,
        /// A read miss refilled: the tag's first use since the context was created.
        FirstUseRead,
        /// A write miss refilled: the tag's first write since the context was created.
        FirstUseWrite,
        /// A read miss refilled: the tag's first use since the context's last flush.
        AfterFlushRead,
        /// A write miss refilled: the tag's first write since the context's last flush.
        AfterFlushWrite,
        /// A read miss refilled: the tag was admitted at its way since the last flush and another
        /// tag evicted it.
        CollisionRead,
        /// A write miss refilled after another tag evicted it from the write set.
        CollisionWrite,
        /// A read miss refilled whose way held another tag (a collision or a first use).
        OccupiedRead,
        /// A write miss refilled whose way held another tag.
        OccupiedWrite,
        /// The third set answered a shared region's tag after the two missed (a read).
        SharedHitRead,
        /// The same for a write.
        SharedHitWrite,
        /// The slow path admitted a shared region's tag into the third set (a read).
        SharedRefillRead,
        /// The same for a write.
        SharedRefillWrite,
        /// The slow path admitted this one read and cached nothing.
        UncachedRead,
        /// The slow path admitted this one write and cached nothing (a write under a lease, a
        /// subdivision with live range grants, a shared region a grant covers).
        UncachedWrite,
        /// The slow path refused a read, or answered a wait or a turn.
        RefusedRead,
        /// The slow path refused a write, or answered a wait or a turn.
        RefusedWrite,
        /// A flush of a context's caches.
        Flushes,
        /// A tag a way's history forgot: more than [`HISTORY`] distinct tags admitted at one way
        /// since the last flush.
        Forgotten,
    }

    /// Counters per row.
    pub const COUNTERS: usize = Counter::Forgotten as usize + 1;

    /// The counters' names in the report, by index.
    pub const NAMES: [&str; COUNTERS] = [
        "value_read",
        "value_write",
        "runtime",
        "region0_read",
        "region0_write",
        "probe_read",
        "probe_write",
        "hit_read",
        "hit_write",
        "first_use_read",
        "first_use_write",
        "after_flush_read",
        "after_flush_write",
        "collision_read",
        "collision_write",
        "occupied_read",
        "occupied_write",
        "shared_hit_read",
        "shared_hit_write",
        "shared_refill_read",
        "shared_refill_write",
        "uncached_read",
        "uncached_write",
        "refused_read",
        "refused_write",
        "flushes",
        "forgotten",
    ];

    /// One thread's row, on lines of its own.
    #[repr(align(128))]
    struct Row([AtomicU64; COUNTERS]);

    static ROWS: [Row; THREADS] = [const { Row([const { AtomicU64::new(0) }; COUNTERS]) }; THREADS];

    static NEXT_ROW: AtomicUsize = AtomicUsize::new(0);

    thread_local! {
        static ROW: usize = NEXT_ROW.fetch_add(1, Ordering::Relaxed) % THREADS;
    }

    /// Counts one event in the calling thread's row.
    #[inline]
    pub fn count(counter: Counter) {
        ROW.with(|&row| {
            ROWS[row].0[counter as usize].fetch_add(1, Ordering::Relaxed);
        });
    }

    /// `read` or `write` by the operation.
    #[inline]
    pub(crate) fn pick(op: Access, read: Counter, write: Counter) -> Counter {
        match op {
            Access::Read => read,
            Access::Write => write,
        }
    }

    /// Why a probe missed, by the state of its way before the refill.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cause {
        /// Not admitted since the context was created.
        FirstUse,
        /// Not admitted since the context's last flush.
        AfterFlush,
        /// Admitted since the last flush and evicted by another tag at its way.
        Collision,
    }

    /// What a missed probe met: its cause, whether its way held another tag, the operation.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Probe {
        /// The cause by the context's history.
        pub cause: Cause,
        /// Whether the way held another tag.
        pub occupied: bool,
        op: Access,
    }

    /// The state the probe of `tag` for `op` missed on, read before the slow path refills it.
    pub fn probe(ctx: &AuthorityContext, tag: Tag, op: Access) -> Probe {
        let way = (tag.0 as usize) & (CACHE_WAYS - 1);
        let (held, history) = match op {
            Access::Read => (ctx.cache_rd[way], &ctx.stats.rd[way]),
            Access::Write => (ctx.cache_wr[way], &ctx.stats.wr[way]),
        };
        let cause = if history.contains(&tag.0) {
            Cause::Collision
        } else if ctx.stats.flushed {
            Cause::AfterFlush
        } else {
            Cause::FirstUse
        };
        Probe {
            cause,
            occupied: held != EMPTY && held != tag.0,
            op,
        }
    }

    /// What the slow path did with a missed probe.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Outcome {
        /// Refilled the read or write set.
        Refilled,
        /// Admitted a shared region's tag into the third set.
        SharedRefilled,
        /// Admitted the access alone, caching nothing.
        Uncached,
        /// Refused it, or answered a wait or a turn.
        Refused,
    }

    /// Counts a missed probe by its outcome, a refill by its cause.
    pub fn missed(probe: Probe, outcome: Outcome) {
        use Counter as C;
        let op = probe.op;
        match outcome {
            Outcome::Refilled => {
                count(match probe.cause {
                    Cause::FirstUse => pick(op, C::FirstUseRead, C::FirstUseWrite),
                    Cause::AfterFlush => pick(op, C::AfterFlushRead, C::AfterFlushWrite),
                    Cause::Collision => pick(op, C::CollisionRead, C::CollisionWrite),
                });
                if probe.occupied {
                    count(pick(op, C::OccupiedRead, C::OccupiedWrite));
                }
            }
            Outcome::SharedRefilled => count(pick(op, C::SharedRefillRead, C::SharedRefillWrite)),
            Outcome::Uncached => count(pick(op, C::UncachedRead, C::UncachedWrite)),
            Outcome::Refused => count(pick(op, C::RefusedRead, C::RefusedWrite)),
        }
    }

    /// The counters summed over every row.
    pub fn totals() -> [u64; COUNTERS] {
        let mut sum = [0u64; COUNTERS];
        for row in &ROWS {
            for (total, counter) in sum.iter_mut().zip(&row.0) {
                *total += counter.load(Ordering::Relaxed);
            }
        }
        sum
    }

    /// Zeroes every counter (a test's start).
    pub fn reset() {
        for row in &ROWS {
            for counter in &row.0 {
                counter.store(0, Ordering::Relaxed);
            }
        }
    }

    /// The report's `key=value` pairs for `totals`, then the derived ones: the probes, the misses
    /// refilled, and the collision rate — collisions per probe, in per cent.
    pub fn summary(totals: &[u64; COUNTERS]) -> String {
        let at = |c: Counter| totals[c as usize];
        let probes = at(Counter::ProbeRead) + at(Counter::ProbeWrite);
        let collisions = at(Counter::CollisionRead) + at(Counter::CollisionWrite);
        let refilled: u64 = [
            Counter::FirstUseRead,
            Counter::FirstUseWrite,
            Counter::AfterFlushRead,
            Counter::AfterFlushWrite,
            Counter::CollisionRead,
            Counter::CollisionWrite,
        ]
        .iter()
        .map(|&c| at(c))
        .sum();
        let mut line: Vec<String> = NAMES
            .iter()
            .zip(totals)
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        line.push(format!("probes={probes}"));
        line.push(format!("refilled={refilled}"));
        line.push(format!(
            "collision_rate_percent={:.4}",
            if probes == 0 {
                0.0
            } else {
                collisions as f64 * 100.0 / probes as f64
            }
        ));
        line.join(" ")
    }

    /// Writes the report for the run `label` (the command line) when `MANYTALK_BARRIER_STATS`
    /// is set: one line to standard error for `1` or `stderr`, else appended to the file the
    /// variable names. A failed write is reported on standard error and changes nothing else.
    pub fn report_from_env(label: &str) {
        let Some(target) = std::env::var_os("MANYTALK_BARRIER_STATS") else {
            return;
        };
        let line = format!("barrier-stats: {label} {}\n", summary(&totals()));
        if target == "1" || target == "stderr" {
            eprint!("{line}");
            return;
        }
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&target)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        if let Err(e) = written {
            eprintln!("barrier-stats: cannot append to {}: {e}", target.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Plain;
    use crate::tables::{Domain, SubdivisionId};
    use crate::tm::Conflict;
    use mt_core::{AllocationClass, Branch, ClassIndex, WorkerId};
    use mt_heap::{AllocRequest, HeapConfig, RootSet};

    fn heap() -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        })
    }

    fn object(heap: &mut Heap, roots: &mut RootSet, tag: Tag, format: Format, len: usize) -> Oop {
        let req = AllocRequest::new(ClassIndex::new(1).unwrap(), format, len).with_tag(tag);
        let oop = heap.alloc(WorkerId(0), roots, req).unwrap();
        roots.push(oop);
        oop
    }

    fn world() -> (SharedTables, AuthorityContext, AuthorityContext) {
        let tables = SharedTables::new();
        let a = tables.create_region(Domain::Process(1));
        let b = tables.create_region(Domain::Process(2));
        let ca = AuthorityContext::new(1, a, SubdivisionId(tables.root_tag(a).0));
        let cb = AuthorityContext::new(2, b, SubdivisionId(tables.root_tag(b).0));
        (tables, ca, cb)
    }

    #[cfg(feature = "barrier-stats")]
    #[test]
    fn the_measuring_build_classifies_a_miss_by_its_ways_history() {
        // ADR-021 E.4 (a), slice WS-P1.2: a miss is a first use, a first use after a flush, or a
        // collision — the tag was admitted at its way since the last flush and another tag that
        // maps to the same `tag & 15` evicted it; the way's occupant is told apart.
        use stats::{Cause, Counter, probe, totals};
        let mut c = AuthorityContext::new(7, crate::tables::RegionId(1), SubdivisionId(3));
        let p = probe(&c, Tag(3), Access::Read);
        assert_eq!((p.cause, p.occupied), (Cause::FirstUse, false));
        c.admit(Tag(3), Access::Read);
        c.admit(Tag(19), Access::Read); // 19 & 15 = 3: evicts 3
        let p = probe(&c, Tag(3), Access::Read);
        assert_eq!((p.cause, p.occupied), (Cause::Collision, true));
        let p = probe(&c, Tag(35), Access::Read); // never admitted, its way taken
        assert_eq!((p.cause, p.occupied), (Cause::FirstUse, true));
        c.flush();
        let p = probe(&c, Tag(3), Access::Read);
        assert_eq!((p.cause, p.occupied), (Cause::AfterFlush, false));
        c.admit(Tag(3), Access::Read);
        let p = probe(&c, Tag(3), Access::Write); // a read verdict admits no write
        assert_eq!((p.cause, p.occupied), (Cause::AfterFlush, false));
        // A way remembers HISTORY distinct tags; the ninth forgets the first, whose later miss is
        // no longer a collision.
        let forgotten = totals()[Counter::Forgotten as usize];
        for k in 0..stats::HISTORY as u32 {
            c.admit(Tag(3 + 16 * (k + 1)), Access::Read);
        }
        assert!(totals()[Counter::Forgotten as usize] > forgotten);
        let p = probe(&c, Tag(3), Access::Read);
        assert_eq!(p.cause, Cause::AfterFlush, "forgotten");
        let p = probe(&c, Tag(3 + 16), Access::Read);
        assert_eq!(p.cause, Cause::Collision, "still remembered");
        assert_eq!(c, c.clone(), "the history takes no part in equality");
        // Through the dispatch: an owned object's first read is a first use, the next ones hit.
        let (tables, mut ca, _) = world();
        let (mut h, mut roots) = (heap(), RootSet::new());
        let o = object(&mut h, &mut roots, ca.home_tag(), Format::Pointers, 2);
        let before = totals();
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &h, o, 0),
            Err(Denied::Retry)
        );
        for _ in 0..10 {
            assert!(read_slot(&mut Plain, &tables, &mut ca, &h, o, 0).is_ok());
        }
        let after = totals();
        let grew = |c: Counter| after[c as usize] - before[c as usize];
        assert!(grew(Counter::ProbeRead) >= 11 && grew(Counter::HitRead) >= 10);
        assert!(grew(Counter::FirstUseRead) >= 1);
    }

    #[test]
    fn dispatch_order_follows_adr_002() {
        let (tables, mut ca, mut cb) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        // `nil` is a completed value in a real image (tag 1).
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let value = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 2);
        let runtime = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 2);
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(IMAGE_SHARED_TAG),
            Format::Pointers,
            2,
        );
        let owned = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 2);
        let one = Oop::small_integer(1).unwrap();
        // 1. completed value: reads succeed, writes are immutable.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, value, 0),
            Ok(nil)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, value, 0, one),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        // 2. runtime-protected: ownership error from application code, fine when trusted.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, runtime, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        let t = Trusted::primitive();
        assert_eq!(read_slot_trusted(&heap, runtime, 0, t), Ok(nil));
        assert_eq!(write_slot_trusted(&mut heap, runtime, 0, one, t), Ok(()));
        assert_eq!(read_slot_trusted(&heap, runtime, 0, t), Ok(one));
        assert_eq!(
            write_slot_trusted(&mut heap, value, 0, one, t),
            Err(AccessFault::Immutable)
        );
        // Publish-once (a lazily materialised description, ADR-011 A.2): the first publication
        // wins, a later one with a stale expectation answers the winner and changes nothing.
        let two = Oop::small_integer(2).unwrap();
        let three = Oop::small_integer(3).unwrap();
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 1, nil, two, t),
            Ok(two)
        );
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 1, nil, three, t),
            Ok(two)
        );
        assert_eq!(read_slot_trusted(&heap, runtime, 1, t), Ok(two));
        assert_eq!(
            publish_slot_once_trusted(&heap, value, 0, one, two, t),
            Err(AccessFault::Immutable)
        );
        assert_eq!(
            publish_slot_once_trusted(&heap, runtime, 9, nil, two, t),
            Err(AccessFault::NoSuchSlot)
        );
        // 3. image-shared: plain access, no cache involvement; a store is boundary validated
        //    (ADR-011 E.3): an owned object is refused and the slot keeps its contents.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, one),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1),
            Ok(one)
        );
        assert!(!ca.permits(Tag(IMAGE_SHARED_TAG), Access::Read));
        let owned_for_store = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot(
                &mut Plain,
                &tables,
                &mut ca,
                &heap,
                shared,
                1,
                owned_for_store
            ),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned { tag: ca.home_tag() }
            )))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1),
            Ok(one)
        );
        assert_eq!(
            write_slot_resolving(
                &mut Plain,
                &tables,
                &mut ca,
                &mut heap,
                shared,
                1,
                owned_for_store
            ),
            Err(AccessFault::Boundary(Violation::ProcessOwned {
                tag: ca.home_tag()
            }))
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, value),
            Ok(()),
            "a read-only object of literals is shareable"
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, shared),
            Ok(()),
            "a shared object is shareable"
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, shared, 1, one),
            Ok(())
        );
        // 4. private region: miss → refill → retry → hit.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0),
            Err(Denied::Retry)
        );
        assert!(ca.permits(ca.home_tag(), Access::Read));
        assert!(!ca.permits(ca.home_tag(), Access::Write));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0),
            Ok(nil)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0, one),
            Err(Denied::Retry)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0, one),
            Ok(())
        );
        // A foreign process is denied before touching contents, and nothing is cached.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, owned, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert!(!cb.permits(ca.home_tag(), Access::Read));
        // Resolving variants for primitives.
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut cb, &heap, owned, 0),
            Err(AccessFault::Ownership)
        );
        let mut cb2 = cb.clone();
        let owned_b = object(&mut heap, &mut roots, cb.home_tag(), Format::Pointers, 1);
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut cb2, &mut heap, owned_b, 0, one),
            Ok(())
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut cb, &heap, owned_b, 0),
            Ok(one)
        );
        assert_eq!(
            resolve(&tables, &mut cb, Tag(IMAGE_SHARED_TAG), Access::Write),
            Ok(())
        );
        assert_eq!(
            resolve(&tables, &mut cb, ca.home_tag(), Access::Read),
            Err(AccessFault::Ownership)
        );
        // Physical checks are total.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 2),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, one, 0),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_slot_trusted(&heap, Oop::NULL, 0, t),
            Err(AccessFault::NoSuchSlot)
        );
    }

    /// A guarded mode (ADR-022 C.4), as `mt-interp`'s `Speculative` mode is: every hook answers
    /// the guard itself, since `read_binding` and `write_binding` reach the mode without the
    /// dispatch.
    struct Guarded;

    impl AccessMode for Guarded {
        const GUARDED: bool = true;

        fn write_owned(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<(), ModeFault> {
            Err(ModeFault::Guard)
        }

        fn read_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<Oop, ModeFault> {
            Err(ModeFault::Guard)
        }

        fn write_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: Oop,
        ) -> Result<(), ModeFault> {
            Err(ModeFault::Guard)
        }

        fn read_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<u64, ModeFault> {
            Err(ModeFault::Guard)
        }

        fn write_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: u64,
            _: u64,
        ) -> Result<(), ModeFault> {
            Err(ModeFault::Guard)
        }
    }

    #[test]
    fn a_guarded_mode_reads_values_and_answers_the_guard_for_every_other_tag() {
        // ADR-022 C.4, B.2 (slice M8.0): the dispatch tests `GUARDED` first. A guarded mode reads
        // a completed value's slots (tag 1) plainly and writes none (`Immutable`, as everywhere);
        // every other tag — runtime-protected, region 0, the process's own home tag — answers
        // `AccessFault::Guard` without reaching the region-0 branch, the cache probe or the slow
        // path, so the context's caches stay empty. The attempt's own chunks are admitted by the
        // range test (WS-L1.1), tested below. `Plain` keeps the release's dispatch.
        let (tables, mut ca, _) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let one = Oop::small_integer(1).unwrap();
        let value = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 2);
        heap.set_slot(value, 1, one);
        let runtime = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 1);
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(IMAGE_SHARED_TAG),
            Format::Pointers,
            1,
        );
        let owned = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        let bytes = object(&mut heap, &mut roots, ca.home_tag(), Format::Bytes, 4);
        assert_eq!(
            read_slot(&mut Guarded, &tables, &mut ca, &heap, value, 1),
            Ok(one)
        );
        assert_eq!(
            write_slot(&mut Guarded, &tables, &mut ca, &heap, value, 0, one),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        for target in [runtime, shared, owned] {
            assert_eq!(
                read_slot(&mut Guarded, &tables, &mut ca, &heap, target, 0),
                Err(Denied::Fault(AccessFault::Guard)),
                "{:?}",
                heap.tag(target)
            );
            assert_eq!(
                write_slot(&mut Guarded, &tables, &mut ca, &heap, target, 0, one),
                Err(Denied::Fault(AccessFault::Guard))
            );
        }
        assert_eq!(
            read_byte(&mut Guarded, &tables, &mut ca, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::Guard))
        );
        assert_eq!(
            write_byte(&mut Guarded, &tables, &mut ca, &mut heap, bytes, 0, 1),
            Err(Denied::Fault(AccessFault::Guard))
        );
        assert!(
            !ca.permits(ca.home_tag(), Access::Read) && !ca.permits(ca.home_tag(), Access::Write),
            "no verdict was cached"
        );
        assert_eq!(denied(ModeFault::Guard), Denied::Fault(AccessFault::Guard));
        // The release's dispatch for `Plain`: an owned object's first read misses and fills.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0),
            Err(Denied::Retry)
        );
        assert!(ca.permits(ca.home_tag(), Access::Read));
        assert!(read_slot(&mut Plain, &tables, &mut ca, &heap, owned, 0).is_ok());
        const { assert!(!<Plain as AccessMode>::GUARDED && <Guarded as AccessMode>::GUARDED) };
    }

    /// A guarded mode whose attempt allocated `own` (ADR-022 C.4; slice WS-L1.1): its range test
    /// admits that object, and its owned-write hook admits a store into it alone.
    struct GuardedOwning {
        own: Oop,
    }

    impl AccessMode for GuardedOwning {
        const GUARDED: bool = true;

        fn guarded_owns(&mut self, _: &Heap, oop: Oop) -> bool {
            oop == self.own
        }

        fn write_owned(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            location: Location,
        ) -> Result<(), ModeFault> {
            if location.object() == self.own {
                Ok(())
            } else {
                Err(ModeFault::Guard)
            }
        }

        fn read_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<Oop, ModeFault> {
            Err(ModeFault::Guard)
        }

        fn write_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: Oop,
        ) -> Result<(), ModeFault> {
            Err(ModeFault::Guard)
        }

        fn read_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<u64, ModeFault> {
            Err(ModeFault::Guard)
        }

        fn write_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: u64,
            _: u64,
        ) -> Result<(), ModeFault> {
            Err(ModeFault::Guard)
        }
    }

    #[test]
    fn a_guarded_mode_reads_and_writes_its_own_allocations_and_nothing_else_of_its_owner() {
        // ADR-022 C.4, B.2 (slice WS-L1.1): the guarded dispatch admits the attempt's own
        // allocation — the mode's range test — for reads and writes, in place, its owned-write
        // hook told first; an object of the same home tag the attempt did not allocate is a
        // guard. A bulk resolution decides by the object too; a check by tag alone, which has
        // no object to test, refuses. Nothing is cached.
        let (tables, mut ca, _) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let one = Oop::small_integer(1).unwrap();
        let own = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 2);
        let other = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 2);
        let value = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 1);
        let mut mode = GuardedOwning { own };
        assert_eq!(
            write_slot(&mut mode, &tables, &mut ca, &heap, own, 1, one),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut mode, &tables, &mut ca, &heap, own, 1),
            Ok(one)
        );
        assert_eq!(
            read_slot(&mut mode, &tables, &mut ca, &heap, other, 0),
            Err(Denied::Fault(AccessFault::Guard))
        );
        assert_eq!(
            write_slot(&mut mode, &tables, &mut ca, &heap, other, 0, one),
            Err(Denied::Fault(AccessFault::Guard))
        );
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut ca, &heap, own, Access::Write),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut ca, &heap, value, Access::Read),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut ca, &heap, value, Access::Write),
            Err(AccessFault::Immutable)
        );
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut ca, &heap, other, Access::Read),
            Err(AccessFault::Guard)
        );
        let home = ca.home_tag();
        assert_eq!(
            resolve_in(&mut mode, &tables, &mut ca, home, Access::Read),
            Err(AccessFault::Guard),
            "by tag alone there is no object to test"
        );
        assert!(
            !ca.permits(ca.home_tag(), Access::Read) && !ca.permits(ca.home_tag(), Access::Write),
            "no verdict was cached"
        );
    }

    #[test]
    fn bytes_and_words_follow_the_same_dispatch() {
        let (tables, mut ca, mut cb) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let t = Trusted::primitive();
        let tag = ca.home_tag();
        let bytes = object(&mut heap, &mut roots, tag, Format::Bytes, 3);
        let words = object(&mut heap, &mut roots, tag, Format::Words, 2);
        let value_bytes = {
            let req = AllocRequest::bytes(ClassIndex::new(1).unwrap(), 2)
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application);
            let oop = heap.alloc(WorkerId(0), &mut roots, req).unwrap();
            heap.set_bytes(oop, b"hi");
            heap.complete_value(oop, 5).unwrap();
            oop
        };
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, bytes, 1, 7),
            Err(Denied::Retry)
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, bytes, 1, 7),
            Ok(())
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut ca, &heap, bytes, 1),
            Ok(7)
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut ca, &heap, bytes).as_deref(),
            Ok(&[0u8, 7, 0][..])
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut ca, &heap, bytes, 3),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut cb, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_word(&mut Plain, &tables, &mut ca, &mut heap, words, 0, 42),
            Ok(())
        );
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, words, 0),
            Ok(42)
        );
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, bytes, 0),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut ca, &heap, words),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut cb, &heap, value_bytes).as_deref(),
            Ok(&b"hi"[..])
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, value_bytes, 0, 1),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        assert_eq!(
            write_byte_trusted(&mut heap, value_bytes, 0, 1, t),
            Err(AccessFault::Immutable)
        );
        assert_eq!(write_byte_trusted(&mut heap, bytes, 2, 9, t), Ok(()));
        assert_eq!(read_byte_trusted(&heap, bytes, 2, t), Ok(9));
        assert_eq!(bytes_trusted(&heap, bytes, t), Ok(&[0u8, 7, 9][..]));
        assert_eq!(write_word_trusted(&mut heap, words, 1, 3, t), Ok(()));
        assert_eq!(read_word_trusted(&heap, words, 1, t), Ok(3));
        assert_eq!(
            write_word_trusted(&mut heap, bytes, 0, 3, t),
            Err(AccessFault::NoSuchSlot)
        );
        assert_eq!(bytes_trusted(&heap, words, t), Err(AccessFault::NoSuchSlot));
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, words, 5),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
        assert_eq!(
            write_word(&mut Plain, &tables, &mut cb, &mut heap, words, 0, 1),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, words, 0, 1),
            Err(Denied::Fault(AccessFault::NoSuchSlot))
        );
    }

    /// An access mode that records the shared reads it is asked for and answers a marker, so a
    /// test sees which reads went through the mode (ADR-019 C.11).
    struct SpyMode {
        shared_reads: Vec<Location>,
    }

    impl AccessMode for SpyMode {
        const GUARDED: bool = false;

        fn write_owned(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<(), ModeFault> {
            Ok(())
        }

        fn read_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            location: Location,
        ) -> Result<Oop, ModeFault> {
            self.shared_reads.push(location);
            Ok(Oop::small_integer(77).unwrap())
        }

        fn write_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: Oop,
        ) -> Result<(), ModeFault> {
            Ok(())
        }

        fn read_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            location: Location,
        ) -> Result<u64, ModeFault> {
            self.shared_reads.push(location);
            Ok(77)
        }

        fn write_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: u64,
            _: u64,
        ) -> Result<(), ModeFault> {
            Ok(())
        }
    }

    #[test]
    fn a_trusted_read_of_a_shared_location_goes_through_the_mode() {
        // ADR-019 C.11 (WS-T1.4): a region-0 slot — a `#globals` instance's, an object's the
        // boot process allocated — is a shared location, read through the mode's `read_shared` in
        // every mode (`Plain`'s versioned read, D.2; the attempt's view, D.3); a runtime-protected
        // or read-only object's slot is the trusted plain load, and the physical check comes
        // first. (A `var` binding's VALUE is `read_binding_trusted`'s, WS-T2.2.)
        let tables = SharedTables::new();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let t = Trusted::primitive();
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(IMAGE_SHARED_TAG),
            Format::Pointers,
            3,
        );
        let runtime = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 1);
        let one = Oop::small_integer(1).unwrap();
        heap.set_slot(shared, 1, one);
        heap.set_slot(runtime, 0, one);
        let mut spy = SpyMode {
            shared_reads: Vec::new(),
        };
        assert_eq!(
            read_shared_slot_trusted(&mut spy, &tables, &heap, shared, 1, t),
            Ok(Oop::small_integer(77).unwrap()),
            "the mode answers a shared location"
        );
        assert_eq!(
            spy.shared_reads,
            [Location::Slot {
                object: shared,
                slot: 1
            }]
        );
        assert_eq!(
            read_shared_slot_trusted(&mut spy, &tables, &heap, runtime, 0, t),
            Ok(one),
            "a runtime structure is a plain load"
        );
        assert_eq!(
            read_shared_slot_trusted(&mut spy, &tables, &heap, shared, 3, t),
            Err(AccessFault::NoSuchSlot)
        );
        assert_eq!(spy.shared_reads.len(), 1, "neither reached the mode");
        // `Plain` reads region 0 with its ordinary protocol: the value itself.
        assert_eq!(
            read_shared_slot_trusted(&mut Plain, &tables, &heap, shared, 1, t),
            Ok(one)
        );
    }

    /// An access mode that records the owned reads the barrier tells it of (TESSERA, ADR-T01
    /// H14; ADR-019 C.12 as amended) and refuses them all when `refuse` is set, as an attempt's
    /// record that cannot grow does.
    struct OwnedReadSpy {
        owned_reads: Vec<(Tag, Oop)>,
        refuse: bool,
    }

    impl AccessMode for OwnedReadSpy {
        const GUARDED: bool = false;

        fn read_owned(&mut self, _: &Heap, tag: Tag, oop: Oop) -> Result<(), ModeFault> {
            if self.refuse {
                return Err(ModeFault::Conflict(crate::tm::Conflict::Exhausted));
            }
            self.owned_reads.push((tag, oop));
            Ok(())
        }

        fn write_owned(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<(), ModeFault> {
            Ok(())
        }

        fn read_shared(
            &mut self,
            _: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<Oop, ModeFault> {
            match location {
                Location::Slot { object, slot } => Ok(heap.slot(object, slot)),
                _ => Ok(Oop::NULL),
            }
        }

        fn write_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: Oop,
        ) -> Result<(), ModeFault> {
            Ok(())
        }

        fn read_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<u64, ModeFault> {
            Ok(0)
        }

        fn write_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: u64,
            _: u64,
        ) -> Result<(), ModeFault> {
            Ok(())
        }
    }

    #[test]
    fn every_owned_read_is_told_to_the_mode_and_nothing_else_is() {
        // TESSERA, ADR-T01 F row H14 (ADR-019 C.12 as amended; slice tessera-hood-readset): a
        // read the dispatch admits as owned — a slot, a byte, a word, the bytes, a primitive's
        // whole-object read — is told to the mode before the load, with the object's tag (a
        // completed value's too: the mode decides what it records); a write, a whole-object write
        // and a region-0 read are not. A refusal of the mode is the read's fault, before the load.
        let (tables, mut ca, _) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let tag = ca.home_tag();
        let slots = object(&mut heap, &mut roots, tag, Format::Pointers, 2);
        let bytes = object(&mut heap, &mut roots, tag, Format::Bytes, 3);
        let words = object(&mut heap, &mut roots, tag, Format::Words, 2);
        let shared = object(
            &mut heap,
            &mut roots,
            Tag(IMAGE_SHARED_TAG),
            Format::Pointers,
            1,
        );
        let value = {
            let req = AllocRequest::bytes(ClassIndex::new(1).unwrap(), 2)
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application);
            let oop = heap.alloc(WorkerId(0), &mut roots, req).unwrap();
            heap.set_bytes(oop, b"hi");
            heap.complete_value(oop, 5).unwrap();
            oop
        };
        let one = Oop::small_integer(1).unwrap();
        let mut spy = OwnedReadSpy {
            owned_reads: Vec::new(),
            refuse: false,
        };
        // The first access misses and fills the cache (`Denied::Retry`); the hook is the hit's.
        assert_eq!(
            write_slot_resolving(&mut spy, &tables, &mut ca, &mut heap, slots, 1, one),
            Ok(())
        );
        assert!(spy.owned_reads.is_empty(), "a write is no read");
        assert_eq!(
            read_slot_resolving(&mut spy, &tables, &mut ca, &heap, slots, 1),
            Ok(one)
        );
        assert_eq!(
            read_byte(&mut spy, &tables, &mut ca, &heap, bytes, 2),
            Ok(0)
        );
        assert_eq!(
            read_word(&mut spy, &tables, &mut ca, &heap, words, 1),
            Ok(0)
        );
        assert_eq!(
            read_bytes(&mut spy, &tables, &mut ca, &heap, value).as_deref(),
            Ok(&b"hi"[..])
        );
        assert!(read_slot_resolving(&mut spy, &tables, &mut ca, &heap, shared, 0).is_ok());
        assert_eq!(
            resolve_object_in(&mut spy, &tables, &mut ca, &heap, words, Access::Read),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            resolve_object_in(&mut spy, &tables, &mut ca, &heap, bytes, Access::Write),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            spy.owned_reads,
            [
                (tag, slots),
                (tag, bytes),
                (tag, words),
                (Tag::VALUE, value),
                (tag, words)
            ],
            "the owned reads, in order; neither the region-0 read nor the writes"
        );
        let mut refusing = OwnedReadSpy {
            owned_reads: Vec::new(),
            refuse: true,
        };
        let exhausted = AccessFault::Conflict(crate::tm::Conflict::Exhausted);
        assert_eq!(
            read_slot(&mut refusing, &tables, &mut ca, &heap, slots, 1),
            Err(Denied::Fault(exhausted))
        );
        assert_eq!(
            read_bytes(&mut refusing, &tables, &mut ca, &heap, bytes),
            Err(Denied::Fault(exhausted))
        );
        assert_eq!(
            resolve_object_in(&mut refusing, &tables, &mut ca, &heap, slots, Access::Read),
            Err(exhausted)
        );
        assert_eq!(
            resolve_object_in(&mut refusing, &tables, &mut ca, &heap, slots, Access::Write),
            Ok(Resolution::Plain),
            "a write never asks"
        );
        // `Plain`'s hook is empty: the same reads answer as they always did.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, slots, 1),
            Ok(one)
        );
    }

    /// An access mode that records the units of the owned writes it is told of, with the bytes
    /// of the object at each, and refuses the write whose position is `refuse`: a test sees
    /// which units a range store logs and that it logs them all before it stores (ADR-019 C.2).
    struct UnitLog {
        units: Vec<usize>,
        seen: Vec<Vec<u8>>,
        refuse: Option<usize>,
    }

    impl UnitLog {
        fn refusing(refuse: Option<usize>) -> UnitLog {
            UnitLog {
                units: Vec::new(),
                seen: Vec::new(),
                refuse,
            }
        }
    }

    impl AccessMode for UnitLog {
        const GUARDED: bool = false;

        fn write_owned(
            &mut self,
            _: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<(), ModeFault> {
            if self.refuse == Some(self.units.len()) {
                return Err(ModeFault::Access(AccessFault::TransactionEffect("refused")));
            }
            let Location::Slot { object, slot } = location else {
                panic!("a byte store logs a slot's unit: {location:?}");
            };
            self.units.push(slot);
            self.seen.push(heap.bytes(object).to_vec());
            Ok(())
        }

        fn read_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<Oop, ModeFault> {
            unreachable!("an owned range store reads nothing through the mode")
        }

        fn write_shared(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: Oop,
        ) -> Result<(), ModeFault> {
            unreachable!("an owned range store writes no shared slot")
        }

        fn read_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
        ) -> Result<u64, ModeFault> {
            unreachable!("an owned range store reads nothing through the mode")
        }

        fn write_shared_unit(
            &mut self,
            _: &SharedTables,
            _: &Heap,
            _: Location,
            _: u64,
            _: u64,
        ) -> Result<(), ModeFault> {
            unreachable!("an owned range store writes no shared unit")
        }
    }

    #[test]
    fn a_range_store_tells_the_mode_of_every_unit_before_it_stores() {
        // ADR-019 C.2, C.11; ADR-T01 F row H11 (slice tessera-hood-bytes): `ByteBuffer >>
        // replaceFrom:to:with:startingAt:`'s store tells the mode of each 64-bit unit the range
        // touches once, in order, every one before the first store, then writes the range's
        // bytes and keeps the edge units' others; a refused unit leaves the object as it was.
        let tables = SharedTables::new();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let t = Trusted::primitive();
        let bytes = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Bytes, 37);
        for i in 0..37 {
            heap.set_byte(bytes, i, i as u8 + 1);
        }
        let original = heap.bytes(bytes).to_vec();
        // Bytes 5 to 28 (0-based): units 0 to 3, the first and the last in part.
        let new: Vec<u8> = (100..124).collect();
        let mut log = UnitLog::refusing(None);
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 5, &new, t),
            Ok(())
        );
        assert_eq!(log.units, [0, 1, 2, 3]);
        assert!(
            log.seen.iter().all(|seen| *seen == original),
            "every unit is told before the first store"
        );
        let mut expected = original.clone();
        expected[5..29].copy_from_slice(&new);
        assert_eq!(heap.bytes(bytes), &expected[..]);
        // The last unit alone, five bytes of the object's 37 (32 to 36), and one byte inside a
        // unit.
        let mut log = UnitLog::refusing(None);
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 32, &[9; 5], t),
            Ok(())
        );
        assert_eq!(log.units, [4]);
        expected[32..37].copy_from_slice(&[9; 5]);
        assert_eq!(heap.bytes(bytes), &expected[..]);
        let mut log = UnitLog::refusing(None);
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 13, &[7], t),
            Ok(())
        );
        assert_eq!(log.units, [1]);
        expected[13] = 7;
        assert_eq!(heap.bytes(bytes), &expected[..]);
        // A refusal at the third unit: nothing was stored, the first two were told.
        let mut log = UnitLog::refusing(Some(2));
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 0, &[0; 37], t),
            Err(AccessFault::TransactionEffect("refused"))
        );
        assert_eq!(log.units, [0, 1]);
        assert_eq!(
            heap.bytes(bytes),
            &expected[..],
            "a refusal before any store"
        );
        // An empty range at either end writes nothing and tells the mode nothing; a range past
        // the end, another format and a completed value are refused before the mode is told.
        let mut log = UnitLog::refusing(None);
        for index in [0, 37] {
            assert_eq!(
                write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, index, &[], t),
                Ok(())
            );
        }
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 38, &[], t),
            Err(AccessFault::NoSuchSlot)
        );
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, bytes, 30, &[0; 8], t),
            Err(AccessFault::NoSuchSlot)
        );
        let pointers = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 4);
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, pointers, 0, &[1], t),
            Err(AccessFault::NoSuchSlot)
        );
        let value = object(&mut heap, &mut roots, Tag::VALUE, Format::Bytes, 4);
        assert_eq!(
            write_owned_bytes_trusted(&mut log, &tables, &mut heap, value, 0, &[1], t),
            Err(AccessFault::Immutable)
        );
        assert!(log.units.is_empty(), "no refusal reached the mode");
        assert_eq!(heap.bytes(bytes), &expected[..]);
        // `Plain` tells nothing and stores: a whole object, every unit.
        let all: Vec<u8> = (0..37).map(|i| 200 - i).collect();
        assert_eq!(
            write_owned_bytes_trusted(&mut Plain, &tables, &mut heap, bytes, 0, &all, t),
            Ok(())
        );
        assert_eq!(heap.bytes(bytes), &all[..]);
    }

    #[test]
    fn inside_an_attempt_trusted_stores_reach_its_own_objects_and_bookkeeping() {
        // ADR-019 C.11 (WS-T1.4): while an attempt is attached to the worker, a trusted store into
        // an object the attempt allocated passes the debug check, and so does a bookkeeping
        // store into an older object; once the attempt is detached the rule no longer applies.
        use mt_core::AttemptId;
        let mut heap = heap();
        let mut roots = RootSet::new();
        let t = Trusted::primitive();
        let one = Oop::small_integer(1).unwrap();
        let older = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 1);
        let attempt = AttemptId(1);
        heap.begin_attempt(WorkerId(0), attempt);
        let own = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 1);
        let own_bytes = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Bytes, 2);
        let own_words = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Words, 1);
        assert_eq!(heap.attempt_of(own), Some(attempt));
        assert_eq!(write_slot_trusted(&mut heap, own, 0, one, t), Ok(()));
        assert_eq!(write_byte_trusted(&mut heap, own_bytes, 1, 5, t), Ok(()));
        assert_eq!(write_word_trusted(&mut heap, own_words, 0, 5, t), Ok(()));
        assert_eq!(
            write_bookkeeping_slot_trusted(&mut heap, older, 0, one, t),
            Ok(())
        );
        assert_eq!(read_slot_trusted(&heap, older, 0, t), Ok(one));
        assert_eq!(
            write_bookkeeping_slot_trusted(&mut heap, older, 1, one, t),
            Err(AccessFault::NoSuchSlot),
            "the physical check stays"
        );
        heap.end_attempt(WorkerId(0), attempt).unwrap();
        assert_eq!(write_slot_trusted(&mut heap, older, 0, one, t), Ok(()));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "ADR-019 C.11")]
    fn a_trusted_store_into_an_older_object_inside_an_attempt_panics() {
        // ADR-019 C.11's debug assertion (WS-T1.4): inside an attempt a trusted store into an
        // object outside the attempt's chunks is neither undo-logged nor buffered — an abort would
        // leave the tentative value standing (§17.2) — so a debug build panics at the store.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let older = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Pointers, 1);
        heap.begin_attempt(WorkerId(0), mt_core::AttemptId(1));
        let _ = write_slot_trusted(
            &mut heap,
            older,
            0,
            Oop::small_integer(1).unwrap(),
            Trusted::primitive(),
        );
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "ADR-019 C.11")]
    fn a_trusted_byte_store_into_an_older_object_inside_an_attempt_panics() {
        // As above for the byte accessor, which the string builder uses.
        let mut heap = heap();
        let mut roots = RootSet::new();
        let older = object(&mut heap, &mut roots, Tag::RUNTIME, Format::Bytes, 4);
        heap.begin_attempt(WorkerId(0), mt_core::AttemptId(1));
        let _ = write_byte_trusted(&mut heap, older, 0, 1, Trusted::primitive());
    }

    #[test]
    fn writes_under_a_lease_are_validated_and_never_cached() {
        // ADR-018 B.4 steps 3 and 5: the owner's alias faults while the exclusive lease lives;
        // the holder reads through the cache, but every write reaches the slow path, which
        // admits the owner's objects and refuses the holder's own private ones before the store.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use mt_core::{LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut owner, mut child) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let region = owner.home.region;
        let (sub, footprint) = tables
            .register_subregion(1, owner.home.subdivision)
            .unwrap();
        let lent = object(&mut heap, &mut roots, sub.tag(), Format::Pointers, 2);
        let kept = object(&mut heap, &mut roots, owner.home_tag(), Format::Pointers, 1);
        let private = object(&mut heap, &mut roots, child.home_tag(), Format::Pointers, 1);
        let lease = LeaseIdx::new(0, 0);
        let mut requests = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(child.pid),
            parent: None,
            manager: false,
        }];
        // The owner's verdict was cached before the grant; acceptance flushes it (B.3).
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut owner, &mut heap, lent, 0, nil),
            Ok(())
        );
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &[lease]).unwrap();
        }
        owner.flush();
        child.leases.push(lease);
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, lent, 0),
            Err(AccessFault::Suspended),
            "the owner's retained alias faults, its authority suspended (§4.15.6; ADR-019 I.1)"
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, kept, 0),
            Ok(nil)
        );
        // The holder: a read verdict is cached ...
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Err(Denied::Retry)
        );
        assert!(child.permits(sub.tag(), Access::Read));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Ok(nil)
        );
        // ... a write never is: each one is validated.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 1, kept),
            Ok(())
        );
        assert!(!child.permits(sub.tag(), Access::Write));
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 1),
            Ok(kept)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 0, private),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned {
                    tag: child.home_tag()
                }
            ))),
            "a reference into the writer's own region never enters borrowed storage"
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Ok(nil),
            "unchanged"
        );
        let one = Oop::small_integer(1).unwrap();
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, lent, 0, one),
            Ok(())
        );
        // Bulk access by a primitive: reads plain, writes validated per reference.
        assert_eq!(
            resolve_object(&tables, &mut child, &heap, lent, Access::Read),
            Ok(Resolution::Plain)
        );
        let resolution = resolve_object(&tables, &mut child, &heap, lent, Access::Write).unwrap();
        assert_eq!(resolution, Resolution::ValidateStores(Domain::Process(1)));
        assert_eq!(
            validate_store(&tables, &heap, resolution, heap.tag(lent), kept),
            Ok(())
        );
        assert!(validate_store(&tables, &heap, resolution, heap.tag(lent), private).is_err());
        assert_eq!(
            resolve(&tables, &mut child, sub.tag(), Access::Write),
            Err(AccessFault::Ownership),
            "a tag-only resolve cannot validate a bulk write under a lease"
        );
        assert_eq!(
            resolve(&tables, &mut child, sub.tag(), Access::Read),
            Ok(())
        );
        // The return restores the owner; the holder's index then names nothing.
        assert!(tables.write().remove_grant(lease).is_some());
        child.flush();
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut owner, &heap, lent, 0),
            Ok(one)
        );
        assert_eq!(
            read_slot_resolving(&mut Plain, &tables, &mut child, &heap, lent, 0),
            Err(AccessFault::Ownership)
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, lent, Access::Write),
            Ok(Resolution::Plain)
        );
    }

    /// An access mode that performs every access as [`Plain`] does and records the verdicts the
    /// barrier's slow path hands it (ADR-020 D.3), as an attempt's mode records a closed child's.
    #[derive(Default)]
    struct Recorder {
        entries: Vec<VerdictEntry>,
        /// The authority the slow path was about to take ([`AccessMode::takes_authority`]).
        taken: Vec<(Tag, Access)>,
        /// The conflict it answers for the next one, once.
        conflict: Option<Conflict>,
    }

    impl AccessMode for Recorder {
        const GUARDED: bool = false;

        fn write_owned(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<(), ModeFault> {
            Plain.write_owned(tables, heap, location)
        }

        fn read_shared(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<Oop, ModeFault> {
            Plain.read_shared(tables, heap, location)
        }

        fn write_shared(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
            value: Oop,
        ) -> Result<(), ModeFault> {
            Plain.write_shared(tables, heap, location, value)
        }

        fn read_shared_unit(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<u64, ModeFault> {
            Plain.read_shared_unit(tables, heap, location)
        }

        fn write_shared_unit(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
            mask: u64,
            bits: u64,
        ) -> Result<(), ModeFault> {
            Plain.write_shared_unit(tables, heap, location, mask, bits)
        }

        fn record_verdict(&mut self, entry: VerdictEntry) {
            self.entries.push(entry);
        }

        fn takes_authority(
            &mut self,
            _: &SharedTables,
            heap: Option<&Heap>,
            tag: Tag,
            op: Access,
        ) -> Result<(), Conflict> {
            assert!(heap.is_some(), "an access to an object names its heap");
            self.taken.push((tag, op));
            self.conflict.take().map_or(Ok(()), Err)
        }
    }

    #[test]
    fn the_slow_path_takes_owner_only_authority_through_the_mode_before_it_caches() {
        // §3.4.1, ADR-019 C.2: every admission of the slow path over owner-only storage — a
        // refill, a write under a lease, a bulk access — asks the mode first; a conflict leaves
        // the tag uncached and is the access's answer, so the next access asks again; a hit asks
        // nothing, and neither do a refusal and a shared region's object.
        let (tables, mut owner, mut stranger) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let home = owner.home_tag();
        let own = object(&mut heap, &mut roots, home, Format::Pointers, 1);
        let conflict = Conflict::ReadInvalidated;
        let mut mode = Recorder {
            conflict: Some(conflict),
            ..Recorder::default()
        };
        assert_eq!(
            read_slot(&mut mode, &tables, &mut owner, &heap, own, 0),
            Err(Denied::Fault(AccessFault::Conflict(conflict)))
        );
        assert!(!owner.permits(home, Access::Read), "nothing cached");
        assert_eq!(
            read_slot(&mut mode, &tables, &mut owner, &heap, own, 0),
            Err(Denied::Retry),
            "asked again, admitted and cached"
        );
        assert_eq!(
            read_slot(&mut mode, &tables, &mut owner, &heap, own, 0),
            Ok(nil)
        );
        assert_eq!(mode.taken, [(home, Access::Read); 2], "a hit asks nothing");
        mode.taken.clear();
        mode.conflict = Some(conflict);
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut owner, &heap, own, Access::Write),
            Err(AccessFault::Conflict(conflict))
        );
        assert!(!owner.permits(home, Access::Write));
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut owner, &heap, own, Access::Write),
            Ok(Resolution::Plain)
        );
        assert_eq!(mode.taken, [(home, Access::Write); 2]);
        mode.taken.clear();
        assert!(read_slot(&mut mode, &tables, &mut stranger, &heap, own, 0).is_err());
        assert!(
            resolve_object_in(&mut mode, &tables, &mut stranger, &heap, own, Access::Read).is_err()
        );
        assert!(mode.taken.is_empty(), "a refusal takes nothing");
        // A shared region's object: its slots carry versions.
        let shared = tables.write().try_create_shared_region(1.into()).unwrap();
        let tag = tables.root_tag(shared);
        let open = object(&mut heap, &mut roots, tag, Format::Pointers, 1);
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut stranger, &heap, open, Access::Read),
            Ok(Resolution::Shared)
        );
        assert!(mode.taken.is_empty());
    }

    #[test]
    fn the_slow_path_hands_every_verdict_to_the_mode_and_a_hit_none() {
        // ADR-020 D.3 (slice WS-A10.1): "the barrier's slow path on a miss, at a refill and for
        // every verdict it never caches" — each with its decider, a negative verdict like a
        // positive one, the store's validation under a lease as a boundary entry; the fast path
        // records nothing. A refill's entry names the tag, an uncached or refused verdict the
        // object's slots.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use crate::tm::Decider;
        use mt_core::{AttemptId, LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut owner, mut child) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let region = owner.home.region;
        let (sub, footprint) = tables
            .register_subregion(1, owner.home.subdivision)
            .unwrap();
        let (other, other_footprint) = tables
            .register_subregion(1, owner.home.subdivision)
            .unwrap();
        let lent = object(&mut heap, &mut roots, sub.tag(), Format::Pointers, 2);
        let kept = object(&mut heap, &mut roots, owner.home_tag(), Format::Pointers, 1);
        let private = object(&mut heap, &mut roots, child.home_tag(), Format::Pointers, 1);
        let excluded = object(&mut heap, &mut roots, other.tag(), Format::Pointers, 1);
        let request = |kind, class, footprint, coverage, holder| GrantRequest {
            kind,
            class,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage,
            holder: Pid(holder),
            parent: None,
            manager: false,
        };
        let (lease, local) = (LeaseIdx::new(0, 0), LeaseIdx::new(1, 0));
        let mut requests = vec![
            request(
                LeaseKind::Exclusive,
                GrantClass::Ordinary,
                footprint,
                Coverage::Subtree(sub),
                child.pid,
            ),
            request(
                LeaseKind::Exclusive,
                GrantClass::TransactionLocal(AttemptId(30)),
                other_footprint,
                Coverage::Subtree(other),
                9,
            ),
        ];
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &[lease, local])
                .unwrap();
        }
        child.leases.push(lease);
        let mut mode = Recorder::default();
        // A refill: one entry about the tag; the hit that follows records nothing.
        assert_eq!(
            read_slot(&mut mode, &tables, &mut owner, &heap, kept, 0),
            Err(Denied::Retry)
        );
        assert_eq!(
            read_slot(&mut mode, &tables, &mut owner, &heap, kept, 0),
            Ok(nil)
        );
        assert_eq!(
            mode.entries,
            [VerdictEntry {
                subject: VerdictSubject::Tag(owner.home_tag()),
                op: VerdictOp::Read,
                verdict: VerdictOutcome::Admitted,
                decider: Decider::Own,
            }]
        );
        mode.entries.clear();
        // Refusals: the owner's suspended alias (an ordinary grant: External), a stranger's
        // missing authority (Own), another transaction's exclusion (External).
        assert!(read_slot(&mut mode, &tables, &mut owner, &heap, lent, 0).is_err());
        assert!(read_slot(&mut mode, &tables, &mut child, &heap, kept, 0).is_err());
        assert_eq!(
            write_slot(&mut mode, &tables, &mut owner, &heap, excluded, 0, nil),
            Err(Denied::Wait(local))
        );
        let slots = |object| VerdictSubject::Slots {
            object,
            first: 0,
            len: 1,
        };
        assert_eq!(
            mode.entries,
            [
                VerdictEntry {
                    subject: slots(lent),
                    op: VerdictOp::Read,
                    verdict: VerdictOutcome::Fault(AccessFault::Suspended),
                    decider: Decider::External,
                },
                VerdictEntry {
                    subject: slots(kept),
                    op: VerdictOp::Read,
                    verdict: VerdictOutcome::Fault(AccessFault::Ownership),
                    decider: Decider::Own,
                },
                VerdictEntry {
                    subject: slots(excluded),
                    op: VerdictOp::Write,
                    verdict: VerdictOutcome::Fault(AccessFault::Coordinate(local)),
                    decider: Decider::External,
                },
            ]
        );
        mode.entries.clear();
        // A write under a lease, never cached: the access's entry and the store's validation, a
        // boundary entry; a refused store's violation is one too.
        assert_eq!(
            write_slot(&mut mode, &tables, &mut child, &heap, lent, 0, kept),
            Ok(())
        );
        assert!(write_slot(&mut mode, &tables, &mut child, &heap, lent, 0, private).is_err());
        let owner_domain = VerdictOp::Boundary(Recipient::Owner(Domain::Process(1)));
        assert_eq!(
            mode.entries
                .iter()
                .map(|e| (e.op, e.verdict, e.decider))
                .collect::<Vec<_>>(),
            [
                (VerdictOp::Write, VerdictOutcome::Admitted, Decider::Own),
                (owner_domain, VerdictOutcome::Admitted, Decider::Own),
                (VerdictOp::Write, VerdictOutcome::Admitted, Decider::Own),
                (
                    owner_domain,
                    VerdictOutcome::Boundary(Violation::ProcessOwned {
                        tag: child.home_tag()
                    }),
                    Decider::External
                ),
            ]
        );
        mode.entries.clear();
        // A primitive's bulk resolution in the mode records its verdict too.
        child.flush();
        assert_eq!(
            resolve_object_in(&mut mode, &tables, &mut child, &heap, lent, Access::Write),
            Ok(Resolution::ValidateStores(Domain::Process(1)))
        );
        assert_eq!(mode.entries.len(), 1);
        assert_eq!(mode.entries[0].decider, Decider::Own);
    }

    /// [`Recorder`] for a candidate (ADR-020 J.3): it waits for its turn at every verdict a
    /// position's grant decides when `waits`, as an attempt's mode does for a preceding one.
    struct Candidate {
        recorder: Recorder,
        waits: bool,
    }

    impl AccessMode for Candidate {
        const GUARDED: bool = false;

        fn write_owned(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<(), ModeFault> {
            self.recorder.write_owned(tables, heap, location)
        }

        fn read_shared(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<Oop, ModeFault> {
            self.recorder.read_shared(tables, heap, location)
        }

        fn write_shared(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
            value: Oop,
        ) -> Result<(), ModeFault> {
            self.recorder.write_shared(tables, heap, location, value)
        }

        fn read_shared_unit(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
        ) -> Result<u64, ModeFault> {
            self.recorder.read_shared_unit(tables, heap, location)
        }

        fn write_shared_unit(
            &mut self,
            tables: &SharedTables,
            heap: &Heap,
            location: Location,
            mask: u64,
            bits: u64,
        ) -> Result<(), ModeFault> {
            self.recorder
                .write_shared_unit(tables, heap, location, mask, bits)
        }

        fn record_verdict(&mut self, entry: VerdictEntry) {
            self.recorder.record_verdict(entry);
        }

        fn awaits_turn(&self, decider: crate::tm::Decider) -> bool {
            self.waits && matches!(decider, crate::tm::Decider::Position { .. })
        }
    }

    #[test]
    fn a_verdict_a_preceding_positions_grant_decides_waits_for_the_candidates_turn() {
        // ADR-020 J.3, D.3 (D35, question 10; slice WS-F4.2): an access of the family that a
        // transaction-local grant held for a position excludes is `OwnershipError` decided by that
        // position; a candidate whose mode says the position precedes it waits for its turn
        // instead — `Denied::Turn` to a bytecode, `AccessFault::Turn` to a primitive's resolution
        // — and the verdict reaches neither its evaluation nor its witness; any other evaluation
        // receives and records the verdict.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use crate::tm::Decider;
        use mt_core::{AttemptId, LeaseIdx, Pid, ScopeIdx};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, owner, _) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let (sub, footprint) = tables
            .register_subregion(1, owner.home.subdivision)
            .unwrap();
        let lent = object(&mut heap, &mut roots, sub.tag(), Format::Pointers, 1);
        let local = LeaseIdx::new(0, 0);
        let mut requests = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::TransactionLocal(AttemptId(30)),
            delegation: Delegation::None,
            footprint,
            region: Some(owner.home.region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(9),
            parent: None,
            manager: false,
        }];
        let scope = ScopeIdx::new(4, 1);
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &[local]).unwrap();
            assert!(t.set_grant_position(local, scope, 0));
        }
        let mut family = owner.clone();
        family.enter_transaction(AttemptId(30));
        for waits in [true, false] {
            let mut mode = Candidate {
                recorder: Recorder::default(),
                waits,
            };
            family.flush();
            let read = read_slot(&mut mode, &tables, &mut family, &heap, lent, 0);
            let resolved =
                resolve_object_in(&mut mode, &tables, &mut family, &heap, lent, Access::Write);
            if waits {
                assert_eq!(read, Err(Denied::Turn));
                assert_eq!(resolved, Err(AccessFault::Turn));
                assert!(mode.recorder.entries.is_empty(), "no verdict reached it");
            } else {
                assert_eq!(read, Err(Denied::Fault(AccessFault::Ownership)));
                assert_eq!(resolved, Err(AccessFault::Ownership));
                assert_eq!(mode.recorder.entries.len(), 2);
                assert!(
                    mode.recorder
                        .entries
                        .iter()
                        .all(|entry| { entry.decider == Decider::Position { scope, position: 0 } })
                );
            }
        }
        // `Plain` never waits: ordinary execution meets the verdict.
        family.flush();
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut family, &heap, lent, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
    }

    #[test]
    fn range_grants_are_checked_per_slot_and_never_cached() {
        // ADR-018 B.4 step 4 (ADR-002's `RangeChecked`): an object with a lent range is decided
        // per slot for everyone touching its subdivision, nothing is cached, a bulk access over
        // a lent slot fails, bytes follow the same rule, and the return restores the cache.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use mt_core::{LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut owner, mut child) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let tag = owner.home_tag();
        let array = object(&mut heap, &mut roots, tag, Format::Pointers, 4);
        let other = object(&mut heap, &mut roots, tag, Format::Pointers, 4);
        let bytes = object(&mut heap, &mut roots, tag, Format::Bytes, 4);
        let one = Oop::small_integer(1).unwrap();
        let (hash, byte_hash) = (heap.ident_hash(array), heap.ident_hash(bytes));
        let (region, root) = (owner.home.region, owner.home.subdivision);
        let lend = |first, len, target: Oop, hash, footprint| GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Range {
                target,
                hash,
                first,
                len,
                layout: 0,
                sub: root,
            },
            holder: Pid(2),
            parent: None,
            manager: false,
        };
        let fp = tables.register_range(1, region, hash, 4, 1, 2).unwrap();
        let bfp = tables
            .register_range(1, region, byte_hash, 4, 0, 2)
            .unwrap();
        // The owner's write verdict was cached before; acceptance flushes it.
        assert_eq!(
            write_slot_resolving(&mut Plain, &tables, &mut owner, &mut heap, array, 0, one),
            Ok(())
        );
        let mut requests = vec![
            lend(1, 2, array, hash, fp),
            lend(0, 2, bytes, byte_hash, bfp),
        ];
        let leases = [LeaseIdx::new(0, 0), LeaseIdx::new(1, 0)];
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&owner, &mut requests, &leases).unwrap();
        }
        owner.flush();
        child.leases.extend(leases);
        // The owner: outside the lent slots, every access proceeds at once and nothing is cached.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 0),
            Ok(one)
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut owner, &heap, array, 3, one),
            Ok(())
        );
        assert!(!owner.permits(tag, Access::Read) && !owner.permits(tag, Access::Write));
        // The owner over a lent slot: its authority suspended (ADR-019 I.1).
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 1),
            Err(Denied::Fault(AccessFault::Suspended))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, other, 1),
            Ok(nil),
            "another object"
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut owner, &heap, bytes, 3),
            Ok(0)
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut owner, &heap, bytes, 1),
            Err(Denied::Fault(AccessFault::Suspended))
        );
        assert_eq!(
            read_bytes(&mut Plain, &tables, &mut owner, &heap, bytes),
            Err(Denied::Fault(AccessFault::Suspended)),
            "a whole-object read over a lent byte"
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, array, Access::Read),
            Err(AccessFault::Suspended)
        );
        assert_eq!(
            resolve_object(&tables, &mut owner, &heap, other, Access::Read),
            Ok(Resolution::Plain)
        );
        assert_eq!(
            resolve(&tables, &mut owner, tag, Access::Read),
            Err(AccessFault::Suspended),
            "never decided by tag alone: refused, the owner's authority suspended"
        );
        // The holder: the lent slots only, writes validated.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut child, &heap, array, 2, one),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, array, 2),
            Ok(one)
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut child, &heap, array, 0),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        let private = object(&mut heap, &mut roots, child.home_tag(), Format::Pointers, 0);
        assert!(matches!(
            write_slot(&mut Plain, &tables, &mut child, &heap, array, 1, private),
            Err(Denied::Fault(AccessFault::Boundary(_)))
        ));
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut child, &mut heap, bytes, 1, 7),
            Ok(())
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut child, &mut heap, bytes, 2, 7),
            Err(Denied::Fault(AccessFault::Ownership))
        );
        assert!(!child.permits(tag, Access::Read));
        assert_eq!(
            resolve_object(&tables, &mut child, &heap, array, Access::Read),
            Err(AccessFault::Ownership),
            "the holder's range is not the whole object"
        );
        // The return: back on the cached path.
        {
            let mut t = tables.write();
            t.remove_grant(leases[0]);
            t.remove_grant(leases[1]);
        }
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 2),
            Err(Denied::Retry)
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut owner, &heap, array, 2),
            Ok(one)
        );
        assert!(owner.permits(tag, Access::Read));
    }
    #[test]
    fn region_zero_bindings_bytes_and_words_reach_the_mode() {
        // ADR-019 D.1, D.2, D.7 (WS-T2.2): a `var` binding's VALUE is the shared location
        // `Location::Binding` — read and written through the mode under the binding's own OREC,
        // the store validated first —, a sealed binding's a plain load that refuses a store; a
        // region-0 byte or word object's units are read and written through the mode's unit
        // accessors, under their stripes, while any other region's stay plain.
        let (tables, mut ca, _) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let shared = Tag(IMAGE_SHARED_TAG);
        let one = Oop::small_integer(1).unwrap();
        let binding = object(&mut heap, &mut roots, shared, Format::Pointers, 3);
        let sealed = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 3);
        for b in [binding, sealed] {
            heap.set_slot(b, 1, Oop::small_integer(5).unwrap());
            heap.set_slot(
                b,
                mt_core::layout::global_binding::OREC,
                crate::shared::Orec::Unlocked(0).to_oop(),
            );
        }
        let mut spy = SpyMode {
            shared_reads: Vec::new(),
        };
        assert_eq!(
            read_binding(&mut spy, &tables, &mut ca, &heap, binding),
            Ok(Oop::small_integer(77).unwrap())
        );
        assert_eq!(spy.shared_reads, [Location::Binding { binding }]);
        assert_eq!(
            read_binding(&mut spy, &tables, &mut ca, &heap, sealed),
            Ok(Oop::small_integer(5).unwrap()),
            "a sealed binding is a plain load"
        );
        assert_eq!(spy.shared_reads.len(), 1);
        assert_eq!(
            write_binding(&mut Plain, &tables, &mut ca, &heap, binding, one),
            Ok(())
        );
        assert_eq!(
            read_binding(&mut Plain, &tables, &mut ca, &heap, binding),
            Ok(one)
        );
        assert_eq!(
            read_binding_trusted(&mut Plain, &tables, &heap, binding, Trusted::primitive()),
            Ok(one)
        );
        assert_ne!(
            heap.slot(binding, mt_core::layout::global_binding::OREC),
            crate::shared::Orec::Unlocked(0).to_oop(),
            "the binding's own orec advanced"
        );
        assert_eq!(
            write_binding(&mut Plain, &tables, &mut ca, &heap, sealed, one),
            Err(Denied::Fault(AccessFault::Immutable))
        );
        let owned = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        assert!(matches!(
            write_binding(&mut Plain, &tables, &mut ca, &heap, binding, owned),
            Err(Denied::Fault(AccessFault::Boundary(_)))
        ));
        assert_eq!(
            read_binding(&mut Plain, &tables, &mut ca, &heap, binding),
            Ok(one),
            "a refused store leaves the binding"
        );
        // Bytes and words of region 0: their units through the mode.
        let bytes = object(&mut heap, &mut roots, shared, Format::Bytes, 9);
        let words = object(&mut heap, &mut roots, shared, Format::Words, 2);
        assert_eq!(
            read_byte(&mut spy, &tables, &mut ca, &heap, bytes, 8),
            Ok(77),
            "byte 8 is byte 0 of unit 1"
        );
        assert_eq!(
            read_word(&mut spy, &tables, &mut ca, &heap, words, 1),
            Ok(77)
        );
        assert_eq!(
            spy.shared_reads[1..],
            [
                Location::byte_unit(bytes, 8),
                Location::Slot {
                    object: words,
                    slot: 1
                }
            ]
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut ca, &mut heap, bytes, 3, 0xAB),
            Ok(())
        );
        assert_eq!(
            read_byte(&mut Plain, &tables, &mut ca, &heap, bytes, 3),
            Ok(0xAB)
        );
        assert_eq!(heap.byte(bytes, 4), 0, "the unit's other bytes kept");
        assert_eq!(
            write_word(&mut Plain, &tables, &mut ca, &mut heap, words, 0, 9),
            Ok(())
        );
        assert_eq!(
            read_word(&mut Plain, &tables, &mut ca, &heap, words, 0),
            Ok(9)
        );
        let stripes = tables.stripes();
        let unit = stripes.orec(stripes.index_of(heap.ident_hash(bytes), 0));
        assert_ne!(
            unit.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "the unit's stripe advanced"
        );
    }

    #[test]
    fn a_shared_regions_objects_are_shared_locations_cached_in_the_third_set() {
        // ADR-019 J.3, J.4, J.6 (WS-A9.4): a shared region's object is open to every execution;
        // the slow path answers `Verdict::Shared`, kept in `cache_sh` and never in the read or
        // write set; every access goes through the mode, a store validated for repeated sharing
        // first; while a grant covers the subdivision its accesses are decided one by one and
        // never cached; a commit's check finds a buffered write a later grant suspends.
        use crate::grants::{Coverage, Delegation, GrantRequest};
        use crate::tables::Principal;
        use mt_core::{LeaseIdx, Pid};
        use mt_ledger::{GrantClass, LeaseKind};
        let (tables, mut ca, mut cb) = world();
        let mut heap = heap();
        let mut roots = RootSet::new();
        let nil = object(&mut heap, &mut roots, Tag::VALUE, Format::Pointers, 0);
        heap.set_nil(nil);
        let int = |v: i64| Oop::small_integer(v).unwrap();
        let (region, root) = tables
            .try_create_shared_region(Principal::process(ca.pid))
            .unwrap();
        assert!(tables.has_shared_regions() && tables.is_shared_tag(root));
        assert!(!tables.is_shared_tag(ca.home_tag()));
        let obj = object(&mut heap, &mut roots, root, Format::Pointers, 2);
        let other = object(&mut heap, &mut roots, root, Format::Pointers, 1);
        let bytes = object(&mut heap, &mut roots, root, Format::Bytes, 3);
        let owned = object(&mut heap, &mut roots, ca.home_tag(), Format::Pointers, 1);
        for i in 0..2 {
            heap.set_slot(obj, i, nil);
        }
        heap.set_slot(other, 0, nil);
        assert!(shares(&tables, &heap, obj) && !shares(&tables, &heap, owned));
        // A stranger to the manager reads: one refill into the third set, then every access goes
        // through the mode — a spy records the read.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, obj, 0),
            Err(Denied::Retry)
        );
        assert!(cb.permits_shared(root));
        assert!(
            !cb.permits(root, Access::Read) && !cb.permits(root, Access::Write),
            "a shared region's tag never enters the read or write set (J.3)"
        );
        let mut spy = SpyMode {
            shared_reads: Vec::new(),
        };
        assert_eq!(
            read_slot(&mut spy, &tables, &mut cb, &heap, obj, 0),
            Ok(int(77))
        );
        assert_eq!(
            spy.shared_reads,
            [Location::Slot {
                object: obj,
                slot: 0
            }]
        );
        // Plain writes under the slot's stripe, no refill needed for a write either.
        let stripes = tables.stripes();
        let stripe = stripes.orec(stripes.index_of(heap.ident_hash(obj), 1));
        let before = stripe.load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut cb, &heap, obj, 1, int(5)),
            Ok(())
        );
        assert_ne!(
            stripe.load(std::sync::atomic::Ordering::SeqCst),
            before,
            "the versioned write advanced the stripe (D.2)"
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, obj, 1),
            Ok(int(5))
        );
        // J.4: a process-owned reference is refused before the slot changes; another shared
        // region's object (or this one's) is stored.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut cb, &heap, obj, 1, owned),
            Err(Denied::Fault(AccessFault::Boundary(
                Violation::ProcessOwned { tag: ca.home_tag() }
            )))
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, obj, 1),
            Ok(int(5))
        );
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut cb, &heap, obj, 1, other),
            Ok(())
        );
        assert!(
            !cb.permits(root, Access::Write),
            "nor after its writes: compiled code stores in place for a tag of the write set alone, so \
             every store into a shared region meets the marks of `crate::precedence` (§16.8.2)"
        );
        // The bulk accessors: `Resolution::Shared`, the bytes unit by unit through the mode.
        assert_eq!(
            resolve_object(&tables, &mut ca, &heap, obj, Access::Write),
            Ok(Resolution::Shared)
        );
        assert_eq!(
            write_byte(&mut Plain, &tables, &mut cb, &mut heap, bytes, 2, 9),
            Ok(())
        );
        let read = read_bytes(&mut Plain, &tables, &mut cb, &heap, bytes).unwrap();
        assert!(
            matches!(read, Cow::Owned(_)),
            "a copy read through the mode"
        );
        assert_eq!(&*read, &[0u8, 0, 9][..]);
        let mut spy = SpyMode {
            shared_reads: Vec::new(),
        };
        assert_eq!(
            read_shared_slot_trusted(&mut spy, &tables, &heap, obj, 0, Trusted::primitive()),
            Ok(int(77)),
            "a trusted read of a shared region's slot goes through the mode (C.11, J.3)"
        );
        assert_eq!(
            read_shared_slot_trusted(&mut spy, &tables, &heap, owned, 0, Trusted::primitive()),
            Ok(nil)
        );
        assert_eq!(spy.shared_reads.len(), 1);
        // J.6: the manager registers a subregion and lends it exclusively to `cb`; the caches
        // are flushed, as the quiescence round of the acceptance does for every process.
        let (sub, footprint) = tables
            .register_subregion(Principal::process(ca.pid), SubdivisionId(root.0))
            .unwrap();
        assert_eq!(
            tables.register_subregion(Principal::process(cb.pid), SubdivisionId(root.0)),
            Err(mt_core::ErrorCategory::OwnershipError),
            "the manager alone registers"
        );
        heap.set_tag(obj, sub.tag());
        let lease = LeaseIdx::new(0, 0);
        let mut requests = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint,
            region: Some(region),
            coverage: Coverage::Subtree(sub),
            holder: Pid(cb.pid),
            parent: None,
            manager: false,
        }];
        {
            let mut t = tables.write();
            t.reserve_grants(&requests);
            t.install_grants(&ca, &mut requests, &[lease]).unwrap();
        }
        ca.flush();
        cb.flush();
        cb.leases.push(lease);
        // The holder reads and writes, each access decided anew and never cached.
        assert_eq!(
            write_slot(&mut Plain, &tables, &mut cb, &heap, obj, 0, int(6)),
            Ok(())
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut cb, &heap, obj, 0),
            Ok(int(6))
        );
        assert!(
            !cb.permits_shared(sub.tag()),
            "a covered subdivision is never cached (J.6)"
        );
        // Everyone else — the manager included — is suspended, and every refusal of a shared
        // region is a suspension: its openness is everyone's authority (I.1).
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, obj, 0),
            Err(Denied::Fault(AccessFault::Suspended))
        );
        assert_eq!(
            resolve_object(&tables, &mut ca, &heap, obj, Access::Read),
            Err(AccessFault::Suspended)
        );
        // The uncovered root stays cached for the manager.
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, other, 0),
            Err(Denied::Retry)
        );
        assert!(ca.permits_shared(root));
        // A commit's check (D.5 step 1): the manager's buffered write of the lent object is
        // suspended now, the holder's is not, an uncovered object's is not.
        let lent = (
            Location::Slot {
                object: obj,
                slot: 0,
            },
            false,
        );
        let free = (
            Location::Slot {
                object: other,
                slot: 0,
            },
            false,
        );
        assert!(!shared_writes_admitted(&tables, &ca, &heap, [lent, free]));
        assert!(shared_writes_admitted(&tables, &ca, &heap, [free]));
        assert!(shared_writes_admitted(&tables, &cb, &heap, [lent, free]));
        // The return restores the access without a stop (J.6): nothing was cached for it.
        assert!(tables.write().remove_grant(lease).is_some());
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, obj, 0),
            Err(Denied::Retry)
        );
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut ca, &heap, obj, 0),
            Ok(int(6))
        );
        assert!(shared_writes_admitted(&tables, &ca, &heap, [lent, free]));
        // J.6's shared epoch: a context that cached the root's verdict and that no flush reached
        // — its worker parked through the install round inside an allocation's collection
        // request, where no authority cache is flushed — meets a grant over the whole region at
        // its next access, because the round advanced the epoch; the cached entry alone would
        // admit the access the grant suspends.
        let mut unflushed = ca.clone();
        assert!(unflushed.permits_shared(root));
        let whole = tables
            .write()
            .whole_region_footprint(Principal::process(ca.pid), region)
            .unwrap();
        let whole_lease = LeaseIdx::new(1, 0);
        let mut whole_requests = vec![GrantRequest {
            kind: LeaseKind::Exclusive,
            class: GrantClass::Ordinary,
            delegation: Delegation::None,
            footprint: whole,
            region: Some(region),
            coverage: Coverage::Subtree(SubdivisionId(root.0)),
            holder: Pid(cb.pid),
            parent: None,
            manager: false,
        }];
        {
            let mut t = tables.write();
            t.reserve_grants(&whole_requests);
            t.install_grants(&ca, &mut whole_requests, &[whole_lease])
                .unwrap();
        }
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut unflushed.clone(), &heap, other, 0),
            Ok(nil),
            "without the epoch's advance the stale entry admits the access"
        );
        tables.advance_shared_epoch();
        assert_eq!(
            read_slot(&mut Plain, &tables, &mut unflushed, &heap, other, 0),
            Err(Denied::Fault(AccessFault::Suspended)),
            "the advanced epoch empties the third set: the grant is found"
        );
        assert!(!unflushed.permits_shared(root));
        assert_eq!(
            resolve_object(&tables, &mut ca.clone(), &heap, other, Access::Read),
            Err(AccessFault::Suspended),
            "resolve_object syncs the epoch too"
        );
        assert!(tables.write().remove_grant(whole_lease).is_some());
    }
}
