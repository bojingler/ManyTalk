//! Broader Level 0's **trace recorder** (ADR-028 K.2; slice WS-D9.2): a measuring build, never
//! shipped, compiled only with the feature `level0-trace`, which logs the committed projection of
//! shared storage — §21.2's first bullet — in **projection order**, for `tools/level0_diff.py
//! trace` to check against the reference semantics. The default build compiles none of it: the
//! module and every hook (`mt-facilities`' shared-storage primitives, [`crate::level0_chain`]'s
//! release and close) are `#[cfg(feature = "level0-trace")]`.
//!
//! # What is recorded
//!
//! Under the reference executor alone — one worker, so the recording order is the execution's
//! order (K.2); under the parallel executor nothing is recorded and the log says so —, for the
//! cells of every `SharedStorage` created while the command runs (`sharedStorageCreate`):
//!
//! - `init`: each cell's initial value at the storage's creation — the location's declaration; a
//!   location whose creation the log does not hold is never recorded, so the image's own storage
//!   stays out and a read without an `init` is a defect of the log or the projection;
//! - `read` and `write`: an ordinary access at its execution, by every process; inside broader
//!   Level 0's chain (`AttemptKind::Level0Chain`) a read made before the chain's first buffered
//!   shared write at its execution too, where D.3 step 2 places it (the re-check's finding 16),
//!   and every later read and every write **at the segment's release**, in program order
//!   ([`released`], from `Interpreter::level0_chain_release`); nothing of a recovered segment —
//!   its pending events are dropped when the chain closes ([`closed`]), §21.3 removing discarded
//!   provisional events. A transaction's accesses and a speculative attempt's (which meet a guard
//!   at any shared access, ADR-022 B.2) are not recorded: the trace workloads make none.
//!
//! Each event is `(process, sequence, kind, location, value)` (K.2; the review's finding 5): the
//! sequence a per-process counter of the process's recorded events taken at the access and carried
//! to the release, never reused, so that a recovered segment's numbers are skipped, not repeated;
//! the location the storage's identity hash and the cell's index; the value a SmallInteger's
//! value, another immediate's bits or a referent's identity hash, all stable across collections.
//!
//! # The log
//!
//! `MANYTALK_LEVEL0_TRACE=FILE` names the file the command appends to ([`begin`], which `main`
//! calls first): a line `# level0-trace: <the command line>`, then one line per event, `PID SEQ
//! KIND LOCATION VALUE AT` — `LOCATION` `c<hash>.<index>` (the hash in hexadecimal, the index
//! 1-based as the corpus's), `VALUE` `n<integer>`, `x<bits>` or `r<hash>`, `AT` `exec` or
//! `release` —, and at the end ([`finish`]) `# level0-trace: N events` and, when the parallel
//! executor ran, `# level0-trace: the parallel executor's accesses are not recorded (ADR-028
//! K.2)`.

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write as _};
use std::sync::{Mutex, PoisonError};

use mt_core::Oop;
use mt_heap::Heap;
use mt_process::{AttemptKind, Process};

use crate::Interpreter;

/// The environment variable naming the log file.
pub const ENV: &str = "MANYTALK_LEVEL0_TRACE";

/// An event's kind (K.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Init,
    Read,
    Write,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Init => "init",
            Kind::Read => "read",
            Kind::Write => "write",
        }
    }
}

/// A recorded value, stable across collections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Small(i64),
    Immediate(u64),
    Reference(u32),
}

/// One event, its sequence number taken at the access.
#[derive(Clone, Copy, Debug)]
struct Event {
    pid: u64,
    seq: u64,
    kind: Kind,
    storage: u32,
    index: usize,
    value: Value,
}

/// A chain's event awaiting its segment's release: the layer (segment) it was made in.
#[derive(Clone, Copy, Debug)]
struct Pending {
    layer: usize,
    event: Event,
}

