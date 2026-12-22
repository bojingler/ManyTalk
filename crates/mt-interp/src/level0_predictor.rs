//! Level 0's predictor (ADR-022 H.2; ADR-028 J.4; slices WS-L1.1, WS-L1.2, WS-L1.5 and, since
//! slice WS-L2.3, its own module): what a worker remembers of the candidate sends its
//! continuations made, so that a send whose attempts do not pay runs inline (§26.3's suppression,
//! §27.5's "disable unsuccessful speculation"). The interpreter's side — candidacy, the lessons,
//! the method cache's summary byte that follows a method's record — is [`crate::level0`]'s.
//!
//! # Three tables (ADR-028 J.4)
//!
//! - **The method records** ([`Predictor`]'s two-way sets, [`PREDICTOR_ENTRIES`] records, set by
//!   the class index and the selector, as slice WS-L1.1 built them): per callee, its static
//!   summary and M8's lessons — a drop of any cause, a refusal of the operands, a run of
//!   zero-overlap observations —, which the method cache's byte follows (the method-level answer
//!   and the send's fast path). Since slice WS-L2.3 a record is keyed by the callee's identity
//!   hash, not by the code epoch (J.4 item 3): a recompiled method is a new object and starts
//!   afresh, while an unchanged one keeps its lesson across other methods' modifications. A way
//!   whose class and selector name another method holds a method that changed, and is free.
//!   Since slice WS-K69 every method that may be a candidate gets a record at its classification
//!   or candidacy (ADR-029 K row 6's replacement rule): a full set gives it the way of a record
//!   not used since the set's last eviction, else of the record that keeps least that nothing
//!   else keeps (`PredictorRecord::eviction_order`), and the evicted record's lesson goes to the
//!   shared table, so that a method is suppressed by its own lessons alone, never by other
//!   methods' lessons that share its set — until then it was no candidate on the worker, which
//!   made candidacy depend on the class table's size (the class index is half of the set's
//!   hash). A method that may never be a candidate, a method whose shared lesson lasts and a
//!   worker that only observes an outcome take a free way only.
//! - **The site records** (`SiteRecord`, [`PREDICTOR_SITES`], two-way sets indexed by the site
//!   as well: the callee, the issuing code's identity hash and the send's `pc`; J.4 item 1): the
//!   lessons of one issuing site — since slice WS-L2.3 the recovery lessons of broader Level 0
//!   (J.4 item 2). A site's lesson suppresses that site through its record and leaves the byte
//!   alone, so the method's other sites still speculate; the method's record carries a bit,
//!   `sites`, that one of its sites has a lesson, and only then does a candidacy look the site up
//!   — one bit test of the record the candidacy reads already, then one set's compare, never a
//!   cost per send. The site records are allocated at the worker's first site lesson.
//! - **The shared table** ([`SharedLessons`], in the session's `World`; J.4 item 3, C9.1's
//!   `prd2`): one word per key — a hash of the method record's key or of the site's — holding the
//!   back-off exponent, whether the suppression lasts, for a method whether a site of it has a
//!   lesson and, since slice WS-K69, the zero-overlap run its record had where it was published
//!   last. A worker publishes a record's lesson when a lesson changes its exponent, lasting bit
//!   or sites' bit, when the record is evicted, and when it learns of a method it keeps no
//!   record of; it merges the word into its own record when it classifies the method (the
//!   method cache's fill, off the send's path) and before each lesson, so the workers learn
//!   together: a lesson taught on one worker reaches the others at their next classification.
//!   The run is merged into a record just placed only: a record found keeps its own.
//!
//! # The predictor is advice (the integrator's ruling 4 on slice WS-L2.3)
//!
//! Nothing the predictor says changes an outcome: a suppressed send runs inline — ordinary
//! execution —, and a send it lets through is an attempt the guards, the acceptance's validation
//! and the chain's release keep sound (ADR-022 B.2, C.5; ADR-028 D.3). So the shared table is
//! lock-free and lossy: a word another key's lesson overwrites (an index collision), a merge a
//! concurrent publication races past (a bounded compare-and-swap that gives up), or a word
//! cleared by a reset loses a lesson — a send then tried again, a missed suppression; a word is
//! read only under its own key's tag and the reader's generation, so a lesson never reaches
//! another key or survives a reset it raced with. A race can lose or delay a lesson, never make
//! one up (`a_race_on_the_shared_table_only_loses_or_delays_a_lesson`).
//!
//! # The reset (ADR-028 R.1)
//!
//! `RuntimeDiagnostics resetLevelZeroPredictor` (`level0ResetPredictor`) moves the shared
//! table's generation ([`SharedLessons::forget`]); the calling worker forgets its
//! records and its method cache's summary bytes at once, every other worker at its next quantum
//! under Level 0 (`Interpreter::run_level0` compares its predictor's generation with the table's:
//! one relaxed load per quantum, with the flag on only). The test runner calls it before each
//! test's seed (`manytalk test` under either form of the flag) and `Level0Case >>
//! forgetPredictions` at the start of `Conformance-LevelZero`'s mechanism tests, so that no test
//! or seed inherits an earlier one's lesson (C9.1's row 3).
//!
//! Since slice WS-K82 the reset costs the same at every size: a worker's records and site
//! records carry its predictor's stamp (`Predictor::forget` moves it, and a record of another
//! stamp is an empty way), and the shared table's words carry the generation, 15 bits of it, so
//! the table is emptied only once every [`LESSON_CLEAR_PERIOD`] resets; a worker whose
//! generation is that far behind neither reads nor publishes. Only the method cache's summary
//! bytes, one a slot — two a set, 4 096 for today's image and at most 32 768 at the default size
//! (ADR-039 C.2) —, are cleared at each reset.
//!
//! # Sizes (slice WS-K82; the size audit's F3 to F5)
//!
//! The three tables are sized from the image's methods when the session opens
//! ([`Level0Sizes::for_methods`], from [`image_methods`] in `Interpreter::new`): a record and a
//! site record per four methods, rounded up to a power of two, at least [`PREDICTOR_ENTRIES`] and
//! [`PREDICTOR_SITES`] (the sizes until the slice) and at most [`PREDICTOR_RECORDS_MAX`]; a
//! shared word per method, rounded up, at least [`LESSON_ENTRIES`] and at most
//! [`LESSON_ENTRIES_MAX`], in sets of [`LESSON_WAYS`] where it was direct-mapped. The same image
//! gives the same sizes, so a seed's trace stays the same run after run; it may move with the
//! image's size, as the sets the keys fall into do. Today's image (9 884 methods) has 4 096
//! records and 16 384 shared words; 150 000 methods 65 536 and 262 144; 300 000 methods 131 072
//! and 524 288.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::layout::{class_object, method_dictionary};
use mt_heap::Heap;

use crate::level0::{LEVEL0_DROP_BACKOFF_MAX, PREDICTOR_ENTRIES, PREDICTOR_WAYS};
use crate::runtime::{rt_int, rt_slot};

/// The site records of a worker's predictor at the least (ADR-028 J.4 item 1; slice WS-L2.3, a
/// stream default; since slice WS-K82 the floor of [`Level0Sizes::sites`], which follows the
/// image): [`PREDICTOR_WAYS`] per set, the set chosen by the callee, the issuing code and the
/// `pc`, so that a method's sites do not share their ways with each other or with the method's
/// own record. Allocated at the worker's first site lesson.
pub const PREDICTOR_SITES: usize = 1024;

/// The most records, and site records, of a worker's predictor (slice WS-K82): 6 MiB of records
/// and 5 MiB of site records a worker, reached from 524 289 methods on.
pub const PREDICTOR_RECORDS_MAX: usize = 1 << 18;

/// The words of the table the workers share at the least (ADR-028 J.4 item 3; slice WS-L2.3, a
/// stream default; since slice WS-K82 the floor of [`Level0Sizes::lessons`], which follows the
/// image): one per key, in sets of [`LESSON_WAYS`] chosen by the key's hash — 32 KiB per session
/// at this size.
pub const LESSON_ENTRIES: usize = 4096;

/// The most words of the shared table (slice WS-K82): 8 MiB per session.
pub const LESSON_ENTRIES_MAX: usize = 1 << 20;

/// The shared table's associativity (slice WS-K82; the size audit's F5): two words per set, so
/// that a key's lesson is lost only to two others of its set, the weaker of the two going.
pub const LESSON_WAYS: usize = 2;

/// How many resets of the shared table pass between two clears of its words (slice WS-K82): half
/// the generations a word's 15 bits tell apart, so that a word written under one generation is
/// cleared before its stamp comes round again.
pub const LESSON_CLEAR_PERIOD: u64 = 1 << 14;

/// The sizes of Level 0's predictor tables for an image (slice WS-K82; the size audit's F3 to
/// F5): the records and the site records of each worker's predictor and the words of the table
/// the workers share, each a power of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level0Sizes {
    /// A worker's method records ([`Predictor`]).
    pub records: usize,
    /// A worker's site records, allocated at its first site lesson.
    pub sites: usize,
    /// The shared table's words ([`SharedLessons`]).
    pub lessons: usize,
}

impl Level0Sizes {
    /// The sizes until slice WS-K82, the floor of every image's: [`PREDICTOR_ENTRIES`],
    /// [`PREDICTOR_SITES`] and [`LESSON_ENTRIES`].
    pub const FLOOR: Level0Sizes = Level0Sizes {
        records: PREDICTOR_ENTRIES,
        sites: PREDICTOR_SITES,
        lessons: LESSON_ENTRIES,
    };

    /// The sizes for an image of `methods` methods: a record and a site record per four methods
    /// and a shared word per method, each rounded up to a power of two, between the floor
    /// ([`Level0Sizes::FLOOR`]) and [`PREDICTOR_RECORDS_MAX`] or [`LESSON_ENTRIES_MAX`].
    pub fn for_methods(methods: usize) -> Level0Sizes {
        let rounded = methods
            .max(1)
            .checked_next_power_of_two()
            .unwrap_or(LESSON_ENTRIES_MAX);
        let records = |floor: usize| (rounded / 4).clamp(floor, PREDICTOR_RECORDS_MAX);
        Level0Sizes {
            records: records(PREDICTOR_ENTRIES),
            sites: records(PREDICTOR_SITES),
            lessons: rounded.clamp(LESSON_ENTRIES, LESSON_ENTRIES_MAX),
        }
    }
}

/// The image's methods (slice WS-K82): the method dictionaries' sizes of every class and
/// metaclass of the class table, as `mt_boot::ImageView::method_count` counts them — one read of
/// two slots per class, at the session's start.
pub fn image_methods(heap: &Heap) -> usize {
    heap.classes()
        .iter()
        .filter_map(|(_, record)| {
            let dictionary = rt_slot(heap, record.class_object, class_object::METHOD_DICTIONARY);
            rt_int(heap, dictionary.ok()?, method_dictionary::SIZE).ok()
        })
        .map(|size| usize::try_from(size).unwrap_or(0))
        .sum()
}

/// How many times a publication retries its compare-and-swap before it gives the lesson up (the
/// table is advice: a lesson lost to a race is learnt again).
const TEACH_TRIES: usize = 4;

