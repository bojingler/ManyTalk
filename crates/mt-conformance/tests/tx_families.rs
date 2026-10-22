//! The family harness at the tm level (ADR-020 R.4; slice WS-T4.1): closed-child families driven
//! through `mt_authority::tm` with the records of `mt_process`, without the interpreter. The
//! parent is an `Attempt` that holds its `TxFamily` in `operation` while the family lives; the
//! members are `Attempt`s linked to it (`MemberLink`) whose reads go through the family's view
//! (`tm::Tx::with_view`), and that hand their records into the family's `Slot`s; the owner's
//! acceptor validates and establishes them in logical order (`tm::validate_contribution`,
//! `tm::Delta::establish`) and folds the family into the parent (`tm::Tx::fold`), which commits.
//! Ordinary writers, ordinary readers and other transactions move and read the same locations.
//! It holds the real TM to WS-T4.0's model (`family_model.rs`, C.8): every step names the model's
//! action in its comment — `ParentRead`, `ParentWrite`, `Admit`, `Start`, `Read` with its
//! extension (`Sample`, `Revalidate`), `Write`, `Complete`, `FamilySample` and `Establish`, the
//! re-execution, `Abandon` and `Retry` of a doom, `Fold`, `Commit`, `OrdinaryWrite`, and the other
//! transaction's `OtherRead`, `OtherWrite` and `OtherCommit`.
//!
//! **The workload.** A family transaction — the parent — reads the ticker `z` and its count `w`
//! (R_P), writes `w + 1` (P), and admits an operation of three members: position 0 moves `x` by
//! `D`, position 1 moves `y` back by `D` — one transfer split over two members, so that a member's
//! write published before the outer commit would tear the pair —, position 2 moves both by `E`;
//! each reads `x` and `y` through its view first and checks their sum against its entry state
//! (`D` for the head at position 1, which sees position 0's write in D; 0 otherwise, and for a
//! candidate, which sees no predecessor), and reads `z` or `w` (`w` must be the parent's, from P).
//! After the fold the parent reads the pair through its redo, checks it, and commits. Other
//! transactions transfer between `x` and `y`; an ordinary writer moves `z` past the members' read
//! versions, so their reads of it extend and revalidate their views; ordinary readers count the
//! pairs they see torn. With a window of 1 every member runs as the head (M6a, J.1); with a larger
//! one, members past the frontier start as candidates (C.3), read without D, and are invalidated at
//! their turn — the conservative answer while their datums are WS-T4.2's — and re-executed as
//! the head (E.1). A collection moves every location's object between steps.
//!
//! **The drivers**, as `tx_stress` has them: the parallel executor's case, each process on a
//! worker thread of a booted session, polling its safepoint between steps with its records lent,
//! beside a collector thread; and the reference executor's case, the processes step-interleaved
//! on one worker under a seed, no orec held between steps (ADR-019 D.6), a collection every
//! `MANYTALK_GC_STRESS` steps (default 61). A family's owner and members share one process, their
//! steps drawn from its own seed, so a candidate runs between the head's steps and the owner's.
//!
//! **The tests.** `members_never_see_an_inconsistent_view` and `readers_never_see_a_family_in_part`
//! are R.4's exit tests as far as they need no interpreter: no member, head or candidate, observes
//! a view no state explains, and no ordinary reader observes a member's or a fold's write before
//! the outer commit or part of one after it; the final pair counts every committed transfer. The
//! negative control reads the base without the view and must find violations. The fold's in-place
//! application of D uses the real ownership predicate of ADR-019 J.7 over heap labels.
//!
//! **The executor legs** (slice WS-F4.1): `executor_members_never_see_an_inconsistent_view` runs
//! the same workload as a Smalltalk doit in a booted session ([`family_workload`]) — the members
//! the interpreter's, materialised by drivers and established by the owner's acceptor — under
//! three seeds of the reference executor and the parallel executor, and under collector stress
//! with `MANYTALK_GC_STRESS`.
//!
//! The matrix has no row for these (they are exit tests, not §34.3 bullets), so they carry no
//! `// conforms:` comment.

mod tm_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mt_authority::shared::{self as cells, Orec};
use mt_authority::tm::{
    self, Conflict, FrozenReads, FrozenRedo, Location, Tx, Validation, ViewRef,
};
use mt_authority::{ModeFault, SharedTables};
use mt_conformance::Xorshift64Star;
use mt_core::{Oop, Pid, ScopeIdx, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, RootSet, Roots};
use mt_interp::World;
use mt_process::FrameRef;
use mt_process::attempt::{Attempt, EntryCheckpoint, MemberLink, MemberMode};
use mt_process::family::{Contribution, FrozenView, MemberOutcome, Slot, TxFamily, TxRoot};
use tm_support::{
    Body, ExecSession, Executors, Kind, Session, attempt, cell, int, orec_of, retry, run_threads,
    scaled, small, tx,
};

/// The counters' cells: the ticker `z` and the parent's count `w`.
const Z: usize = 0;
const W: usize = 1;

/// The positions of a family.
const POSITIONS: usize = 3;

/// The members' transfers: position 0 moves `x` by `D` and position 1 moves `y` back by `D`;
/// position 2 moves both by `E`.
const D: i64 = 3;
const E: i64 = 5;

/// The seeds of the reference executor's case (100 in a release build).
const SEEDS: u64 = scaled(10);

/// The family transactions each family process commits in the parallel executor's case.
const ROUNDS: u64 = scaled(25);

/// The transfers each other transaction commits in the parallel executor's case.
const TRANSFERS: u64 = scaled(100);

/// The ordinary writes of `z` in the parallel executor's case.
const TICKS: u64 = scaled(200);

/// Where a run's locations live: `x` and `y` as cells 0 and 1 of one storage, or each of a kind
/// (ADR-019 D.1: a binding's own orec, a region-0 slot's stripe); `z` and `w` as cells of a
/// storage of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    OneStorage,
    Kinds(Kind, Kind),
}

/// The pins of a run's objects in its session: `x`'s, `y`'s (the same storage for
/// [`Layout::OneStorage`]) and the counters'.
#[derive(Clone, Copy, Debug)]
struct Pins {
    layout: Layout,
    x: usize,
    y: usize,
    counters: usize,
}

impl Pins {
    fn new(session: &mut Session, layout: Layout) -> Pins {
        let (x, y) = match layout {
            Layout::OneStorage => {
                let xy = session.storage(2);
                (xy, xy)
            }
            Layout::Kinds(kx, ky) => (session.location(kx), session.location(ky)),
        };
        Pins {
            layout,
            x,
            y,
            counters: session.storage(2),
        }
    }

    /// The roots a worker starts with: `x`'s object, `y`'s, the counters'.
    fn rooted(self, session: &Session) -> Vec<Oop> {
        vec![
            session.pinned(self.x),
            session.pinned(self.y),
            session.pinned(self.counters),
        ]
    }
}

