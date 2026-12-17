//! The model check of broader Level 0's chain (ADR-028 N.3; slice WS-L2.1): one owner whose
//! continuation runs as a chain of three segments over two shared locations, resolved, released
//! and recovered as D.1–D.4 describe it, against an interfering ordinary writer, a transactional
//! reader and — one each — a callee's drop and a cancellation. Checked against the record (D, E),
//! not against the code, which `mt-interp`'s chain and the corpus's stage-8 tests test; ADR-015 §6
//! asks a model check of a new hand-over primitive, and the release is the TM's commit protocol
//! with an ordinary release, so the model checks the new composition. An exit test of milestone
//! M9 that is not a row (N.3, N.4 step 5): `scripts/check.sh` runs its bounded configuration
//! (N.5), the stage-8 gate its full bound in release. Slice WS-D9.1 wrote the file as a skeleton
//! of ignored tests, whose names it keeps; slice WS-L2.1 wrote the model.
//!
//! # The model
//!
//! Two shared locations, `A` (initially 4) and `B` (0), each a value, a version and an orec that
//! is free, held by the chain's release or held by the writer. The owner's program is three
//! segments, each after a candidate send whose callee is pure:
//!
//! - segment 1: read `A`, write `B := 11`, read `A` again — the re-check's finding 15's shape:
//!   a location read before the chain's first buffered write and read again after it;
//! - segment 2: read `A` — a segment that buffers no write and reads after the chain's first
//!   buffered write, which its release must validate all the same (D.3 step 2);
//! - segment 3: write `A := 31`, write `B := 32` — a release of two writes, which the reader must
//!   see all or none of.
//!
//! The chain records each read in its read set — the location's version, deduplicated against
//! the entries the read set's filter remembers since its last clearing (at each segment's start,
//! and at the chain's first buffered write, C.2) — and buffers each write. The resolution
//! (D.1) validates the whole chain without a lock (the earliest stale segment noted), then per
//! segment in issue order: its callee **accepted** — and then its segment released, or recovered
//! when the validation found it stale —, **dropped** (once: the segment recovered, the send and
//! the suffix re-executed inline), or the owner **cancelled** (once: the earliest unreleased
//! segment recovered and nothing re-executed). A **release** (D.3) takes four kinds of step: the
//! lock of every location the segment writes (waiting while the writer holds one); the check —
//! every read entry made after the chain's first buffered write current, its linearization point —;
//! the write-back of each buffered write; the unlock at new versions. A failed check unlocks
//! unchanged and recovers the segment. A **recovery** (D.4) selects the segment's own checkpoint,
//! discards its entries and the later segments', and re-executes from there as ordinary
//! execution: every read and write established at once.
//!
//! The **writer** writes `A := 100` and then `A := 101`, each an ordinary write: the orec locked
//! when free (else it waits), the value stored, the orec released at a new version. The
//! **reader** runs one read-only transaction over `A` and `B` (TL2: each read waits while the
//! orec is held; the commit validates both versions), retrying at most twice.
//!
//! # The properties
//!
//! The **projection** is the sequence of placed events: an ordinary access at its step; a
//! chain's read made before the chain's first buffered write at its execution; every other event
//! of a segment at its release's check, in program order (D.3, D.6). The model keeps the
//! projection's memory and checks:
//!
//! - **S** (sequential consistency, §21.2, §23.7.2): every placed read returns the value of the
//!   latest placed write of its location;
//! - **N** (no released write repeated or retracted, §23.7.3): each of the owner's writes is
//!   published at most once;
//! - **F** (the frontier, D.5): a recovery never selects a checkpoint behind a released segment;
//! - **L** (every orec a release locks is released): outside a release no orec is the chain's;
//! - **W** (an ordinary writer meeting a held orec waits and then writes, with no ownership
//!   failure: `F-34.3-130`'s progress leg, which no script can order): every run ends with the
//!   writer's writes done;
//! - **T** (the reader sees a release's writes all or none — an implementation property of the
//!   coordinated release, not a guarantee, §23.7.1's last sentence, E.2's first bullet: dropped
//!   with the coordination under O.6's off-ramp 2): every pair the reader commits is a state the
//!   projection passed through.
//!
//! # The seeded defects (N.3)
//!
//! `NoValidation` (a release without D.3's step 2), `EmptyBufferShortcut` (a release of a segment
//! that wrote nothing skips its validation, as `Tx::commit`'s empty-buffer shortcut would),
//! `RecoverBehindFrontier` (a recovery to segment 1's checkpoint after segment 1's release) and
//! `FilterUncleared` (the read set's filter left uncleared at the chain's first buffered write):
//! each must be found as a counterexample to the property it breaks.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Instant;