/// One record of a worker's predictor (ADR-022 B.1, H.2; ADR-028 J.4): the callee's static
/// summary, computed at its first consideration on this worker, and its history — consecutive
/// zero-overlap observations, the back-off exponent and the candidacies still suppressed —, and
/// since slice WS-L2.3 whether one of its sites has a lesson (`sites`). Keyed by the class
/// index and the selector's and the callee's identity hashes (definitive at allocation, §2.2, so
/// the record survives a collection, which the method cache does not); since slice WS-L2.3 no
/// longer by the code epoch (J.4 item 3). No oop: nothing to trace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PredictorRecord {
    /// The stamp of the predictor that placed the record (slice WS-K82; until then a `valid`
    /// flag): a record is live while it is its predictor's stamp ([`Predictor::is_live`]), so the
    /// reset forgets every record by moving the stamp. 0, a record of no table, is no stamp.
    pub(crate) stamp: u16,
    pub(crate) class: u32,
    pub(crate) selector: u32,
    pub(crate) method: u32,
    pub(crate) summary: u16,
    pub(crate) zero: u8,
    pub(crate) k: u8,
    pub(crate) skip: u16,
    pub(crate) forever: bool,
    /// One of the method's sites has a lesson, on this worker or in the shared table (ADR-028
    /// J.4 item 1): a candidacy of it looks its site up.
    pub(crate) sites: bool,
    /// Used since its set's last eviction (slice WS-K69's second chance): placed, or found by a
    /// classification, a candidacy, a countdown or a lesson. An eviction clears it on the set's
    /// other way, so that a record no send has used since — a method no longer sent, its
    /// countdown frozen — goes before a live one ([`Predictor::place_evicting`]).
    pub(crate) used: bool,
}

impl PredictorRecord {
    /// A fresh record of `method` sent as `selector` to class index `class`, with its `summary`
    /// and no history, used — of no table yet (stamp 0): a placement stamps it.
    pub(crate) fn fresh(class: u32, selector: u32, method: u32, summary: u16) -> PredictorRecord {
        PredictorRecord {
            class,
            selector,
            method,
            summary,
            used: true,
            ..PredictorRecord::default()
        }
    }

    /// Whether the record, live under the predictor's `stamp`, is the one of the method whose
    /// identity hash is `method`, sent to class index `class` (slice WS-K69: a countdown's check
    /// that its slot's record is still its method's). The selector is not compared, so that the
    /// suppressed send computes one identity hash: two methods of one class whose identity hashes
    /// are equal and whose sends meet in one set are taken for each other — a countdown of the
    /// wrong record, advice that errs.
    pub(crate) fn is_for(&self, stamp: u16, class: u32, method: u32) -> bool {
        self.stamp == stamp && self.class == class && self.method == method
    }

    /// Whether the record has a history the predictor must keep (H.2): a suppression — counting
    /// down or for ever —, a back-off exponent or zero-overlap run that the next lesson builds
    /// on, or a site's lesson its bit points to. A record without one may give its way to
    /// another method.
    pub(crate) fn has_history(&self) -> bool {
        self.forever || self.k != 0 || self.skip != 0 || self.zero != 0 || self.sites
    }

    /// The record's suppression (H.2; slice WS-L1.2), what its method cache entry's byte shows:
    /// `None` — none —, `Some(false)` — for the candidacies its countdown has left —,
    /// `Some(true)` — until the method changes (since slice WS-L2.3; until the epoch moved
    /// before).
    pub(crate) fn suppression(&self) -> Option<bool> {
        if self.forever {
            Some(true)
        } else if self.skip > 0 {
            Some(false)
        } else {
            None
        }
    }

    /// The record's next suppression (H.2): 2^k candidacies, k one more, and once k has reached
    /// `cap` — the lesson's kind's cap, [`crate::level0::LEVEL0_BACKOFF_MAX`] for a zero-overlap
    /// lesson and [`LEVEL0_DROP_BACKOFF_MAX`] for a drop or a refusal (slice WS-L1.5) — until the
    /// method changes.
    pub(crate) fn back_off(&mut self, cap: u8) {
        if self.k >= cap {
            self.forever = true;
        } else {
            self.k += 1;
            self.skip = 1 << self.k;
        }
        self.zero = 0;
    }

    /// The record's lesson as the shared table keeps it, its zero-overlap run included (slice
    /// WS-K69).
    pub(crate) fn lesson(&self) -> Lesson {
        Lesson {
            k: self.k,
            lasting: self.forever,
            sites: self.sites,
            zero: self.zero,
        }
    }

    /// The record's lesson of `zero` (H.2): `None` — a drop, which backs off to
    /// [`LEVEL0_DROP_BACKOFF_MAX`] —, `Some(true)` — a zero-overlap observation,
    /// [`crate::level0::LEVEL0_ZERO_OVERLAP`] of which in a row back off to
    /// [`crate::level0::LEVEL0_BACKOFF_MAX`] —, `Some(false)` — an overlap, which ends the run.
    pub(crate) fn learn(&mut self, zero: Option<bool>) {
        match zero {
            None => self.back_off(LEVEL0_DROP_BACKOFF_MAX),
            Some(true) => {
                self.zero += 1;
                if self.zero >= crate::level0::LEVEL0_ZERO_OVERLAP {
                    self.back_off(crate::level0::LEVEL0_BACKOFF_MAX);
                }
            }
            Some(false) => self.zero = 0,
        }
    }

    /// What of the record's history this worker keeps nowhere else (ADR-022 H.2 as slice WS-K69
    /// amends it): the countdown, then the zero-overlap run. A lasting suppression counts as
    /// none: the method cache entry's byte shows neither bit then and never asks for the record
    /// again, and the shared table holds the lesson for the method's next classification — as
    /// advice, lossy as all of it, so that a lasting lesson lost there is learnt again —, as it
    /// holds the exponent, the sites' bit and, at the eviction, the run.
    pub(crate) fn kept_alone(&self) -> (u16, u8) {
        if self.forever {
            (0, 0)
        } else {
            (self.skip, self.zero)
        }
    }

    /// The order in which a full set gives its ways to a new method (slice WS-K69), the least
    /// first: a record not used since the set's last eviction before a used one (the second
    /// chance), then [`kept_alone`](Self::kept_alone); of two equal ways the first.
    pub(crate) fn eviction_order(&self) -> (bool, u16, u8) {
        let (skip, zero) = self.kept_alone();
        (self.used, skip, zero)
    }

    /// Merges the shared table's `lesson` in (J.4 item 3): the larger exponent, a lasting
    /// suppression, the sites' bit. The countdown and the zero-overlap run stay this worker's.
    pub(crate) fn adopt(&mut self, lesson: Lesson) {
        self.k = self.k.max(lesson.k);
        self.forever |= lesson.lasting;
        self.sites |= lesson.sites;
    }

    /// Merges the shared table's `lesson` into a record just placed (slice WS-K69): as
    /// [`adopt`](Self::adopt) does, and the zero-overlap run the lesson carries — the run of the
    /// method's record where it was published last, at its eviction or by a worker that kept no
    /// record —, so that an eviction does not end a run (three methods whose sends meet in one
    /// set would otherwise never reach [`crate::level0::LEVEL0_ZERO_OVERLAP`]).
    pub(crate) fn adopt_fresh(&mut self, lesson: Lesson) {
        self.adopt(lesson);
        self.zero = self
            .zero
            .max(lesson.zero)
            .min(crate::level0::LEVEL0_ZERO_OVERLAP - 1);
    }
}

/// The key of a site record (ADR-028 J.4 item 1): the callee's identity hash, the issuing code's
/// (the `CompiledMethod` or `CompiledBlock` of the frame that sends) and the send's `pc`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SiteKey {
    /// The callee's identity hash.
    pub(crate) method: u32,
    /// The issuing code's identity hash.
    pub(crate) code: u32,
    /// The `pc` of the `Send` or `SuperSend`.
    pub(crate) pc: u32,
}

/// One site record (ADR-028 J.4 items 1 and 2; slice WS-L2.3): a site's back-off, kept as a
/// method's is — 2^k candidacies after its k-th lesson, k up to [`LEVEL0_DROP_BACKOFF_MAX`],
/// then until the callee changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SiteRecord {
    /// The predictor's stamp at the placement (slice WS-K82), as [`PredictorRecord::stamp`].
    pub(crate) stamp: u16,
    pub(crate) key: SiteKey,
    pub(crate) k: u8,
    pub(crate) skip: u16,
    pub(crate) forever: bool,
}

impl SiteRecord {
    /// One candidacy at the site (J.4 item 1): `true` — suppressed, the countdown one shorter —
    /// or `false` — the site may speculate.
    pub(crate) fn count_down(&mut self) -> bool {
        if self.forever {
            return true;
        }
        if self.skip > 0 {
            self.skip -= 1;
            return true;
        }
        false
    }

    /// The site's next suppression after a lesson (J.4 item 2: "as a drop does").
    pub(crate) fn back_off(&mut self) {
        if self.k >= LEVEL0_DROP_BACKOFF_MAX {
            self.forever = true;
        } else {
            self.k += 1;
            self.skip = 1 << self.k;
        }
    }

    /// The record's lesson as the shared table keeps it.
    pub(crate) fn lesson(&self) -> Lesson {
        Lesson {
            k: self.k,
            lasting: self.forever,
            sites: false,
            zero: 0,
        }
    }
}

/// A worker's predictor (ADR-022 H.2; slice WS-L1.1; ADR-028 J.4): [`PREDICTOR_ENTRIES`] method
/// records beside the method cache, [`PREDICTOR_WAYS`] per set — B.1's "parallel array", carrying
/// the summary and the history, keyed so that neither the method cache's fill nor its emptying at
/// a collection touches it (the `Plain` path pays nothing for it, departure of slice L1.1) —, and
/// since slice WS-L2.3 the site records and the generation of the shared table it was last
/// synchronised with. A method finds its record in its set or is placed in a way that holds no
/// history, or another method of the same class and selector; when both ways hold a history,
/// a method that may be a candidate is placed since slice WS-K69 in the way a record not used
/// since the set's last eviction holds, else in the way whose record keeps least that nothing
/// else keeps (`Predictor::place_evicting`). Until then a record with a history never yielded
/// and the method was no candidate on this worker (an evicted suppression let a method that
/// always drops be issued at every send while lessons lived in the records alone); since slice
/// WS-L2.3 the shared table keeps each lesson's exponent and lasting bit, and since slice WS-K69
/// the evicted record's zero-overlap run, which the evicted method's next placement merges, so
/// an eviction costs the evicted method's countdown at most. Allocated at the worker's first
/// consideration, since slice WS-K82 of the image's size ([`Level0Sizes`]), which the predictor
/// keeps for the session: a record's index stays its index until the session ends.
#[derive(Debug)]
pub struct Predictor {
    /// The method records, [`Level0Sizes::records`] of them.
    pub(crate) records: Vec<PredictorRecord>,
    /// The site records, empty until the first site lesson, then [`Level0Sizes::sites`] of them.
    pub(crate) sites: Vec<SiteRecord>,
    /// How many site records the first site lesson allocates.
    site_entries: usize,
    /// The stamp of the live records and site records (slice WS-K82): never 0, moved by each
    /// reset ([`forget`](Self::forget)).
    pub(crate) stamp: u16,
    /// The shared table's generation this predictor's records belong to: another one means a
    /// reset since, which forgets them.
    pub(crate) generation: u64,
}

