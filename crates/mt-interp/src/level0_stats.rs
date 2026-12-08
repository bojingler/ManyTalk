//! Restricted Level 0's **per-method attribution** (slice WS-L1.5; ADR-022's notes of slice L1.5,
//! for WS-C9.1's review of the corpus): a measuring build, never shipped, compiled only with the
//! feature `level0-stats`, which counts per method what `RuntimeDiagnostics levelZero` counts per
//! session (N.1), so that the corpus's methods can be ranked by what the flag costs or gains on
//! them. The default build compiles none of it: the module, the interpreter's field and every
//! recording statement in [`crate::level0`] are `#[cfg(feature = "level0-stats")]`.
//!
//! # What is counted
//!
//! Per candidate method — the method a candidate send resolved to, keyed on each worker by its
//! identity hash and its selector's, named `Class>>selector` (`Class class>>selector` on the class
//! side) at its first event there:
//!
//! - `candidates` and `suppressed`: N.1's counters — every candidacy, the countdown of a method
//!   under back-off included, and those the predictor's say ended (the record suppressed, or none
//!   left for the method);
//! - `refused`, the candidacies the predictor let through that issued no attempt, by C.1's cause:
//!   `process` (item 3: masked, in a transaction, no home region, an allocation domain or a
//!   default lease, not a bytecode frame), `full` (item 5: no free slot), `receiver` and
//!   `argument` (item 2), `authority` (the home subdivision's verdict, B.2), `unscheduled` (no
//!   scheduler slot), `inline` (H.3: the send a rewind left its frame at, once) and `other` (no
//!   attempt id left, or a wrong arity — the remainder: `candidates = suppressed + refused +
//!   attempts` per method);
//! - `attempts`, `accepted` and of those `zero_overlap` (H.2's judgement at the acceptance),
//!   `dropped` by cause (`guard`, `exception`, `epoch`, `cancelled`, `pressure`, as N.1 counts
//!   them), `rewinds` (an issuing frame rewound to the method's send, C.7, C.8);
//! - `backoffs`: the predictor's lessons that lengthened the method's suppression (H.2: a drop, a
//!   refusal of the operands under slice L1.5's first lever, the last of a zero-overlap run);
//! - `attempt_us`: the accepted attempts' own runs, first run's start to completion, summed in
//!   microseconds (the parallel executor's clock; 0 under the reference executor, which reads
//!   none, F.4);
//! - since slice WS-C9.1, the work in interpreter steps (`Process.steps`, one per bytecode or
//!   native transition), exact under either executor and the same under the reference executor
//!   run after run: `steps_done`, the steps of the attempts' runs that ended in a completion —
//!   the method's body run in the guarded `Speculative` mode instead of inline —,
//!   `steps_preempted`, those of runs a quantum's end interrupted (the attempt went on later),
//!   `steps_dropped`, those of runs that ended dropped — work thrown away, to be done again
//!   inline —, and `steps_rewound`, the continuation's own steps from the issue to a rewind
//!   (C.7, C.8), thrown away with the prefix and replayed. A drop's cost is
//!   `steps_dropped + steps_rewound` steps beside its fixed costs; ADR-022's notes of slice C9.1
//!   rank the corpus's methods by them;
//! - since slice WS-K69, `evictions`: the placements of the method's record that took a way
//!   another live method's lesson held (ADR-022 H.2 as the slice amends it: a full two-way set
//!   gives a method that may be a candidate the way whose record keeps least alone, where until
//!   then the method got no record and was no candidate), the method that lost its record not
//!   named (its record holds hashes, not the method).
//!
//! # The report
//!
//! [`report_from_env`], which `manytalk`'s `main` calls as its command returns, writes when
//! `MANYTALK_LEVEL0_STATS` is set — to standard error for `1` or `stderr`, else appended to the
//! file the variable names — a line `# level0-stats: <the command line>`, a tab-separated table
//! with a header row and one row per method name (every worker's counts summed, a method replaced
//! since summed with its predecessor), sorted by `candidates`, then `refused`, then `attempts`,
//! all descending, and a last line `# totals: …` with the columns' sums. WS-C9.1 ranks by any
//! column. Each worker counts into its own table under an uncontended lock, registered at its
//! first event; the counts are exact at the report, which reads every table once the command
//! has returned.

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mt_bytecode::layout::method;
use mt_core::Oop;
use mt_heap::Heap;
use mt_process::DropCause;