/// A step's locations, read from its worker's roots after every collection.
#[derive(Clone, Copy, Debug)]
struct At {
    x: Location,
    y: Location,
    z: Location,
    w: Location,
}

impl At {
    fn of(layout: Layout, roots: &[Oop]) -> At {
        let (x, y) = match layout {
            Layout::OneStorage => (cell(roots[0], 0), cell(roots[0], 1)),
            Layout::Kinds(kx, ky) => (kx.at(roots[0]), ky.at(roots[1])),
        };
        At {
            x,
            y,
            z: cell(roots[2], Z),
            w: cell(roots[2], W),
        }
    }

    fn of_loc(self, loc: Loc) -> Location {
        match loc {
            Loc::X => self.x,
            Loc::Y => self.y,
            Loc::Z => self.z,
            Loc::W => self.w,
        }
    }
}

/// What the processes of a run counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    /// Outer commits of family transactions.
    family_commits: u64,
    /// Commits of the other transactions.
    transfers: u64,
    /// Members started as the head, and as candidates (C.3).
    heads: u64,
    candidates: u64,
    /// The owner's verdicts (D.1–D.2): established, and invalidated for re-execution (E.1).
    establishments: u64,
    invalidations: u64,
    /// Members that re-executed themselves on a stale read of their own (E.1–E.2).
    reexecutions: u64,
    /// Dooms (E.3): by a member's extension or a family extension.
    dooms: u64,
    /// Outer attempts retried: after a doom, a failed commit or a read of their own.
    outer_retries: u64,
    /// Folds (C.6).
    folds: u64,
    /// Views checked — members', parents' after the fold, other transactions' — and violations.
    views: u64,
    violations: u64,
    /// Ordinary pairs read while `x`'s orec stayed unchanged, and such pairs torn.
    pairs: u64,
    torn: u64,
    /// Ordinary writes of `z`.
    ticks: u64,
    /// Collections.
    collections: u64,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.family_commits += o.family_commits;
        self.transfers += o.transfers;
        self.heads += o.heads;
        self.candidates += o.candidates;
        self.establishments += o.establishments;
        self.invalidations += o.invalidations;
        self.reexecutions += o.reexecutions;
        self.dooms += o.dooms;
        self.outer_retries += o.outer_retries;
        self.folds += o.folds;
        self.views += o.views;
        self.violations += o.violations;
        self.pairs += o.pairs;
        self.torn += o.torn;
        self.ticks += o.ticks;
        self.collections += o.collections;
    }

    fn sum(all: &[Tally]) -> Tally {
        let mut total = Tally::default();
        all.iter().for_each(|t| total.add(t));
        total
    }
}

/// What a step reaches.
struct Ctx<'a> {
    heap: &'a Heap,
    tables: &'a SharedTables,
    world: &'a World,
    at: At,
    tally: &'a mut Tally,
}

/// The locations a member's callback names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loc {
    X,
    Y,
    Z,
    W,
}

/// One step of a member's callback.
#[derive(Clone, Copy, Debug)]
enum Op {
    /// The model's `Read`: through the view (C.3), extending past the member's `rv` (C.4).
    Read(Loc),
    /// The check before completion: `x + y` as the member's entry state has it (R.4).
    Check,
    /// The model's `Write`: what the member read of the location, moved by the amount, into its
    /// redo buffer.
    Write(Loc, i64),
}

/// The callback of the member at `position`.
fn program(position: usize) -> &'static [Op] {
    use Loc::{W as LW, X, Y, Z as LZ};
    match position {
        0 => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LZ),
            Op::Read(LW),
            Op::Write(X, D),
        ],
        1 => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LZ),
            Op::Write(Y, -D),
        ],
        _ => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LW),
            Op::Write(X, E),
            Op::Write(Y, -E),
        ],
    }
}

/// `x + y` in the view of the member at `position` running as `mode`: its entry state's for the
/// head — position 0 moved `x` by `D`, position 1 `y` back by `D` —, the base's for a candidate,
/// which sees no predecessor (C.3).
fn expected_sum(position: usize, mode: MemberMode) -> i64 {
    match (mode, position) {
        (MemberMode::Head, 1) => D,
        _ => 0,
    }
}

/// The TM state of a member's record reading through its family's view, as `mt_interp`'s `tx()`
/// builds it for a member (WS-F4.1): the record's fields, the link's family and mode.
fn member_tx(a: &mut Attempt) -> Tx<'_> {
    let Attempt {
        age,
        rv,
        reads,
        redo,
        member,
        ..
    } = a;
    let link = member.as_ref().expect("a member's record");
    Tx::new(*age, rv, reads, redo).with_view(ViewRef {
        family: &*link.family,
        head: link.mode == MemberMode::Head,
    })
}

/// Where a member is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Unstarted,
    Running(usize),
    /// Handed in (`Slot::Complete`), waiting for its turn (`WaitReason::Turn`).
    Waiting,
    Done,
    Abandoned,
}

/// A member of the current family: its record while it runs, and what its reads answered.
#[derive(Debug)]
struct Member {
    position: usize,
    record: Option<Attempt>,
    mode: MemberMode,
    stage: Stage,
    seen: [i64; 4],
}

impl Member {
    fn new(position: usize) -> Member {
        Member {
            position,
            record: None,
            mode: MemberMode::Head,
            stage: Stage::Unstarted,
            seen: [0; 4],
        }
    }

    /// The model's `Start` (H.3, B.3): a fresh record and label, the transaction's age, the
    /// parent's label, `rv` from the family (C.4), linked to the family as the head or a
    /// candidate. A re-execution starts the same way (E.1).
    fn start(&mut self, world: &World, parent: &Attempt, family: &Arc<TxFamily>, mode: MemberMode) {
        let id = world.next_attempt_id().expect("an attempt id");
        let mut record = Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 0,
            },
            0,
            family.rv.load(Ordering::SeqCst),
            parent.code_epoch,
            EntryCheckpoint::default(),
        );
        record.age = parent.age;
        record.parent = Some(parent.id);
        record.member = Some(MemberLink {
            family: Arc::clone(family),
            position: self.position as u32,
            mode,
        });
        self.record = Some(record);
        self.mode = mode;
        self.stage = Stage::Running(0);
        self.seen = [0; 4];
    }

    /// One step of the callback.
    fn op(&mut self, c: &mut Ctx<'_>, op: Op, control: bool, w: i64) -> Result<(), ModeFault> {
        let record = self.record.as_mut().expect("a running member's record");
        match op {
            Op::Read(loc) => {
                let at = c.at.of_loc(loc);
                let value = if control {
                    // The negative control: the base without the view, unvalidated.
                    cells::plain_read(c.tables, c.heap, at)?
                } else {
                    member_tx(record).read(c.tables, c.heap, at)?
                };
                self.seen[loc as usize] = small(value);
                if loc == Loc::W && !control && small(value) != w {
                    // P answers `w` before the base (C.3 step 3).
                    c.tally.violations += 1;
                }
            }
            Op::Check => {
                c.tally.views += 1;
                let expected = expected_sum(self.position, self.mode);
                if self.seen[Loc::X as usize] + self.seen[Loc::Y as usize] != expected {
                    c.tally.violations += 1;
                }
            }
            Op::Write(loc, delta) => {
                let value = int(self.seen[loc as usize] + delta);
                member_tx(record).write(c.heap, c.at.of_loc(loc), value)?;
            }
        }
        Ok(())
    }
}