impl Predictor {
    /// A predictor without records, of the shared table's `generation`, with the records and
    /// the site records of `sizes` (powers of two, at least [`PREDICTOR_WAYS`], at most 2^25 so
    /// that a set's index fits the mix's 24 bits: checked, since the set functions mask with
    /// them).
    pub(crate) fn new(generation: u64, sizes: Level0Sizes) -> Predictor {
        for entries in [sizes.records, sizes.sites] {
            assert!(
                entries.is_power_of_two()
                    && entries >= PREDICTOR_WAYS
                    && entries / PREDICTOR_WAYS <= 1 << 24,
                "a predictor table of {entries} records"
            );
        }
        Predictor {
            records: vec![PredictorRecord::default(); sizes.records],
            sites: Vec::new(),
            site_entries: sizes.sites,
            stamp: 1,
            generation,
        }
    }

    /// Forgets every record and site record (ADR-028 R.1, the reset), now of `generation`: since
    /// slice WS-K82 by moving the stamp, whatever the size; once in 65 535 resets, when the stamp
    /// comes round, by emptying both tables. The allocations are kept.
    pub(crate) fn forget(&mut self, generation: u64) {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.records.fill(PredictorRecord::default());
            self.sites.fill(SiteRecord::default());
            self.stamp = 1;
        }
        self.generation = generation;
    }

    /// Whether `record` is live: placed under this predictor's stamp, since its last reset.
    pub(crate) fn is_live(&self, record: &PredictorRecord) -> bool {
        record.stamp == self.stamp
    }

    /// The first record of the set of a class index and a selector's identity hash in a table of
    /// `entries` records: bits 40 and up of the mix, as many as the table has sets (at most 24).
    pub(crate) fn set_in(entries: usize, class: u32, selector: u32) -> usize {
        let h = u64::from(class)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(u64::from(selector))
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        ((h >> 40) as usize & (entries / PREDICTOR_WAYS - 1)) * PREDICTOR_WAYS
    }

    /// The first record of the set of a class index and a selector's identity hash.
    pub(crate) fn set(&self, class: u32, selector: u32) -> usize {
        Predictor::set_in(self.records.len(), class, selector)
    }

    /// The index of the record of `method` sent as `selector` to class index `class`, if this
    /// worker keeps one.
    pub(crate) fn find(&self, class: u32, selector: u32, method: u32) -> Option<usize> {
        let set = self.set(class, selector);
        (set..set + PREDICTOR_WAYS).find(|&at| {
            let r = &self.records[at];
            self.is_live(r) && r.class == class && r.selector == selector && r.method == method
        })
    }

    /// The free way of `method`'s set, sent as `selector` to class index `class`: a way that is
    /// empty (since slice WS-K82 a record of an earlier stamp is one), holds another method of
    /// the same class and selector (the method changed since: J.4 item 3's "a recompiled method
    /// starts afresh", its predecessor's lesson moot), or holds no history; `None` when both ways
    /// keep one of live methods.
    pub(crate) fn free_way(&self, class: u32, selector: u32, method: u32) -> Option<usize> {
        let set = self.set(class, selector);
        let ways = set..set + PREDICTOR_WAYS;
        ways.clone()
            .find(|&at| !self.is_live(&self.records[at]))
            .or_else(|| {
                ways.clone().find(|&at| {
                    let r = &self.records[at];
                    r.class == class && r.selector == selector && r.method != method
                })
            })
            .or_else(|| ways.clone().find(|&at| !self.records[at].has_history()))
    }

    /// Places a fresh record of `method` with `summary` in the free way of its set
    /// ([`free_way`](Self::free_way)); `None` when there is none. A method that may never be a
    /// candidate is placed so (its record only keeps its summary), and since slice WS-K69 a
    /// method whose shared lesson lasts and the record of an observing worker; any other method
    /// that may be a candidate is placed by [`place_evicting`](Self::place_evicting).
    pub(crate) fn place(
        &mut self,
        class: u32,
        selector: u32,
        method: u32,
        summary: u16,
    ) -> Option<usize> {
        let at = self.free_way(class, selector, method)?;
        self.records[at] = self.fresh(class, selector, method, summary);
        Some(at)
    }

    /// [`PredictorRecord::fresh`] stamped with this predictor's stamp, live once stored.
    pub(crate) fn fresh(
        &self,
        class: u32,
        selector: u32,
        method: u32,
        summary: u16,
    ) -> PredictorRecord {
        PredictorRecord {
            stamp: self.stamp,
            ..PredictorRecord::fresh(class, selector, method, summary)
        }
    }

    /// Places a fresh record of `method` with `summary` in its set, always (ADR-022 H.2 as slice
    /// WS-K69 amends it; ADR-029 K row 6's replacement rule): a free way as
    /// [`place`](Self::place) takes one, else the way that comes first in
    /// [`PredictorRecord::eviction_order`] — a record not used since the set's last eviction,
    /// else the one that keeps least alone, the first of two equal ones —, whose `used` bit the
    /// set's other way then loses. Answers the record's index and the record evicted, if the way
    /// held another live method's lesson: the caller publishes it to the shared table — its
    /// exponent, lasting bit, sites' bit and zero-overlap run — for the evicted method's next
    /// placement to merge, so that the eviction costs its countdown on this worker at most.
    pub(crate) fn place_evicting(
        &mut self,
        class: u32,
        selector: u32,
        method: u32,
        summary: u16,
    ) -> (usize, Option<PredictorRecord>) {
        if let Some(at) = self.place(class, selector, method, summary) {
            return (at, None);
        }
        let set = self.set(class, selector);
        let at = (set..set + PREDICTOR_WAYS)
            .min_by_key(|&at| self.records[at].eviction_order())
            .expect("PREDICTOR_WAYS ways");
        let evicted = self.records[at];
        self.records[at] = self.fresh(class, selector, method, summary);
        for other in (set..set + PREDICTOR_WAYS).filter(|&other| other != at) {
            self.records[other].used = false;
        }
        (at, Some(evicted))
    }

    /// The first site record of the set of site `key` in a table of `entries` site records.
    pub(crate) fn site_set_in(entries: usize, key: SiteKey) -> usize {
        let h = mix(
            (u64::from(key.method) << 32) | u64::from(key.code),
            u64::from(key.pc),
            0x5173_5EED,
        );
        (h as usize & (entries / PREDICTOR_WAYS - 1)) * PREDICTOR_WAYS
    }

    /// The first site record of the set of site `key`.
    pub(crate) fn site_set(&self, key: SiteKey) -> usize {
        Predictor::site_set_in(self.site_entries, key)
    }

    /// The index of site `key`'s record, if this worker keeps one.
    pub(crate) fn find_site(&self, key: SiteKey) -> Option<usize> {
        if self.sites.is_empty() {
            return None;
        }
        let set = self.site_set(key);
        (set..set + PREDICTOR_WAYS)
            .find(|&at| self.sites[at].stamp == self.stamp && self.sites[at].key == key)
    }

    /// Places a record of site `key` with the shared table's `lesson` adopted (its exponent and
    /// whether it lasts; the countdown none): a way that is empty (or of an earlier stamp), else
    /// the way whose lesson is weaker — not lasting, the smaller exponent —; `None` when both
    /// ways' suppressions last (the lesson is lost on this worker: a site's lasting suppression
    /// never yields; the shared table still suppresses the site once its lesson lasts there,
    /// `Interpreter::level0_site_suppressed`).
    pub(crate) fn place_site(&mut self, key: SiteKey, lesson: Lesson) -> Option<usize> {
        if self.sites.is_empty() {
            self.sites = vec![SiteRecord::default(); self.site_entries];
        }
        let set = self.site_set(key);
        let at = (set..set + PREDICTOR_WAYS)
            .find(|&at| self.sites[at].stamp != self.stamp)
            .or_else(|| {
                (set..set + PREDICTOR_WAYS)
                    .filter(|&at| !self.sites[at].forever)
                    .min_by_key(|&at| self.sites[at].k)
            })?;
        self.sites[at] = SiteRecord {
            stamp: self.stamp,
            key,
            k: lesson.k,
            skip: 0,
            forever: lesson.lasting,
        };
        Some(at)
    }

    /// Whether a candidacy at site `key` is suppressed by the site's lesson (ADR-028 J.4 item 1;
    /// slice WS-L2.3, `Interpreter::level0_site_suppressed`, here since slice WS-K82): the site's
    /// record on this worker counts one candidacy down; a site this worker keeps no record of
    /// takes the workers' shared lesson of it in `lessons`, if any (J.4 item 3), placed so that
    /// the next candidacy finds it — and suppressed when that lesson lasts, placed or not (a set
    /// whose two ways last places no site, the size audit's F4).
    pub(crate) fn site_suppressed(&mut self, lessons: &SharedLessons, key: SiteKey) -> bool {
        if let Some(at) = self.find_site(key) {
            return self.sites[at].count_down();
        }
        let lesson = lessons.lesson(LessonKey::site(key), self.generation);
        if lesson.is_empty() {
            return false;
        }
        let _ = self.place_site(key, lesson);
        lesson.lasting
    }

    /// The recovery lesson of site `key` (ADR-028 J.4 item 2; slice WS-L2.3,
    /// `Interpreter::level0_teach_site`, here since slice WS-K82): the site's record — found, or
    /// placed ([`place_site`](Self::place_site)), or none when its set's two ways last — merges
    /// the shared lesson in `lessons`, backs off as a drop does, and is published there, so that
    /// a site without a record still reaches a lasting suppression through the shared table
    /// after its third lesson.
    pub(crate) fn teach_site(&mut self, lessons: &SharedLessons, key: SiteKey) {
        let shared = lessons.lesson(LessonKey::site(key), self.generation);
        let at = self
            .find_site(key)
            .or_else(|| self.place_site(key, Lesson::default()));
        let mut record = at.map_or_else(
            || SiteRecord {
                stamp: self.stamp,
                key,
                ..SiteRecord::default()
            },
            |at| self.sites[at],
        );
        record.k = record.k.max(shared.k);
        record.forever |= shared.lasting;
        record.back_off();
        if let Some(at) = at {
            self.sites[at] = record;
        }
        lessons.teach(LessonKey::site(key), record.lesson(), self.generation);
    }
}

/// A lesson as the shared table keeps it (ADR-028 J.4 item 3): the back-off exponent, whether the
/// suppression lasts until the method changes, for a method's key whether one of its sites has a
/// lesson and, since slice WS-K69, the zero-overlap run of the method's record where it was
/// published last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lesson {
    pub(crate) k: u8,
    pub(crate) lasting: bool,
    pub(crate) sites: bool,
    /// The zero-overlap run (slice WS-K69), below [`crate::level0::LEVEL0_ZERO_OVERLAP`]: a
    /// count of consecutive observations, which an overlap ends, so a publication's run replaces
    /// the word's ([`Lesson::merge`]).
    pub(crate) zero: u8,
}