use crate::Interpreter;
use crate::runtime::{rt_bytes, rt_slot};

/// Why a candidacy the predictor let through issued no attempt (the `refused_*` columns; C.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// C.1 item 3: masked, in a transaction, no home region, an allocation domain or a default
    /// lease, not a bytecode frame.
    Process = 0,
    /// C.1 item 5: no free slot.
    Full = 1,
    /// C.1 item 2: the receiver.
    Receiver = 2,
    /// C.1 item 2: an argument.
    Argument = 3,
    /// B.2, C.1: the home subdivision's verdict.
    Authority = 4,
    /// No scheduler slot (an attempt is a scheduler entry).
    Unscheduled = 5,
    /// H.3: the send a rewind left its frame at executes inline once.
    Inline = 6,
}

/// The counted refusals' column names, in [`Refusal`]'s order; `other` follows them.
const REFUSALS: [&str; 7] = [
    "process",
    "full",
    "receiver",
    "argument",
    "authority",
    "unscheduled",
    "inline",
];

/// The drops' column names, in N.1's order (guard, exception, epoch, cancelled, pressure).
const DROPS: [&str; 5] = ["guard", "exception", "epoch", "cancelled", "pressure"];

/// One method's counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MethodStats {
    /// Candidacies, the countdowns of a method under back-off included (N.1's `candidates`).
    pub candidates: u64,
    /// Candidacies the predictor's say ended (N.1's `suppressed`).
    pub suppressed: u64,
    /// Candidacies the predictor let through that issued no attempt, by [`Refusal`].
    pub refused: [u64; 7],
    /// Attempts issued.
    pub attempts: u64,
    /// Attempts accepted.
    pub accepted: u64,
    /// Accepted attempts judged zero overlap (H.2).
    pub zero_overlap: u64,
    /// Attempts dropped, by cause (guard, exception, epoch, cancelled, pressure).
    pub dropped: [u64; 5],
    /// Rewinds of an issuing frame to the method's send.
    pub rewinds: u64,
    /// Lessons that lengthened the method's suppression.
    pub backoffs: u64,
    /// The accepted attempts' own runs, in nanoseconds.
    pub attempt_ns: u64,
    /// Steps of attempt runs that ended in a completion (slice WS-C9.1).
    pub steps_done: u64,
    /// Steps of attempt runs a quantum's end interrupted (slice WS-C9.1).
    pub steps_preempted: u64,
    /// Steps of attempt runs that ended dropped: thrown away (slice WS-C9.1).
    pub steps_dropped: u64,
    /// The continuation's steps from an issue to the rewind to its send: thrown away and replayed
    /// (slice WS-C9.1).
    pub steps_rewound: u64,
    /// Placements of the method's record that took a way another live method's lesson held
    /// (slice WS-K69: ADR-022 H.2's replacement rule, `Predictor::place`).
    pub evictions: u64,
}

impl MethodStats {
    /// Adds `other`'s counts to these.
    pub fn add(&mut self, other: &MethodStats) {
        self.candidates += other.candidates;
        self.suppressed += other.suppressed;
        for (a, b) in self.refused.iter_mut().zip(other.refused) {
            *a += b;
        }
        self.attempts += other.attempts;
        self.accepted += other.accepted;
        self.zero_overlap += other.zero_overlap;
        for (a, b) in self.dropped.iter_mut().zip(other.dropped) {
            *a += b;
        }
        self.rewinds += other.rewinds;
        self.backoffs += other.backoffs;
        self.attempt_ns += other.attempt_ns;
        self.steps_done += other.steps_done;
        self.steps_preempted += other.steps_preempted;
        self.steps_dropped += other.steps_dropped;
        self.steps_rewound += other.steps_rewound;
        self.evictions += other.evictions;
    }

