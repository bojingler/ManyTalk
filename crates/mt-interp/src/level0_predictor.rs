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
//! `RuntimeDiagnostics resetLevelZeroPredictor` (`level0ResetPredictor`) empties the shared
//! table and moves its generation ([`SharedLessons::forget`]); the calling worker forgets its
//! records and its method cache's summary bytes at once, every other worker at its next quantum
//! under Level 0 (`Interpreter::run_level0` compares its predictor's generation with the table's:
//! one relaxed load per quantum, with the flag on only). The test runner calls it before each
//! test's seed (`manytalk test` under either form of the flag) and `Level0Case >>
//! forgetPredictions` at the start of `Conformance-LevelZero`'s mechanism tests, so that no test
//! or seed inherits an earlier one's lesson (C9.1's row 3).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::level0::{LEVEL0_DROP_BACKOFF_MAX, PREDICTOR_ENTRIES, PREDICTOR_WAYS};

/// The site records of a worker's predictor (ADR-028 J.4 item 1; slice WS-L2.3, a stream
/// default): [`PREDICTOR_WAYS`] per set, the set chosen by the callee, the issuing code and the
/// `pc`, so that a method's sites do not share their ways with each other or with the method's
/// own record. Allocated at the worker's first site lesson.
pub const PREDICTOR_SITES: usize = 1024;