/// Where a family transaction's parent is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    ReadZ,
    ReadW,
    WriteW,
    Admit,
    Family,
    AfterX,
    AfterY,
    Commit,
}

/// A process committing `left` more family transactions: the parent, the owner's acceptor and the
/// members of its current family, their steps drawn from its own generator.
#[derive(Debug)]
struct Group {
    /// The outer attempt: `operation` holds the family while it lives, which `Attempt::trace`
    /// visits — its frozen view, delta and slots — through it (ADR-020 M).
    parent: Attempt,
    root: Arc<TxRoot>,
    phase: Phase,
    family: Option<Arc<TxFamily>>,
    frontier: usize,
    members: Vec<Member>,
    /// `w` as the parent read it and then as its P holds it.
    w: i64,
    /// `x` as the parent read it after the fold.
    x: i64,
    left: u64,
    /// How many positions from the frontier may run (J.2; 1 for M6a's serial heads).
    window: usize,
    control: bool,
    scope: ScopeIdx,
    rng: Xorshift64Star,
}

impl Group {
    fn new(world: &World, left: u64, window: usize, control: bool, seed: u64, n: u32) -> Group {
        let parent = attempt(world);
        Group {
            root: Arc::new(TxRoot::new(parent.age)),
            parent,
            phase: Phase::ReadZ,
            family: None,
            frontier: 0,
            members: Vec::new(),
            w: 0,
            x: 0,
            left,
            window: window.max(1),
            control,
            scope: ScopeIdx::new(n, 1),
            rng: Xorshift64Star::new(seed),
        }
    }

    fn done(&self) -> bool {
        self.left == 0
    }