/// The lesson's bits of a shared word: the exponent (four bits), lasting, sites, and since slice
/// WS-K69 the zero-overlap run (three bits).
const K_BITS: u64 = 0xF;
const LASTING: u64 = 1 << 4;
const SITES: u64 = 1 << 5;
const ZERO_SHIFT: u32 = 6;
const ZERO_BITS: u64 = 0x7;
/// A word's parts: the key's tag (bits 24–63), the generation it was written under (bits 9–23,
/// its low 15 bits, since slice WS-K82; bits 16–23, 8 of them, before) and the lesson (bits 0–8,
/// where 0–15 were reserved). An empty word is 0, whose tag no key has (a tag's top bit is set).
const LESSON_MASK: u64 = 0x1FF;
const GENERATION_SHIFT: u32 = 9;
const GENERATION_MASK: u64 = 0x7FFF << GENERATION_SHIFT;
const TAG_MASK: u64 = !(LESSON_MASK | GENERATION_MASK);
const _: () = assert!(TAG_MASK == !0 << 24, "the tag keeps bits 24–63");
const _: () = assert!(LESSON_CLEAR_PERIOD * 2 == (GENERATION_MASK >> GENERATION_SHIFT) + 1);
const _: () = assert!(
    LESSON_ENTRIES_MAX / LESSON_WAYS <= 1 << 24,
    "index bits under the tag's"
);
const _: () = assert!(
    PREDICTOR_RECORDS_MAX / PREDICTOR_WAYS <= 1 << 24,
    "the set's 24 bits"
);

impl Lesson {
    fn bits(self) -> u64 {
        u64::from(self.k).min(K_BITS)
            | if self.lasting { LASTING } else { 0 }
            | if self.sites { SITES } else { 0 }
            | u64::from(self.zero).min(ZERO_BITS) << ZERO_SHIFT
    }

    fn from_bits(bits: u64) -> Lesson {
        Lesson {
            k: (bits & K_BITS) as u8,
            lasting: bits & LASTING != 0,
            sites: bits & SITES != 0,
            zero: ((bits >> ZERO_SHIFT) & ZERO_BITS) as u8,
        }
    }

    /// The two lessons together, `other` the newer: the larger exponent, either lasting, either's
    /// sites, and the newer's zero-overlap run (slice WS-K69: a run that an overlap ended is 0,
    /// not the older run).
    pub(crate) fn merge(self, other: Lesson) -> Lesson {
        Lesson {
            k: self.k.max(other.k),
            lasting: self.lasting | other.lasting,
            sites: self.sites | other.sites,
            zero: other.zero,
        }
    }

    /// The lesson without its zero-overlap run: what a record publishes a change of (a run grows
    /// on its worker and reaches the table at the record's eviction).
    pub(crate) fn without_run(self) -> Lesson {
        Lesson { zero: 0, ..self }
    }

    /// Whether the lesson says nothing.
    pub(crate) fn is_empty(self) -> bool {
        self == Lesson::default()
    }

    /// What the lesson is worth keeping in the shared table, ordered (slice WS-K82): a countdown
    /// is worth less than a suppression that lasts — which costs the most attempts to learn
    /// again, and which a worker's record gives up first (slice WS-K69) —, then the smaller
    /// exponent less than the larger, no sites' bit less than one, the shorter zero-overlap run
    /// less than the longer. A set's victim is the least (`victim`); a newcomer always gets in.
    fn worth(self) -> (bool, u8, bool, u8) {
        (self.lasting, self.k, self.sites, self.zero)
    }
}

/// A key of the shared table (ADR-028 J.4 item 3): the hash of a method record's key or of a
/// site's, the two kinds kept apart by their seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LessonKey(u64);

impl LessonKey {
    /// The key of the method record of `method` sent as `selector` to class index `class`.
    pub(crate) fn method(class: u32, selector: u32, method: u32) -> LessonKey {
        LessonKey(mix(
            (u64::from(class) << 32) | u64::from(selector),
            u64::from(method),
            0x4D45_7448,
        ))
    }

    /// The key of site `key`.
    pub(crate) fn site(key: SiteKey) -> LessonKey {
        LessonKey(mix(
            (u64::from(key.method) << 32) | u64::from(key.code),
            u64::from(key.pc),
            0x5349_5445,
        ))
    }

    /// The first word of the key's set in a table of `entries` words (low bits of the hash,
    /// below the tag's), and the key's tag.
    fn slot(self, entries: usize) -> (usize, u64) {
        (
            (self.0 as usize & (entries / LESSON_WAYS - 1)) * LESSON_WAYS,
            (self.0 | (1 << 63)) & TAG_MASK,
        )
    }
}

/// A 64-bit mix of two words and a seed (splitmix64's finaliser).
fn mix(a: u64, b: u64, seed: u64) -> u64 {
    let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.rotate_left(29) ^ seed;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 32)
}

/// The lessons the workers share (ADR-028 J.4 item 3, R.1; slice WS-L2.3; C9.1's `prd2`): a
/// session's table in its `World`, and the generation a reset moves. Lock-free and lossy —
/// advice, never an outcome (the module documentation): each word holds one key's tag, the
/// generation it was written under and a lesson; a word of another key or another generation
/// reads as no lesson. Since slice WS-K82 (the size audit's F5) the words are
/// [`Level0Sizes::lessons`] — sized from the image, at least [`LESSON_ENTRIES`] —, allocated at
/// the first lesson (none without the flag), in sets of [`LESSON_WAYS`] where they were
/// direct-mapped.
#[derive(Debug)]
pub struct SharedLessons {
    generation: AtomicU64,
    /// How many words the table has once allocated: a power of two, at least [`LESSON_WAYS`].
    entries: usize,
    words: OnceLock<Box<[AtomicU64]>>,
}

impl Default for SharedLessons {
    fn default() -> SharedLessons {
        SharedLessons::new()
    }
}

impl SharedLessons {
    /// An empty table of generation 0 and [`LESSON_ENTRIES`] words.
    pub fn new() -> SharedLessons {
        SharedLessons::with_entries(LESSON_ENTRIES)
    }

    /// An empty table of generation 0 and `entries` words, a power of two of at least
    /// [`LESSON_WAYS`] (slice WS-K82: [`Level0Sizes::lessons`]), allocated at its first use.
    pub fn with_entries(entries: usize) -> SharedLessons {
        assert!(
            entries.is_power_of_two() && entries >= LESSON_WAYS,
            "the shared table's words: {entries}"
        );
        SharedLessons {
            generation: AtomicU64::new(0),
            entries,
            words: OnceLock::new(),
        }
    }

    /// How many words the table has (or will have at its first use).
    pub fn entries(&self) -> usize {
        self.entries
    }

    /// The words, allocated at the first lesson read or published.
    fn words(&self) -> &[AtomicU64] {
        self.words
            .get_or_init(|| (0..self.entries).map(|_| AtomicU64::new(0)).collect())
    }

    /// The words of `key`'s set and the key's tag.
    fn set_of(&self, key: LessonKey) -> (&[AtomicU64], u64) {
        let (first, tag) = key.slot(self.entries);
        (&self.words()[first..first + LESSON_WAYS], tag)
    }

    /// The table's generation: a predictor of another one forgets its records (R.1). One relaxed
    /// load.
    #[inline]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// The reset (ADR-028 R.1): the generation moved, which every word of an earlier one no
    /// longer answers to; answers the new generation. A publication racing with it writes under
    /// the old generation, which no reader of the new one takes. Since slice WS-K82 the words are
    /// emptied only when the new generation is a multiple of [`LESSON_CLEAR_PERIOD`], so that the
    /// reset costs the same at every size: a word keeps 15 bits of its generation, so one written
    /// under generation g is emptied by one of the two clears after it, before generation
    /// g + 2^15 could read it (and a publication racing with a reset is a quantum's, never
    /// 2^14 resets').
    pub fn forget(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if generation.is_multiple_of(LESSON_CLEAR_PERIOD)
            && let Some(words) = self.words.get()
        {
            // The new generation before the clear's stores, by the memory model: a publisher
            // whose compare-and-swap reads a cleared word and then fences (`teach`) reads the new
            // generation too. Once in LESSON_CLEAR_PERIOD resets.
            std::sync::atomic::fence(Ordering::Release);
            for word in &**words {
                word.store(0, Ordering::Relaxed);
            }
        }
        generation
    }

    /// The lesson of `key` under `generation` — none when no word of its set holds the key's
    /// lesson of that generation (the first that does, should a race have written it twice), and
    /// none for a generation [`LESSON_CLEAR_PERIOD`] or more behind the table's, whose stamp a
    /// newer word may have (slice WS-K82, as [`teach`](Self::teach) drops its publications).
    pub(crate) fn lesson(&self, key: LessonKey, generation: u64) -> Lesson {
        if self.is_stale(generation) {
            return Lesson::default();
        }
        let (ways, tag) = self.set_of(key);
        let stamped = tag | stamp(generation);
        ways.iter()
            .map(|word| word.load(Ordering::Relaxed))
            .find(|&word| word & !LESSON_MASK == stamped)
            .map_or_else(Lesson::default, Lesson::from_bits)
    }

    /// Publishes `lesson` of `key`, learnt under `generation`: merged into the word of its set
    /// that holds the key's lesson of that generation, else written over the set's victim — a
    /// word with no lesson of that generation, else (slice WS-K82) the one whose lesson is worth
    /// least ([`Lesson::worth`]: a countdown before a lasting suppression, the smaller exponent
    /// first), the first of two equal ones — another key's lesson lost to the collision. An empty
    /// lesson, which only ends the key's zero-overlap run, is written over nothing else. A
    /// bounded compare-and-swap: a publication that loses [`TEACH_TRIES`] races gives up, the
    /// lesson to be learnt again. Two workers publishing the same key at once may each take a
    /// way; [`lesson`](Self::lesson) and the merge then use the first, and the other, a lesson
    /// taught for the key, is lost or comes back late, as a race may lose or delay a lesson.
    ///
    /// A publication of a generation [`LESSON_CLEAR_PERIOD`] or more behind the table's is
    /// dropped (slice WS-K82): a clear may have run since that generation, and a word written
    /// after it would keep its stamp past the next clear, into the generation 2^15 later whose
    /// stamp it is. A reset that runs that far between the check and the write takes the word
    /// back after the write. Only a publication stopped again, between the write and taking it
    /// back, for most of 2^14 resets could still be read under that later generation: a wrong
    /// lesson, which is advice and costs attempts, never an answer.
    pub(crate) fn teach(&self, key: LessonKey, lesson: Lesson, generation: u64) {
        let (ways, tag) = self.set_of(key);
        let stamped = tag | stamp(generation);
        for _ in 0..TEACH_TRIES {
            if self.is_stale(generation) {
                return;
            }
            let current: [u64; LESSON_WAYS] =
                std::array::from_fn(|way| ways[way].load(Ordering::Relaxed));
            let (way, merged) = match current
                .iter()
                .position(|&word| word & !LESSON_MASK == stamped)
            {
                Some(way) => (way, Lesson::from_bits(current[way]).merge(lesson)),
                None if lesson.is_empty() => return,
                None => (victim(&current, generation), lesson),
            };
            let next = stamped | merged.bits();
            if next == current[way] {
                return;
            }
            if ways[way]
                .compare_exchange_weak(current[way], next, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                // A full fence, so that the generation is read after the write, not before it.
                std::sync::atomic::fence(Ordering::SeqCst);
                if self.is_stale(generation) {
                    let _ =
                        ways[way].compare_exchange(next, 0, Ordering::Relaxed, Ordering::Relaxed);
                }
                return;
            }
        }
    }

