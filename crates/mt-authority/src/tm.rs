//! The transactional-memory vocabulary of ADR-019 D (§3.3–3.4, §16.3, §16.7.1; ADR-006
//! "TL2-hybrid transactional memory"): the shared locations a mode's accesses name
//! ([`Location`]), what an attempt keeps of its shared reads and writes ([`ReadSet`],
//! [`RedoBuffer`]) and why an attempt must retry ([`Conflict`]).
//!
//! **Slice M5.0 declares the types** (ADR-019 A.5): no attempt exists yet and nothing records an
//! entry. WS-T2.1 builds TL2's bodies over `SharedStorage` cells — reads with the lazy clock and
//! the sample-first extension (D.3), the redo buffer (D.4), the commit with older wins (D.5) —
//! and WS-T2.2 over the striped orecs of region 0 and the inline orecs of `var` bindings (D.1,
//! D.7); WS-T1 drives them from the attempt (`mt_process::attempt::Attempt.reads` and `.redo`).
//! The containers keep their entries private so that their owner may change the representation
//! (an index for the redo buffer's lookups, D.4) without changing a caller.
//!
//! Every type here is plain data the collector reaches through its holder: an entry that names a
//! heap object holds its oop, traced with the attempt (ADR-019 M), and an entry of a stripe holds
//! the stripe's index, no oop (D.1). The redo buffer is keyed by `(identity hash, unit)` (M), never
//! by an address, so a collection rehashes nothing.

use mt_core::Oop;

/// A shared location (ADR-019 A.5, D.1): what `mode::AccessMode::read_shared` and
/// `write_shared` access, and what `write_owned` is told is about to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    /// Cell `index` (0-based) of a `SharedStorage`'s storage object
    /// (`mt_core::layout::shared_storage_object`), whose orec is inline beside its value.
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based (the corpus index less one).
        index: usize,
    },
    /// Unit `slot` of `object`: a pointer slot, or the 64-bit unit of a byte or word object that
    /// a byte or word access touches (D.1: byte and word objects stripe by their units; the unit
    /// of byte `i` is `i / 8`). A slot of a region-0 object, of a shared region's object or of a
    /// class object's `var` slot takes its orec from the stripe table; the `VALUE` of a `var`
    /// binding from the binding's own `OREC` (`mt_core::layout::global_binding`, D.1's
    /// fallback), which the slices that bring region 0 under its orecs tell apart (WS-T2.2).
    Slot {
        /// The object.
        object: Oop,
        /// The pointer slot or 64-bit unit.
        slot: usize,
    },
}

impl Location {
    /// The heap object the location belongs to: the storage object of a cell, the object of a
    /// slot.
    pub const fn object(self) -> Oop {
        match self {
            Location::Cell { storage, .. } => storage,
            Location::Slot { object, .. } => object,
        }
    }

    /// The location of byte `index` of a byte object: its 64-bit unit (D.1).
    pub const fn byte_unit(object: Oop, index: usize) -> Location {
        Location::Slot {
            object,
            slot: index / 8,
        }
    }

    /// Visits the oop the location holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Location::Cell { storage, .. } => visitor(storage),
            Location::Slot { object, .. } => visitor(object),
        }
    }
}

/// One shared read of an attempt (ADR-019 D.3 step 3): the orec it was validated against and the
/// version that orec carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadEntry {
    /// A `SharedStorage` cell: its inline orec (a root while recorded, ADR-019 M).
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based.
        index: u32,
        /// The version read (`Unlocked(version)`).
        version: u64,
    },
    /// A `var` binding's `VALUE`: the binding's inline `OREC` (D.1's fallback; a root while
    /// recorded).
    Binding {
        /// The binding object.
        binding: Oop,
        /// The version read.
        version: u64,
    },
    /// A striped location (D.1): the stripe's index in the session's `orecs::StripeTable` — no
    /// oop, so a stripe entry survives collections and is never traced.
    Stripe {
        /// The stripe index.
        stripe: u32,
        /// The version read.
        version: u64,
    },
}

impl ReadEntry {
    /// The version the entry recorded.
    pub const fn version(self) -> u64 {
        match self {
            ReadEntry::Cell { version, .. }
            | ReadEntry::Binding { version, .. }
            | ReadEntry::Stripe { version, .. } => version,
        }
    }

    /// Visits the oop the entry holds, if any (a stripe holds none).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            ReadEntry::Cell { storage, .. } => visitor(storage),
            ReadEntry::Binding { binding, .. } => visitor(binding),
            ReadEntry::Stripe { .. } => {}
        }
    }
}

/// How many entries of each kind a [`ReadSet`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of `var` bindings.
    pub bindings: usize,
    /// Entries of stripes.
    pub stripes: usize,
}

/// The shared reads of an attempt (ADR-019 D.3): every entry was valid at the attempt's read
/// version `rv`, so the set describes one state, the state at the last sample (§16.3,
/// §16.7.2). Owner-only reads take no entry (§3.4.1). WS-T2.1 records and revalidates entries;
/// a commit and a rollback empty the set (M: "proportional to live obligations").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadSet {
    entries: Vec<ReadEntry>,
}