use stateright::{Checker, HasDiscoveries, Model, Property};

/// Location `A`.
const A: u8 = 0;
/// Location `B`.
const B: u8 = 1;

/// One operation of a segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    /// A shared read of the location.
    Read(u8),
    /// A shared write of the value into the location.
    Write(u8, u8),
}

/// The owner's program: three segments (the module documentation).
const PROGRAM: [&[Op]; 3] = [
    &[Op::Read(A), Op::Write(B, 11), Op::Read(A)],
    &[Op::Read(A)],
    &[Op::Write(A, 31), Op::Write(B, 32)],
];

/// The owner's writes, numbered for property N: `(segment, op)` → index.
const WRITES: [(u8, u8); 3] = [(0, 1), (2, 0), (2, 1)];

/// The values each location may hold, for the reader's pairs (property T).
const VALUES_A: [u8; 5] = [4, 31, 100, 101, 102];
const VALUES_B: [u8; 3] = [0, 11, 32];

/// The writer's values: the bounded configuration writes the first two, the full bound all three.
const WRITER: [u8; 3] = [100, 101, 102];

/// A location's orec holder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Holder {
    Free,
    Chain,
    Writer,
}

/// A shared location: its value, version and orec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Loc {
    val: u8,
    ver: u8,
    lock: Holder,
}

/// One executed operation of a segment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Done {
    /// The value a read observed.
    obs: u8,
    /// The version a read recorded, when it took a read-set entry.
    entry: Option<u8>,
    /// Whether the read is placed at the release: made after the chain's first buffered write, or
    /// answered by the segment's own buffered write.
    at_release: bool,
    /// Whether the read was answered by the segment's own buffered write (no entry).
    own: bool,
}

/// A segment's record: its operations executed, the first operation the read set's filter
/// remembers from (its last clearing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Seg {
    done: [Done; 3],
    ran: u8,
    window: u8,
}

/// The owner's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Owner {
    /// The chain runs segment `seg`'s operation `pc`.
    Chain {
        seg: u8,
        pc: u8,
    },
    /// The resolution's whole-chain validation (D.1 step 1).
    Validate,
    /// Slot `seg`'s outcome: accepted, dropped or cancelled.
    Outcome {
        seg: u8,
    },
    /// The release of segment `seg` (D.3): its lock, check, write-back of entry `wb`, unlock.
    Lock {
        seg: u8,
    },
    Check {
        seg: u8,
    },
    WriteBack {
        seg: u8,
        wb: u8,
    },
    Unlock {
        seg: u8,
    },
    /// Ordinary execution after a recovery: segment `seg`'s operation `pc`.
    Inline {
        seg: u8,
        pc: u8,
    },
    /// The program ended, or the owner was cancelled.
    Ended,
}

/// The reader's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Reader {
    ReadA { tries: u8 },
    ReadB { tries: u8, a: (u8, u8) },
    Commit { tries: u8, a: (u8, u8), b: (u8, u8) },
    Ended,
}