    /// Visits the records the process holds: the parent's — its family with it — and its running
    /// members'.
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.parent.trace(visitor);
        for member in &mut self.members {
            if let Some(record) = &mut member.record {
                record.trace(visitor);
            }
        }
    }

    fn step(&mut self, c: &mut Ctx<'_>) {
        if self.phase == Phase::Family {
            let actors: Vec<usize> = (0..=POSITIONS).filter(|&a| self.enabled(a)).collect();
            assert!(!actors.is_empty(), "a family that cannot move: {self:?}");
            match actors[self.rng.next_below(actors.len() as u64) as usize] {
                POSITIONS => self.acceptor_step(c),
                i => self.member_step(c, i),
            }
        } else {
            self.parent_step(c);
        }
    }

    /// Whether actor `a` can move: the owner (`POSITIONS`) or the member at position `a`.
    fn enabled(&self, a: usize) -> bool {
        let family = self.family.as_ref().expect("a family");
        let doomed = self.root.is_doomed();
        let slots = family.slots.lock().unwrap();
        if a == POSITIONS {
            return if doomed {
                self.members
                    .iter()
                    .all(|m| !matches!(m.stage, Stage::Running(_) | Stage::Waiting))
            } else {
                self.frontier == POSITIONS || matches!(slots[self.frontier], Slot::Complete(_))
            };
        }
        match self.members[a].stage {
            Stage::Unstarted => !doomed && a < self.frontier + self.window,
            Stage::Running(_) => true,
            Stage::Waiting => {
                doomed || matches!(slots[a], Slot::Established(_) | Slot::Reexecute(_))
            }
            Stage::Done | Stage::Abandoned => false,
        }
    }

    /// The parent's steps outside its family.
    fn parent_step(&mut self, c: &mut Ctx<'_>) {
        let (tables, heap, at) = (c.tables, c.heap, c.at);
        let outcome = match self.phase {
            // The model's `ParentRead`: R_P.
            Phase::ReadZ => tx(&mut self.parent).read(tables, heap, at.z).map(drop),
            Phase::ReadW => tx(&mut self.parent)
                .read(tables, heap, at.w)
                .map(|v| self.w = small(v)),
            // The model's `ParentWrite`: P.
            Phase::WriteW => {
                let w = self.w + 1;
                tx(&mut self.parent)
                    .write(heap, at.w, int(w))
                    .map(|()| self.w = w)
            }
            Phase::Admit => {
                self.admit();
                return;
            }
            // After the fold the parent reads what its members wrote through its redo (C.6).
            Phase::AfterX => tx(&mut self.parent)
                .read(tables, heap, at.x)
                .map(|v| self.x = small(v)),
            Phase::AfterY => tx(&mut self.parent).read(tables, heap, at.y).map(|v| {
                c.tally.views += 1;
                if self.x + small(v) != 0 {
                    c.tally.violations += 1;
                }
            }),
            // The model's `Commit` (ADR-019 D.5): a writing commit validates every retained read.
            Phase::Commit => tx(&mut self.parent).commit(tables, heap).map(drop),
            Phase::Family => unreachable!("the family's steps are the acceptor's and the members'"),
        };
        match outcome {
            Ok(()) => {
                self.phase = match self.phase {
                    Phase::ReadZ => Phase::ReadW,
                    Phase::ReadW => Phase::WriteW,
                    Phase::WriteW => Phase::Admit,
                    Phase::AfterX => Phase::AfterY,
                    Phase::AfterY => Phase::Commit,
                    _ => {
                        c.tally.family_commits += 1;
                        self.left -= 1;
                        self.parent = attempt(c.world);
                        self.root = Arc::new(TxRoot::new(self.parent.age));
                        Phase::ReadZ
                    }
                }
            }
            Err(ModeFault::Conflict(_)) => self.restart(c),
            Err(fault) => panic!("a parent's step {:?}: {fault:?}", self.phase),
        }
    }

    /// The model's `Admit` (H.2, C.1): the parent's redo and read set frozen into a new family —
    /// P and R_P —, its `rv` the parent's; the parent holds it in `operation`.
    fn admit(&mut self) {
        let frozen = FrozenView {
            redo: FrozenRedo::freeze(&mut self.parent.redo).expect("room to freeze"),
            reads: FrozenReads::freeze(&mut self.parent.reads).expect("room to freeze"),
        };
        let family = Arc::new(TxFamily::new(
            Arc::clone(&self.root),
            self.parent.id,
            Pid(0),
            self.scope,
            POSITIONS as u32,
            self.window as u32,
            self.parent.rv,
            frozen,
        ));
        self.parent.operation = Some(Arc::clone(&family));
        self.parent.root = Some(Arc::clone(&self.root));
        self.family = Some(family);
        self.frontier = 0;
        self.members = (0..POSITIONS).map(Member::new).collect();
        self.phase = Phase::Family;
    }

    /// The model's `Retry` (E.3; ADR-019 B.6): the outer attempt retries — its logs dropped, a
    /// fresh id, the same age —, the family dropped with every contribution in its slots.
    fn restart(&mut self, c: &mut Ctx<'_>) {
        if let Some(family) = self.family.take() {
            family
                .slots
                .lock()
                .unwrap()
                .iter_mut()
                .for_each(|slot| *slot = Slot::Unstarted);
        }
        self.parent.operation = None;
        self.parent.root = None;
        self.members.clear();
        retry(c.world, &mut self.parent);
        self.root = Arc::new(TxRoot::new(self.parent.age));
        self.phase = Phase::ReadZ;
        c.tally.outer_retries += 1;
    }

    /// The owner's acceptor (D.1), one event per step.
    fn acceptor_step(&mut self, c: &mut Ctx<'_>) {
        let family = Arc::clone(self.family.as_ref().expect("a family"));
        if self.root.is_doomed() {
            // Every member has stopped (E.3): the outermost attempt retries.
            c.tally.dooms += 1;
            self.restart(c);
            return;
        }
        if self.frontier == POSITIONS {
            // The model's `Fold` (C.6): P and R_P given back, R_est joined, D applied — nothing
            // here is the parent's own storage, so all of it into its redo —, its rv the family's.
            let mut delta = family.delta.lock().unwrap();
            let rv = family.rv.load(Ordering::SeqCst);
            tx(&mut self.parent)
                .fold(
                    c.heap,
                    (&family.frozen.redo, &family.frozen.reads),
                    &mut delta,
                    rv,
                    |_| false,
                )
                .expect("the fold's growth");
            drop(delta);
            self.parent.operation = None;
            self.parent.root = None;
            self.family = None;
            c.tally.folds += 1;
            self.phase = Phase::AfterX;
            return;
        }
        // The model's `FamilySample` and `Establish` (D.1 steps 1–2) for the frontier's
        // contribution.
        let i = self.frontier;
        let contribution =
            match std::mem::replace(&mut family.slots.lock().unwrap()[i], Slot::Unstarted) {
                Slot::Complete(contribution) => contribution,
                other => unreachable!("position {i}: {other:?}"),
            };
        let record = &contribution.record;
        let link = record.member.as_ref().expect("a member's record");
        let verdict = if link.mode == MemberMode::Candidate {
            // A candidate's datums are WS-T4.2's to validate; invalid until then (E.1's
            // conservative invalidation, §16.7.1).
            Validation::Invalid
        } else {
            tm::validate_contribution(
                c.tables,
                c.heap,
                &*family,
                record.rv,
                &record.reads,
                &record.witness,
                |_, _| false,
            )
        };
        match verdict {
            Validation::Valid => {
                // D.4: its redo into D, its reads into R_est.
                family
                    .delta
                    .lock()
                    .unwrap()
                    .establish(c.heap, Some(&record.redo), &record.reads)
                    .expect("R_est's growth");
                family.slots.lock().unwrap()[i] = Slot::Established(MemberOutcome::Succeeded);
                self.frontier += 1;
                c.tally.establishments += 1;
            }
            Validation::Invalid => {
                // E.1: the record handed back to re-execute as the head.
                family.slots.lock().unwrap()[i] = Slot::Reexecute(contribution.record);
                c.tally.invalidations += 1;
            }
            Validation::Doomed => self.root.doomed.store(true, Ordering::SeqCst),
        }
    }

    fn member_step(&mut self, c: &mut Ctx<'_>, i: usize) {
        let family = Arc::clone(self.family.as_ref().expect("a family"));
        let doomed = self.root.is_doomed();
        let (frontier, control, w) = (self.frontier, self.control, self.w);
        let m = &mut self.members[i];
        match m.stage {
            Stage::Unstarted => {
                // The model's `Start`: the head when every predecessor is established (C.3).
                let mode = if i == frontier {
                    MemberMode::Head
                } else {
                    MemberMode::Candidate
                };
                m.start(c.world, &self.parent, &family, mode);
                family.slots.lock().unwrap()[i] = Slot::Running { mode };
                match mode {
                    MemberMode::Head => c.tally.heads += 1,
                    MemberMode::Candidate => c.tally.candidates += 1,
                }
            }
            Stage::Running(_) | Stage::Waiting if doomed => {
                // The model's `Abandon` (E.3): the member stops at its next safepoint.
                m.record = None;
                m.stage = Stage::Abandoned;
            }
            Stage::Running(pc) => {
                let ops = program(i);
                match m.op(c, ops[pc], control, w) {
                    Ok(()) if pc + 1 == ops.len() => {
                        // The model's `Complete` (D.1): the record handed into the slot.
                        let record = m.record.take().expect("a running member's record");
                        family.slots.lock().unwrap()[i] = Slot::Complete(Box::new(Contribution {
                            record: Box::new(record),
                            outcome: MemberOutcome::Succeeded,
                            payload: Oop::NULL,
                            minimal: None,
                            report: None,
                        }));
                        m.stage = Stage::Waiting;
                    }
                    Ok(()) => m.stage = Stage::Running(pc + 1),
                    Err(ModeFault::Conflict(Conflict::ReadInvalidated)) => {
                        // The model's `Revalidate` failing on its own reads or the recheck: the
                        // member re-executes itself (E.1–E.2).
                        c.tally.reexecutions += 1;
                        let mode = if i == frontier {
                            MemberMode::Head
                        } else {
                            MemberMode::Candidate
                        };
                        m.start(c.world, &self.parent, &family, mode);
                        family.slots.lock().unwrap()[i] = Slot::Running { mode };
                    }
                    Err(ModeFault::Conflict(Conflict::Doomed)) => {
                        // The model's `Revalidate` failing on R_P or R_est: the doom (E.3).
                        self.root.doomed.store(true, Ordering::SeqCst);
                        m.record = None;
                        m.stage = Stage::Abandoned;
                    }
                    Err(fault) => panic!("member {i} at {:?}: {fault:?}", ops[pc]),
                }
            }
            Stage::Waiting => {
                let mut slots = family.slots.lock().unwrap();
                match std::mem::replace(&mut slots[i], Slot::Unstarted) {
                    Slot::Established(outcome) => {
                        slots[i] = Slot::Established(outcome);
                        m.stage = Stage::Done;
                    }
                    Slot::Reexecute(record) => {
                        // Invalid at its turn (E.1): a fresh record and label, as the head.
                        drop(record);
                        m.start(c.world, &self.parent, &family, MemberMode::Head);
                        slots[i] = Slot::Running {
                            mode: MemberMode::Head,
                        };
                    }
                    other => unreachable!("member {i} waiting at {other:?}"),
                }
            }
            Stage::Done | Stage::Abandoned => unreachable!("member {i} cannot move"),
        }
    }
}