impl ReadSet {
    /// An empty read set.
    pub const fn new() -> ReadSet {
        ReadSet {
            entries: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the set is empty (a read-only attempt with no shared read).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in recording order.
    pub fn entries(&self) -> &[ReadEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> ReadCounts {
        let mut counts = ReadCounts::default();
        for entry in &self.entries {
            match entry {
                ReadEntry::Cell { .. } => counts.cells += 1,
                ReadEntry::Binding { .. } => counts.bindings += 1,
                ReadEntry::Stripe { .. } => counts.stripes += 1,
            }
        }
        counts
    }

    /// Empties the set, keeping its capacity (a commit, a rollback; allocation-free).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Visits every oop the entries hold.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }
}

/// One buffered shared write of an attempt (ADR-019 D.4): the location and the value its commit
/// writes back. Both are roots while buffered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RedoEntry {
    /// The location written.
    pub location: Location,
    /// The value, validated for repeated sharing when it was buffered.
    pub value: Oop,
}

impl RedoEntry {
    /// Visits the oops the entry holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.location.trace(visitor);
        visitor(&mut self.value);
    }
}

/// How many entries of each kind a [`RedoBuffer`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RedoCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of slots (region-0 objects, `var` bindings, shared regions' objects).
    pub slots: usize,
}

/// The shared writes of an attempt (ADR-019 D.4): no orec is touched before commit, and a later
/// read in the attempt answers the buffered value (D.3 step 1). Keyed by `(identity hash, unit)`
/// (M) by its owner, WS-T2.1; a commit writes the entries back under their locked orecs (D.5) and
/// a rollback drops them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RedoBuffer {
    entries: Vec<RedoEntry>,
}

impl RedoBuffer {
    /// An empty buffer.
    pub const fn new() -> RedoBuffer {
        RedoBuffer {
            entries: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the buffer is empty: the attempt commits at its last `rv` sample, without a lock
    /// or a clock tick (D.5).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in buffering order.
    pub fn entries(&self) -> &[RedoEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> RedoCounts {
        let mut counts = RedoCounts::default();
        for entry in &self.entries {
            match entry.location {
                Location::Cell { .. } => counts.cells += 1,
                Location::Slot { .. } => counts.slots += 1,
            }
        }
        counts
    }

    /// Empties the buffer, keeping its capacity (a commit, a rollback; allocation-free).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Visits every oop the entries hold.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }
}

/// Why a transactional access or a commit cannot go on and the attempt must retry (ADR-019 B.6):
/// internal conflict recovery, never an application exception, cancellation or callback (§16.5,
/// §4.16.6; F-34.3-090). Plain data; the retry transition is `Interpreter::retry_attempt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Conflict {
    /// A read could not be made consistent (D.3 step 4): the read set failed its revalidation,
    /// or the location changed between the sample and the recheck.
    ReadInvalidated,
    /// The commit met an orec an older transaction's commit holds, released what it locked and
    /// gives way (B.9: no commit waits for a younger one, so no cycle forms).
    OlderHolder,
    /// The commit's validation failed (D.5 step 3): a read-set entry no longer carries its
    /// version.
    ValidationFailed,
    /// Authority changed under the attempt (D.5 step 1; §4.15.6): a `Granted` orec, or a live
    /// grant that now suspends a write.
    AuthorityChanged,
    /// The code-modification epoch changed (B.10): the attempt reruns under the new code.
    CodeChanged,
}

impl Conflict {
    /// A short description for diagnostics (`RuntimeDiagnostics attempts`, N).
    pub const fn describe(self) -> &'static str {
        match self {
            Conflict::ReadInvalidated => "a shared read could not be made consistent",
            Conflict::OlderHolder => "an older transaction's commit holds a location",
            Conflict::ValidationFailed => "the commit's validation failed",
            Conflict::AuthorityChanged => "authority changed under the attempt",
            Conflict::CodeChanged => "code was modified while the attempt ran",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    #[test]
    fn locations_name_their_object_and_trace_it() {
        let mut cell = Location::Cell {
            storage: int(1),
            index: 3,
        };
        let mut slot = Location::Slot {
            object: int(2),
            slot: 0,
        };
        assert_eq!((cell.object(), slot.object()), (int(1), int(2)));
        assert_eq!(
            Location::byte_unit(int(5), 17),
            Location::Slot {
                object: int(5),
                slot: 2
            },
            "byte 17 lies in unit 2"
        );
        let mut seen = Vec::new();
        cell.trace(&mut |o| seen.push(*o));
        slot.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(1), int(2)]);
    }

    #[test]
    fn the_logs_start_empty_and_stripe_entries_hold_no_oop() {
        // ADR-019 M: read-set entries of cells and bindings are roots, a stripe's is not.
        let mut reads = ReadSet::new();
        assert!(reads.is_empty() && reads.entries().is_empty());
        assert_eq!(reads.counts(), ReadCounts::default());
        let mut visited = 0;
        reads.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entries = [
            ReadEntry::Cell {
                storage: int(1),
                index: 0,
                version: 4,
            },
            ReadEntry::Binding {
                binding: int(2),
                version: 5,
            },
            ReadEntry::Stripe {
                stripe: 7,
                version: 6,
            },
        ];
        assert_eq!(entries.map(ReadEntry::version), [4, 5, 6]);
        let mut oops = 0;
        for entry in &mut entries {
            entry.trace(&mut |_| oops += 1);
        }
        assert_eq!(oops, 2, "the stripe holds none");
        let mut redo = RedoBuffer::new();
        assert!(redo.is_empty() && redo.entries().is_empty());
        assert_eq!(redo.counts(), RedoCounts::default());
        redo.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entry = RedoEntry {
            location: Location::Cell {
                storage: int(3),
                index: 1,
            },
            value: int(9),
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), int(9)], "the storage and the value");
        reads.clear();
        redo.clear();
        assert_eq!((reads.len(), redo.len()), (0, 0));
    }

    #[test]
    fn conflicts_are_distinct_and_described() {
        let all = [
            Conflict::ReadInvalidated,
            Conflict::OlderHolder,
            Conflict::ValidationFailed,
            Conflict::AuthorityChanged,
            Conflict::CodeChanged,
        ];
        for (i, c) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|d| d != c));
            assert!(!c.describe().is_empty());
        }
    }
}