/// The seeded defects (the module documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Defect {
    NoValidation,
    EmptyBufferShortcut,
    RecoverBehindFrontier,
    FilterUncleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct State {
    mem: [Loc; 2],
    /// The projection's memory (the module documentation).
    oracle: [u8; 2],
    /// The projection's states passed through, a bit per pair of `VALUES_A` × `VALUES_B`.
    seen: u16,
    owner: Owner,
    segs: [Seg; 3],
    /// Whether the chain has buffered a shared write (its `first_write` set).
    written: bool,
    /// The segments released.
    released: u8,
    /// The earliest stale segment the whole-chain validation found.
    stale: Option<u8>,
    drops: u8,
    cancels: u8,
    /// How many times each of the owner's writes was published (property N).
    published: [u8; 3],
    writer: u8,
    writer_locked: bool,
    reader: Reader,
    /// What the reader committed.
    committed: Option<(u8, u8)>,
    /// Properties S and F broken (bits 1 and 2).
    broken: u8,
}

const BROKE_S: u8 = 1;
const BROKE_F: u8 = 2;

fn pair(a: u8, b: u8) -> u16 {
    let ia = VALUES_A.iter().position(|&v| v == a).unwrap_or(0);
    let ib = VALUES_B.iter().position(|&v| v == b).unwrap_or(0);
    1 << (ia * VALUES_B.len() + ib)
}

impl State {
    fn initial() -> State {
        let mem = [
            Loc {
                val: 4,
                ver: 0,
                lock: Holder::Free,
            },
            Loc {
                val: 0,
                ver: 0,
                lock: Holder::Free,
            },
        ];
        State {
            mem,
            oracle: [4, 0],
            seen: pair(4, 0),
            owner: Owner::Chain { seg: 0, pc: 0 },
            segs: [Seg::default(); 3],
            written: false,
            released: 0,
            stale: None,
            drops: 0,
            cancels: 0,
            published: [0; 3],
            writer: 0,
            writer_locked: false,
            reader: Reader::ReadA { tries: 0 },
            committed: None,
            broken: 0,
        }
    }

    /// The projection's write of `val` into `loc`, and the state it passes through.
    fn place_write(&mut self, loc: u8, val: u8) {
        self.oracle[usize::from(loc)] = val;
    }

    fn note_seen(&mut self) {
        self.seen |= pair(self.oracle[0], self.oracle[1]);
    }

    /// The projection's read of `loc` returning `obs`.
    fn place_read(&mut self, loc: u8, obs: u8) {
        if self.oracle[usize::from(loc)] != obs {
            self.broken |= BROKE_S;
        }
    }

    fn publish(&mut self, seg: u8, op: u8) {
        if let Some(k) = WRITES.iter().position(|&w| w == (seg, op)) {
            self.published[k] = self.published[k].saturating_add(1);
        }
    }

    /// The segment's own buffered value of `loc`, if it wrote it before operation `pc`.
    fn own_write(seg: u8, pc: u8, loc: u8) -> Option<u8> {
        PROGRAM[usize::from(seg)][..usize::from(pc)]
            .iter()
            .rev()
            .find_map(|op| match *op {
                Op::Write(l, v) if l == loc => Some(v),
                _ => None,
            })
    }

    /// Segment `seg`'s write locations.
    fn writes_of(seg: u8) -> impl Iterator<Item = (u8, u8, u8)> {
        PROGRAM[usize::from(seg)]
            .iter()
            .enumerate()
            .filter_map(|(i, op)| match *op {
                Op::Write(l, v) => Some((i as u8, l, v)),
                Op::Read(_) => None,
            })
    }

    /// Whether every validated read entry of `seg` — made after the chain's first buffered write
    /// — is current: the version recorded, the orec free or the chain's (its own write's lock).
    fn reads_current(&self, seg: u8) -> bool {
        let s = &self.segs[usize::from(seg)];
        PROGRAM[usize::from(seg)]
            .iter()
            .enumerate()
            .take(usize::from(s.ran))
            .all(|(i, op)| match (*op, s.done[i]) {
                (
                    Op::Read(l),
                    Done {
                        entry: Some(v),
                        at_release: true,
                        ..
                    },
                ) => {
                    let m = self.mem[usize::from(l)];
                    m.ver == v && m.lock != Holder::Writer
                }
                _ => true,
            })
    }
}

