//! Object IDs (§2.1, decision D5) and the small identifier newtypes shared by the runtime crates:
//! attempts and workers (ADR-006, ADR-001), the M2 scheduler and ledger ids of ADR-011 A.1
//! (`Pid`, `ChildIdx`, `EndpointIdx`, `PoolId`, `CheckpointId`, `ServiceId`, `Deadline`) and the
//! actor id of ADR-017 (`ActorId`: a slot and its generation, like the ledger's record indices).

use std::fmt;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttemptId(pub u64);

/// Identifies a worker: the owner of one allocation handle, one identity-hash stream and one
/// object-ID block (ADR-001). Never exposed to Smalltalk code (ADR-006 hook 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkerId(pub u32);

/// A logical process id (ADR-011 A.1): the index of the scheduler's `ProcessSlot`, stable for
/// the life of the process. Diagnostics may show it (§31); it never stands for a worker
/// (ADR-006 hook 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pid(pub u32);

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

/// A timer deadline in milliseconds on the executor's clock (ADR-011 B.3): the monotonic clock
/// in parallel mode, a virtual clock that jumps to the earliest deadline when nothing is
/// runnable in reference mode. Ordered so that the executor's timer heap pops the earliest.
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
        }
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
