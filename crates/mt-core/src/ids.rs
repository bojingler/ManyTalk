//! Object IDs (§2.1, decision D5) and the small identifier newtypes shared by the runtime crates:
//! attempts and workers (ADR-006, ADR-001), the M2 scheduler and ledger ids of ADR-011 A.1
//! (`Pid`, `ChildIdx`, `EndpointIdx`, `PoolId`, `CheckpointId`, `ServiceId`, `Deadline`), the
//! actor id of ADR-017 (`ActorId`: a slot and its generation, like the ledger's record indices)
//! and the structured-execution ids of ADR-018 A.1 (`LeaseIdx`, `ScopeIdx`), packed the same way;
//! a pid is 48 bits wide since M4.0 (ADR-018 A.1). Slice M5.0 (ADR-019 A.1) fixes what an
//! [`AttemptId`] names — one attempt of a transaction (§16.5), a retry taking a fresh one — and adds
//! [`AccessWaitIdx`], the access queue of a waiting shared-storage access (§4.14.2; ADR-019 I.2).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// A stable 64-bit object ID (§2.1, ADR-001 decision D5).
///
/// Bits 0–47 hold a counter value that went through the per-image 48-bit bijection; bits 48–63
/// are reserved: zero today, never interpreted by the baseline, preserved verbatim across image
/// save and restore. IDs encode no allocation order, address or ownership.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct ObjectId(u64);

/// A counter value outside `0..2^48` was offered to [`ObjectId::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InvalidObjectId(pub u64);

impl fmt::Display for InvalidObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x} is not a 48-bit object-ID counter value", self.0)
    }
}

impl std::error::Error for InvalidObjectId {}

impl ObjectId {
    /// Number of counter bits.
    pub const COUNTER_BITS: u32 = 48;
    /// One past the largest counter value: 2⁴⁸.
    pub const COUNTER_LIMIT: u64 = 1 << Self::COUNTER_BITS;
    const COUNTER_MASK: u64 = Self::COUNTER_LIMIT - 1;

    /// An ID with the given (already scrambled) counter value and zero reserved bits.
    pub const fn new(counter: u64) -> Result<ObjectId, InvalidObjectId> {
        if counter < Self::COUNTER_LIMIT {
            Ok(ObjectId(counter))
        } else {
            Err(InvalidObjectId(counter))
        }
    }

    /// An ID from its two parts; `reserved` occupies bits 48–63.
    pub const fn from_parts(counter: u64, reserved: u16) -> Result<ObjectId, InvalidObjectId> {
        match Self::new(counter) {
            Ok(id) => Ok(ObjectId(id.0 | ((reserved as u64) << Self::COUNTER_BITS))),
            Err(e) => Err(e),
        }
    }

    /// Reinterprets a stored 64-bit word; every word is a valid ID bit pattern.
    pub const fn from_raw(raw: u64) -> ObjectId {
        ObjectId(raw)
    }

    /// The 64-bit word.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// The 48-bit counter value (bits 0–47).
    pub const fn counter(self) -> u64 {
        self.0 & Self::COUNTER_MASK
    }

    /// The 16 reserved bits (48–63).
    pub const fn reserved(self) -> u16 {
        (self.0 >> Self::COUNTER_BITS) as u16
    }
}

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({:#014x}", self.counter())?;
        if self.reserved() != 0 {
            write!(f, ", reserved {:#06x}", self.reserved())?;
        }
        write!(f, ")")
    }
}

/// Identifies a transaction or Level 0 attempt (ADR-006). Allocation chunks are labelled with
/// the attempt that was current when they were opened (hook 11).
///
/// **One attempt, not one transaction** (ADR-019 A.1): every attempt of `Transaction atomic:` —
/// a retry included (§16.5) — draws a fresh id from the session's counter, which starts at
/// [`AttemptId::FIRST`] because `TxLocked(0)` stays the ordinary writer's pseudo-attempt in an
/// orec (`mt_authority::shared::write_cell`; ADR-011's slice-2 notes). A transaction's *age* is
/// the id of its first attempt, kept across its retries; unique among live transactions, it is
/// what a commit writes into the orecs it locks (`TxLocked(age)`), so that a competing commit can
/// read the holder's age (older wins, ADR-019 B.9). Ids stay below [`AttemptId::LIMIT`], the
/// payload of an orec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttemptId(pub u64);