/// How far the configuration reaches: the writer's writes, the callees' drops, the reader's
/// retries.
#[derive(Clone, Copy, Debug)]
struct Bound {
    writes: u8,
    drops: u8,
    retries: u8,
}

/// `scripts/check.sh`'s configuration (N.5).
const BOUNDED: Bound = Bound {
    writes: 2,
    drops: 1,
    retries: 2,
};

/// The stage-8 gate's (N.4 step 5).
const FULL: Bound = Bound {
    writes: 3,
    drops: 2,
    retries: 3,
};

/// The model: the configuration's bound and defect.
struct ChainModel {
    bound: Bound,
    defect: Option<Defect>,
}

/// The steps the model takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// The owner's next step; `choice` picks a callee's outcome at `Outcome` (0 accepted, 1
    /// dropped, 2 cancelled).
    Owner(u8),
    /// The writer's next step.
    Writer,
    /// The reader's next step.
    Reader,
}

impl ChainModel {
    fn has(&self, defect: Defect) -> bool {
        self.defect == Some(defect)
    }

    /// The owner's chain read of `loc` at segment `seg`, operation `pc`.
    fn chain_read(&self, s: &mut State, seg: u8, pc: u8, loc: u8) {
        if let Some(v) = State::own_write(seg, pc, loc) {
            s.segs[usize::from(seg)].done[usize::from(pc)] = Done {
                obs: v,
                entry: None,
                at_release: true,
                own: true,
            };
            return;
        }
        let m = s.mem[usize::from(loc)];
        let window = s.segs[usize::from(seg)].window;
        // The read set's filter: an equal entry since its last clearing takes no new entry.
        let deduplicated = PROGRAM[usize::from(seg)]
            .iter()
            .enumerate()
            .skip(usize::from(window))
            .take(usize::from(pc).saturating_sub(usize::from(window)))
            .any(|(i, op)| {
                *op == Op::Read(loc) && s.segs[usize::from(seg)].done[i].entry == Some(m.ver)
            });
        let at_release = s.written;
        if !at_release {
            // A read before the chain's first buffered write is placed where it is made.
            s.place_read(loc, m.val);
        }
        s.segs[usize::from(seg)].done[usize::from(pc)] = Done {
            obs: m.val,
            entry: (!deduplicated).then_some(m.ver),
            at_release,
            own: false,
        };
    }

    /// The recovery of segment `seg` (D.4): its checkpoint selected, its entries and the later
    /// segments' discarded, the continuation re-executed inline from it, or the owner ended when
    /// cancelled.
    fn recover(&self, s: &mut State, seg: u8, cancelled: bool) {
        let checkpoint = if self.has(Defect::RecoverBehindFrontier) {
            0
        } else {
            seg
        };
        if checkpoint < s.released {
            s.broken |= BROKE_F;
        }
        for later in s.segs.iter_mut().skip(usize::from(checkpoint)) {
            *later = Seg::default();
        }
        s.stale = None;
        s.owner = if cancelled {
            Owner::Ended
        } else {
            Owner::Inline {
                seg: checkpoint,
                pc: 0,
            }
        };
    }

    fn owner_enabled(&self, s: &State) -> Vec<u8> {
        match s.owner {
            Owner::Chain { seg, pc } => match PROGRAM[usize::from(seg)][usize::from(pc)] {
                Op::Read(l) if State::own_write(seg, pc, l).is_none() => {
                    if s.mem[usize::from(l)].lock == Holder::Writer {
                        vec![]
                    } else {
                        vec![0]
                    }
                }
                _ => vec![0],
            },
            Owner::Outcome { .. } => {
                let mut choices = vec![0];
                if s.drops < self.bound.drops {
                    choices.push(1);
                }
                if s.cancels == 0 {
                    choices.push(2);
                }
                choices
            }
            Owner::Lock { seg } => {
                if State::writes_of(seg)
                    .any(|(_, l, _)| s.mem[usize::from(l)].lock == Holder::Writer)
                {
                    vec![]
                } else {
                    vec![0]
                }
            }
            Owner::Inline { seg, pc } => {
                let l = match PROGRAM[usize::from(seg)][usize::from(pc)] {
                    Op::Read(l) | Op::Write(l, _) => l,
                };
                if s.mem[usize::from(l)].lock == Holder::Free {
                    vec![0]
                } else {
                    vec![]
                }
            }
            Owner::Ended => vec![],
            _ => vec![0],
        }
    }

