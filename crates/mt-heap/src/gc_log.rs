//! The measuring feature `gc-log` (ADR-031 I.1, J.1; slice WS-P8.0; never shipped): one record per
//! collection, nothing per allocation, written as the command returns under `MANYTALK_GC_LOG`.
//! `gc_costs --only ladder` (`crates/mt-conformance/benches/gc_costs.rs`) reads it to get what
//! `RuntimeDiagnostics collections` cannot say (ADR-031 I.1): that protocol's `lastLiveWords` is
//! the to-space's carved top, a whole number of copy chunks, and it has neither the threshold nor
//! the words allocated.
//!
//! Timing is never read from this build: elapsed times and the totals of a run come from the
//! shipped binary, this one's runs being separate (ADR-031 J.1). A collection's pause in a record
//! is the same `Instant` span that [`crate::GcStats::last_pause`] reports, and the record is
//! written after it is taken.
//!
//! The default build compiles none of this: the collector's two call sites and the copier's
//! counter are `#[cfg(feature = "gc-log")]`, and the machine code of a build without it is byte
//! for byte the same (`__TEXT,__text`, ADR-029 H.3's check).

use std::cell::Cell;
use std::io::Write;
use std::sync::Mutex;
use std::time::Duration;

/// One collection, as ADR-031 I.1 lists its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcRecord {
    /// `full`: an allocation found the active space above the threshold; `requested`:
    /// `RuntimeDiagnostics collectGarbage`, the stress mode, an image save, a full actor table;
    /// since slice WS-P8.0d `runner`: a requested collection the test runner leads between two
    /// tests (`Session::collect`, under a [`Label`]).
    pub cause: &'static str,
    /// The collection's pause, as `GcStats::last_pause`.
    pub pause: Duration,
    /// The words carved in from-space when it started: the live data plus the garbage plus every
    /// chunk tail. Less the last record's [`to_top_words`](Self::to_top_words), what the mutators
    /// carved since the last collection.
    pub used_words_before: usize,
    /// The words of the objects it copied, exactly (chunk tails excluded): the survivors.
    pub copied_words: u64,
    /// The to-space's carved top after it (`Space::top`), a whole number of copy chunks: what
    /// `RuntimeDiagnostics collections` reports as `lastLiveWords`.
    pub to_top_words: usize,
    /// The threshold after it, in words (the capacity the next collection is triggered at).
    pub threshold_after_words: usize,
    /// The worker slots attached when it ran.
    pub workers: u32,
}

/// The records of this process, in order.
static RECORDS: Mutex<Vec<GcRecord>> = Mutex::new(Vec::new());

thread_local! {
    /// The cause a requested collection this thread leads is recorded under, while a [`Label`]
    /// lives (slice WS-P8.0d).
    static LABEL: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// While it lives, every requested collection its thread leads is recorded under its cause in
/// place of `requested` (slice WS-P8.0d; ADR-031 I.1, the collections by cause): the test runner's
/// collection between two tests, `runner`, apart from a program's own `RuntimeDiagnostics
/// collectGarbage`. A collection the space's threshold forced keeps `full`.
#[must_use]
pub struct Label(Option<&'static str>);

impl Label {
    /// Labels this thread's requested collections `cause` until the answer is dropped.
    pub fn set(cause: &'static str) -> Label {
        Label(LABEL.with(|l| l.replace(Some(cause))))
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        LABEL.with(|l| l.set(self.0));
    }
}

/// The cause a collection is recorded under: a requested one's label on this thread, if any.
pub(crate) fn cause(cause: &'static str) -> &'static str {
    if cause == "requested" {
        LABEL.with(Cell::get).unwrap_or(cause)
    } else {
        cause
    }
}

/// Appends one collection's record; the world is still stopped, but the pause was already read.
pub(crate) fn record(record: GcRecord) {
    RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(record);
}

/// The records so far, a copy (for tests).
pub fn records() -> Vec<GcRecord> {
    RECORDS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// One record as one line: `gc-log: n=<k> cause=<c> pause_ns=<p> used_words=<u> copied_words=<w>
/// to_top_words=<t> threshold_after_words=<a> workers=<n>`, the fields' order fixed so that a
/// reader splits on spaces.
pub fn line(n: usize, r: &GcRecord) -> String {
    format!(
        "gc-log: n={n} cause={} pause_ns={} used_words={} copied_words={} to_top_words={} \
         threshold_after_words={} workers={}",
        r.cause,
        r.pause.as_nanos(),
        r.used_words_before,
        r.copied_words,
        r.to_top_words,
        r.threshold_after_words,
        r.workers
    )
}

/// Writes the records as the command returns, as `barrier-stats` and `level0-stats` report:
/// `MANYTALK_GC_LOG=1` (or `stderr`) to standard error, any other value names a file the lines are
/// appended to, nothing when unset. `label` is the command line, after a first line
/// `gc-log: command <label>`.
pub fn report_from_env(label: &str) {
    let Some(target) = std::env::var_os("MANYTALK_GC_LOG") else {
        return;
    };
    let records = RECORDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .split_off(0);
    let mut text = format!("gc-log: command {label}\n");
    for (n, r) in records.iter().enumerate() {
        text.push_str(&line(n, r));
        text.push('\n');
    }
    let target = target.to_string_lossy();
    if target == "1" || target == "stderr" {
        eprint!("{text}");
    } else if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(target.as_ref())
    {
        let _ = file.write_all(text.as_bytes());
    } else {
        eprintln!("gc-log: cannot append to {target}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet};
    use mt_core::{Branch, Format, Oop};

    /// A collection of a small heap, with garbage and one survivor, is recorded with the words that
    /// survive it and the threshold (ADR-031 I.1).
    #[test]
    fn one_record_per_collection_with_copied_and_threshold() {
        let before = records().len();
        let mut heap = Heap::new(HeapConfig {
            initial_words: 64 * 1024,
            max_words: 1024 * 1024,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Bytes,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        let worker = heap.worker();
        for _ in 0..4 {
            heap.alloc(worker, &mut roots, AllocRequest::bytes(class, 1024))
                .unwrap();
        }
        let live = heap
            .alloc(worker, &mut roots, AllocRequest::bytes(class, 8))
            .unwrap();
        roots.push(live);
        heap.collect(&mut [&mut roots]);
        // The log is global to the process; other tests may be collecting beside this one.
        let new: Vec<GcRecord> = records()
            .split_off(before)
            .into_iter()
            .filter(|r| r.cause == "requested" && r.threshold_after_words == 64 * 1024)
            .collect();
        assert!(
            !new.is_empty(),
            "the requested collection's record: {new:?}"
        );
        // The copied words fit the words carved before it; the to-space's top may exceed both by a
        // copy chunk's tail.
        assert!(new[0].copied_words > 0);
        assert!(new[0].copied_words <= new[0].used_words_before as u64);
        assert!(new[0].copied_words <= new[0].to_top_words as u64);
        assert!(line(0, &new[0]).starts_with("gc-log: n=0 cause=requested pause_ns="));
        // Slice WS-P8.0d: under a label the same requested collection is the runner's, and the
        // label ends with its guard.
        let before = records().len();
        {
            let _label = Label::set("runner");
            assert_eq!((cause("requested"), cause("full")), ("runner", "full"));
            heap.collect(&mut [&mut roots]);
        }
        assert_eq!(cause("requested"), "requested");
        assert!(
            records()
                .split_off(before)
                .iter()
                .any(|r| r.cause == "runner"),
            "the runner's record"
        );
    }
}