impl AttemptId {
    /// The first id a session issues: 1, since 0 is the ordinary writer's pseudo-attempt.
    pub const FIRST: AttemptId = AttemptId(1);
    /// One past the largest id: 2⁶⁰, the payload width of an orec (a SmallInteger's 62 bits less
    /// two state bits; `mt_authority::shared::Orec::PAYLOAD_BITS`).
    pub const LIMIT: u64 = 1 << 60;

    /// Whether the id can be written into an orec: at least [`FIRST`](Self::FIRST), below
    /// [`LIMIT`](Self::LIMIT).
    pub const fn is_valid(self) -> bool {
        self.0 >= Self::FIRST.0 && self.0 < Self::LIMIT
    }
}

/// The session's attempt counter (ADR-019 A.1): the world draws the ids of the attempts from it, and
/// the authority tables read it when an access begins to wait, to tell the transactions that began
/// before from those that come after (ADR-020 I.5).
#[derive(Debug)]
pub struct AttemptIds(AtomicU64);

impl AttemptIds {
    /// Draws a fresh id: one atomic increment. `None` once [`AttemptId::LIMIT`] is reached.
    pub fn draw(&self) -> Option<AttemptId> {
        let id = AttemptId(self.0.fetch_add(1, Ordering::Relaxed));
        id.is_valid().then_some(id)
    }

    /// The id that the next attempt gets: every attempt so far has a smaller one.
    pub fn upcoming(&self) -> AttemptId {
        AttemptId(self.0.load(Ordering::Relaxed))
    }
}

impl Default for AttemptIds {
    fn default() -> AttemptIds {
        AttemptIds(AtomicU64::new(AttemptId::FIRST.0))
    }
}

/// Identifies a worker: the owner of one allocation handle, one identity-hash stream and one
/// object-ID block (ADR-001). Never exposed to Smalltalk code (ADR-006 hook 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkerId(pub u32);

/// A logical process id (ADR-011 A.1): the key of the scheduler's `ProcessSlot`, stable for the
/// life of the process and never reused. Diagnostics may show it (§31); it never stands for a
/// worker (ADR-006 hook 10).
///
/// **48 bits since M4.0** (ADR-018 A.1, the integrator's decision at the review): below
/// [`Pid::LIMIT`] = 2⁴⁸, the width of the object-ID counter (D5). Bulk operations draw a pid per
/// invocation and pids are never reused, so 32 bits would be reachable in a long run; 48 bits are
/// not (about nine years at 10⁶ pids per second). Every layout holds a pid in a SmallInteger
/// ([`Pid::as_small`]), and exhausting the space is a resource failure at admission, never a
/// wrap (`Scheduler::next_pid` answers `None` from the limit on).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pid(pub u64);

impl Pid {
    /// Number of bits a pid uses: 48 (ADR-018 A.1).
    pub const BITS: u32 = 48;
    /// One past the largest pid: 2⁴⁸.
    pub const LIMIT: u64 = 1 << Self::BITS;

    /// The SmallInteger payload a layout slot holds for this pid (`process_object::PID`, the
    /// `PRINCIPAL` and `RECIPIENT` slots of the handles, a handle's `ORIGIN`): the pid itself,
    /// which fits because it is below 2⁴⁸.
    pub const fn as_small(self) -> i64 {
        self.0 as i64
    }

    /// The pid a SmallInteger slot denotes; `None` for a negative value or one at or above
    /// [`Pid::LIMIT`].
    pub const fn from_small(value: i64) -> Option<Pid> {
        if value >= 0 && (value as u64) < Self::LIMIT {
            Some(Pid(value as u64))
        } else {
            None
        }
    }
}

