//! **The roots' records** (ADR-034 A.5, A.9, E.4; slice WS-RC0; spec §29): what makes a
//! compaction's two visits of the roots checkable.
//!
//! A sliding compaction visits every root twice in its stop ([`Visit::Mark`], then
//! [`Visit::Rewrite`]; [`Roots`]' contract). Each visit records the oops it is handed, in order
//! ([`RootRecord`]): the mark visit's visitor writes nothing back, so the oops it was handed are the
//! ones it left; the rewrite visit records each oop before it maps it, once. A sound holder hands
//! the same oops in the same order both times, so **the two records are equal**; a location
//! skipped, repeated or added in either visit makes them differ — a repeat in the second visit
//! hands its mapped value the second time —, and so does a holder whose locations depend on what
//! the first visit did, such as one that rebuilt a table keyed by oops in the mark visit and
//! iterates it in another order. A location is known by its place in the order, not by its
//! address: some holders hand a temporary (`mt_interp`'s `World`).
//!
//! **Every build** keeps each visit's count and an order-sensitive digest, and a compaction aborts
//! on a difference (A.9: from its first cleared slot on, the heap is neither the old one nor the
//! new). **The test builds** ([`TEST_BUILD`]: the unit tests and the never-shipped feature
//! `heap-verify`) keep the whole records, name the first difference, and run **a third,
//! read-only visit** ([`Visit::Read`]) after the rewrite, whose oops must equal the rewrite's
//! mapping of the first record, element by element: a holder that dropped what the rewrite wrote —
//! a `World` that skipped its rebuild — is found there (the re-check's N2).
//!
//! [`check_visits`] runs the three visits over one holder, outside any heap, for the holder's own
//! crate's tests: every implementor of [`Roots`] can be checked against A.5's contract where it
//! lives.

use mt_core::Oop;

use crate::gc::{Roots, Visit};
use crate::ids::mix64;
use crate::{ephemeron, weak};

/// Whether this is a test build of the heap (ADR-034 A.5, E.4): the unit tests and the
/// never-shipped feature `heap-verify`, which keep the roots' whole records, run the third,
/// read-only visit of every compaction and the heap verifier after every collection.
pub const TEST_BUILD: bool = cfg!(any(test, feature = "heap-verify"));

/// The oops one visit of the roots was handed, in order (ADR-034 A.5, A.9): their count and an
/// order-sensitive digest in every build, and the oops themselves where the record is whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootRecord {
    count: u64,
    digest: u64,
    oops: Option<Vec<Oop>>,
}

impl RootRecord {
    /// An empty record, keeping the oops themselves when `whole` (the test builds).
    pub fn new(whole: bool) -> RootRecord {
        RootRecord {
            count: 0,
            digest: 0,
            oops: whole.then(Vec::new),
        }
    }

    /// Notes the next oop the visit was handed.
    #[inline]
    pub fn note(&mut self, oop: Oop) {
        // Order-sensitive: each oop is mixed into the digest so far, never added to it.
        self.digest = mix64(self.digest.rotate_left(23) ^ oop.raw());
        self.count += 1;
        if let Some(oops) = &mut self.oops {
            oops.push(oop);
        }
    }

    /// How many oops the visit was handed.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The order-sensitive digest of the oops the visit was handed.
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// The oops the visit was handed, in order, where the record is whole.
    pub fn oops(&self) -> Option<&[Oop]> {
        self.oops.as_deref()
    }

    /// Where `other`, a later visit's record of the same stop, differs from this one, or `None`
    /// when they are equal: with both records whole the first position at which they differ;
    /// otherwise the counts, or the digests where the counts agree.
    pub fn compare(&self, other: &RootRecord) -> Option<RecordDifference> {
        match (&self.oops, &other.oops) {
            (Some(a), Some(b)) => {
                let at = a.iter().zip(b).position(|(x, y)| x != y);
                match at {
                    Some(at) => Some(RecordDifference::At {
                        at: at as u64,
                        expected: a[at],
                        found: b[at],
                        counts: (self.count, other.count),
                    }),
                    None if a.len() != b.len() => Some(RecordDifference::Count {
                        expected: self.count,
                        found: other.count,
                        next: a.get(b.len()).or_else(|| b.get(a.len())).copied(),
                    }),
                    None => None,
                }
            }
            _ if self.count != other.count => Some(RecordDifference::Count {
                expected: self.count,
                found: other.count,
                next: None,
            }),
            _ if self.digest != other.digest => {
                Some(RecordDifference::Digest { count: self.count })
            }
            _ => None,
        }
    }
}