    /// Counts a refusal of `cause`.
    pub fn refuse(&mut self, cause: Refusal) {
        self.refused[cause as usize] += 1;
    }

    /// Counts a drop of `cause` in N.1's column (`DropCause::None` as a guard's).
    pub fn drop_of(&mut self, cause: DropCause) {
        let column = match cause {
            DropCause::Guard | DropCause::None => 0,
            DropCause::Exception => 1,
            DropCause::Epoch => 2,
            DropCause::Cancelled => 3,
            DropCause::Pressure => 4,
        };
        self.dropped[column] += 1;
    }

    /// The refused candidacies whose cause was not counted — no attempt id left, a wrong arity:
    /// the remainder of `candidates` after `suppressed`, the counted refusals and `attempts`.
    pub fn other(&self) -> u64 {
        self.candidates
            .saturating_sub(self.suppressed + self.refused.iter().sum::<u64>() + self.attempts)
    }

    /// Every refused candidacy, `other` included.
    pub fn refused_total(&self) -> u64 {
        self.refused.iter().sum::<u64>() + self.other()
    }
}

/// One worker's table: the method's key → its name and counts.
type Table = HashMap<u64, (String, MethodStats)>;

/// Every worker's table, for the report: each registered at its worker's first event.
static TABLES: Mutex<Vec<Arc<Mutex<Table>>>> = Mutex::new(Vec::new());

/// The continuation's step count at each issue, by the owner's pid and the slot (slice WS-C9.1):
/// read again at a rewind to the slot's send, for `steps_rewound`. One lock for every worker: the
/// measuring build's.
static ISSUED_STEPS: Mutex<Option<HashMap<(u64, u8), u64>>> = Mutex::new(None);

/// Notes that the process `pid` issued its slot `slot` at its step count `steps` (slice WS-C9.1).
pub fn note_issue(pid: u64, slot: u8, steps: u64) {
    ISSUED_STEPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert((pid, slot), steps);
}

/// The step count at which the process `pid` issued its slot `slot`, if noted (slice WS-C9.1).
pub fn issued_at(pid: u64, slot: u8) -> Option<u64> {
    ISSUED_STEPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|issued| issued.get(&(pid, slot)).copied())
}

/// A worker's handle on its own table (the interpreter's field in the measuring build).
#[derive(Debug, Default)]
pub struct Local {
    table: OnceLock<Arc<Mutex<Table>>>,
}

impl Local {
    /// Applies `count` to the counts of the method `key` names, named by `name` at its first
    /// event on this worker.
    pub fn record(
        &self,
        key: u64,
        name: impl FnOnce() -> String,
        count: impl FnOnce(&mut MethodStats),
    ) {
        let table = self.table.get_or_init(|| {
            let table = Arc::new(Mutex::new(Table::new()));
            TABLES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Arc::clone(&table));
            table
        });
        let mut table = table.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = table
            .entry(key)
            .or_insert_with(|| (name(), MethodStats::default()));
        count(&mut entry.1);
    }

    /// This worker's counts by method name (the report's rows of one worker; for tests).
    pub fn rows(&self) -> Vec<(String, MethodStats)> {
        let mut by_name: HashMap<String, MethodStats> = HashMap::new();
        if let Some(table) = self.table.get() {
            let table = table.lock().unwrap_or_else(PoisonError::into_inner);
            for (name, stats) in table.values() {
                by_name.entry(name.clone()).or_default().add(stats);
            }
        }
        by_name.into_iter().collect()
    }
}

impl Interpreter {
    /// This worker's per-method counts (the measuring build's; for tests).
    pub fn level0_stats(&self) -> &Local {
        &self.level0_stats
    }