    fn owner_step(&self, s: &mut State, choice: u8) {
        match s.owner {
            Owner::Chain { seg, pc } => {
                match PROGRAM[usize::from(seg)][usize::from(pc)] {
                    Op::Read(l) => self.chain_read(s, seg, pc, l),
                    Op::Write(..) => {
                        if !s.written {
                            s.written = true;
                            // C.2: the filter cleared at the chain's first buffered write.
                            if !self.has(Defect::FilterUncleared) {
                                s.segs[usize::from(seg)].window = pc + 1;
                            }
                        }
                    }
                }
                s.segs[usize::from(seg)].ran = pc + 1;
                let next = usize::from(pc) + 1;
                s.owner = if next < PROGRAM[usize::from(seg)].len() {
                    Owner::Chain { seg, pc: pc + 1 }
                } else if usize::from(seg) + 1 < PROGRAM.len() {
                    // The next issue: a new segment, its filter cleared.
                    Owner::Chain {
                        seg: seg + 1,
                        pc: 0,
                    }
                } else {
                    Owner::Validate
                };
            }
            Owner::Validate => {
                s.stale = (s.released..3).find(|&seg| !s.reads_current(seg));
                s.owner = Owner::Outcome { seg: s.released };
            }
            Owner::Outcome { seg } => match choice {
                1 => {
                    s.drops += 1;
                    self.recover(s, seg, false);
                }
                2 => {
                    s.cancels += 1;
                    self.recover(s, seg, true);
                }
                _ => {
                    if s.stale.is_some_and(|stale| stale <= seg) {
                        self.recover(s, seg, false);
                    } else {
                        s.owner = Owner::Lock { seg };
                    }
                }
            },
            Owner::Lock { seg } => {
                for (_, l, _) in State::writes_of(seg) {
                    s.mem[usize::from(l)].lock = Holder::Chain;
                }
                s.owner = Owner::Check { seg };
            }
            Owner::Check { seg } => {
                let wrote = State::writes_of(seg).next().is_some();
                let skip = self.has(Defect::NoValidation)
                    || (self.has(Defect::EmptyBufferShortcut) && !wrote);
                if skip || s.reads_current(seg) {
                    // The linearization point: the segment's events placed in program order.
                    for (i, op) in PROGRAM[usize::from(seg)].iter().enumerate() {
                        let done = s.segs[usize::from(seg)].done[i];
                        match *op {
                            Op::Read(l) if done.at_release => s.place_read(l, done.obs),
                            Op::Read(_) => {}
                            Op::Write(l, v) => s.place_write(l, v),
                        }
                    }
                    s.note_seen();
                    s.owner = Owner::WriteBack { seg, wb: 0 };
                } else {
                    for (_, l, _) in State::writes_of(seg) {
                        s.mem[usize::from(l)].lock = Holder::Free;
                    }
                    self.recover(s, seg, false);
                }
            }
            Owner::WriteBack { seg, wb } => {
                if let Some((i, l, v)) = State::writes_of(seg).nth(usize::from(wb)) {
                    s.mem[usize::from(l)].val = v;
                    s.publish(seg, i);
                    s.owner = Owner::WriteBack { seg, wb: wb + 1 };
                } else {
                    s.owner = Owner::Unlock { seg };
                }
            }
            Owner::Unlock { seg } => {
                for (_, l, _) in State::writes_of(seg) {
                    let m = &mut s.mem[usize::from(l)];
                    m.ver += 1;
                    m.lock = Holder::Free;
                }
                s.released += 1;
                s.owner = if s.released < 3 {
                    Owner::Outcome { seg: s.released }
                } else {
                    Owner::Ended
                };
            }
            Owner::Inline { seg, pc } => {
                match PROGRAM[usize::from(seg)][usize::from(pc)] {
                    Op::Read(l) => {
                        let v = s.mem[usize::from(l)].val;
                        s.place_read(l, v);
                    }
                    Op::Write(l, v) => {
                        let m = &mut s.mem[usize::from(l)];
                        m.val = v;
                        m.ver += 1;
                        s.place_write(l, v);
                        s.note_seen();
                        s.publish(seg, pc);
                    }
                }
                let next = usize::from(pc) + 1;
                s.owner = if next < PROGRAM[usize::from(seg)].len() {
                    Owner::Inline { seg, pc: pc + 1 }
                } else if usize::from(seg) + 1 < PROGRAM.len() {
                    Owner::Inline {
                        seg: seg + 1,
                        pc: 0,
                    }
                } else {
                    Owner::Ended
                };
            }
            Owner::Ended => {}
        }
    }