/// Number of bits of each half (slot, generation) of a packed record index.
pub const INDEX_HALF_BITS: u32 = 31;
/// The largest slot or generation a packed record index can carry: 2³¹ − 1.
pub const INDEX_HALF_MAX: u32 = (1 << INDEX_HALF_BITS) - 1;
/// The largest packed record index: 2⁶² − 1, which is `Oop::SMALL_INTEGER_MAX`, so every packed
/// index is a non-negative SmallInteger.
pub const INDEX_MAX: i64 = (1 << (2 * INDEX_HALF_BITS)) - 1;

const fn pack_index(slot: u32, generation: u32) -> Option<i64> {
    if slot > INDEX_HALF_MAX || generation > INDEX_HALF_MAX {
        return None;
    }
    Some(((generation as i64) << INDEX_HALF_BITS) | slot as i64)
}

const fn unpack_index(packed: i64) -> Option<(u32, u32)> {
    if packed < 0 || packed > INDEX_MAX {
        return None;
    }
    Some((
        (packed & INDEX_HALF_MAX as i64) as u32,
        (packed >> INDEX_HALF_BITS) as u32,
    ))
}

/// Index of a ledger child record (ADR-011 C.1): the slab slot plus the slot's generation at
/// acceptance. A record lives from acceptance to settlement; afterwards the slot is reused
/// under the next generation, so a stale index is recognised and means "terminal, read the
/// handle". [`pack`](Self::pack) fits the pair into one SmallInteger (`generation << 31 | slot`, in
/// `0..=`[`INDEX_MAX`]) for the `CHILD` slot of a `future_object`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChildIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation when the record was accepted.
    pub generation: u32,
}

impl ChildIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> ChildIdx {
        ChildIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<ChildIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(ChildIdx { slot, generation }),
            None => None,
        }
    }
}

/// Index of a ledger endpoint record (ADR-011 C.1), with the shape and packing of
/// [`ChildIdx`]; stored in the `ENDPOINT` slot of a `transfer_receiver`. Endpoint records
/// outlive the endpoint's terminal state until the producer child has settled (§4.20.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EndpointIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation when the record was accepted.
    pub generation: u32,
}

impl EndpointIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> EndpointIdx {
        EndpointIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<EndpointIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(EndpointIdx { slot, generation }),
            None => None,
        }
    }
}

/// A scheduling pool (ADR-011 A.1, §6.6): `0` is the default pool; a second pool exists only
/// when the VM flag configures it (`Task execute:on:` takes `#default` or `#secondary`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PoolId(pub u8);

impl PoolId {
    /// The default pool every process is eligible for.
    pub const DEFAULT: PoolId = PoolId(0);
    /// The secondary pool a VM flag configures (`--secondary-pool N`; ADR-011 H.1): `Task
    /// execute:on: #secondary` admits a child that only the secondary pool's workers run (§6.6).
    pub const SECONDARY: PoolId = PoolId(1);
}

/// A checkpoint of an installed schedule script (ADR-011 A.1), by declaration position; the
/// payload of `WaitReason::Checkpoint` while a process holds at one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CheckpointId(pub u16);

/// A submitted blocking-service operation as the interpreter sees it (ADR-011 B.3): `mt-net`'s
/// `OperationId`, recorded against the parked process until its completion arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ServiceId(pub u64);

/// An actor id (§13; ADR-017 A.2 and its M4 slice 0 amendment, "freeing actor records"): the
/// slot of the ledger's actor table plus the slot's generation when the actor was accepted, with
/// the shape and packing of [`ChildIdx`]. A terminated actor's record is reclaimed once nothing
/// in the runtime refers to it, and its slot is reused under a later generation, so a stale id —
/// kept by an `ActorReference`, an `ActorControl`, the domain of a region the actor owned — names
/// nobody: every table lookup compares the generation, and the actor that reuses the slot is
/// never reached through it (no ABA; §15.8). [`pack`](Self::pack) fits the pair into one
/// SmallInteger (`generation << 31 | slot`) for the `ACTOR` slots of `actor_reference` and
/// `actor_control`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActorId {
    /// The actor table's slot.
    pub slot: u32,
    /// The slot's generation when the actor was accepted.
    pub generation: u32,
}

impl ActorId {
    /// The id of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> ActorId {
        ActorId { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The id a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<ActorId> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(ActorId { slot, generation }),
            None => None,
        }
    }
}