/// One logical process of a run.
#[derive(Debug)]
enum Proc {
    /// Family transactions.
    Group(Box<Group>),
    /// The other transaction: `left` more transfers `x += d, y -= d`, its view checked (the
    /// model's `OtherRead`, `OtherWrite`, `OtherCommit`).
    Transfer {
        a: Box<Attempt>,
        phase: u8,
        x: i64,
        y: i64,
        d: i64,
        left: u64,
    },
    /// The ordinary writer: `left` more writes of `z` (the model's `OrdinaryWrite`).
    Ticker { n: i64, left: u64 },
    /// An ordinary reader: `left` more pairs, counted when `x`'s orec stayed unchanged.
    Reader {
        phase: u8,
        before: Orec,
        x: i64,
        y: i64,
        left: u64,
    },
}

impl Proc {
    fn done(&self) -> bool {
        match self {
            Proc::Group(group) => group.done(),
            Proc::Transfer { left, .. } | Proc::Ticker { left, .. } | Proc::Reader { left, .. } => {
                *left == 0
            }
        }
    }

    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Proc::Group(group) => group.trace(visitor),
            Proc::Transfer { a, .. } => a.trace(visitor),
            Proc::Ticker { .. } | Proc::Reader { .. } => {}
        }
    }

    fn step(&mut self, c: &mut Ctx<'_>) {
        let (heap, tables, world, at) = (c.heap, c.tables, c.world, c.at);
        match self {
            Proc::Group(group) => group.step(c),
            Proc::Transfer {
                a,
                phase,
                x,
                y,
                d,
                left,
            } => {
                let outcome = match *phase {
                    0 => tx(a).read(tables, heap, at.x).map(|v| *x = small(v)),
                    1 => tx(a).read(tables, heap, at.y).map(|v| *y = small(v)),
                    2 => tx(a).write(heap, at.x, int(*x + *d)),
                    3 => tx(a).write(heap, at.y, int(*y - *d)),
                    _ => tx(a).commit(tables, heap).map(drop),
                };
                match outcome {
                    Ok(()) if *phase == 4 => {
                        c.tally.transfers += 1;
                        *left -= 1;
                        *phase = 0;
                        **a = attempt(world);
                    }
                    Ok(()) => {
                        if *phase == 1 {
                            c.tally.views += 1;
                            if *x + *y != 0 {
                                c.tally.violations += 1;
                            }
                        }
                        *phase += 1;
                    }
                    Err(ModeFault::Conflict(_)) => {
                        retry(world, a);
                        *phase = 0;
                    }
                    Err(fault) => panic!("the other transaction: {fault:?}"),
                }
            }
            Proc::Ticker { n, left } => {
                *n += 1;
                cells::plain_write(tables, heap, at.z, int(*n)).expect("z writes");
                c.tally.ticks += 1;
                *left -= 1;
            }
            Proc::Reader {
                phase,
                before,
                x,
                y,
                left,
            } => match *phase {
                0 => {
                    *before = orec_of(tables, heap, at.x);
                    *x = small(cells::plain_read(tables, heap, at.x).expect("x reads"));
                    *phase = 1;
                }
                1 => {
                    *y = small(cells::plain_read(tables, heap, at.y).expect("y reads"));
                    *phase = 2;
                }
                _ => {
                    if matches!(*before, Orec::Unlocked(_))
                        && orec_of(tables, heap, at.x) == *before
                    {
                        c.tally.pairs += 1;
                        if *x + *y != 0 {
                            c.tally.torn += 1;
                        }
                    }
                    *left = left.saturating_sub(1);
                    *phase = 0;
                }
            },
        }
    }
}

/// A process's records as collector roots.
struct ProcRoots<'a>(&'a mut Proc);

impl Roots for ProcRoots<'_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.trace(visitor);
    }
}

/// Every location of a run back at 0 by ordinary writes.
fn reset(session: &mut Session, pins: Pins) {
    let tables = session.tables();
    let at = At::of(pins.layout, &pins.rooted(session));
    for location in [at.x, at.y, at.z, at.w] {
        cells::plain_write(&tables, &session.heap, location, int(0)).expect("a reset");
    }
}

/// The run's pair and count after it: `x` counts every committed transfer, `y` keeps `x + y = 0`,
/// `w` every committed family transaction.
fn finals(session: &Session, pins: Pins) -> (i64, i64, i64) {
    let tables = session.tables();
    let at = At::of(pins.layout, &pins.rooted(session));
    let read = |l| small(cells::plain_read(&tables, &session.heap, l).expect("a read"));
    (read(at.x), read(at.y), read(at.w))
}

/// What `transfers` other transactions moved, `d` being `t + 1` for the `t`-th, and `families`
/// family transactions, each moving `x` by `D + E`.
fn moved(transfers: &[(i64, u64)], families: u64) -> i64 {
    transfers.iter().map(|&(d, n)| d * n as i64).sum::<i64>() + (D + E) * families as i64
}