    fn writer_enabled(&self, s: &State) -> bool {
        if s.writer >= self.bound.writes {
            return false;
        }
        s.writer_locked || s.mem[usize::from(A)].lock == Holder::Free
    }

    fn writer_step(s: &mut State) {
        let a = &mut s.mem[usize::from(A)];
        if !s.writer_locked {
            a.lock = Holder::Writer;
            s.writer_locked = true;
            return;
        }
        let v = WRITER[usize::from(s.writer)];
        a.val = v;
        a.ver += 1;
        a.lock = Holder::Free;
        s.writer_locked = false;
        s.writer += 1;
        s.place_write(A, v);
        s.note_seen();
    }

    fn reader_enabled(s: &State) -> bool {
        match s.reader {
            Reader::ReadA { .. } => s.mem[usize::from(A)].lock == Holder::Free,
            Reader::ReadB { .. } => s.mem[usize::from(B)].lock == Holder::Free,
            Reader::Commit { .. } => true,
            Reader::Ended => false,
        }
    }

    fn reader_step(&self, s: &mut State) {
        s.reader = match s.reader {
            Reader::ReadA { tries } => {
                let m = s.mem[usize::from(A)];
                Reader::ReadB {
                    tries,
                    a: (m.val, m.ver),
                }
            }
            Reader::ReadB { tries, a } => {
                let m = s.mem[usize::from(B)];
                Reader::Commit {
                    tries,
                    a,
                    b: (m.val, m.ver),
                }
            }
            Reader::Commit { tries, a, b } => {
                let (ma, mb) = (s.mem[usize::from(A)], s.mem[usize::from(B)]);
                let holds = |m: Loc, (_, ver): (u8, u8)| m.ver == ver && m.lock == Holder::Free;
                if holds(ma, a) && holds(mb, b) {
                    s.committed = Some((a.0, b.0));
                    Reader::Ended
                } else if tries < self.bound.retries {
                    Reader::ReadA { tries: tries + 1 }
                } else {
                    Reader::Ended
                }
            }
            Reader::Ended => Reader::Ended,
        };
    }

    /// Whether the owner is inside a release's lock: between its lock and its unlock.
    fn releasing(s: &State) -> bool {
        matches!(
            s.owner,
            Owner::Check { .. } | Owner::WriteBack { .. } | Owner::Unlock { .. }
        )
    }
}

const PROPERTY_S: &str = "S: the projection is sequentially consistent";
const PROPERTY_N: &str = "N: no released write is repeated";
const PROPERTY_F: &str = "F: no recovery selects a checkpoint behind the frontier";
const PROPERTY_L: &str = "L: every orec a release locks is released";
const PROPERTY_W: &str = "W: the writer meeting a held orec waits and then writes";
const PROPERTY_T: &str = "T: the reader sees a release's writes all or none";