    /// Whether `generation` is [`LESSON_CLEAR_PERIOD`] or more behind the table's: a clear may
    /// have run since, so that its words neither read nor publish (slice WS-K82).
    fn is_stale(&self, generation: u64) -> bool {
        self.generation().saturating_sub(generation) >= LESSON_CLEAR_PERIOD
    }
}

/// The way of a set, read as `words`, that a key without a word of `generation` there takes
/// (slice WS-K82): the first word that holds no lesson of `generation` — empty, or written under
/// another generation —, else the first whose lesson is worth least ([`Lesson::worth`]).
fn victim(words: &[u64; LESSON_WAYS], generation: u64) -> usize {
    let current = |word: u64| word & TAG_MASK != 0 && word & GENERATION_MASK == stamp(generation);
    words
        .iter()
        .position(|&word| !current(word))
        .unwrap_or_else(|| {
            (0..LESSON_WAYS)
                .min_by_key(|&way| Lesson::from_bits(words[way]).worth())
                .expect("LESSON_WAYS ways")
        })
}

/// A generation's stamp in a word.
fn stamp(generation: u64) -> u64 {
    (generation << GENERATION_SHIFT) & GENERATION_MASK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level0::LEVEL0_BACKOFF_MAX;

    #[test]
    fn the_predictor_backs_off_by_powers_of_two_and_then_until_the_method_changes() {
        // H.2: the k-th lesson suppresses the next 2^k candidacies, k from 1 to its kind's cap —
        // 10 for zero-overlap lessons, and since slice WS-L1.5 2 for drops and refusals —, then
        // for ever (since slice WS-L2.3 until the method changes, a new method's record starting
        // afresh). A site backs off as a drop does (ADR-028 J.4 item 2).
        for cap in [LEVEL0_BACKOFF_MAX, LEVEL0_DROP_BACKOFF_MAX] {
            let mut record = PredictorRecord::default();
            for k in 1..=cap {
                record.back_off(cap);
                assert_eq!((record.k, record.skip, record.forever), (k, 1 << k, false));
            }
            record.back_off(cap);
            assert!(record.forever, "cap {cap}");
        }
        // One exponent counts both kinds: a drop after three zero-overlap back-offs is past the
        // drop kind's cap.
        let mut record = PredictorRecord::default();
        for _ in 0..3 {
            record.back_off(LEVEL0_BACKOFF_MAX);
        }
        record.back_off(LEVEL0_DROP_BACKOFF_MAX);
        assert!(record.forever);
        let mut site = SiteRecord::default();
        for k in 1..=LEVEL0_DROP_BACKOFF_MAX {
            site.back_off();
            assert_eq!((site.k, site.skip, site.forever), (k, 1 << k, false));
            for _ in 0..1 << k {
                assert!(site.count_down(), "suppressed for 2^k candidacies");
            }
            assert!(!site.count_down(), "then a candidate again");
        }
        site.back_off();
        assert!(site.forever && site.count_down() && site.count_down());
        assert_eq!(
            Predictor::set_in(PREDICTOR_ENTRIES, 7, 99),
            Predictor::set_in(PREDICTOR_ENTRIES, 7, 99),
            "a pure index"
        );
        assert!(Predictor::set_in(PREDICTOR_ENTRIES, 7, 99) + PREDICTOR_WAYS <= PREDICTOR_ENTRIES);
        assert_eq!(
            Predictor::set_in(PREDICTOR_ENTRIES, 7, 99) % PREDICTOR_WAYS,
            0
        );
        let key = SiteKey {
            method: 5,
            code: 6,
            pc: 7,
        };
        assert!(Predictor::site_set_in(PREDICTOR_SITES, key) + PREDICTOR_WAYS <= PREDICTOR_SITES);
        assert_eq!(
            Predictor::site_set_in(PREDICTOR_SITES, key) % PREDICTOR_WAYS,
            0
        );
    }

    #[test]
    fn a_records_suppression_is_what_its_entrys_byte_shows() {
        // H.2's back-off on the record (slice WS-L1.2): none, a countdown, or for ever.
        let mut record = PredictorRecord::default();
        assert_eq!(record.suppression(), None);
        record.back_off(LEVEL0_BACKOFF_MAX);
        assert_eq!((record.suppression(), record.skip), (Some(false), 2));
        record.skip = 0;
        assert_eq!(record.suppression(), None, "the countdown ended");
        record.k = LEVEL0_BACKOFF_MAX;
        record.back_off(LEVEL0_BACKOFF_MAX);
        assert_eq!(record.suppression(), Some(true));
        // A site's lesson leaves the method's suppression alone (ADR-028 J.4 item 1): the bit
        // keeps the record's way, the byte shows no suppression.
        let mut record = PredictorRecord {
            stamp: 1,
            ..PredictorRecord::default()
        };
        assert!(!record.has_history());
        record.sites = true;
        assert!(record.has_history());
        assert_eq!(record.suppression(), None);
    }

    #[test]
    fn a_record_with_a_history_keeps_its_way_and_a_changed_method_frees_it() {
        // H.2 (slice WS-L1.1): three methods of one set — two placed; a lesson gives the first
        // a history; the third takes the second's way, which has none, and a fourth finds no way
        // (no candidate) while the first keeps its suppression. Since slice WS-L2.3 (ADR-028
        // J.4 item 3) the record is the method's, not the epoch's: no epoch frees a way, but
        // another method of the same class and selector — the method changed — takes the way of
        // its predecessor, whose lesson is moot.
        let (class, selector) = (3, 41);
        // Selectors of the same set, found by search: the set is a hash of both keys.
        let set = Predictor::set_in(PREDICTOR_ENTRIES, class, selector);
        let mut same = (0..100_000)
            .filter(|&s| s != selector && Predictor::set_in(PREDICTOR_ENTRIES, class, s) == set);
        let (other, third, fourth) = (
            same.next().expect("a second selector of the set"),
            same.next().expect("a third"),
            same.next().expect("a fourth"),
        );
        let mut predictor = Predictor::new(0, Level0Sizes::FLOOR);
        let a = predictor.place(class, selector, 100, 7).expect("a way");
        let b = predictor
            .place(class, other, 200, 7)
            .expect("the other way");
        assert_ne!(a, b);
        assert_eq!(predictor.find(class, selector, 100), Some(a));
        predictor.records[a].back_off(LEVEL0_BACKOFF_MAX);
        let c = predictor
            .place(class, third, 300, 7)
            .expect("b had no history");
        assert_eq!(c, b);
        assert_eq!(predictor.find(class, other, 200), None, "b's way is c's");
        predictor.records[c].back_off(LEVEL0_BACKOFF_MAX);
        assert_eq!(
            predictor.place(class, fourth, 400, 7),
            None,
            "both keep a history of live methods"
        );
        assert_eq!(
            predictor.find(class, selector, 100),
            Some(a),
            "a's suppression stays"
        );
        // `class >> selector` recompiled: the new method takes the old one's way, afresh.
        let a2 = predictor
            .place(class, selector, 101, 7)
            .expect("the changed method's way");
        assert_eq!(a2, a);
        assert_eq!(predictor.records[a2].suppression(), None, "afresh");
        assert_eq!(predictor.find(class, selector, 100), None);
    }

    #[test]
    fn a_full_set_gives_a_new_method_the_way_that_keeps_least_alone() {
        // ADR-022 H.2 as slice WS-K69 amends it (ADR-029 K row 6's replacement rule): a method
        // that may be a candidate is placed whatever its set holds. Two placed; a lesson gives
        // the first a history; the third takes the second's way, which has none. A fourth, both
        // ways keeping a history, is placed all the same (an eviction): `place` finds it no way,
        // and until slice WS-K69 it was then no candidate, so other methods' lessons decided its
        // candidacy. Of two used records the way given is the one whose record keeps least that
        // nothing else keeps (`kept_alone`): a lasting suppression before a countdown (the byte
        // and the shared table keep a lasting lesson), the shorter countdown before the longer,
        // the shorter zero-overlap run before the longer. The evicted record is answered, for
        // its lesson's publication. Another method of the same class and selector — the method
        // changed — takes its predecessor's way, whose lesson is moot (no eviction).
        let (class, selector) = (3, 41);
        // Selectors of the same set, found by search: the set is a hash of both keys.
        let set = Predictor::set_in(PREDICTOR_ENTRIES, class, selector);
        let same: Vec<u32> = (0..100_000)
            .filter(|&s| s != selector && Predictor::set_in(PREDICTOR_ENTRIES, class, s) == set)
            .take(5)
            .collect();
        let (other, third, fourth, fifth, sixth) = (same[0], same[1], same[2], same[3], same[4]);
        let mut predictor = Predictor::new(0, Level0Sizes::FLOOR);
        let (a, evicted) = predictor.place_evicting(class, selector, 100, 7);
        assert!(evicted.is_none(), "an empty way");
        let (b, evicted) = predictor.place_evicting(class, other, 200, 7);
        assert!(evicted.is_none() && a != b, "the other way");
        assert_eq!(predictor.find(class, selector, 100), Some(a));
        predictor.records[a].back_off(LEVEL0_BACKOFF_MAX);
        let (c, evicted) = predictor.place_evicting(class, third, 300, 7);
        assert_eq!((c, evicted), (b, None), "b had no history");
        assert_eq!(predictor.find(class, other, 200), None, "b's way is c's");
        // Both ways keep a countdown, a's of 2 candidacies and c's of 4.
        predictor.records[c].back_off(LEVEL0_BACKOFF_MAX);
        predictor.records[c].back_off(LEVEL0_BACKOFF_MAX);
        assert_eq!(
            (predictor.records[a].skip, predictor.records[c].skip),
            (2, 4)
        );
        assert_eq!(predictor.place(class, fourth, 400, 7), None, "no free way");
        let gone = predictor.records[a];
        let (d, evicted) = predictor.place_evicting(class, fourth, 400, 7);
        assert_eq!(
            (d, evicted),
            (a, Some(gone)),
            "the shorter countdown yields"
        );
        assert_eq!(predictor.find(class, selector, 100), None, "a's way is d's");
        assert_eq!(predictor.records[d].suppression(), None, "d starts afresh");
        assert_eq!(
            predictor.find(class, third, 300),
            Some(c),
            "c keeps its way"
        );
        assert!(
            predictor.records[d].used && !predictor.records[c].used,
            "the eviction took c's second chance"
        );
        // A lasting suppression yields before a countdown: d lasts, c counts down, both used.
        predictor.records[d].forever = true;
        predictor.records[c].used = true;
        let (e, evicted) = predictor.place_evicting(class, fifth, 500, 7);
        assert_eq!((e, evicted.is_some()), (d, true), "the lasting one yields");
        assert_eq!(predictor.find(class, third, 300), Some(c));
        // Two zero-overlap runs, without a countdown: the shorter yields.
        predictor.records[e].zero = 3;
        let record = &mut predictor.records[c];
        (record.k, record.skip, record.zero, record.used) = (0, 0, 1, true);
        let (f, evicted) = predictor.place_evicting(class, sixth, 600, 7);
        assert_eq!((f, evicted.is_some()), (c, true), "the shorter run yields");
        assert_eq!(predictor.find(class, fifth, 500), Some(e));
        // `class >> fifth` recompiled: the new method takes the old one's way, afresh, and the
        // predecessor's lesson is no eviction.
        predictor.records[e].back_off(LEVEL0_BACKOFF_MAX);
        let (e2, evicted) = predictor.place_evicting(class, fifth, 501, 7);
        assert_eq!((e2, evicted), (e, None), "the changed method's way");
        assert_eq!(predictor.records[e2].suppression(), None, "afresh");
        assert_eq!(predictor.find(class, fifth, 500), None);
        // A countdown's check: a record is its class's and method's alone, and live (slice
        // WS-K82: of the predictor's stamp, which the reset moves).
        let stamp = predictor.stamp;
        assert!(predictor.records[e2].is_for(stamp, class, 501));
        assert!(!predictor.records[e2].is_for(stamp, class, 500));
        assert!(!predictor.records[e2].is_for(stamp, class + 1, 501));
        assert!(!predictor.records[f].is_for(stamp, class, 501));
        predictor.forget(1);
        assert!(!predictor.records[e2].is_for(predictor.stamp, class, 501));
    }

    #[test]
    fn a_record_unused_since_the_sets_last_eviction_goes_first_and_ties_go_to_the_first_way() {
        // Slice WS-K69's second chance (the review of 69685983, finding 1a): a record whose
        // method is no longer sent keeps its countdown frozen, and a countdown always outranks a
        // live method's zero-overlap run, so by `kept_alone` alone it would pin its way and leave
        // the set one way for every live method. The `used` bit — set by a placement and by
        // every classification, candidacy, countdown and lesson that finds the record, cleared on
        // the set's other way at an eviction — makes a record unused since the set's last
        // eviction go first. Of two equal ways the first goes (`min_by_key`).
        let (class, selector) = (3, 41);
        let set = Predictor::set_in(PREDICTOR_ENTRIES, class, selector);
        let same: Vec<u32> = (0..100_000)
            .filter(|&s| s != selector && Predictor::set_in(PREDICTOR_ENTRIES, class, s) == set)
            .take(4)
            .collect();
        let mut predictor = Predictor::new(0, Level0Sizes::FLOOR);
        // Two records with equal histories, both used: the first way yields.
        let x = predictor.place(class, same[0], 10, 7).expect("a way");
        let y = predictor
            .place(class, same[1], 20, 7)
            .expect("the other way");
        predictor.records[x].back_off(LEVEL0_DROP_BACKOFF_MAX);
        predictor.records[y].back_off(LEVEL0_DROP_BACKOFF_MAX);
        assert_eq!(
            predictor.records[x].eviction_order(),
            predictor.records[y].eviction_order()
        );
        let (live, evicted) = predictor.place_evicting(class, selector, 100, 7);
        assert_eq!(
            (live, evicted.is_some()),
            (set, true),
            "the first of two equal ways"
        );
        let stale = if live == x { y } else { x };
        assert!(!predictor.records[stale].used, "its second chance gone");
        // The stale record's countdown is frozen at 2; the live method, whose candidacies use
        // its record, has a zero-overlap run of 2 — by `kept_alone` alone it would yield.
        predictor.records[live].zero = 2;
        predictor.records[live].used = true;
        assert!(predictor.records[stale].kept_alone() > predictor.records[live].kept_alone());
        let (newcomer, _) = predictor.place_evicting(class, same[2], 300, 7);
        assert_eq!(newcomer, stale, "the stale record goes first");
        assert_eq!(
            predictor.find(class, selector, 100),
            Some(live),
            "the live method keeps its way"
        );
        // The live record, unused since this eviction, would go next — unless used again.
        assert!(!predictor.records[live].used);
        predictor.records[live].used = true;
        predictor.records[newcomer].back_off(LEVEL0_DROP_BACKOFF_MAX);
        predictor.records[newcomer].used = false;
        let (fourth, _) = predictor.place_evicting(class, same[3], 400, 7);
        assert_eq!(fourth, newcomer, "an unused countdown before a used run");
        assert_eq!(predictor.find(class, selector, 100), Some(live));
    }

    #[test]
    fn a_sites_record_is_kept_apart_from_the_methods_other_sites() {
        // ADR-028 J.4 item 1 (slice WS-L2.3): two sites of one callee have records of their own;
        // a lesson at one suppresses it and leaves the other a candidate; a site whose ways both
        // last loses a new lesson rather than evicting a lasting one.
        let mut predictor = Predictor::new(0, Level0Sizes::FLOOR);
        let here = SiteKey {
            method: 100,
            code: 9,
            pc: 12,
        };
        let there = SiteKey { pc: 30, ..here };
        assert_eq!(predictor.find_site(here), None);
        let at = predictor
            .place_site(here, Lesson::default())
            .expect("a way");
        predictor.sites[at].back_off();
        assert_eq!(predictor.find_site(here), Some(at));
        assert_eq!(
            predictor.find_site(there),
            None,
            "the other site has no lesson"
        );
        assert!(
            predictor.sites[at].count_down(),
            "the taught site is suppressed"
        );
        // A placement adopts the shared lesson's exponent and lasting bit, no countdown.
        let lasting = Lesson {
            k: 2,
            lasting: true,
            ..Lesson::default()
        };
        let there_at = predictor.place_site(there, lasting).expect("a way");
        assert!(predictor.sites[there_at].forever);
        // Fill one set with two lasting lessons: a third site of the set is not placed.
        let set = Predictor::site_set_in(PREDICTOR_SITES, here);
        let mut same = (0..100_000u32)
            .map(|pc| SiteKey { pc, ..here })
            .filter(|k| *k != here && Predictor::site_set_in(PREDICTOR_SITES, *k) == set);
        let (s1, s2) = (same.next().expect("one"), same.next().expect("two"));
        let mut predictor = Predictor::new(0, Level0Sizes::FLOOR);
        assert!(predictor.place_site(s1, lasting).is_some());
        assert!(predictor.place_site(here, Lesson::default()).is_some());
        let s2_at = predictor
            .place_site(s2, Lesson::default())
            .expect("the weaker way yields");
        assert_eq!(predictor.find_site(here), None);
        predictor.sites[s2_at].forever = true;
        assert_eq!(
            predictor.place_site(here, Lesson::default()),
            None,
            "two lasting ways keep their lessons"
        );
        // The reset forgets every record.
        predictor.forget(5);
        assert_eq!((predictor.find_site(s1), predictor.generation), (None, 5));
        assert!(predictor.records.iter().all(|r| !predictor.is_live(r)));
    }

    #[test]
    fn the_shared_table_keeps_a_keys_lesson_merges_it_and_forgets_it_at_a_reset() {
        // ADR-028 J.4 item 3, R.1 (slice WS-L2.3): a lesson published under a generation is read
        // back under its key and generation alone, merged with a later one, and gone after the
        // reset — also when it is published again under the old generation.
        let table = SharedLessons::new();
        let key = LessonKey::method(3, 41, 100);
        let site = LessonKey::site(SiteKey {
            method: 100,
            code: 9,
            pc: 12,
        });
        assert_ne!(key, site, "the two kinds of key are apart");
        let g = table.generation();
        assert!(table.lesson(key, g).is_empty());
        let one = Lesson {
            k: 1,
            ..Lesson::default()
        };
        table.teach(key, one, g);
        assert_eq!(table.lesson(key, g), one);
        assert!(table.lesson(LessonKey::method(3, 41, 101), g).is_empty());
        table.teach(
            key,
            Lesson {
                sites: true,
                zero: 2,
                ..Lesson::default()
            },
            g,
        );
        assert_eq!(
            table.lesson(key, g),
            Lesson {
                k: 1,
                lasting: false,
                sites: true,
                zero: 2,
            },
            "merged"
        );
        // Slice WS-K69: the zero-overlap run is the newest publication's — an empty lesson ends
        // it — and an empty lesson is written over no other key's word.
        table.teach(key, Lesson::default(), g);
        assert_eq!(
            table.lesson(key, g),
            Lesson {
                k: 1,
                sites: true,
                ..Lesson::default()
            },
            "the run ended, the rest kept"
        );
        let other = LessonKey::method(3, 41, 101);
        table.teach(other, Lesson::default(), g);
        assert!(table.lesson(other, g).is_empty());
        let next = table.forget();
        assert_eq!(next, g + 1);
        assert!(table.lesson(key, next).is_empty(), "forgotten");
        table.teach(key, one, g);
        assert!(
            table.lesson(key, next).is_empty(),
            "a publication racing with the reset is no lesson of the new generation"
        );
    }

    #[test]
    fn a_race_on_the_shared_table_only_loses_or_delays_a_lesson() {
        // The integrator's ruling 4 on slice WS-L2.3: threads publish lessons of keys that share
        // words of a small table, concurrently, while others read. Whatever the interleaving, a
        // key's lesson read back is never more than the lessons taught for that key — no lesson
        // made up, none of another key's —; a lesson may be lost to a collision or a race. Since
        // slice WS-K82 the table's sets are two-way: at its floor, each key taught by one thread,
        // and at 65 536 words, each key taught by two threads at once, which may give it both
        // ways of its set (`SharedLessons::teach`).
        for (entries, publishers) in [(LESSON_ENTRIES, 1), (1 << 16, 2)] {
            race_on_the_shared_table(entries, publishers);
        }
    }

    /// [`a_race_on_the_shared_table_only_loses_or_delays_a_lesson`] over a table of `entries`
    /// words, each key taught by `publishers` threads.
    fn race_on_the_shared_table(entries: usize, publishers: usize) {
        let table = std::sync::Arc::new(SharedLessons::with_entries(entries));
        let generation = table.generation();
        // Each key's taught lessons: key i is taught exponents up to `i % 3`, lasting for i % 5
        // == 0, and nothing for i % 7 == 0.
        let taught = |i: u32| -> Lesson {
            if i.is_multiple_of(7) {
                Lesson::default()
            } else {
                Lesson {
                    k: (i % 3) as u8,
                    lasting: i.is_multiple_of(5),
                    sites: i.is_multiple_of(2),
                    zero: (i % 4) as u8,
                }
            }
        };
        let keys: Vec<(u32, LessonKey)> = (0..20_000u32)
            .map(|i| (i, LessonKey::method(i % 13, i, i.wrapping_mul(7))))
            .collect();
        let threads: Vec<_> = (0..4)
            .map(|t| {
                let table = std::sync::Arc::clone(&table);
                let keys = keys.clone();
                std::thread::spawn(move || {
                    for (n, &(i, key)) in keys.iter().enumerate() {
                        if (0..publishers).any(|p| (n + p) % 4 == t) {
                            let full = taught(i);
                            for k in 0..=full.k {
                                table.teach(key, Lesson { k, ..full }, generation);
                            }
                        } else {
                            let _ = table.lesson(key, generation);
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no panic");
        }
        let mut kept = 0;
        for &(i, key) in &keys {
            let read = table.lesson(key, generation);
            let full = taught(i);
            assert!(read.k <= full.k, "key {i}: an exponent never taught");
            assert!(
                !read.lasting || full.lasting,
                "key {i}: a lasting lesson never taught"
            );
            assert!(
                !read.sites || full.sites,
                "key {i}: a sites bit never taught"
            );
            assert!(
                read.zero == 0 || read.zero == full.zero,
                "key {i}: a run never taught"
            );
            kept += usize::from(!read.is_empty());
        }
        assert!(
            kept > 0 && kept <= entries,
            "{kept} lessons kept of 20 000 keys in {entries} words"
        );
    }

    /// A deterministic stream of 64-bit values (xorshift64*), for the keys of the size tests.
    fn keys_from(seed: u64) -> impl Iterator<Item = u64> {
        let mut x = seed | 1;
        std::iter::from_fn(move || {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            Some(x.wrapping_mul(0x2545_F491_4F6C_DD1D))
        })
    }

    /// The image sizes of the size audit (section 3): today's image, a Pharo-sized one and an
    /// application.
    const IMAGES: [(&str, usize); 3] = [
        ("today", 9_884),
        ("Pharo", 150_000),
        ("application", 300_000),
    ];

    #[test]
    fn the_tables_are_sized_from_the_images_methods() {
        // Slice WS-K82 (the size audit's F3 to F5): a record and a site record per four methods
        // and a shared word per method, rounded up to a power of two, between the sizes until the
        // slice and the caps.
        assert_eq!(Level0Sizes::for_methods(0), Level0Sizes::FLOOR);
        assert_eq!(Level0Sizes::for_methods(4_096), Level0Sizes::FLOOR);
        let sizes = |r, l| Level0Sizes {
            records: r,
            sites: r,
            lessons: l,
        };
        assert_eq!(Level0Sizes::for_methods(9_884), sizes(4_096, 16_384));
        assert_eq!(Level0Sizes::for_methods(150_000), sizes(65_536, 262_144));
        assert_eq!(Level0Sizes::for_methods(300_000), sizes(131_072, 524_288));
        assert_eq!(
            Level0Sizes::for_methods(usize::MAX),
            sizes(PREDICTOR_RECORDS_MAX, LESSON_ENTRIES_MAX)
        );
        for methods in [1, 1_000, 9_884, 65_537, 1 << 20, 3 << 20] {
            let s = Level0Sizes::for_methods(methods);
            assert!(s.records.is_power_of_two() && s.sites.is_power_of_two());
            assert!(s.lessons.is_power_of_two());
            assert!((PREDICTOR_ENTRIES..=PREDICTOR_RECORDS_MAX).contains(&s.records));
            assert!((LESSON_ENTRIES..=LESSON_ENTRIES_MAX).contains(&s.lessons));
            assert!(
                s.records * 4 >= methods.min(PREDICTOR_RECORDS_MAX * 4),
                "{methods}"
            );
            assert!(s.lessons >= methods.min(LESSON_ENTRIES_MAX), "{methods}");
            // Every set function stays inside its table at that size.
            let predictor = Predictor::new(0, s);
            for x in keys_from(methods as u64).take(1_000) {
                let set = predictor.set(x as u32 & 0xFFFF, (x >> 32) as u32);
                assert!(set.is_multiple_of(PREDICTOR_WAYS) && set + PREDICTOR_WAYS <= s.records);
                let key = SiteKey {
                    method: x as u32,
                    code: (x >> 32) as u32,
                    pc: (x >> 48) as u32,
                };
                let site = predictor.site_set(key);
                assert!(site.is_multiple_of(PREDICTOR_WAYS) && site + PREDICTOR_WAYS <= s.sites);
                let (first, _) = LessonKey(x).slot(s.lessons);
                assert!(first % LESSON_WAYS == 0 && first + LESSON_WAYS <= s.lessons);
            }
        }
    }

    #[test]
    fn the_image_sized_tables_keep_what_the_size_audit_counts() {
        // The size audit's section 4, recomputed by slice WS-K82 with the tables' own set
        // functions over random keys: of W live keys, the share whose set holds at most as many
        // keys as it has ways — they never evict one another, whatever the order. The Poisson
        // model gave 42 % of 1 000 records and 78 % of 1 000 shared keys before the slice, 0.4 %
        // and 38 % of 4 000, 0 and 9 % of 10 000; at the image-sized geometry it gives
        // records / shared keys of 91 / 99.3, 42 / 91 and 4.5 / 66 % on today's image, 99.95 /
        // 100, 99.3 / 99.95 and 96 / 99.7 % at Pharo size, 99.99 / 100, 99.8 / 99.99 and 99 /
        // 99.93 % at application size. Run with `--nocapture` for the table.
        let share = |sets: &[usize], ways: usize| {
            let mut count = std::collections::HashMap::new();
            for set in sets {
                *count.entry(set).or_insert(0usize) += 1;
            }
            sets.iter().filter(|set| count[set] <= ways).count() as f64 / sets.len() as f64
        };
        let mut lines = Vec::new();
        for (name, methods) in IMAGES {
            let sizes = Level0Sizes::for_methods(methods);
            let predictor = Predictor::new(0, sizes);
            for w in [1_000usize, 4_000, 10_000] {
                // Random class indices up to 60 000 and selector hashes; random 64-bit lesson
                // keys (the mix's output).
                let records: Vec<usize> = keys_from(w as u64 ^ methods as u64)
                    .take(w)
                    .map(|x| predictor.set((x % 60_000) as u32, (x >> 32) as u32))
                    .collect();
                let lessons: Vec<usize> = keys_from(!(w as u64) ^ methods as u64)
                    .take(w)
                    .map(|x| LessonKey(x).slot(sizes.lessons).0)
                    .collect();
                let (r, l) = (
                    share(&records, PREDICTOR_WAYS),
                    share(&lessons, LESSON_WAYS),
                );
                lines.push(format!(
                    "{name} ({methods} methods, {} records, {} words), W = {w}: records {:.1} %, \
                     shared keys {:.1} %",
                    sizes.records,
                    sizes.lessons,
                    r * 100.0,
                    l * 100.0
                ));
                // The model's share less three points (the keys' own scatter).
                let model = |sets: usize, ways: u32| {
                    let lambda = w as f64 / sets as f64;
                    (0..ways)
                        .map(|k| {
                            (-lambda).exp() * lambda.powi(k as i32)
                                / (1..=k).map(f64::from).product::<f64>()
                        })
                        .sum::<f64>()
                };
                assert!(
                    r >= model(sizes.records / PREDICTOR_WAYS, 2) - 0.03,
                    "{lines:?}"
                );
                assert!(
                    l >= model(sizes.lessons / LESSON_WAYS, 2) - 0.03,
                    "{lines:?}"
                );
                if methods >= 150_000 {
                    assert!(r >= 0.94 && l >= 0.99, "{lines:?}");
                }
            }
        }
        for line in lines {
            eprintln!("{line}");
        }
    }

    /// `n` selectors whose sends to class index `class` meet in one set of `predictor`, a set
    /// whose first record's index is above 65 535 (the widened record index, slice WS-K82).
    fn selectors_of_a_high_set(predictor: &Predictor, class: u32, n: usize) -> Vec<u32> {
        let selector = (0..u32::MAX)
            .find(|&s| predictor.set(class, s) > usize::from(u16::MAX))
            .expect("a set past 65 535");
        let set = predictor.set(class, selector);
        std::iter::once(selector)
            .chain((0..u32::MAX).filter(|&s| s != selector && predictor.set(class, s) == set))
            .take(n)
            .collect()
    }

    #[test]
    fn a_set_filled_past_two_ways_at_the_image_sized_table_still_places_every_candidate() {
        // The size audit's F3 at the image-sized geometry (slice WS-K82), whatever the image: a
        // predictor of an application's size (131 072 records), three methods of one set whose
        // records lie past 65 535. Two keep histories; the third is placed all the same, in the
        // way that keeps least alone (slice WS-K69's rule), and the evicted record is answered
        // for its lesson's publication. Its index is the one the method cache's slot names
        // (`u32` since the slice; `Interpreter`'s countdown test reads it back).
        let mut predictor = Predictor::new(0, Level0Sizes::for_methods(300_000));
        assert_eq!(predictor.records.len(), 131_072);
        let class = 3;
        let s = selectors_of_a_high_set(&predictor, class, 3);
        let a = predictor.place(class, s[0], 100, 7).expect("a way");
        let b = predictor.place(class, s[1], 200, 7).expect("the other way");
        assert!(a > usize::from(u16::MAX) && b > usize::from(u16::MAX));
        predictor.records[a].back_off(LEVEL0_DROP_BACKOFF_MAX);
        for _ in 0..2 {
            predictor.records[b].back_off(LEVEL0_DROP_BACKOFF_MAX);
        }
        assert_eq!(predictor.place(class, s[2], 300, 7), None, "no free way");
        let gone = predictor.records[a];
        let (c, evicted) = predictor.place_evicting(class, s[2], 300, 7);
        assert_eq!(
            (c, evicted),
            (a, Some(gone)),
            "the shorter countdown yields"
        );
        assert_eq!(predictor.find(class, s[2], 300), Some(c));
        assert_eq!(predictor.find(class, s[0], 100), None);
        assert_eq!(predictor.find(class, s[1], 200), Some(b), "b keeps its way");
        // The reset forgets them all at once, the table's size kept.
        predictor.forget(1);
        assert_eq!(predictor.find(class, s[1], 200), None);
        assert_eq!(
            predictor.place(class, s[1], 200, 7),
            Some(a),
            "an empty set again"
        );
        assert_eq!(predictor.records.len(), 131_072);
    }

    #[test]
    fn a_site_whose_set_lasts_twice_over_learns_its_lasting_lesson_through_the_shared_table() {
        // The size audit's F4 at the image-sized geometry (slice WS-K82): a site whose set's two
        // ways hold lasting suppressions gets no record (a site's lasting lesson never yields).
        // Its recoveries' lessons still reach the shared table: the first two are countdowns this
        // worker cannot keep, and the third lasts there, so its candidacies are suppressed from
        // then on — the countdowns lost, the lasting suppression kept. A worker with a record of
        // the site keeps its countdowns as before.
        let sizes = Level0Sizes::for_methods(300_000);
        let lessons = SharedLessons::with_entries(sizes.lessons);
        let mut predictor = Predictor::new(lessons.generation(), sizes);
        let here = SiteKey {
            method: 100,
            code: 9,
            pc: 12,
        };
        let set = predictor.site_set(here);
        let same: Vec<SiteKey> = (0..u32::MAX)
            .map(|pc| SiteKey { pc, ..here })
            .filter(|k| *k != here && Predictor::site_set_in(sizes.sites, *k) == set)
            .take(2)
            .collect();
        let lasting = Lesson {
            k: LEVEL0_DROP_BACKOFF_MAX,
            lasting: true,
            ..Lesson::default()
        };
        for other in same {
            assert!(predictor.place_site(other, lasting).is_some());
        }
        assert!(!predictor.site_suppressed(&lessons, here), "no lesson yet");
        for lesson in 1..=u32::from(LEVEL0_DROP_BACKOFF_MAX) {
            predictor.teach_site(&lessons, here);
            assert_eq!(
                predictor.find_site(here),
                None,
                "lesson {lesson}: no record"
            );
            assert!(
                !predictor.site_suppressed(&lessons, here),
                "lesson {lesson}: its countdown is lost on this worker"
            );
        }
        predictor.teach_site(&lessons, here);
        let shared = lessons.lesson(LessonKey::site(here), predictor.generation);
        assert!(shared.lasting, "the third lesson lasts in the shared table");
        for _ in 0..3 {
            assert!(
                predictor.site_suppressed(&lessons, here),
                "suppressed for good"
            );
        }
        assert_eq!(predictor.find_site(here), None, "still without a record");
        // A worker whose set has room keeps the site's countdown.
        let mut roomy = Predictor::new(lessons.generation(), sizes);
        let there = SiteKey { pc: 30, ..here };
        roomy.teach_site(&lessons, there);
        assert!(roomy.find_site(there).is_some());
        assert!(roomy.site_suppressed(&lessons, there) && roomy.site_suppressed(&lessons, there));
        assert!(
            !roomy.site_suppressed(&lessons, there),
            "2 candidacies after one lesson"
        );
    }

    #[test]
    fn a_collision_in_a_two_way_set_loses_the_weaker_lesson_and_makes_none_up() {
        // The size audit's F5 at the slice's associativity (slice WS-K82): the shared table at an
        // application's size (524 288 words), keys of one two-way set found by search. A third
        // key of the set takes the way of the lesson worth least — a countdown before a lasting
        // suppression, the smaller exponent first —, whose key reads no lesson any more: lost,
        // never another key's. An empty lesson takes no way. A word written under an earlier
        // generation goes before any current lesson.
        let entries = Level0Sizes::for_methods(300_000).lessons;
        let table = SharedLessons::with_entries(entries);
        let g = table.generation();
        let first = LessonKey::method(3, 0, 100).slot(entries).0;
        let keys: Vec<LessonKey> = (0..u32::MAX)
            .map(|s| LessonKey::method(3, s, 100))
            .filter(|key| key.slot(entries).0 == first)
            .take(6)
            .collect();
        let (a, b, c, d, e, f) = (keys[0], keys[1], keys[2], keys[3], keys[4], keys[5]);
        let lesson = |k, lasting| Lesson {
            k,
            lasting,
            ..Lesson::default()
        };
        table.teach(a, lesson(2, true), g);
        table.teach(b, lesson(1, false), g);
        assert_eq!(table.lesson(a, g), lesson(2, true));
        assert_eq!(table.lesson(b, g), lesson(1, false), "both kept: two ways");
        table.teach(c, lesson(1, false), g);
        assert_eq!(
            table.lesson(b, g),
            Lesson::default(),
            "b's countdown lost to c"
        );
        assert_eq!(
            table.lesson(a, g),
            lesson(2, true),
            "the lasting lesson stays"
        );
        assert_eq!(table.lesson(c, g), lesson(1, false));
        table.teach(d, lesson(3, false), g);
        assert_eq!(
            table.lesson(c, g),
            Lesson::default(),
            "the smaller exponent goes"
        );
        assert_eq!(table.lesson(d, g), lesson(3, false));
        table.teach(e, lesson(1, true), g);
        assert_eq!(
            table.lesson(d, g),
            Lesson::default(),
            "a countdown before a lasting one"
        );
        assert_eq!(
            (table.lesson(a, g), table.lesson(e, g)),
            (lesson(2, true), lesson(1, true))
        );
        table.teach(f, Lesson::default(), g);
        assert!(
            table.lesson(f, g).is_empty(),
            "an empty lesson takes no way"
        );
        assert_eq!(table.lesson(e, g), lesson(1, true));
        // Two lasting lessons: a newcomer takes the smaller exponent's way.
        table.teach(f, lesson(1, false), g);
        assert_eq!(table.lesson(e, g), Lesson::default());
        assert_eq!(table.lesson(a, g), lesson(2, true));
        // The reset: nothing of the old generation reads, and its words go first.
        let next = table.forget();
        assert!(keys.iter().all(|&key| table.lesson(key, next).is_empty()));
        table.teach(b, lesson(1, false), next);
        table.teach(c, lesson(1, false), next);
        assert_eq!(
            (table.lesson(b, next), table.lesson(c, next)),
            (lesson(1, false), lesson(1, false)),
            "the old generation's lasting lessons gave their ways"
        );
    }

    #[test]
    fn the_reset_costs_the_same_at_every_size_and_no_word_outlives_its_stamp() {
        // Slice WS-K82 (the integrator's request): the reset moves a predictor's stamp and the
        // shared table's generation instead of emptying the tables, which grew with the image.
        // A predictor's records and site records of an earlier stamp are empty ways; once in
        // 65 535 resets, when the stamp comes round, the tables are emptied. A shared word keeps
        // 15 bits of its generation and the words are emptied every LESSON_CLEAR_PERIOD resets,
        // so a word written under generation g never reads under g + 2^15, whose stamp is its.
        let sizes = Level0Sizes::for_methods(300_000);
        let mut predictor = Predictor::new(0, sizes);
        let at = predictor.place(3, 41, 100, 7).expect("a way");
        let site = SiteKey {
            method: 100,
            code: 9,
            pc: 12,
        };
        let site_at = predictor
            .place_site(site, Lesson::default())
            .expect("a way");
        for n in 1..=u32::from(u16::MAX) + 2 {
            predictor.forget(u64::from(n));
            assert_eq!(predictor.find(3, 41, 100), None, "reset {n}");
            assert_eq!(predictor.find_site(site), None, "reset {n}");
            assert_ne!(predictor.stamp, 0);
            if n == u32::from(u16::MAX) {
                assert_eq!(
                    predictor.stamp, 1,
                    "the stamp came round: the tables emptied"
                );
                assert_eq!(predictor.records[at], PredictorRecord::default());
                assert_eq!(predictor.sites[site_at], SiteRecord::default());
            }
        }
        let table = SharedLessons::with_entries(sizes.lessons);
        let key = LessonKey::method(3, 41, 100);
        let one = Lesson {
            k: 1,
            ..Lesson::default()
        };
        table.teach(key, one, 0);
        let mut generation = 0;
        while generation < 1 << 15 {
            generation = table.forget();
            assert!(table.lesson(key, generation).is_empty(), "{generation}");
            if generation == LESSON_CLEAR_PERIOD {
                assert!(
                    table.words().iter().all(|w| w.load(Ordering::Relaxed) == 0),
                    "cleared"
                );
                // A publication racing with that clear, under the old generation.
                table.teach(key, one, generation - 1);
            }
        }
        // The racing word's stamp comes round at LESSON_CLEAR_PERIOD - 1 + 2^15; the clear at
        // 2^15 took it before.
        let round = LESSON_CLEAR_PERIOD - 1 + (1 << 15);
        assert_eq!(
            stamp(round),
            stamp(LESSON_CLEAR_PERIOD - 1),
            "the same stamp"
        );
        assert!(
            table.lesson(key, round).is_empty(),
            "the racing word is gone"
        );
    }

    #[test]
    fn a_reset_racing_with_publishers_and_readers_makes_no_lesson_up() {
        // Slice WS-K82 (the review): resets move the generation through four clears and more
        // while publishers teach and readers read. Each publisher teaches every key the exponent
        // the key fixes and, as its run, the era of the generation it publishes under (bits
        // 14-16, which differ for a generation 2^15 away, whose stamp is the same). One publishes
        // under the table's generation, the others as stale workers would, 2^14 - 1, 2^14 and
        // 2^15 generations behind it, the last two dropped. A reader that finds a lesson under
        // the generation it read finds its key's exponent and that generation's era: no word of
        // another key, and none written under a generation of the same stamp, outlived a clear.
        let table = SharedLessons::with_entries(LESSON_ENTRIES);
        let era = |generation: u64| ((generation / LESSON_CLEAR_PERIOD) % 8) as u8;
        let exponent = |i: u32| (i % 15 + 1) as u8;
        let keys: Vec<(u32, LessonKey)> = (0..2_000u32)
            .map(|i| (i, LessonKey::method(i % 13, i, i.wrapping_mul(7))))
            .collect();
        let done = std::sync::atomic::AtomicBool::new(false);
        let found = AtomicU64::new(0);
        std::thread::scope(|scope| {
            for lag in [0, LESSON_CLEAR_PERIOD - 1, LESSON_CLEAR_PERIOD, 1 << 15] {
                let (table, keys, done) = (&table, &keys, &done);
                scope.spawn(move || {
                    while !done.load(Ordering::Relaxed) {
                        for &(i, key) in keys {
                            let generation = table.generation().saturating_sub(lag);
                            let lesson = Lesson {
                                k: exponent(i),
                                zero: era(generation),
                                ..Lesson::default()
                            };
                            table.teach(key, lesson, generation);
                        }
                    }
                });
            }
            for _ in 0..2 {
                let (table, keys, done, found) = (&table, &keys, &done, &found);
                scope.spawn(move || {
                    while !done.load(Ordering::Relaxed) {
                        for &(i, key) in keys {
                            let generation = table.generation();
                            let read = table.lesson(key, generation);
                            // A reader stopped inside `lesson` while 2^14 resets or more went by
                            // is the window `teach` documents: no verdict on its read.
                            let behind = table.generation() - generation;
                            if read.is_empty() || behind >= LESSON_CLEAR_PERIOD {
                                continue;
                            }
                            assert_eq!(read.k, exponent(i), "key {i}: another key's lesson");
                            assert_eq!(
                                read.zero,
                                era(generation),
                                "key {i} under {generation}: a lesson of another generation"
                            );
                            found.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
            let (table, done, found) = (&table, &done, &found);
            scope.spawn(move || {
                // At least four clears, and on until the readers have found lessons (at most
                // 64 clears).
                while (table.generation() < 4 * LESSON_CLEAR_PERIOD + 8
                    || found.load(Ordering::Relaxed) < 1_000)
                    && table.generation() < 64 * LESSON_CLEAR_PERIOD
                {
                    let _ = table.forget();
                    for _ in 0..64 {
                        std::hint::spin_loop();
                    }
                }
                done.store(true, Ordering::Relaxed);
            });
        });
        assert!(
            found.load(Ordering::Relaxed) >= 1_000,
            "{} lessons read",
            found.load(Ordering::Relaxed)
        );
    }

    #[test]
    fn a_publication_a_clear_period_behind_is_dropped() {
        // Slice WS-K82 (the review): a stale worker's publication, of a generation
        // LESSON_CLEAR_PERIOD or more behind the table's, is dropped, and so is its read. One
        // written after the clear since it would keep its stamp past the next clear, into the
        // generation 2^15 later. One period less one behind is still written.
        let table = SharedLessons::with_entries(LESSON_ENTRIES);
        let key = LessonKey::method(3, 41, 100);
        let one = Lesson {
            k: 1,
            ..Lesson::default()
        };
        let mut generation = 0;
        while generation < LESSON_CLEAR_PERIOD + 1 {
            generation = table.forget();
        }
        table.teach(key, one, 1);
        assert!(
            table.words().iter().all(|w| w.load(Ordering::Relaxed) == 0),
            "dropped"
        );
        assert!(table.lesson(key, 1).is_empty());
        table.teach(key, one, 2);
        assert_eq!(table.lesson(key, 2), one, "a period less one behind");
        // The clear at 2^15 takes it before its stamp comes round.
        while generation < 2 + (1 << 15) {
            generation = table.forget();
        }
        assert_eq!(stamp(generation), stamp(2));
        assert!(table.lesson(key, generation).is_empty(), "cleared");
    }
}