    /// Counts an event of the candidate method `method` on this worker (see the module
    /// documentation); a `method` that is not an object counts nothing.
    pub(crate) fn level0_stat(
        &self,
        heap: &Heap,
        method: Oop,
        count: impl FnOnce(&mut MethodStats),
    ) {
        if !method.is_reference() {
            return;
        }
        let selector = rt_slot(heap, method, method::SELECTOR).unwrap_or(Oop::NULL);
        let selector_hash = if selector.is_reference() {
            heap.ident_hash(selector)
        } else {
            0
        };
        let key = (u64::from(heap.ident_hash(method)) << 32) | u64::from(selector_hash);
        self.level0_stats
            .record(key, || method_name(self, heap, method, selector), count);
    }
}

/// `Class>>selector` of `method`, `?` for a part that does not read.
fn method_name(interp: &Interpreter, heap: &Heap, method: Oop, selector: Oop) -> String {
    let class = rt_slot(heap, method, method::CLASS)
        .ok()
        .and_then(|class| crate::compiled_code::behavior_name(interp, heap, class).ok())
        .unwrap_or_else(|| "?".to_string());
    let selector = rt_bytes(heap, selector)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .unwrap_or_else(|_| "?".to_string());
    format!("{class}>>{selector}")
}

/// Every worker's counts summed by method name, in the report's order.
pub fn totals() -> Vec<(String, MethodStats)> {
    let mut by_name: HashMap<String, MethodStats> = HashMap::new();
    let tables = TABLES.lock().unwrap_or_else(PoisonError::into_inner);
    for table in tables.iter() {
        let table = table.lock().unwrap_or_else(PoisonError::into_inner);
        for (name, stats) in table.values() {
            by_name.entry(name.clone()).or_default().add(stats);
        }
    }
    let mut rows: Vec<(String, MethodStats)> = by_name.into_iter().collect();
    rows.sort_by(|(an, a), (bn, b)| {
        b.candidates
            .cmp(&a.candidates)
            .then(b.refused_total().cmp(&a.refused_total()))
            .then(b.attempts.cmp(&a.attempts))
            .then(an.cmp(bn))
    });
    rows
}

/// One row's counts after its first column, tab-separated, in the header's order.
fn columns(s: &MethodStats) -> String {
    let mut out = format!("{}\t{}\t{}", s.candidates, s.suppressed, s.refused_total());
    for n in s.refused {
        out.push_str(&format!("\t{n}"));
    }
    out.push_str(&format!(
        "\t{}\t{}\t{}\t{}\t{}",
        s.other(),
        s.attempts,
        s.accepted,
        s.zero_overlap,
        s.dropped.iter().sum::<u64>()
    ));
    for n in s.dropped {
        out.push_str(&format!("\t{n}"));
    }
    out.push_str(&format!(
        "\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        s.rewinds,
        s.backoffs,
        s.attempt_ns / 1_000,
        s.steps_done,
        s.steps_preempted,
        s.steps_dropped,
        s.steps_rewound,
        s.evictions
    ));
    out
}

/// The report's table: a header row, one tab-separated row per method, the sums' comment line.
pub fn table() -> String {
    let mut out = String::from("method\tcandidates\tsuppressed\trefused");
    for cause in REFUSALS {
        out.push_str(&format!("\trefused_{cause}"));
    }
    out.push_str("\trefused_other\tattempts\taccepted\tzero_overlap\tdropped");
    for cause in DROPS {
        out.push_str(&format!("\tdropped_{cause}"));
    }
    out.push_str("\trewinds\tbackoffs\tattempt_us");
    out.push_str("\tsteps_done\tsteps_preempted\tsteps_dropped\tsteps_rewound\tevictions\n");
    let mut sums = MethodStats::default();
    for (name, stats) in totals() {
        sums.add(&stats);
        out.push_str(&format!("{name}\t{}\n", columns(&stats)));
    }
    out.push_str(&format!("# totals:\t{}\n", columns(&sums)));
    out
}