/// Where two visits' records of one stop differ (ADR-034 A.5; [`RootRecord::compare`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordDifference {
    /// The whole records differ first at oop number `at` (from 0): the earlier visit was handed
    /// `expected` there, the later one `found`; `counts` are the two visits' counts.
    At {
        /// The position of the first difference, from 0.
        at: u64,
        /// What the earlier visit was handed there (for the third visit: the rewrite's mapping of
        /// it).
        expected: Oop,
        /// What the later visit was handed there.
        found: Oop,
        /// The two visits' counts.
        counts: (u64, u64),
    },
    /// The visits were handed `expected` and `found` oops, equal up to the shorter's end; `next`
    /// is the longer record's first oop past it, where the records are whole.
    Count {
        /// The earlier visit's count.
        expected: u64,
        /// The later visit's count.
        found: u64,
        /// The longer record's first oop past the shorter's end, where the records are whole.
        next: Option<Oop>,
    },
    /// The counts agree (`count`) and the order-sensitive digests do not: some oop differs, or
    /// two are swapped (a build that keeps no whole records cannot say which).
    Digest {
        /// The count both visits agree on.
        count: u64,
    },
}

impl std::fmt::Display for RecordDifference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecordDifference::At {
                at,
                expected,
                found,
                counts: (a, b),
            } => write!(
                f,
                "the oop at position {at} differs: {expected:?} expected, {found:?} found ({a} and \
                 {b} oops)"
            ),
            RecordDifference::Count {
                expected,
                found,
                next: Some(next),
            } => write!(
                f,
                "{expected} oops expected, {found} found, equal up to the shorter's end; the \
                 longer's next is {next:?}"
            ),
            RecordDifference::Count {
                expected, found, ..
            } => write!(f, "{expected} oops expected, {found} found"),
            RecordDifference::Digest { count } => {
                write!(f, "{count} oops each, their order-sensitive digests differ")
            }
        }
    }
}

/// The records of one holder's three visits ([`check_visits`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitRecords {
    /// The mark visit's record: the oops it was handed (and left).
    pub mark: RootRecord,
    /// The rewrite visit's record: the oops it was handed, before it mapped them.
    pub rewrite: RootRecord,
    /// What the rewrite visit wrote back, in order: its mapping of the oops it was handed.
    pub mapped: RootRecord,
    /// The read-only third visit's record.
    pub read: RootRecord,
}

/// Which of a holder's visits broke ADR-034 A.5's contract ([`check_visits`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitsDiffer {
    /// The rewrite visit was handed other oops than the mark visit: a location skipped, repeated
    /// or added, or one that depends on what the mark visit did.
    Rewrite(RecordDifference),
    /// The third visit was handed other oops than the rewrite's mapping of the first visit's: a
    /// holder that dropped what the rewrite wrote, or rebuilt a table in another order.
    Read(RecordDifference),
}

impl std::fmt::Display for VisitsDiffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VisitsDiffer::Rewrite(d) => write!(
                f,
                "the roots' records differ between the mark and the rewrite visit (ADR-034 A.5): \
                 {d}"
            ),
            VisitsDiffer::Read(d) => write!(
                f,
                "the third visit differs from the rewrite's mapping of the first (ADR-034 A.5): \
                 {d}"
            ),
        }
    }
}

impl std::error::Error for VisitsDiffer {}