/// The collection period of the reference executor's case: `MANYTALK_GC_STRESS=N` collects every
/// N steps, as `manytalk` collects at every N-th allocation; 61 by default.
fn collect_every() -> u64 {
    std::env::var("MANYTALK_GC_STRESS")
        .ok()
        .and_then(|n| n.parse::<u64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(61)
}

/// The reference executor's case under `seed`: the processes step-interleaved on the session's
/// one worker, the next drawn from the seed among those not done; no orec is held between steps
/// (ADR-019 D.6); every [`collect_every`] steps a collection moves every object with every record
/// lent.
fn interleave(session: &mut Session, seed: u64, procs: &mut [Proc], pins: Pins) -> Tally {
    let (tables, world) = (session.tables(), session.world());
    let every = collect_every();
    reset(session, pins);
    let mut rng = Xorshift64Star::new(seed);
    let mut tally = Tally::default();
    for steps in 1u64.. {
        let live: Vec<usize> = (0..procs.len()).filter(|&i| !procs[i].done()).collect();
        if live.is_empty() {
            break;
        }
        assert!(
            steps < 5_000_000,
            "seed {seed}: no progress after {steps} steps"
        );
        let next = live[rng.next_below(live.len() as u64) as usize];
        let at = At::of(pins.layout, &pins.rooted(session));
        procs[next].step(&mut Ctx {
            heap: &session.heap,
            tables: &tables,
            world: &world,
            at,
            tally: &mut tally,
        });
        assert!(
            [at.x, at.y, at.z, at.w]
                .iter()
                .all(|&l| !matches!(orec_of(&tables, &session.heap, l), Orec::TxLocked(_))),
            "seed {seed}, step {steps}: an orec is held between steps"
        );
        if steps.is_multiple_of(every) {
            let mut lent: Vec<ProcRoots<'_>> = procs.iter_mut().map(ProcRoots).collect();
            let Session { heap, interp, .. } = session;
            let mut roots: Vec<&mut dyn Roots> = vec![interp];
            roots.extend(lent.iter_mut().map(|r| r as &mut dyn Roots));
            heap.collect(&mut roots);
            tally.collections += 1;
        }
    }
    tally
}

/// The reference executor's case over `seeds`: per seed two family processes — one of serial
/// heads (M6a), one whose members run ahead as candidates (a window of 2) —, the other
/// transaction, the ordinary writer and an ordinary reader. Answers the tally, every seed's final
/// pair and count checked.
fn seeded(layout: Layout, seeds: std::ops::RangeInclusive<u64>, control: bool) -> Tally {
    let mut total = Tally::default();
    for seed in seeds {
        let mut session = Session::open();
        let pins = Pins::new(&mut session, layout);
        let world = session.world();
        let mut procs = vec![
            Proc::Group(Box::new(Group::new(&world, 2, 1, control, seed, 1))),
            Proc::Group(Box::new(Group::new(
                &world,
                2,
                2,
                control,
                seed ^ 0x5DEE_CE66,
                2,
            ))),
            Proc::Transfer {
                a: Box::new(attempt(&world)),
                phase: 0,
                x: 0,
                y: 0,
                d: 1,
                left: 4,
            },
            Proc::Ticker { n: 0, left: 24 },
            Proc::Reader {
                phase: 0,
                before: Orec::Unlocked(0),
                x: 0,
                y: 0,
                left: 24,
            },
        ];
        let tally = interleave(&mut session, seed, &mut procs, pins);
        if !control {
            let x = moved(&[(1, tally.transfers)], tally.family_commits);
            assert_eq!(
                finals(&session, pins),
                (x, -x, tally.family_commits as i64),
                "seed {seed}: {tally:?}"
            );
            assert_eq!(tally.family_commits, 4, "seed {seed}");
        }
        total.add(&tally);
    }
    total
}

/// The parallel executor's case over `layout`: `groups` family processes (window, family
/// transactions), the other transactions, the ordinary writer, `readers` ordinary readers and a
/// collector, each on a worker thread polling its safepoint between steps with its records lent.
/// Answers the tally, the final pair and count checked.
fn threaded(layout: Layout, groups: &[(usize, u64)], readers: u32) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    reset(&mut session, pins);
    let (world, tables) = (session.world(), session.tables());
    // Every process but the readers has a budget — finitely many external writes, as the model's
    // (L) assumes —; the readers and the collector go on until every budget is spent.
    let finished = Arc::new(AtomicU32::new(0));
    let mut procs: Vec<Proc> = Vec::new();
    for (n, &(window, rounds)) in groups.iter().enumerate() {
        let group = Group::new(
            &world,
            rounds,
            window,
            false,
            0xF00D + n as u64,
            n as u32 + 1,
        );
        procs.push(Proc::Group(Box::new(group)));
    }
    let transfers: Vec<(i64, u64)> = (1..=2).map(|d| (d, TRANSFERS)).collect();
    for &(d, left) in &transfers {
        procs.push(Proc::Transfer {
            a: Box::new(attempt(&world)),
            phase: 0,
            x: 0,
            y: 0,
            d,
            left,
        });
    }
    procs.push(Proc::Ticker { n: 0, left: TICKS });
    let bounded = procs.len() as u32;
    for _ in 0..readers {
        procs.push(Proc::Reader {
            phase: 0,
            before: Orec::Unlocked(0),
            x: 0,
            y: 0,
            left: u64::MAX,
        });
    }
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    for mut proc in procs {
        let (world, tables, finished) = (
            Arc::clone(&world),
            Arc::clone(&tables),
            Arc::clone(&finished),
        );
        let reader = matches!(proc, Proc::Reader { .. });
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            loop {
                let stop = if reader {
                    finished.load(Ordering::SeqCst) == bounded && tally.pairs > 0
                } else {
                    proc.done()
                };
                if stop {
                    break;
                }
                heap.safepoint(&mut [&mut roots, &mut ProcRoots(&mut proc)]);
                let at = At::of(layout, &roots.oops);
                proc.step(&mut Ctx {
                    heap: &heap,
                    tables: &tables,
                    world: &world,
                    at,
                    tally: &mut tally,
                });
            }
            if !reader {
                finished.fetch_add(1, Ordering::SeqCst);
            }
            tally
        }));
    }
    {
        let finished = Arc::clone(&finished);
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            while tally.collections == 0
                || (finished.load(Ordering::SeqCst) < bounded && tally.collections < 64)
            {
                heap.collect(&mut [&mut roots]);
                tally.collections += 1;
                for _ in 0..200 {
                    std::thread::yield_now();
                }
            }
            tally
        }));
    }
    let rooted = pins.rooted(&session);
    let total = Tally::sum(&run_threads(&mut session, &rooted, bodies));
    let committed: u64 = groups.iter().map(|&(_, rounds)| rounds).sum();
    assert_eq!(total.family_commits, committed, "{layout:?}: {total:?}");
    let x = moved(&transfers, committed);
    assert_eq!(
        finals(&session, pins),
        (x, -x, committed as i64),
        "{layout:?}: {total:?}"
    );
    total
}

/// The layouts the harness runs over: cells of one storage, and a `var` binding beside a region-0
/// slot under its stripe (ADR-019 D.1), whose frozen and retained entries hold an oop and none.
const LAYOUTS: [Layout; 2] = [
    Layout::OneStorage,
    Layout::Kinds(Kind::Binding, Kind::Stripe),
];

#[test]
fn members_never_see_an_inconsistent_view() {
    // R.4's family opacity at the tm level (ADR-020 C.3–C.5; §16.3, §16.7.2–16.7.4, §24.4):
    // members of concurrent families — heads reading D, candidates without it — check `x + y`
    // against their entry state before they complete while other transactions transfer, an
    // ordinary writer moves `z` past their read versions and a collector moves every object; no
    // member and no parent after its fold sees a view no state explains, and every family
    // transaction commits. The parallel executor's case on threads, then the reference executor's
    // over SEEDS seeds.
    for layout in LAYOUTS {
        let total = threaded(
            layout,
            &[(1, ROUNDS), (1, ROUNDS), (2, ROUNDS), (3, ROUNDS)],
            0,
        );
        assert_eq!(total.violations, 0, "{layout:?}: {total:?}");
        assert!(
            total.views > 0 && total.collections > 0,
            "{layout:?}: {total:?}"
        );
        assert!(total.folds >= total.family_commits, "{layout:?}: {total:?}");
        eprintln!("threads, {layout:?}: {total:?}");
    }
    let mut total = Tally::default();
    for layout in LAYOUTS {
        total.add(&seeded(layout, 1..=SEEDS, false));
    }
    eprintln!("{SEEDS} seeds per layout: {total:?}");
    assert_eq!(total.violations, 0, "{total:?}");
    assert!(total.candidates > 0, "candidates ran: {total:?}");
    assert!(
        total.invalidations + total.reexecutions + total.dooms > 0,
        "the recovery paths ran: {total:?}"
    );
    assert!(total.collections > 0, "{total:?}");
}