/// Writes the report of the run `label` (the command line) when `MANYTALK_LEVEL0_STATS` is set:
/// to standard error for `1` or `stderr`, else appended to the file the variable names. A failed
/// write is reported on standard error and changes nothing else.
pub fn report_from_env(label: &str) {
    let Some(target) = std::env::var_os("MANYTALK_LEVEL0_STATS") else {
        return;
    };
    let report = format!("# level0-stats: {label}\n{}", table());
    if target == "1" || target == "stderr" {
        eprint!("{report}");
        return;
    }
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&target)
        .and_then(|mut file| file.write_all(report.as_bytes()));
    if let Err(e) = written {
        eprintln!("level0-stats: cannot append to {}: {e}", target.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workers_counts_are_summed_by_name_ranked_and_balanced() {
        let local = Local::default();
        local.record(7, || "L15Foo>>bar:".to_string(), |s| s.candidates += 3);
        local.record(
            7,
            || unreachable!("named at its first event"),
            |s| {
                s.suppressed += 1;
                s.refuse(Refusal::Receiver);
            },
        );
        local.record(9, || "L15Foo>>bar:".to_string(), |s| s.candidates += 1);
        let other = Local::default();
        other.record(
            1,
            || "L15Baz class>>qux".to_string(),
            |s| {
                s.candidates += 2;
                s.attempts += 1;
                s.drop_of(DropCause::Guard);
            },
        );
        let rows = totals();
        let bar = &rows
            .iter()
            .find(|(n, _)| n == "L15Foo>>bar:")
            .expect("a row")
            .1;
        assert_eq!(bar.candidates, 4, "two keys of one name summed");
        assert_eq!(bar.refused[Refusal::Receiver as usize], 1);
        assert_eq!(
            bar.other(),
            2,
            "the remainder: 4 - 1 suppressed - 1 refused - 0 attempts"
        );
        assert_eq!(bar.refused_total(), 3);
        let text = table();
        let header = text.lines().next().expect("a header");
        let width = header.split('\t').count();
        assert_eq!(width, 1 + 3 + 7 + 1 + 4 + 5 + 3 + 4 + 1);
        assert!(
            text.lines()
                .all(|l| l.starts_with('#') || l.split('\t').count() == width)
        );
        assert!(text.contains("L15Baz class>>qux\t2\t0\t1\t"));
        let order: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split('\t').next())
            .filter(|n| n.starts_with("L15"))
            .collect();
        assert_eq!(
            order,
            ["L15Foo>>bar:", "L15Baz class>>qux"],
            "by candidates"
        );
        assert!(
            text.lines()
                .last()
                .is_some_and(|l| l.starts_with("# totals:\t"))
        );
    }

    #[test]
    fn the_steps_of_attempts_and_rewinds_are_counted_by_how_they_ended() {
        // Slice WS-C9.1: the four step columns, in the header's order, which since slice WS-K69
        // the predictor's evictions follow.
        let local = Local::default();
        local.record(
            11,
            || "C91Foo>>steps".to_string(),
            |s| {
                s.steps_done += 40;
                s.steps_preempted += 3;
                s.steps_dropped += 25;
                s.steps_rewound += 6;
                s.evictions += 1;
            },
        );
        local.record(12, || "C91Foo>>steps".to_string(), |s| s.steps_done += 2);
        let text = table();
        let header: Vec<&str> = text.lines().next().expect("a header").split('\t').collect();
        let row: Vec<&str> = text
            .lines()
            .find(|l| l.starts_with("C91Foo>>steps\t"))
            .expect("a row")
            .split('\t')
            .collect();
        let column = |name: &str| row[header.iter().position(|h| *h == name).expect(name)];
        assert_eq!(column("steps_done"), "42", "two keys of one name summed");
        assert_eq!(column("steps_preempted"), "3");
        assert_eq!(column("steps_dropped"), "25");
        assert_eq!(column("steps_rewound"), "6");
        assert_eq!(column("evictions"), "1");
        assert_eq!(header.last(), Some(&"evictions"));
        // The issue's step count is kept per process and slot until the next issue of the slot.
        note_issue(9_001, 3, 120);
        assert_eq!(issued_at(9_001, 3), Some(120));
        note_issue(9_001, 3, 150);
        assert_eq!(issued_at(9_001, 3), Some(150));
        assert_eq!(issued_at(9_001, 4), None);
    }
}