/// The recorder's state, one per command.
struct Recorder {
    out: Option<BufWriter<File>>,
    /// The storages whose creation the log holds, by identity hash (the declared locations).
    declared: HashSet<u32>,
    /// Each process's next sequence number.
    seq: HashMap<u64, u64>,
    /// Each process's chain events awaiting their segments' releases, in program order.
    pending: HashMap<u64, Vec<Pending>>,
    events: u64,
    parallel: bool,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// Opens the log `MANYTALK_LEVEL0_TRACE` names, appending, and writes the command's header; with
/// the variable unset the recorder stays off. `main` calls it before the command runs.
pub fn begin(command: &str) {
    let Ok(path) = std::env::var(ENV) else {
        return;
    };
    let file = match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("manytalk: level0-trace: cannot open {path}: {error}");
            return;
        }
    };
    let mut out = BufWriter::new(file);
    let _ = writeln!(out, "# level0-trace: {command}");
    *RECORDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Recorder {
        out: Some(out),
        declared: HashSet::new(),
        seq: HashMap::new(),
        pending: HashMap::new(),
        events: 0,
        parallel: false,
    });
}

/// Writes the log's last lines and flushes it; `main` calls it as the command returns.
pub fn finish() {
    let mut guard = RECORDER.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    let (events, parallel) = (recorder.events, recorder.parallel);
    if let Some(out) = recorder.out.as_mut() {
        let _ = writeln!(out, "# level0-trace: {events} events");
        if parallel {
            let _ = writeln!(
                out,
                // ADR-028 K.2.
                "# level0-trace: the parallel executor's accesses are not recorded"
            );
        }
        let _ = out.flush();
    }
    *guard = None;
}

/// Runs `f` over the recorder when it is on and the executor is the reference executor (K.2);
/// under the parallel executor notes that it ran.
fn with(interp: &Interpreter, f: impl FnOnce(&mut Recorder)) {
    let mut guard = RECORDER.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(recorder) = guard.as_mut() else {
        return;
    };
    if !matches!(interp.sched.mode(), mt_sched::Mode::Reference { .. }) {
        recorder.parallel = true;
        return;
    }
    f(recorder);
}

fn value_of(heap: &Heap, oop: Oop) -> Value {
    if let Some(n) = oop.small_integer_value() {
        Value::Small(n)
    } else if oop.is_reference() {
        Value::Reference(heap.ident_hash(oop))
    } else {
        Value::Immediate(oop.raw())
    }
}

impl Recorder {
    fn next_seq(&mut self, pid: u64) -> u64 {
        let next = self.seq.entry(pid).or_insert(1);
        let seq = *next;
        *next += 1;
        seq
    }

    fn emit(&mut self, event: &Event, at: &str) {
        self.events += 1;
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let value = match event.value {
            Value::Small(n) => format!("n{n}"),
            Value::Immediate(bits) => format!("x{bits:x}"),
            Value::Reference(hash) => format!("r{hash}"),
        };
        let _ = writeln!(
            out,
            "{} {} {} c{:x}.{} {} {}",
            event.pid,
            event.seq,
            event.kind.name(),
            event.storage,
            event.index + 1,
            value,
            at
        );
    }

    /// Records an access of a declared cell: at its execution, or pending in the chain's segment.
    fn access(&mut self, process: &Process, kind: Kind, storage: u32, index: usize, value: Value) {
        if !self.declared.contains(&storage) || process.txn.is_some() {
            return;
        }
        // D.3 step 2: inside the chain a read before its first buffered write is placed where it
        // is made; every later read and every write waits for its segment's release.
        let layer = match process.attempt.as_deref() {
            None => None,
            Some(chain) if chain.kind == AttemptKind::Level0Chain => {
                if kind == Kind::Read && chain.chain.first_write.is_none() {
                    None
                } else {
                    Some(chain.layers.len().saturating_sub(1))
                }
            }
            // A speculative attempt's or a transaction's record: not recorded (the module's
            // documentation).
            Some(_) => return,
        };
        let pid = process.pid;
        let event = Event {
            pid,
            seq: self.next_seq(pid),
            kind,
            storage,
            index,
            value,
        };
        match layer {
            None => self.emit(&event, "exec"),
            Some(layer) => self
                .pending
                .entry(pid)
                .or_default()
                .push(Pending { layer, event }),
        }
    }
}