impl Model for ChainModel {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State::initial()]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        if s.broken != 0 {
            return;
        }
        for choice in self.owner_enabled(s) {
            out.push(Action::Owner(choice));
        }
        if self.writer_enabled(s) {
            out.push(Action::Writer);
        }
        if ChainModel::reader_enabled(s) {
            out.push(Action::Reader);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = *last;
        match action {
            Action::Owner(choice) => self.owner_step(&mut s, choice),
            Action::Writer => ChainModel::writer_step(&mut s),
            Action::Reader => self.reader_step(&mut s),
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_S, |_, s: &State| s.broken & BROKE_S == 0),
            Property::always(PROPERTY_N, |_, s: &State| {
                s.published.iter().all(|&n| n <= 1)
            }),
            Property::always(PROPERTY_F, |_, s: &State| s.broken & BROKE_F == 0),
            Property::always(PROPERTY_L, |_, s: &State| {
                ChainModel::releasing(s) || s.mem.iter().all(|m| m.lock != Holder::Chain)
            }),
            Property::eventually(PROPERTY_W, |m: &ChainModel, s: &State| {
                s.writer == m.bound.writes
            }),
            Property::always(PROPERTY_T, |_, s: &State| {
                s.committed.is_none_or(|(a, b)| s.seen & pair(a, b) != 0)
            }),
        ]
    }
}

/// What one check found: the states, and the properties broken with their counterexamples.
struct Report {
    unique: usize,
    seconds: f64,
    failures: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} states; {:.2} s", self.unique, self.seconds)
    }
}

fn check(bound: Bound, defect: Option<Defect>) -> Report {
    let started = Instant::now();
    let checker = ChainModel { bound, defect }.checker().spawn_bfs().join();
    assert!(checker.is_done(), "the search ran to its end");
    let failures = checker
        .discoveries()
        .into_iter()
        .map(|(property, path)| format!("{property}: {:?}", path.into_actions()))
        .collect();
    Report {
        unique: checker.unique_state_count(),
        seconds: started.elapsed().as_secs_f64(),
        failures,
    }
}

/// Every property over every reachable state of `bound`'s configuration.
fn assert_holds(bound: Bound) {
    let report = check(bound, None);
    eprintln!("level0_chain_model, {bound:?}: {report}");
    assert!(
        report.failures.is_empty(),
        "the chain as recorded breaks a property — a design finding:\n{}",
        report.failures.join("\n")
    );
    assert!(report.unique > 1_000, "the search explores: {report}");
}

/// The chain's protocol holds at a small bound, the one `scripts/check.sh` runs (N.5).
#[test]
fn the_chain_protocol_holds_in_the_bounded_configuration() {
    assert_holds(BOUNDED);
}

/// The chain's protocol holds at its full bound, the stage-8 gate's step 5 in release (N.4).
#[test]
#[ignore = "the full bound: cargo test --release --test level0_chain_model -- --include-ignored"]
fn the_chain_protocol_holds_at_its_full_bound() {
    assert_holds(FULL);
}

/// Every seeded defect of N.3 breaks the property it names.
#[test]
fn every_seeded_defect_is_caught() {
    // ADR-028 N.3: each seeded defect's counterexample breaks the property it names.
    let seeded = [
        (Defect::NoValidation, PROPERTY_S),
        (Defect::EmptyBufferShortcut, PROPERTY_S),
        (Defect::RecoverBehindFrontier, PROPERTY_F),
        (Defect::FilterUncleared, PROPERTY_S),
    ];
    let mut missed = Vec::new();
    for (defect, property) in seeded {
        let checker = ChainModel {
            bound: BOUNDED,
            defect: Some(defect),
        }
        .checker()
        .finish_when(HasDiscoveries::AnyOf(BTreeSet::from([property])))
        .spawn_bfs()
        .join();
        match checker.discovery(property) {
            Some(path) => eprintln!(
                "seeded {defect:?} breaks {property}: {:?}",
                path.into_actions()
            ),
            None => missed.push(format!(
                "{defect:?} ({property}): found instead {:?}",
                checker.discoveries().keys().collect::<Vec<_>>()
            )),
        }
    }
    assert!(
        missed.is_empty(),
        "seeded defects not found:\n{}",
        missed.join("\n")
    );
}