/// Index of a lease (ADR-018 A.1, B.2): the slot of the ledger's lease records plus the slot's
/// generation, with the shape and packing of [`ChildIdx`]. It replaces M1's
/// `mt_authority::LeaseId`: the ledger's `LeaseRecord` (the admission and settlement obligation)
/// and the authority tables' grant entry (what the barrier consults) share it, and the `LEASE`
/// slot of a `borrow_lease` or `allocation_lease` handle holds it packed. A returned lease's
/// slot is reused under the next generation, so a stale index reads as returned; the record a
/// sequential-lending operation reuses advances its generation at every grant (B.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LeaseIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation when the lease was accepted (or last re-granted).
    pub generation: u32,
}

impl LeaseIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> LeaseIdx {
        LeaseIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<LeaseIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(LeaseIdx { slot, generation }),
            None => None,
        }
    }
}

/// Index of a structured operation's scope record (ADR-018 A.1, E.2): a task scope, a parallel
/// collection or a reduction — the slot of the ledger's scope records plus its generation, with
/// the shape and packing of [`ChildIdx`]. It replaces the ledger's M2 placeholder
/// (`mt_ledger::ScopeIdx(u32)`); the `SCOPE` slot of a `task_scope` holds it packed until the
/// scope exits, and `WaitReason::Scope` and a callback's `Process.invocation` carry it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScopeIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation when the operation was admitted.
    pub generation: u32,
}

impl ScopeIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> ScopeIdx {
        ScopeIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<ScopeIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(ScopeIdx { slot, generation }),
            None => None,
        }
    }
}

/// Index of an offer channel (ADR-041 I.1; §19.12.8): the slot of the ledger's channel records plus
/// its generation, with the shape and packing of [`ChildIdx`]. A supervised child's record names its
/// channel; a stale index reads as a closed channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation.
    pub generation: u32,
}

impl ChannelIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> ChannelIdx {
        ChannelIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<ChannelIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(ChannelIdx { slot, generation }),
            None => None,
        }
    }
}

/// Index of a posted offer (ADR-041 I.1; §19.12.8): the slot of the ledger's offer records plus its
/// generation, with the shape and packing of [`ChildIdx`]. A live offer holds it packed, and
/// `WaitReason::Offer` carries it; a stale index reads as an offer that is no longer pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OfferIdx {
    /// The slab slot.
    pub slot: u32,
    /// The slot's generation.
    pub generation: u32,
}

impl OfferIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> OfferIdx {
        OfferIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<OfferIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(OfferIdx { slot, generation }),
            None => None,
        }
    }
}

/// Index of an access queue (ADR-019 A.1, I.2; §4.14.2): the waiting accesses
/// (`SharedReference >> awaitAt:`, `awaitAt:put:`) to one `SharedStorage` that a live ordinary
/// grant suspends, in an order for each slot of the storage — an entry of the authority tables'
/// queues plus the entry's generation, with the shape and packing of [`LeaseIdx`].
/// `WaitReason::Access` and a queued access's `AccessWait` frame carry it; a queue whose last
/// waiter left is freed and its entry reused under the next generation, so a stale index names no
/// queue (WS-A9.2 builds the queues).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccessWaitIdx {
    /// The queue's entry.
    pub slot: u32,
    /// The entry's generation when the queue was created.
    pub generation: u32,
}

impl AccessWaitIdx {
    /// The index of `slot` under generation `generation`.
    pub const fn new(slot: u32, generation: u32) -> AccessWaitIdx {
        AccessWaitIdx { slot, generation }
    }

    /// The SmallInteger payload, or `None` when a half exceeds [`INDEX_HALF_MAX`].
    pub const fn pack(self) -> Option<i64> {
        pack_index(self.slot, self.generation)
    }

    /// The index a payload written by [`pack`](Self::pack) denotes; `None` for a negative or
    /// oversized value.
    pub const fn unpack(packed: i64) -> Option<AccessWaitIdx> {
        match unpack_index(packed) {
            Some((slot, generation)) => Some(AccessWaitIdx { slot, generation }),
            None => None,
        }
    }
}