/// `sharedStorageCreate` made `storage` with `cells` cells holding `initial`: each cell's `init`,
/// the storage declared.
pub fn created(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    storage: Oop,
    cells: usize,
    initial: Oop,
) {
    with(interp, |recorder| {
        let hash = heap.ident_hash(storage);
        recorder.declared.insert(hash);
        // A new storage under a hash an older one had ends the older's events: the checker starts
        // the location afresh at its `init`, and nothing pending names the new one yet.
        let value = value_of(heap, initial);
        for index in 0..cells {
            let event = Event {
                pid: process.pid,
                seq: recorder.next_seq(process.pid),
                kind: Kind::Init,
                storage: hash,
                index,
                value,
            };
            recorder.emit(&event, "exec");
        }
    });
}

/// A read of cell `index` (0-based) of `storage` answered `value`.
pub fn read(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    storage: Oop,
    index: usize,
    value: Oop,
) {
    with(interp, |recorder| {
        let (hash, value) = (heap.ident_hash(storage), value_of(heap, value));
        recorder.access(process, Kind::Read, hash, index, value);
    });
}

/// A write of `value` into cell `index` (0-based) of `storage` was made (or buffered).
pub fn write(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    storage: Oop,
    index: usize,
    value: Oop,
) {
    with(interp, |recorder| {
        let (hash, value) = (heap.ident_hash(storage), value_of(heap, value));
        recorder.access(process, Kind::Write, hash, index, value);
    });
}

/// The chain of process `pid` released its segment `layer` (`Interpreter::level0_chain_release`):
/// the pending events of that segment and of every earlier one, in program order, at this point
/// of the projection.
pub fn released(interp: &Interpreter, pid: u64, layer: usize) {
    with(interp, |recorder| recorder.release(pid, layer));
}

/// The chain of process `pid` closed (`Interpreter::level0_chain_close`): every segment left
/// unreleased was recovered or ended, so its pending events are dropped — their sequence numbers
/// skipped (§21.3).
pub fn closed(interp: &Interpreter, pid: u64) {
    with(interp, |recorder| {
        recorder.pending.remove(&pid);
    });
}

impl Recorder {
    /// Emits process `pid`'s pending events of segments `..= layer`, in program order.
    fn release(&mut self, pid: u64, layer: usize) {
        let Some(pending) = self.pending.get_mut(&pid) else {
            return;
        };
        let upto = pending.partition_point(|p| p.layer <= layer);
        let due: Vec<Pending> = pending.drain(..upto).collect();
        for p in due {
            self.emit(&p.event, "release");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorder() -> Recorder {
        Recorder {
            out: None,
            declared: HashSet::from([7]),
            seq: HashMap::new(),
            pending: HashMap::new(),
            events: 0,
            parallel: false,
        }
    }

    fn pending(layer: usize, seq: u64) -> Pending {
        Pending {
            layer,
            event: Event {
                pid: 1,
                seq,
                kind: Kind::Write,
                storage: 7,
                index: 0,
                value: Value::Small(1),
            },
        }
    }

    #[test]
    fn a_release_emits_its_segments_events_and_leaves_the_later_ones_pending() {
        // K.2: a segment's pending events leave at its release, the earlier segments' with them;
        // a later segment's wait for its own release, and a sequence number is never reused.
        let mut recorder = recorder();
        recorder.pending.insert(
            1,
            vec![pending(0, 1), pending(1, 2), pending(1, 3), pending(2, 4)],
        );
        recorder.release(1, 1);
        assert_eq!(recorder.events, 3);
        let left: Vec<u64> = recorder.pending[&1].iter().map(|p| p.event.seq).collect();
        assert_eq!(left, [4]);
        recorder.release(1, 1);
        assert_eq!(recorder.events, 3, "nothing is emitted twice");
        assert_eq!(recorder.next_seq(1), 1);
        assert_eq!(recorder.next_seq(1), 2, "a sequence number is never reused");
    }
}