#[test]
fn the_view_harness_finds_violations_when_members_read_the_base_without_the_view() {
    // The negative control: members that read `x`, `y` and `w` from the base without their view —
    // no D, no P, no per-read validation — see what no entry state explains, which the same
    // checks count.
    let total = seeded(Layout::OneStorage, 1..=4, true);
    eprintln!("the control: {total:?}");
    assert!(
        total.violations > 0,
        "the harness must see a member that reads without its view: {total:?}"
    );
}

#[test]
fn readers_never_see_a_family_in_part() {
    // R.4's strong isolation with families (ADR-020 C.6–C.7; §3.4, §20.1, §20.3): a family's
    // writes — a transfer split over two members — reach the heap only with its outer commit, all
    // at once, so ordinary readers never see a member's or a fold's write before it, or part of
    // one after it; the final pair counts every committed transfer.
    for layout in LAYOUTS {
        let total = threaded(layout, &[(1, ROUNDS), (2, ROUNDS)], 4);
        assert_eq!(total.torn, 0, "{layout:?}: torn pairs: {total:?}");
        assert!(total.pairs > 0, "{layout:?}: {total:?}");
        assert_eq!(total.violations, 0, "{layout:?}: {total:?}");
        eprintln!("threads with readers, {layout:?}: {total:?}");
    }
    let total = seeded(Layout::OneStorage, 1..=SEEDS, false);
    eprintln!("{SEEDS} seeds with a reader: {total:?}");
    assert_eq!(total.torn, 0, "{total:?}");
    assert!(total.pairs > 0, "{total:?}");
}

#[test]
fn the_fold_writes_what_the_parent_owns_in_place_and_the_outer_commit_publishes_the_rest() {
    // ADR-020 C.6 with ADR-019 J.7 as built: the parent allocates a region-0 object in its own
    // chunks, which its record owns (`Attempt::owns`, its label's ranges); a member, whose label
    // is another, writes the object's slot through its redo as shared storage, and a cell; the
    // fold writes the slot in place — the innermost label owns the object, so no undo entry —
    // and buffers the cell, which the outer commit publishes as it relabels the parent's chunks
    // into committed state.
    let mut session = Session::open();
    let pins = Pins::new(&mut session, Layout::OneStorage);
    reset(&mut session, pins);
    let (world, tables) = (session.world(), session.tables());
    let worker = WorkerId(0);
    let mut parent = attempt(&world);
    session.heap.begin_attempt(worker, parent.id);
    let array = session
        .interp
        .well_known_class(mt_core::layout::well_known_classes::ARRAY)
        .expect("Array");
    let request = AllocRequest::pointers(array, 2).with_tag(Tag(mt_core::layout::IMAGE_SHARED_TAG));
    let object = {
        let Session { heap, interp, .. } = &mut session;
        heap.alloc(worker, interp, request).expect("an object")
    };
    session.heap.set_slot(object, 0, int(0));
    session.heap.set_slot(object, 1, int(0));
    assert!(parent.owns(&session.heap, object), "the parent's own");
    let at = At::of(pins.layout, &pins.rooted(&session));
    let heap = &session.heap;
    // The model's `Admit`, `Start`, `Write`, `Complete`, `Establish`.
    let frozen = FrozenView {
        redo: FrozenRedo::freeze(&mut parent.redo).unwrap(),
        reads: FrozenReads::freeze(&mut parent.reads).unwrap(),
    };
    let root = Arc::new(TxRoot::new(parent.age));
    let family = Arc::new(TxFamily::new(
        root,
        parent.id,
        Pid(0),
        ScopeIdx::new(1, 1),
        1,
        0,
        parent.rv,
        frozen,
    ));
    parent.operation = Some(Arc::clone(&family));
    let mut member = Member::new(0);
    member.start(&world, &parent, &family, MemberMode::Head);
    let record = member.record.as_mut().unwrap();
    assert!(!record.owns(heap, object), "a member's labels are its own");
    let slot = Location::Slot { object, slot: 0 };
    member_tx(record).write(heap, slot, int(42)).unwrap();
    member_tx(record).write(heap, at.x, int(7)).unwrap();
    member_tx(record).write(heap, at.y, int(-7)).unwrap();
    assert_eq!(
        heap.slot(object, 0),
        int(0),
        "nothing in place before the fold"
    );
    assert_eq!(
        tm::validate_contribution(
            &tables,
            heap,
            &*family,
            record.rv,
            &record.reads,
            &record.witness,
            |_, _| false
        ),
        Validation::Valid
    );
    family
        .delta
        .lock()
        .unwrap()
        .establish(heap, Some(&record.redo), &record.reads)
        .unwrap();
    member.record = None;
    // The model's `Fold`: the slot in place, the cells into the redo buffer.
    let undo = parent.undo.len();
    {
        let Attempt {
            age,
            id,
            rv,
            reads,
            redo,
            chunks,
            ..
        } = &mut parent;
        let mut delta = family.delta.lock().unwrap();
        let family_rv = family.rv.load(Ordering::SeqCst);
        let mut owned = |entry: &tm::RedoEntry| {
            let object = entry.location.object();
            if !chunks.is_current(heap) {
                chunks.refresh(heap, *id);
            }
            chunks.contains(object)
        };
        Tx::new(*age, rv, reads, redo)
            .fold(
                heap,
                (&family.frozen.redo, &family.frozen.reads),
                &mut delta,
                family_rv,
                &mut owned,
            )
            .unwrap();
    }
    parent.operation = None;
    assert_eq!(heap.slot(object, 0), int(42), "written in place");
    assert_eq!(
        parent.undo.len(),
        undo,
        "the innermost label owns it: no undo entry"
    );
    assert_eq!(parent.redo.len(), 2, "the cells buffered, the slot not");
    assert_eq!(
        cells::plain_read(&tables, heap, at.x),
        Ok(int(0)),
        "nothing published before the commit"
    );
    // The model's `Commit`.
    assert!(matches!(
        tx(&mut parent).commit(&tables, heap),
        Ok(tm::Committed::Written { .. })
    ));
    session.heap.end_attempt(worker, parent.id).unwrap();
    session.heap.commit_attempt(parent.id, None).unwrap();
    let heap = &session.heap;
    assert_eq!(cells::plain_read(&tables, heap, at.x), Ok(int(7)));
    assert_eq!(cells::plain_read(&tables, heap, at.y), Ok(int(-7)));
    assert_eq!(
        heap.slot(object, 0),
        int(42),
        "kept with the committed chunks"
    );
}