/// A timer deadline in milliseconds on the executor's clock (ADR-011 B.3, `mt_sched::Clock`):
/// the monotonic clock in parallel mode and under `manytalk run` and `manytalk serve`, a virtual
/// clock that jumps to the earliest deadline when nothing is runnable and no service operation
/// is pending in reference mode otherwise (`manytalk test`). Ordered so that the executor's
/// timer heap pops the earliest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Deadline(pub u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_indices_pack_into_a_small_integer_and_back() {
        use crate::Oop;
        assert_eq!(INDEX_MAX, Oop::SMALL_INTEGER_MAX);
        for (slot, generation) in [
            (0, 0),
            (1, 0),
            (0, 1),
            (12_345, 678),
            (INDEX_HALF_MAX, INDEX_HALF_MAX),
        ] {
            let child = ChildIdx::new(slot, generation);
            let packed = child.pack().unwrap();
            assert!(
                Oop::small_integer(packed).is_some(),
                "{packed} is a SmallInteger"
            );
            assert!(packed >= 0);
            assert_eq!(ChildIdx::unpack(packed), Some(child));
            let endpoint = EndpointIdx::new(slot, generation);
            assert_eq!(
                endpoint.pack(),
                Some(packed),
                "same packing for both indices"
            );
            assert_eq!(EndpointIdx::unpack(packed), Some(endpoint));
            let actor = ActorId::new(slot, generation);
            assert_eq!(actor.pack(), Some(packed), "actor ids pack the same way");
            assert_eq!(ActorId::unpack(packed), Some(actor));
            let channel = ChannelIdx::new(slot, generation);
            assert_eq!(channel.pack(), Some(packed), "channels pack the same way");
            assert_eq!(ChannelIdx::unpack(packed), Some(channel));
            let offer = OfferIdx::new(slot, generation);
            assert_eq!(offer.pack(), Some(packed), "offers pack the same way");
            assert_eq!(OfferIdx::unpack(packed), Some(offer));
            // ADR-018 A.1: lease and scope indices too.
            let lease = LeaseIdx::new(slot, generation);
            assert_eq!(
                lease.pack(),
                Some(packed),
                "lease indices pack the same way"
            );
            assert_eq!(LeaseIdx::unpack(packed), Some(lease));
            let scope = ScopeIdx::new(slot, generation);
            assert_eq!(
                scope.pack(),
                Some(packed),
                "scope indices pack the same way"
            );
            assert_eq!(ScopeIdx::unpack(packed), Some(scope));
            // ADR-019 A.1: access queues too.
            let queue = AccessWaitIdx::new(slot, generation);
            assert_eq!(
                queue.pack(),
                Some(packed),
                "access queues pack the same way"
            );
            assert_eq!(AccessWaitIdx::unpack(packed), Some(queue));
        }
        assert_eq!(AccessWaitIdx::new(0, INDEX_HALF_MAX + 1).pack(), None);
        assert_eq!(AccessWaitIdx::unpack(-2), None);
        assert_eq!(LeaseIdx::new(INDEX_HALF_MAX + 1, 0).pack(), None);
        assert_eq!(ScopeIdx::unpack(-1), None);
        assert_ne!(
            LeaseIdx::new(2, 0),
            LeaseIdx::new(2, 1),
            "a re-grant reads as new"
        );
        // A reused slot's id differs from the stale one by its generation only.
        assert_ne!(ActorId::new(4, 0), ActorId::new(4, 1));
        assert_eq!(
            ActorId::new(4, 0).pack(),
            Some(4),
            "generation 0 packs as the slot"
        );
        assert_eq!(ActorId::new(0, INDEX_HALF_MAX + 1).pack(), None);
        assert_eq!(ActorId::unpack(-3), None);
        assert_eq!(ChildIdx::new(3, 2).pack(), Some((2 << 31) | 3));
        assert_eq!(ChildIdx::new(INDEX_HALF_MAX + 1, 0).pack(), None);
        assert_eq!(EndpointIdx::new(0, INDEX_HALF_MAX + 1).pack(), None);
        assert_eq!(ChildIdx::unpack(-1), None);
        assert_eq!(EndpointIdx::unpack(INDEX_MAX + 1), None);
        assert_eq!(
            ChildIdx::unpack(INDEX_MAX),
            Some(ChildIdx::new(INDEX_HALF_MAX, INDEX_HALF_MAX))
        );
        // Stale indices differ by generation only.
        assert_ne!(ChildIdx::new(7, 1), ChildIdx::new(7, 2));
        assert_eq!(PoolId::DEFAULT, PoolId(0));
        assert!(Deadline(5) < Deadline(6) && Pid(1) < Pid(2));
        assert_eq!(
            format!(
                "{:?} {:?} {:?} {:?}",
                CheckpointId(1),
                ServiceId(2),
                ActorId::new(3, 5),
                Pid(4)
            ),
            "CheckpointId(1) ServiceId(2) ActorId { slot: 3, generation: 5 } Pid(4)"
        );
    }

    #[test]
    fn pids_are_48_bits_and_fit_a_small_integer() {
        use crate::Oop;
        // ADR-018 A.1: a pid is below 2^48, so every layout slot holds it as a SmallInteger.
        assert_eq!(
            Pid::LIMIT,
            ObjectId::COUNTER_LIMIT,
            "the width of the object-ID counter"
        );
        let largest = Pid(Pid::LIMIT - 1);
        assert!(Oop::small_integer(largest.as_small()).is_some());
        assert_eq!(Pid::from_small(largest.as_small()), Some(largest));
        assert_eq!(Pid::from_small(0), Some(Pid(0)));
        assert_eq!(Pid::from_small(-1), None);
        assert_eq!(Pid::from_small(1 << 48), None, "never beyond the limit");
        assert_eq!(
            Pid(u64::from(u32::MAX) + 1).as_small(),
            1 << 32,
            "past 32 bits"
        );
    }

    #[test]
    fn attempt_ids_start_at_one_and_fit_an_orec() {
        // ADR-019 A.1: 0 is the ordinary writer's pseudo-attempt, 2^60 the orec payload.
        assert_eq!(AttemptId::FIRST, AttemptId(1));
        assert!(
            !AttemptId(0).is_valid(),
            "TxLocked(0) is the ordinary writer's"
        );
        assert!(AttemptId::FIRST.is_valid());
        assert!(AttemptId(AttemptId::LIMIT - 1).is_valid());
        assert!(!AttemptId(AttemptId::LIMIT).is_valid());
        assert!(
            AttemptId(2) > AttemptId::FIRST,
            "ages order transactions, the older first"
        );
    }

    #[test]
    fn object_ids_split_into_counter_and_reserved_bits() {
        let max = ObjectId::new(ObjectId::COUNTER_LIMIT - 1).unwrap();
        assert_eq!(
            (max.counter(), max.reserved(), max.raw()),
            (0xFFFF_FFFF_FFFF, 0, 0xFFFF_FFFF_FFFF)
        );
        assert_eq!(
            ObjectId::new(ObjectId::COUNTER_LIMIT),
            Err(InvalidObjectId(1 << 48))
        );
        assert_eq!(
            ObjectId::new(u64::MAX).unwrap_err().to_string(),
            "0xffffffffffffffff is not a 48-bit object-ID counter value"
        );
        let both = ObjectId::from_parts(0x1234_5678_9ABC, 0xBEEF).unwrap();
        assert_eq!(
            (both.counter(), both.reserved()),
            (0x1234_5678_9ABC, 0xBEEF)
        );
        assert_eq!(both.raw(), 0xBEEF_1234_5678_9ABC);
        assert_eq!(
            ObjectId::from_raw(both.raw()),
            both,
            "reserved bits survive verbatim"
        );
        assert_eq!(
            ObjectId::from_parts(1 << 48, 0),
            Err(InvalidObjectId(1 << 48))
        );
        assert_eq!(
            format!("{:?}", ObjectId::new(0x2a).unwrap()),
            "ObjectId(0x00000000002a)"
        );
        assert_eq!(
            format!("{both:?}"),
            "ObjectId(0x123456789abc, reserved 0xbeef)"
        );
    }
}