/// Runs a compaction's three visits of the roots over one holder, outside any heap (ADR-034 A.5;
/// slice WS-RC0), for the holder's own crate's tests: the mark visit, whose visitor writes nothing
/// back; the rewrite visit, whose visitor maps each oop it is handed by `map` (references and
/// immediates alike: `map` decides); and the read-only third visit — each with the weak policy's
/// reports and the ephemeron roots' naming open on this thread, as a collection's leader opens
/// them, and what was reported and named dropped. Answers the three records when the rewrite
/// visit was handed what the mark visit was and the third visit the rewrite's mapping of it,
/// element by element; otherwise which visit broke the contract, and where.
///
/// `map` should be injective over the oops the holder hands, and should change them, so that a
/// skipped rebuild or a second mapping shows (`|o| Oop::from_raw(o.raw() + 8)` over references,
/// for instance). The holder's oops are mapped once afterwards, as a collection's would be.
pub fn check_visits(
    holder: &mut dyn Roots,
    map: &mut dyn FnMut(Oop) -> Oop,
) -> Result<VisitRecords, VisitsDiffer> {
    /// One visit with the contexts of a collection's root tracing open, what they collected
    /// dropped.
    fn visit(holder: &mut dyn Roots, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        weak::begin_reports();
        ephemeron::begin_naming();
        holder.trace(visit, visitor);
        let _ = weak::end_reports();
        let _ = ephemeron::end_naming();
    }
    let mut mark = RootRecord::new(true);
    visit(holder, Visit::Mark, &mut |o| mark.note(*o));
    let mut rewrite = RootRecord::new(true);
    let mut mapped = RootRecord::new(true);
    visit(holder, Visit::Rewrite, &mut |o| {
        rewrite.note(*o);
        *o = map(*o);
        mapped.note(*o);
    });
    if let Some(d) = mark.compare(&rewrite) {
        return Err(VisitsDiffer::Rewrite(d));
    }
    let mut read = RootRecord::new(true);
    visit(holder, Visit::Read, &mut |o| read.note(*o));
    if let Some(d) = mapped.compare(&read) {
        return Err(VisitsDiffer::Read(d));
    }
    Ok(VisitRecords {
        mark,
        rewrite,
        mapped,
        read,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn reference(k: u64) -> Oop {
        Oop::from_address(0x1_0000 + 8 * k)
    }

    /// Moves every reference up by a word: injective, and never the identity.
    fn bump(o: Oop) -> Oop {
        if o.is_reference() {
            Oop::from_address(o.raw() + 8)
        } else {
            o
        }
    }

    #[test]
    fn a_record_is_order_sensitive_and_names_the_first_difference() {
        // ADR-034 A.5, A.9: the count and the digest in every build, the whole list where kept.
        let record = |oops: &[Oop], whole| {
            let mut r = RootRecord::new(whole);
            oops.iter().for_each(|&o| r.note(o));
            r
        };
        let (a, b, c) = (reference(1), reference(2), int(3));
        assert_eq!(
            record(&[a, b, c], false).compare(&record(&[a, b, c], false)),
            None
        );
        assert_eq!(
            record(&[a, b, c], false).compare(&record(&[b, a, c], false)),
            Some(RecordDifference::Digest { count: 3 }),
            "a swap changes the digest"
        );
        assert_eq!(
            record(&[a, b, c], false).compare(&record(&[a, b], false)),
            Some(RecordDifference::Count {
                expected: 3,
                found: 2,
                next: None
            })
        );
        assert_eq!(
            record(&[a, b, c], true).compare(&record(&[a, c, b], true)),
            Some(RecordDifference::At {
                at: 1,
                expected: b,
                found: c,
                counts: (3, 3)
            })
        );
        assert_eq!(
            record(&[a, b], true).compare(&record(&[a, b, c], true)),
            Some(RecordDifference::Count {
                expected: 2,
                found: 3,
                next: Some(c)
            })
        );
        let whole = record(&[a, b, c], true);
        assert_eq!(whole.oops(), Some(&[a, b, c][..]));
        assert_eq!(whole.count(), 3);
        assert_eq!(whole.digest(), record(&[a, b, c], false).digest());
    }

    /// A holder of plain fields and a table keyed by oops, rebuilt as `rebuild` says: in the
    /// rewrite visit (sound), in every visit, or never.
    struct Keyed {
        plain: Vec<Oop>,
        order: Vec<u64>,
        lens: HashMap<u64, u32>,
        rebuild: Rebuild,
        skip_in_rewrite: bool,
        twice_in_rewrite: bool,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Rebuild {
        WhereRewriting,
        Never,
        /// In every visit, from a hash table, whose iteration order need not survive the rebuild.
        EveryVisitFromTheTable,
    }

    impl Roots for Keyed {
        fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            for (k, o) in self.plain.iter_mut().enumerate() {
                if visit == Visit::Rewrite && self.skip_in_rewrite && k == 2 {
                    continue;
                }
                visitor(o);
                if visit == Visit::Rewrite && self.twice_in_rewrite && k == 2 {
                    visitor(o);
                }
            }
            let rebuild = match self.rebuild {
                Rebuild::WhereRewriting => visit.rewrites(),
                Rebuild::Never => false,
                Rebuild::EveryVisitFromTheTable => true,
            };
            if self.rebuild == Rebuild::EveryVisitFromTheTable {
                // As `World` did before slice WS-RC0: drained in the table's order, rebuilt.
                let moved: Vec<(u64, u32)> = self
                    .lens
                    .drain()
                    .map(|(raw, len)| {
                        let mut o = Oop::from_raw(raw);
                        visitor(&mut o);
                        (o.raw(), len)
                    })
                    .collect();
                self.lens.extend(moved);
                return;
            }
            let mut lens = HashMap::new();
            for key in &mut self.order {
                let mut o = Oop::from_raw(*key);
                visitor(&mut o);
                if rebuild {
                    lens.insert(o.raw(), self.lens[key]);
                    *key = o.raw();
                }
            }
            if rebuild {
                self.lens = lens;
            }
        }
    }

    fn keyed(rebuild: Rebuild) -> Keyed {
        let order: Vec<u64> = (10..74).map(|k| reference(k).raw()).collect();
        Keyed {
            plain: vec![reference(1), int(7), reference(2), Oop::NULL],
            lens: order.iter().map(|&k| (k, k as u32 % 13)).collect(),
            order,
            rebuild,
            skip_in_rewrite: false,
            twice_in_rewrite: false,
        }
    }

    #[test]
    fn a_sound_holder_passes_the_three_visits() {
        // ADR-034 A.5: the same oops in the same order in the mark and the rewrite visit, and the
        // rewrite's mapping of them in the third; the table rebuilt in the rewrite visit alone,
        // its order kept.
        let mut holder = keyed(Rebuild::WhereRewriting);
        let records = check_visits(&mut holder, &mut bump).expect("a sound holder");
        assert_eq!(records.mark.count(), 4 + 64);
        assert_eq!(records.mark, records.rewrite);
        assert_eq!(records.mapped.oops(), records.read.oops());
        assert_eq!(holder.plain[0], bump(reference(1)), "written back once");
        assert!(holder.lens.contains_key(&bump(reference(10)).raw()));
    }

    #[test]
    fn a_holder_that_breaks_the_contract_is_named() {
        // ADR-034 E.4's seeded defects at the level of one holder: a root skipped in the rewrite
        // visit, one rewritten twice, a table rebuilt in every visit from a hash table, a rebuild
        // skipped in the rewrite visit.
        let mut skipped = keyed(Rebuild::WhereRewriting);
        skipped.skip_in_rewrite = true;
        assert!(matches!(
            check_visits(&mut skipped, &mut bump),
            Err(VisitsDiffer::Rewrite(RecordDifference::At { at: 2, .. }))
        ));
        let mut twice = keyed(Rebuild::WhereRewriting);
        twice.twice_in_rewrite = true;
        match check_visits(&mut twice, &mut bump) {
            Err(VisitsDiffer::Rewrite(RecordDifference::At { at: 3, found, .. })) => {
                assert_eq!(
                    found,
                    bump(reference(2)),
                    "the repeat hands its mapped value"
                )
            }
            other => panic!("a root rewritten twice: {other:?}"),
        }
        let mut no_rebuild = keyed(Rebuild::Never);
        let err = check_visits(&mut no_rebuild, &mut bump).unwrap_err();
        assert!(
            matches!(err, VisitsDiffer::Read(RecordDifference::At { at: 4, .. })),
            "the third visit finds the dropped rebuild: {err}"
        );
        // A hash table rebuilt in every visit, from other keys: its order need not survive, and
        // with 64 keys it does not.
        let mut hashed = keyed(Rebuild::EveryVisitFromTheTable);
        let err = check_visits(&mut hashed, &mut bump).unwrap_err();
        assert!(
            matches!(err, VisitsDiffer::Rewrite(_) | VisitsDiffer::Read(_)),
            "{err}"
        );
    }
}