/// The executors of the executor-level legs (slice WS-F4.1), as `tx_stress` has them: three seeds
/// of the reference executor, which preempts processes between steps, and the parallel executor
/// with four workers.
const EXECUTORS: [Executors; 4] = [
    Executors::Reference(1),
    Executors::Reference(2),
    Executors::Reference(3),
    Executors::Parallel(4),
];

/// The family workload of the executor-level legs (slice WS-F4.1), [`program`]'s through the
/// interpreter: `families` processes each run `rounds` transactions that read the ticker `z` and
/// the count `w`, write `w + 1` and run a `parallelCollect:` of three members — position 0 moves
/// `x` by `D`, position 1 moves `y` back by `D`, position 2 moves both by `E` —, each reading `x`,
/// yielding and reading `y` and checking their sum against its entry state (`D` at position 1,
/// which sees position 0's write in D; 0 otherwise), that it reads the parent's `w + 1` (P) and no
/// `z` older than the parent's; after the fold the parent checks the pair and the answers. Every
/// failed check signals an `Error` — from a member it fails the operation, which crosses the
/// transaction — and counts. Meanwhile `transferers` processes commit `commits` transfers each
/// between `x` and `y`, `readers` processes run `reads` read-only transactions each that read
/// the pair across a yield and count a sum other than 0, and an ordinary ticker moves `z` `ticks`
/// times; every writer is bounded, so the families commit once the contention ends (ADR-019 B.9
/// promises no progress under indefinite contention). Answers `{ violations. x. y. w. z }`.
fn family_workload(
    families: u64,
    rounds: u64,
    transferers: u64,
    commits: u64,
    readers: u64,
    reads: u64,
    ticks: u64,
) -> String {
    format!(
        "| cells families transferers readers ticker var violations | \
         cells := SharedStorage size: 5 initial: 0. \
         families := (1 to: {families}) collect: [ :f | \
             [ | var count | count := 0. \
               [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {rounds} do: [ :k | \
                   [ Transaction atomic: [ | z w answers | \
                       z := cells at: 3. w := cells at: 4. cells at: 4 put: w + 1. \
                       answers := #(0 1 2) parallelCollect: [ :p | | x y | \
                           x := cells at: 1. Processor yield. y := cells at: 2. \
                           x + y = (p = 1 ifTrue: [ {D} ] ifFalse: [ 0 ]) \
                               ifFalse: [ Error signal: 'a member saw a torn view' ]. \
                           (cells at: 4) = (w + 1) \
                               ifFalse: [ Error signal: 'a member missed its parent''s write' ]. \
                           (cells at: 3) < z ifTrue: [ Error signal: 'a member saw z go back' ]. \
                           p = 0 ifTrue: [ cells at: 1 put: x + {D} ]. \
                           p = 1 ifTrue: [ cells at: 2 put: y - {D} ]. \
                           p = 2 ifTrue: [ cells at: 1 put: x + {E}. cells at: 2 put: y - {E} ]. \
                           p ]. \
                       (cells at: 1) + (cells at: 2) = 0 \
                           ifFalse: [ Error signal: 'the parent saw a torn fold' ]. \
                       answers = #(0 1 2) \
                           ifFalse: [ Error signal: 'the answers out of logical order' ] ] ] \
                       on: Error do: [ :e | count := count + 1. e return: nil ] ]. \
               count ] future ]. \
         transferers := (1 to: {transferers}) collect: [ :t | \
             [ [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {commits} do: [ :k | \
                   Transaction atomic: [ \
                       cells at: 1 put: (cells at: 1) + 1. cells at: 2 put: (cells at: 2) - 1 ]. \
                   Processor yield ]. \
               0 ] future ]. \
         readers := (1 to: {readers}) collect: [ :r | \
             [ | var count | count := 0. \
               [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {reads} do: [ :k | \
                   (Transaction atomic: [ | x | x := cells at: 1. Processor yield. x + (cells at: 2) ]) = 0 \
                       ifFalse: [ count := count + 1 ] ]. \
               count ] future ]. \
         ticker := [ [ (cells at: 5) = 0 ] whileTrue: [ Processor yield ]. \
             1 to: {ticks} do: [ :k | cells at: 3 put: (cells at: 3) + 1. Processor yield ]. \
             0 ] future. \
         cells at: 5 put: 1. \
         violations := 0. \
         families do: [ :each | violations := violations + each value ]. \
         transferers do: [ :each | each value ]. \
         readers do: [ :each | violations := violations + each value ]. \
         ticker value. \
         Array with: violations with: (cells at: 1) with: (cells at: 2) with: (cells at: 4) \
             with: (cells at: 3)"
    )
}

#[test]
fn executor_members_never_see_an_inconsistent_view() {
    // R.4's family opacity and strong isolation through the executor (ADR-020 C.3–C.7, D, E.1,
    // E.3, H; slice WS-F4.1; §16.3, §16.7.2–16.7.4, §20.1, §20.3): the members are the
    // interpreter's — materialised by drivers, their records begun at their boundaries, handed in
    // and established by the owner's acceptor in logical order, re-executed or doomed with their
    // transaction as their views go stale —, under three seeds of the reference executor and under
    // the parallel executor (and under collector stress with `MANYTALK_GC_STRESS`). No member and
    // no parent after its fold sees a view no state explains, no read-only transaction sees a
    // family or a transfer in part, every family commits once with its answers in logical order,
    // and the members ran as attempts of their own, some of them more than once.
    let (families, rounds) = (2, scaled(3));
    let (transferers, commits) = (2, scaled(10));
    let (readers, reads) = (2, scaled(10));
    let ticks = scaled(20);
    let mut again = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::open(executors);
        let mark = s.attempt_mark();
        let seen = s.ints(&family_workload(
            families,
            rounds,
            transferers,
            commits,
            readers,
            reads,
            ticks,
        ));
        let attempts = s.attempts_since(mark);
        assert_eq!(seen[0], 0, "{executors:?}: a check failed: {seen:?}");
        let x = (families * rounds) as i64 * (D + E) + (transferers * commits) as i64;
        assert_eq!(
            (seen[1], seen[2]),
            (x, -x),
            "{executors:?}: every transfer and every family committed once"
        );
        assert_eq!(seen[3], (families * rounds) as i64, "{executors:?}: w");
        assert_eq!(seen[4], ticks as i64, "{executors:?}: z");
        let transactions = families * rounds * (1 + POSITIONS as u64) + transferers * commits;
        assert!(
            attempts >= transactions + readers * reads,
            "{executors:?}: the members ran as attempts of their own: {attempts}"
        );
        again += attempts - transactions - readers * reads;
        eprintln!("{executors:?}: {attempts} attempts for {transactions} transactions");
    }
    assert!(again > 0, "retries, re-executions or dooms ran");
}