/// The words of the table the workers share (ADR-028 J.4 item 3; slice WS-L2.3, a stream
/// default): one per key, direct-mapped by the key's hash — 32 KiB per session.
pub const LESSON_ENTRIES: usize = 4096;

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
    pub(crate) valid: bool,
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
    /// and no history, used.
    pub(crate) fn fresh(class: u32, selector: u32, method: u32, summary: u16) -> PredictorRecord {
        PredictorRecord {
            valid: true,
            class,
            selector,
            method,
            summary,
            used: true,
            ..PredictorRecord::default()
        }
    }

    /// Whether the record is the one of the method whose identity hash is `method`, sent to class
    /// index `class` (slice WS-K69: a countdown's check that its slot's record is still its
    /// method's). The selector is not compared, so that the suppressed send computes one identity
    /// hash: two methods of one class whose identity hashes are equal and whose sends meet in
    /// one set are taken for each other — a countdown of the wrong record, advice that errs.
    pub(crate) fn is_for(&self, class: u32, method: u32) -> bool {
        self.valid && self.class == class && self.method == method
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
    pub(crate) valid: bool,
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
/// consideration.
#[derive(Debug)]
pub struct Predictor {
    pub(crate) records: Vec<PredictorRecord>,
    /// The site records, empty until the first site lesson.
    pub(crate) sites: Vec<SiteRecord>,
    /// The shared table's generation this predictor's records belong to: another one means a
    /// reset since, which forgets them.
    pub(crate) generation: u64,
}

impl Predictor {
    /// A predictor without records, of the shared table's `generation`.
    pub(crate) fn new(generation: u64) -> Predictor {
        Predictor {
            records: vec![PredictorRecord::default(); PREDICTOR_ENTRIES],
            sites: Vec::new(),
            generation,
        }
    }

    /// Forgets every record (ADR-028 R.1, the reset), now of `generation`; the allocation kept.
    pub(crate) fn forget(&mut self, generation: u64) {
        self.records.fill(PredictorRecord::default());
        self.sites.clear();
        self.generation = generation;
    }

    /// The first record of the set of a class index and a selector's identity hash.
    pub(crate) fn set(class: u32, selector: u32) -> usize {
        let h = u64::from(class)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(u64::from(selector))
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        ((h >> 40) as usize & (PREDICTOR_ENTRIES / PREDICTOR_WAYS - 1)) * PREDICTOR_WAYS
    }

    /// The index of the record of `method` sent as `selector` to class index `class`, if this
    /// worker keeps one.
    pub(crate) fn find(&self, class: u32, selector: u32, method: u32) -> Option<usize> {
        let set = Predictor::set(class, selector);
        (set..set + PREDICTOR_WAYS).find(|&at| {
            let r = &self.records[at];
            r.valid && r.class == class && r.selector == selector && r.method == method
        })
    }

    /// The free way of `method`'s set, sent as `selector` to class index `class`: a way that is
    /// empty, holds another method of the same class and selector (the method changed since:
    /// J.4 item 3's "a recompiled method starts afresh", its predecessor's lesson moot), or holds
    /// no history; `None` when both ways keep one of live methods.
    pub(crate) fn free_way(&self, class: u32, selector: u32, method: u32) -> Option<usize> {
        let set = Predictor::set(class, selector);
        let ways = set..set + PREDICTOR_WAYS;
        ways.clone()
            .find(|&at| !self.records[at].valid)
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
        self.records[at] = PredictorRecord::fresh(class, selector, method, summary);
        Some(at)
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
        let set = Predictor::set(class, selector);
        let at = (set..set + PREDICTOR_WAYS)
            .min_by_key(|&at| self.records[at].eviction_order())
            .expect("PREDICTOR_WAYS ways");
        let evicted = self.records[at];
        self.records[at] = PredictorRecord::fresh(class, selector, method, summary);
        for other in (set..set + PREDICTOR_WAYS).filter(|&other| other != at) {
            self.records[other].used = false;
        }
        (at, Some(evicted))
    }

    /// The first record of the set of site `key`.
    pub(crate) fn site_set(key: SiteKey) -> usize {
        let h = mix(
            (u64::from(key.method) << 32) | u64::from(key.code),
            u64::from(key.pc),
            0x5173_5EED,
        );
        (h as usize & (PREDICTOR_SITES / PREDICTOR_WAYS - 1)) * PREDICTOR_WAYS
    }

    /// The index of site `key`'s record, if this worker keeps one.
    pub(crate) fn find_site(&self, key: SiteKey) -> Option<usize> {
        if self.sites.is_empty() {
            return None;
        }
        let set = Predictor::site_set(key);
        (set..set + PREDICTOR_WAYS).find(|&at| self.sites[at].valid && self.sites[at].key == key)
    }

    /// Places a record of site `key` with the shared table's `lesson` adopted (its exponent and
    /// whether it lasts; the countdown none): a way that is empty, else the way whose lesson is
    /// weaker — not lasting, the smaller exponent —; `None` when both ways' suppressions last
    /// (the lesson is lost on this worker: a site's lasting suppression never yields).
    pub(crate) fn place_site(&mut self, key: SiteKey, lesson: Lesson) -> Option<usize> {
        if self.sites.is_empty() {
            self.sites = vec![SiteRecord::default(); PREDICTOR_SITES];
        }
        let set = Predictor::site_set(key);
        let at = (set..set + PREDICTOR_WAYS)
            .find(|&at| !self.sites[at].valid)
            .or_else(|| {
                (set..set + PREDICTOR_WAYS)
                    .filter(|&at| !self.sites[at].forever)
                    .min_by_key(|&at| self.sites[at].k)
            })?;
        self.sites[at] = SiteRecord {
            valid: true,
            key,
            k: lesson.k,
            skip: 0,
            forever: lesson.lasting,
        };
        Some(at)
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
/// A word's parts: the key's tag (bits 24–63), the generation it was written under (16–23) and
/// the lesson (0–15). An empty word is 0, whose tag no key has (a tag's top bit is set).
const LESSON_MASK: u64 = 0xFFFF;
const GENERATION_SHIFT: u32 = 16;
const GENERATION_MASK: u64 = 0xFF << GENERATION_SHIFT;
const TAG_MASK: u64 = !(LESSON_MASK | GENERATION_MASK);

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

    /// The word's index and the key's tag.
    fn slot(self) -> (usize, u64) {
        (
            self.0 as usize & (LESSON_ENTRIES - 1),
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
/// session's table of [`LESSON_ENTRIES`] words in its `World`, and the generation a reset moves.
/// Lock-free and lossy — advice, never an outcome (the module documentation): each word holds
/// one key's tag, the generation it was written under and a lesson; a word of another key
/// or another generation reads as no lesson.
#[derive(Debug)]
pub struct SharedLessons {
    generation: AtomicU64,
    words: Box<[AtomicU64]>,
}

impl Default for SharedLessons {
    fn default() -> SharedLessons {
        SharedLessons::new()
    }
}

impl SharedLessons {
    /// An empty table of generation 0.
    pub fn new() -> SharedLessons {
        SharedLessons {
            generation: AtomicU64::new(0),
            words: (0..LESSON_ENTRIES).map(|_| AtomicU64::new(0)).collect(),
        }
    }

    /// The table's generation: a predictor of another one forgets its records (R.1). One relaxed
    /// load.
    #[inline]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// The reset (ADR-028 R.1): every word emptied and the generation moved; answers the new
    /// generation. A publication racing with it writes under the old generation, which no
    /// reader of the new one takes.
    pub fn forget(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        for word in &*self.words {
            word.store(0, Ordering::Relaxed);
        }
        generation
    }

    /// The lesson of `key` under `generation` — none when the word holds another key's, or was
    /// written under another generation.
    pub(crate) fn lesson(&self, key: LessonKey, generation: u64) -> Lesson {
        let (index, tag) = key.slot();
        let word = self.words[index].load(Ordering::Relaxed);
        if word & TAG_MASK == tag && word & GENERATION_MASK == stamp(generation) {
            Lesson::from_bits(word)
        } else {
            Lesson::default()
        }
    }

    /// Publishes `lesson` of `key`, learnt under `generation`: merged into the word when it holds
    /// the key's lesson of that generation, else written over it (another key's lesson lost to
    /// the collision) — but an empty lesson, which only ends the key's zero-overlap run, is
    /// written over nothing else. A bounded compare-and-swap: a publication that loses
    /// [`TEACH_TRIES`] races gives up, the lesson to be learnt again.
    pub(crate) fn teach(&self, key: LessonKey, lesson: Lesson, generation: u64) {
        let (index, tag) = key.slot();
        let word = &self.words[index];
        let mut current = word.load(Ordering::Relaxed);
        for _ in 0..TEACH_TRIES {
            let stamped = tag | stamp(generation);
            let merged = if current & !LESSON_MASK == stamped {
                Lesson::from_bits(current).merge(lesson)
            } else if lesson.is_empty() {
                return;
            } else {
                lesson
            };
            let next = stamped | merged.bits();
            if next == current {
                return;
            }
            match word.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return,
                Err(found) => current = found,
            }
        }
    }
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
        assert_eq!(Predictor::set(7, 99), Predictor::set(7, 99), "a pure index");
        assert!(Predictor::set(7, 99) + PREDICTOR_WAYS <= PREDICTOR_ENTRIES);
        assert_eq!(Predictor::set(7, 99) % PREDICTOR_WAYS, 0);
        let key = SiteKey {
            method: 5,
            code: 6,
            pc: 7,
        };
        assert!(Predictor::site_set(key) + PREDICTOR_WAYS <= PREDICTOR_SITES);
        assert_eq!(Predictor::site_set(key) % PREDICTOR_WAYS, 0);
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
            valid: true,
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
        let set = Predictor::set(class, selector);
        let mut same = (0..100_000).filter(|&s| s != selector && Predictor::set(class, s) == set);
        let (other, third, fourth) = (
            same.next().expect("a second selector of the set"),
            same.next().expect("a third"),
            same.next().expect("a fourth"),
        );
        let mut predictor = Predictor::new(0);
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
        let set = Predictor::set(class, selector);
        let same: Vec<u32> = (0..100_000)
            .filter(|&s| s != selector && Predictor::set(class, s) == set)
            .take(5)
            .collect();
        let (other, third, fourth, fifth, sixth) = (same[0], same[1], same[2], same[3], same[4]);
        let mut predictor = Predictor::new(0);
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
        // A countdown's check: a record is its class's and method's alone.
        assert!(predictor.records[e2].is_for(class, 501));
        assert!(!predictor.records[e2].is_for(class, 500));
        assert!(!predictor.records[e2].is_for(class + 1, 501));
        assert!(!predictor.records[f].is_for(class, 501));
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
        let set = Predictor::set(class, selector);
        let same: Vec<u32> = (0..100_000)
            .filter(|&s| s != selector && Predictor::set(class, s) == set)
            .take(4)
            .collect();
        let mut predictor = Predictor::new(0);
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
        let mut predictor = Predictor::new(0);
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
        let set = Predictor::site_set(here);
        let mut same = (0..100_000u32)
            .map(|pc| SiteKey { pc, ..here })
            .filter(|k| *k != here && Predictor::site_set(*k) == set);
        let (s1, s2) = (same.next().expect("one"), same.next().expect("two"));
        let mut predictor = Predictor::new(0);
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
        assert!(predictor.records.iter().all(|r| !r.valid));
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
        // made up, none of another key's —; a lesson may be lost to a collision or a race.
        let table = std::sync::Arc::new(SharedLessons::new());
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
                        if n % 4 == t {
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
            kept > 0 && kept <= LESSON_ENTRIES,
            "{kept} lessons kept of 20 000 keys"
        );
    }
}
