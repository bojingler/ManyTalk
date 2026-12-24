//! The family harness at the tm level (ADR-020 R.4; slices WS-T4.1 and WS-T4.2): closed-child
//! families driven through `mt_authority::tm` with the records of `mt_process`, without the
//! interpreter. The parent is an `Attempt` that holds its `TxFamily` in `operation` while the
//! family lives; the members are `Attempt`s linked to it (`MemberLink`) whose reads go through the
//! family's view (`tm::Tx::with_view`, with the record's witness log), and that hand their records
//! into the family's `Slot`s; the owner's acceptor validates and establishes them in logical order
//! (`tm::validate_contribution`, `tm::Delta::establish`), sets the turn flag of a running
//! candidate the frontier reaches, which then validates at its next step (`tm::validate_promotion`,
//! J.3), and folds the family into the parent (`tm::Tx::fold`), which commits. Ordinary writers,
//! ordinary readers and other transactions move and read the same locations. It holds the real TM
//! to WS-T4.0's model (`family_model.rs`, C.8): every step names the model's action in its comment
//! — `ParentRead`, `ParentWrite`, `Admit`, `Start`, `Read` with its extension (`Sample`,
//! `Revalidate`), `Write`, `Denied`, `Park`, `Complete`, `SetTurn`, `Promote`, `FamilySample` and
//! `Establish`, the re-execution, `Abandon` and `Retry` of a doom, `Fold`, `Commit`,
//! `OrdinaryWrite`, and the other transaction's `OtherRead`, `OtherWrite` and `OtherCommit`.
//!
//! **The workload.** A family transaction — the parent — reads the ticker `z` and its count `w`
//! (R_P), writes `w + 1` (P), and admits an operation of three members whose plan lends the cell
//! `g` to position 0 and the cell `h` to position 1, each an exclusive transaction-local grant held
//! from the admission to its holder's establishment (H.2, I.1, I.6). Position 0 moves `x` by `d`,
//! position 1 moves `y` back by `d` — one transfer split over two members, so that a member's write
//! published before the outer commit would tear the pair —, position 2 moves both by `E`; `d` is
//! drawn per family transaction, `D` or 0, and a move by 0 writes the word the base holds, which a
//! candidate's datum then agrees with (D.2 item 2's "holds exactly the datum"). Each member reads
//! `x` and `y` through its view first and checks their sum against its view's state (`d` for the
//! head at position 1, which sees position 0's write in D; 0 otherwise, and for a candidate, which
//! sees no predecessor), and reads `z` or `w` (`w` must be the parent's, from P). Position 0 reads
//! and increments `g`, position 1 `h`, under their own grants; position 0's access to `h` meets
//! position 1's grant, a later position's, and is denied (`OwnershipError`, handled), which E_0
//! gives too; position 2 reads both after their holders' writes, which as the head it sees in D.
//! After the fold the parent reads the pair through its redo, checks it, and commits. Other
//! transactions transfer between `x` and `y`; an ordinary writer moves `z` past the members' read
//! versions, so their reads of it extend and revalidate their views; ordinary readers count the
//! pairs they see torn. A collection moves every location's object between steps.
//!
//! **Heads and candidates.** With a window of 1 every member runs as the head (M6a, J.1). With a
//! larger one, members past the frontier start as candidates (C.3): they read without D, record
//! the datum of every read their view answers (D.3), keep their `rv` private (C.4), and are
//! validated by datum — at their establishment when they complete before their turn, or at their
//! promotion when the frontier reaches them still running (J.3), after which they continue as the
//! head or re-execute as the head (E.1–E.2). A candidate whose access meets a preceding position's
//! grant parks for its turn under J.3's parking rule; **with the rule off** it is denied, records
//! the verdict entry with its decider and runs on, and D.2's item 3 invalidates it at its
//! establishment (D.2's last paragraph, which WS-T4.0's model found).
//!
//! **What every establishment is checked against** (the model's (E) and (V)): the established
//! member's observations are those its actual entry state E_i gives — the head's sum, the lent
//! cells' values, D's writes included — and so are its verdicts: admitted for its own grant and
//! for a returned one, denied for a later position's (§16.7.3, §16.7.8, §20.13.1).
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
//! a view no state explains, none is established on observations or verdicts its entry state does
//! not give, and no ordinary reader observes a member's or a fold's write before the outer commit
//! or part of one after it; the final pair counts every committed transfer.
//! `with_the_parking_rule_off_item_3_invalidates_the_candidates_that_ran_on` is T4.2's leg of D.2's
//! item 3 failing. The negative controls must find violations: members that read the base without
//! the view; candidates validated by their versions alone, without their datums (the model's
//! `ByVersion`); and the parking rule off with item 3 skipped (the model's `NoParking` with
//! `NoVerdictCheck`). The fold's in-place application of D uses the real ownership predicate of
//! ADR-019 J.7 over heap labels.
//!
//! **The executor legs** (slice WS-F4.1): `executor_members_never_see_an_inconsistent_view` runs
//! the same workload as a Smalltalk doit in a booted session ([`family_workload`]) — the members
//! the interpreter's, materialised by drivers and established by the owner's acceptor — under
//! three seeds of the reference executor and the parallel executor, and under collector stress
//! with `MANYTALK_GC_STRESS` — under a window of 0, every member the head (M6a's serial
//! readiness), and since WS-F4.2 under the default window too ([`WINDOWS`]), the later members
//! running ahead as candidates, invalidated, promoted or restarted at their turn as their views
//! go stale.
//!
//! The matrix has no row for these (they are exit tests, not §34.3 bullets), so they carry no
//! `// conforms:` comment.

mod tm_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mt_authority::shared::{self as cells, Orec};
use mt_authority::tm::{
    self, Conflict, Decider, FrozenReads, FrozenRedo, Location, Tx, Validation, VerdictEntry,
    VerdictOp, VerdictOutcome, VerdictSubject, ViewRef, WitnessLog,
};
use mt_authority::{AccessFault, ModeFault, SharedTables};
use mt_conformance::Xorshift64Star;
use mt_core::{Oop, Pid, ScopeIdx, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, RootSet, Roots, Visit};
use mt_interp::World;
use mt_process::FrameRef;
use mt_process::attempt::{Attempt, EntryCheckpoint, MemberLink, MemberMode};
use mt_process::family::{Contribution, FrozenView, MemberOutcome, Slot, TxFamily, TxRoot};
use tm_support::{
    Body, ExecSession, Executors, Kind, Session, attempt, cell, int, orec_of, retry, run_threads,
    scaled, small, tx,
};

/// The counters' cells: the ticker `z`, the parent's count `w`, and `g` and `h`, which the plan
/// lends to positions 0 and 1.
const Z: usize = 0;
const W: usize = 1;
const G: usize = 2;
const H: usize = 3;
const COUNTERS: usize = 4;

/// The positions of a family.
const POSITIONS: usize = 3;

/// The members' transfers: position 0 moves `x` by `d` — `D` or 0, drawn per family transaction
/// — and position 1 moves `y` back by `d`; position 2 moves both by `E`.
const D: i64 = 3;
const E: i64 = 5;

/// What a member noted for an access its verdict denied (I.2's `#denied`).
const DENIED: i64 = i64::MIN;

/// The seeds of the reference executor's case (100 in a release build).
const SEEDS: u64 = scaled(10);

/// The family transactions each family process commits in the parallel executor's case.
const ROUNDS: u64 = scaled(25);

/// The transfers each other transaction commits in the parallel executor's case.
const TRANSFERS: u64 = scaled(100);

/// The ordinary writes of `z` in the parallel executor's case.
const TICKS: u64 = scaled(200);

/// Where a run's locations live: `x` and `y` as cells 0 and 1 of one storage, or each of a kind
/// (ADR-019 D.1: a binding's own orec, a region-0 slot's stripe); `z`, `w`, `g` and `h` as cells
/// of a storage of their own.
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
            counters: session.storage(COUNTERS),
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
    g: Location,
    h: Location,
    /// The counters' storage, the subject of the lent cells' verdict entries.
    counters: Oop,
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
            g: cell(roots[2], G),
            h: cell(roots[2], H),
            counters: roots[2],
        }
    }

    fn of_loc(self, loc: Loc) -> Location {
        match loc {
            Loc::X => self.x,
            Loc::Y => self.y,
            Loc::Z => self.z,
            Loc::W => self.w,
            Loc::G => self.g,
            Loc::H => self.h,
        }
    }
}

/// What the processes of a run counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    /// Outer commits of family transactions, and what they moved `x` by in all.
    family_commits: u64,
    moved: i64,
    /// Commits of the other transactions.
    transfers: u64,
    /// Members started as the head, and as candidates (C.3).
    heads: u64,
    candidates: u64,
    /// The owner's verdicts (D.1–D.2): established, and invalidated for re-execution (E.1).
    establishments: u64,
    invalidations: u64,
    /// Candidates established at their turn by their datums, without a promotion (D.2 item 2),
    /// and candidates' contributions invalidated.
    datum_establishments: u64,
    candidate_invalidations: u64,
    /// Invalid contributions whose verdict entries D.2's item 3 refused.
    verdict_failures: u64,
    /// Candidates whose turn came while they ran (J.3): promoted to the head, and re-executed as
    /// the head because their witness or base reads did not hold.
    promotions: u64,
    promotion_restarts: u64,
    /// Candidates parked at a preceding position's grant (J.3), and candidates denied by one
    /// with the parking rule off, which ran on.
    parks: u64,
    denials: u64,
    /// Members that re-executed themselves on a stale read of their own (E.1–E.2).
    reexecutions: u64,
    /// Dooms (E.3): by a member's extension, a family extension or a promotion's.
    dooms: u64,
    /// Outer attempts retried: after a doom, a failed commit or a read of their own.
    outer_retries: u64,
    /// Folds (C.6).
    folds: u64,
    /// Views checked — members', parents' after the fold, other transactions', establishments'
    /// entry states — and violations.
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
        self.moved += o.moved;
        self.transfers += o.transfers;
        self.heads += o.heads;
        self.candidates += o.candidates;
        self.establishments += o.establishments;
        self.invalidations += o.invalidations;
        self.datum_establishments += o.datum_establishments;
        self.candidate_invalidations += o.candidate_invalidations;
        self.verdict_failures += o.verdict_failures;
        self.promotions += o.promotions;
        self.promotion_restarts += o.promotion_restarts;
        self.parks += o.parks;
        self.denials += o.denials;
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
    G,
    H,
}

impl Loc {
    /// The position whose grant the plan lends the location to, if any (H.2): `g` to position 0,
    /// `h` to position 1.
    fn holder(self) -> Option<usize> {
        match self {
            Loc::G => Some(0),
            Loc::H => Some(1),
            Loc::X | Loc::Y | Loc::Z | Loc::W => None,
        }
    }

    /// The lent location whose counters' cell is `index`.
    fn lent(index: u32) -> Loc {
        match index as usize {
            G => Loc::G,
            H => Loc::H,
            other => unreachable!("cell {other} is lent to no position"),
        }
    }

    /// The counters' cell of a lent location.
    fn index(self) -> u32 {
        match self {
            Loc::G => G as u32,
            Loc::H => H as u32,
            other => unreachable!("{other:?} is no lent cell"),
        }
    }
}

/// What a write adds to what the member read of the location.
#[derive(Clone, Copy, Debug)]
enum Amount {
    /// The family transaction's `d`, and its negation.
    Transfer,
    Back,
    /// `E` and its negation.
    Plus,
    Minus,
    /// One: the lent cells' increments.
    One,
}

impl Amount {
    fn of(self, d: i64) -> i64 {
        match self {
            Amount::Transfer => d,
            Amount::Back => -d,
            Amount::Plus => E,
            Amount::Minus => -E,
            Amount::One => 1,
        }
    }
}

/// One step of a member's callback.
#[derive(Clone, Copy, Debug)]
enum Op {
    /// The model's `Read`: through the view (C.3), extending past the member's `rv` (C.4).
    Read(Loc),
    /// The check before completion: `x + y` as the member's view has it (R.4).
    Check,
    /// The model's `Write`: what the member read of the location, moved by the amount, into its
    /// redo buffer.
    Write(Loc, Amount),
    /// An access to a location the plan lends (I.1, D.3): its verdict first — admitted under the
    /// member's own grant or a returned one, denied under another position's active grant (the
    /// model's `Denied`), a verdict entry naming its decider either way —, or, for a candidate
    /// meeting a preceding position's grant under J.3's parking rule, a park for its turn before
    /// the verdict reaches its evaluation (the model's `Park`); then, admitted, the read through
    /// the view.
    Access(Loc),
}

/// The callback of the member at `position`.
fn program(position: usize) -> &'static [Op] {
    use Loc::{G as LG, H as LH, W as LW, X, Y, Z as LZ};
    match position {
        0 => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LZ),
            Op::Read(LW),
            Op::Write(X, Amount::Transfer),
            Op::Access(LG),
            Op::Write(LG, Amount::One),
            Op::Access(LH),
        ],
        1 => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LZ),
            Op::Access(LH),
            Op::Write(LH, Amount::One),
            Op::Write(Y, Amount::Back),
        ],
        _ => &[
            Op::Read(X),
            Op::Read(Y),
            Op::Check,
            Op::Read(LW),
            Op::Write(X, Amount::Plus),
            Op::Write(Y, Amount::Minus),
            Op::Access(LG),
            Op::Access(LH),
        ],
    }
}

/// `x + y` in the view of the member at `position` running as `mode`: its entry state's for the
/// head — position 0 moved `x` by `d`, position 1 `y` back by `d` —, the base's for a candidate,
/// which sees no predecessor (C.3).
fn expected_sum(position: usize, mode: MemberMode, d: i64) -> i64 {
    match (mode, position) {
        (MemberMode::Head, 1) => d,
        _ => 0,
    }
}

/// The value of a lent cell in the view of the member at `position` running as `mode`, `w` being
/// the parent's count in P: its holder incremented it from the committed count `w - 1`, so the
/// head of a later position reads `w` in D, and every other view the base's `w - 1`.
fn expected_lent(loc: Loc, position: usize, mode: MemberMode, w: i64) -> i64 {
    match loc.holder() {
        Some(holder) if mode == MemberMode::Head && holder < position => w,
        _ => w - 1,
    }
}

/// The TM state of a member's record reading through its family's view, as `mt_interp`'s `tx()`
/// builds it for a member (WS-F4.1, WS-T4.2): the record's fields, the link's family and mode, the
/// record's witness log.
fn member_tx(a: &mut Attempt) -> Tx<'_> {
    let Attempt {
        age,
        rv,
        reads,
        redo,
        member,
        witness,
        ..
    } = a;
    let link = member.as_ref().expect("a member's record");
    Tx::new(*age, rv, reads, redo).with_view(
        ViewRef {
            family: &*link.family,
            head: link.mode == MemberMode::Head,
        },
        witness,
    )
}

/// Where a member is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Unstarted,
    Running(usize),
    /// Parked for its turn at the access at this step (J.3; `WaitReason::Turn` at ADR-019 F.3's
    /// `ReExecute` frame).
    Parked(usize),
    /// Handed in (`Slot::Complete`), waiting for its turn (`WaitReason::Turn`).
    Waiting,
    Done,
    Abandoned,
}

/// What a step of a callback did.
enum Flow {
    Next,
    Park,
}

/// A deliberate departure the negative controls switch on, as the model's seeded defects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Defect {
    None,
    /// Candidates validated by their base reads' versions alone, their datums not compared with
    /// D (the model's `ByVersion`): the acceptor and the promotion are given an empty witness.
    ByVersion,
    /// D.2's item 3 skipped (the model's `NoVerdictCheck`).
    NoVerdictCheck,
}

/// How a family process runs its families.
#[derive(Clone, Copy, Debug)]
struct Config {
    /// How many positions from the frontier may run (J.2; 1 for M6a's serial heads).
    window: usize,
    /// J.3's parking rule: a candidate whose access meets a preceding position's grant parks for
    /// its turn; off, it is denied and runs on (R.4's harness variant).
    parking: bool,
    /// The negative control: members read the base without their view.
    control: bool,
    defect: Defect,
}

impl Config {
    const fn new(window: usize, parking: bool) -> Config {
        Config {
            window,
            parking,
            control: false,
            defect: Defect::None,
        }
    }
}

/// What a member's steps read of its family and parent.
#[derive(Clone, Copy, Debug)]
struct Env {
    frontier: usize,
    parking: bool,
    control: bool,
    w: i64,
    d: i64,
    scope: ScopeIdx,
}

/// A member of the current family: its record while it runs, and what its reads answered.
#[derive(Debug)]
struct Member {
    position: usize,
    record: Option<Attempt>,
    mode: MemberMode,
    stage: Stage,
    seen: [i64; 6],
}

impl Member {
    fn new(position: usize) -> Member {
        Member {
            position,
            record: None,
            mode: MemberMode::Head,
            stage: Stage::Unstarted,
            seen: [0; 6],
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
        family.turns[self.position].store(false, Ordering::SeqCst);
        self.record = Some(record);
        self.mode = mode;
        self.stage = Stage::Running(0);
        self.seen = [0; 6];
    }

    /// One step of the callback.
    fn op(&mut self, c: &mut Ctx<'_>, op: Op, env: Env) -> Result<Flow, ModeFault> {
        let record = self.record.as_mut().expect("a running member's record");
        match op {
            Op::Read(loc) => {
                let at = c.at.of_loc(loc);
                let value = if env.control {
                    // The negative control: the base without the view, unvalidated.
                    cells::plain_read(c.tables, c.heap, at)?
                } else {
                    member_tx(record).read(c.tables, c.heap, at)?
                };
                self.seen[loc as usize] = small(value);
                if loc == Loc::W && !env.control && small(value) != env.w {
                    // P answers `w` before the base (C.3 step 3).
                    c.tally.violations += 1;
                }
            }
            Op::Check => {
                c.tally.views += 1;
                let expected = expected_sum(self.position, self.mode, env.d);
                if self.seen[Loc::X as usize] + self.seen[Loc::Y as usize] != expected {
                    c.tally.violations += 1;
                }
            }
            Op::Write(loc, amount) => {
                let value = int(self.seen[loc as usize] + amount.of(env.d));
                member_tx(record).write(c.heap, c.at.of_loc(loc), value)?;
            }
            Op::Access(loc) => {
                let holder = loc.holder().expect("a lent location");
                let subject = VerdictSubject::Slots {
                    object: c.at.counters,
                    first: loc.index(),
                    len: 1,
                };
                // The family's verdict (I.1, D.3): the member's own grant, a grant returned at
                // its holder's establishment (I.6), or another position's active grant.
                let admitted = if holder == self.position {
                    Some(Decider::Own)
                } else if holder < env.frontier {
                    Some(Decider::None)
                } else {
                    None
                };
                let Some(decider) = admitted else {
                    let preceding = holder < self.position;
                    if preceding && self.mode == MemberMode::Candidate && env.parking {
                        // J.3: parked before the verdict reaches its evaluation.
                        return Ok(Flow::Park);
                    }
                    if preceding {
                        // A head never meets a preceding position's grant: every predecessor
                        // is established and its grant returned (D.3).
                        if self.mode == MemberMode::Head {
                            c.tally.violations += 1;
                        }
                        c.tally.denials += 1;
                    }
                    record.witness.record_verdict(VerdictEntry {
                        subject,
                        op: VerdictOp::Read,
                        verdict: VerdictOutcome::Fault(AccessFault::Ownership),
                        decider: Decider::Position {
                            scope: env.scope,
                            position: holder as u32,
                        },
                    });
                    self.seen[loc as usize] = DENIED;
                    return Ok(Flow::Next);
                };
                record.witness.record_verdict(VerdictEntry {
                    subject,
                    op: VerdictOp::Read,
                    verdict: VerdictOutcome::Admitted,
                    decider,
                });
                let at = c.at.of_loc(loc);
                let value = if env.control {
                    cells::plain_read(c.tables, c.heap, at)?
                } else {
                    member_tx(record).read(c.tables, c.heap, at)?
                };
                self.seen[loc as usize] = small(value);
                c.tally.views += 1;
                if small(value) != expected_lent(loc, self.position, self.mode, env.w) {
                    c.tally.violations += 1;
                }
            }
        }
        Ok(Flow::Next)
    }

    /// The model's (E) and (V) for this member at its establishment (§16.7.3, §16.7.8, D.3): what
    /// it observed is what its actual entry state E_i gives — the head's sum, each lent cell
    /// denied while a later position holds it and otherwise as the head reads it —, and so is
    /// every verdict entry in `witness`: admitted unless a later position holds the cell.
    fn entry_state_holds(&self, witness: &WitnessLog, w: i64, d: i64) -> bool {
        let i = self.position;
        let mut holds = self.seen[Loc::X as usize] + self.seen[Loc::Y as usize]
            == expected_sum(i, MemberMode::Head, d);
        for op in program(i) {
            if let Op::Access(loc) = *op {
                let later = loc.holder().is_some_and(|holder| holder > i);
                let expected = if later {
                    DENIED
                } else {
                    expected_lent(loc, i, MemberMode::Head, w)
                };
                holds &= self.seen[loc as usize] == expected;
            }
        }
        for entry in witness.verdicts() {
            let VerdictSubject::Slots { first, .. } = entry.subject else {
                unreachable!("the harness records the lent cells' verdicts");
            };
            let later = Loc::lent(first).holder().is_some_and(|holder| holder > i);
            holds &= matches!(entry.verdict, VerdictOutcome::Admitted) != later;
        }
        holds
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
    /// The current family transaction's transfer, `D` or 0.
    d: i64,
    /// `x` as the parent read it after the fold.
    x: i64,
    left: u64,
    config: Config,
    scope: ScopeIdx,
    rng: Xorshift64Star,
}

impl Group {
    fn new(world: &World, left: u64, config: Config, seed: u64, n: u32) -> Group {
        let parent = attempt(world);
        Group {
            root: Arc::new(TxRoot::new(parent.age)),
            parent,
            phase: Phase::ReadZ,
            family: None,
            frontier: 0,
            members: Vec::new(),
            w: 0,
            d: D,
            x: 0,
            left,
            config: Config {
                window: config.window.max(1),
                ..config
            },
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
        if a == POSITIONS {
            return if doomed {
                self.members.iter().all(|m| {
                    !matches!(
                        m.stage,
                        Stage::Running(_) | Stage::Parked(_) | Stage::Waiting
                    )
                })
            } else {
                self.frontier == POSITIONS
                    || family
                        .slots
                        .lock(self.frontier as u32)
                        .is_some_and(|slot| matches!(*slot, Slot::Complete(_)))
            };
        }
        match self.members[a].stage {
            Stage::Unstarted => !doomed && a < self.frontier + self.config.window,
            Stage::Running(_) => true,
            Stage::Parked(_) => doomed || family.turns[a].load(Ordering::SeqCst),
            Stage::Waiting => {
                doomed
                    || family.slots.lock(a as u32).is_some_and(|slot| {
                        matches!(*slot, Slot::Established(_) | Slot::Reexecute(_))
                    })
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
                        c.tally.moved += self.d + E;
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
    /// P and R_P —, its `rv` the parent's; the parent holds it in `operation`; the plan's grants
    /// of `g` and `h` are the family's from now until their holders' establishments; the family
    /// transaction's transfer `d` is drawn.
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
            self.config.window as u32,
            self.parent.rv,
            frozen,
        ));
        self.parent.operation = Some(Arc::clone(&family));
        self.parent.root = Some(Arc::clone(&self.root));
        self.family = Some(family);
        self.frontier = 0;
        self.members = (0..POSITIONS).map(Member::new).collect();
        self.d = if self.rng.next_below(2) == 0 { 0 } else { D };
        self.phase = Phase::Family;
    }

    /// The model's `Retry` (E.3; ADR-019 B.6): the outer attempt retries — its logs dropped, a
    /// fresh id, the same age —, the family dropped with every contribution in its slots.
    fn restart(&mut self, c: &mut Ctx<'_>) {
        if let Some(family) = self.family.take() {
            family.slots.for_each(|_, slot| *slot = Slot::Unstarted);
        }
        self.parent.operation = None;
        self.parent.root = None;
        self.members.clear();
        retry(c.world, &mut self.parent);
        self.root = Arc::new(TxRoot::new(self.parent.age));
        self.phase = Phase::ReadZ;
        c.tally.outer_retries += 1;
    }

    /// The mode a member at position `i` (re)starts in: the head when every predecessor is
    /// established (C.3).
    fn mode_at(&self, i: usize) -> MemberMode {
        if i == self.frontier {
            MemberMode::Head
        } else {
            MemberMode::Candidate
        }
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
        // contribution: D.2's items 1 to 3, item 2 a candidate's datums.
        let i = self.frontier;
        let contribution =
            match std::mem::replace(&mut *family.slots.lock(i as u32).unwrap(), Slot::Unstarted) {
                Slot::Complete(contribution) => contribution,
                other => unreachable!("position {i}: {other:?}"),
            };
        let record = &contribution.record;
        let link = record.member.as_ref().expect("a member's record");
        let candidate = link.mode == MemberMode::Candidate;
        let precedes = |scope, j| family.precedes(scope, j, i as u32);
        let unwitnessed = WitnessLog::new();
        let witness = match self.config.defect {
            Defect::ByVersion => &unwitnessed,
            _ => &record.witness,
        };
        let skip_verdicts = self.config.defect == Defect::NoVerdictCheck;
        let verdict = tm::validate_contribution(
            c.tables,
            c.heap,
            &*family,
            record.rv,
            &record.reads,
            witness,
            candidate,
            |scope, j| !skip_verdicts && precedes(scope, j),
        );
        match verdict {
            Validation::Valid => {
                // The model's (E) and (V): established only on what E_i gives.
                c.tally.views += 1;
                if !self.members[i].entry_state_holds(&record.witness, self.w, self.d) {
                    c.tally.violations += 1;
                }
                // D.4: its redo into D, its reads into R_est; I.6: its grant returns.
                family
                    .delta
                    .lock()
                    .unwrap()
                    .establish(c.heap, Some(&record.redo), &record.reads)
                    .expect("R_est's growth");
                *family.slots.lock(i as u32).unwrap() = Slot::Established(MemberOutcome::Succeeded);
                self.frontier += 1;
                c.tally.establishments += 1;
                if candidate {
                    c.tally.datum_establishments += 1;
                }
                // The model's `SetTurn` (D.1's last lines, J.3): the frontier's running
                // candidate validates at its next step.
                if let Some(next) = self.members.get(self.frontier)
                    && next.mode == MemberMode::Candidate
                    && matches!(next.stage, Stage::Running(_) | Stage::Parked(_))
                {
                    family.turns[self.frontier].store(true, Ordering::SeqCst);
                }
            }
            Validation::Invalid => {
                // E.1: the record handed back to re-execute as the head.
                if !tm::verdicts_hold(&record.witness, precedes) {
                    c.tally.verdict_failures += 1;
                }
                if candidate {
                    c.tally.candidate_invalidations += 1;
                }
                *family.slots.lock(i as u32).unwrap() = Slot::Reexecute(contribution.record);
                c.tally.invalidations += 1;
            }
            Validation::Doomed => self.root.doomed.store(true, Ordering::SeqCst),
        }
    }

    /// The model's `Promote` (J.3) for the candidate at `i`, whose turn flag is set: the family
    /// extension when its `rv` exceeds the family's, then its witness against D and its base
    /// reads; it continues as the head, re-executes as the head, or dooms the transaction.
    fn promote(&mut self, c: &mut Ctx<'_>, i: usize, pc: usize) {
        let family = Arc::clone(self.family.as_ref().expect("a family"));
        family.turns[i].store(false, Ordering::SeqCst);
        let by_version = self.config.defect == Defect::ByVersion;
        let mode = self.mode_at(i);
        let m = &mut self.members[i];
        let record = m.record.as_mut().expect("a running candidate's record");
        let unwitnessed = WitnessLog::new();
        let witness = if by_version {
            &unwitnessed
        } else {
            &record.witness
        };
        match tm::validate_promotion(
            c.tables,
            c.heap,
            &*family,
            record.rv,
            &record.reads,
            witness,
        ) {
            Validation::Valid => {
                // `#childPromoted`: the head from its next access on, its witness kept for D.2's
                // item 3 at its establishment.
                record.member.as_mut().expect("a member's link").mode = MemberMode::Head;
                m.mode = MemberMode::Head;
                m.stage = Stage::Running(pc);
                c.tally.promotions += 1;
            }
            Validation::Invalid => {
                // E.2: it discards itself and re-executes as the head.
                m.start(c.world, &self.parent, &family, mode);
                c.tally.promotion_restarts += 1;
            }
            Validation::Doomed => {
                self.root.doomed.store(true, Ordering::SeqCst);
                m.record = None;
                m.stage = Stage::Abandoned;
                return;
            }
        }
        *family.slots.lock(i as u32).unwrap() = Slot::Running {
            mode: MemberMode::Head,
        };
    }

    fn member_step(&mut self, c: &mut Ctx<'_>, i: usize) {
        let family = Arc::clone(self.family.as_ref().expect("a family"));
        let doomed = self.root.is_doomed();
        let env = Env {
            frontier: self.frontier,
            parking: self.config.parking,
            control: self.config.control,
            w: self.w,
            d: self.d,
            scope: self.scope,
        };
        let mode = self.mode_at(i);
        if let Stage::Running(pc) | Stage::Parked(pc) = self.members[i].stage
            && !doomed
            && self.members[i].mode == MemberMode::Candidate
            && family.turns[i].load(Ordering::SeqCst)
        {
            // J.3: at its next safepoint, or as it wakes from its park, the candidate whose turn
            // has come validates.
            return self.promote(c, i, pc);
        }
        let m = &mut self.members[i];
        match m.stage {
            Stage::Unstarted => {
                // The model's `Start`: the head when every predecessor is established (C.3).
                m.start(c.world, &self.parent, &family, mode);
                *family.slots.lock(i as u32).unwrap() = Slot::Running { mode };
                match mode {
                    MemberMode::Head => c.tally.heads += 1,
                    MemberMode::Candidate => c.tally.candidates += 1,
                }
            }
            Stage::Running(_) | Stage::Parked(_) | Stage::Waiting if doomed => {
                // The model's `Abandon` (E.3): the member stops at its next safepoint.
                m.record = None;
                m.stage = Stage::Abandoned;
            }
            Stage::Parked(_) => unreachable!("member {i} parked without its turn"),
            Stage::Running(pc) => {
                let ops = program(i);
                match m.op(c, ops[pc], env) {
                    Ok(Flow::Park) => {
                        m.stage = Stage::Parked(pc);
                        c.tally.parks += 1;
                    }
                    Ok(Flow::Next) if pc + 1 == ops.len() => {
                        // The model's `Complete` (D.1): the record handed into the slot.
                        let record = m.record.take().expect("a running member's record");
                        *family.slots.lock(i as u32).unwrap() =
                            Slot::Complete(Box::new(Contribution {
                                record: Box::new(record),
                                outcome: MemberOutcome::Succeeded,
                                payload: Oop::NULL,
                                minimal: None,
                                report: None,
                            }));
                        m.stage = Stage::Waiting;
                    }
                    Ok(Flow::Next) => m.stage = Stage::Running(pc + 1),
                    Err(ModeFault::Conflict(Conflict::ReadInvalidated)) => {
                        // The model's `Revalidate` failing on its own reads or the recheck: the
                        // member re-executes itself (E.1–E.2).
                        c.tally.reexecutions += 1;
                        m.start(c.world, &self.parent, &family, mode);
                        *family.slots.lock(i as u32).unwrap() = Slot::Running { mode };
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
                let mut slot = family.slots.lock(i as u32).unwrap();
                match std::mem::replace(&mut *slot, Slot::Unstarted) {
                    Slot::Established(outcome) => {
                        *slot = Slot::Established(outcome);
                        m.stage = Stage::Done;
                    }
                    Slot::Reexecute(record) => {
                        // Invalid at its turn (E.1): a fresh record and label, as the head.
                        drop(record);
                        m.start(c.world, &self.parent, &family, MemberMode::Head);
                        *slot = Slot::Running {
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
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.0.trace(visitor);
    }
}

/// Every location of a run back at 0 by ordinary writes.
fn reset(session: &mut Session, pins: Pins) {
    let tables = session.tables();
    let at = At::of(pins.layout, &pins.rooted(session));
    for location in [at.x, at.y, at.z, at.w, at.g, at.h] {
        cells::plain_write(&tables, &session.heap, location, int(0)).expect("a reset");
    }
}

/// The run's pair and counts after it: `x` counts every committed transfer, `y` keeps `x + y =
/// 0`, `w`, `g` and `h` every committed family transaction.
fn finals(session: &Session, pins: Pins) -> (i64, i64, i64, i64, i64) {
    let tables = session.tables();
    let at = At::of(pins.layout, &pins.rooted(session));
    let read = |l| small(cells::plain_read(&tables, &session.heap, l).expect("a read"));
    (read(at.x), read(at.y), read(at.w), read(at.g), read(at.h))
}

/// What `transfers` other transactions moved, `d` being `t + 1` for the `t`-th, and the family
/// transactions, whose moves the tally adds up.
fn moved(transfers: &[(i64, u64)], tally: &Tally) -> i64 {
    transfers.iter().map(|&(d, n)| d * n as i64).sum::<i64>() + tally.moved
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
            [at.x, at.y, at.z, at.w, at.g, at.h]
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

/// The reference executor's case over `seeds`: per seed one family process per configuration,
/// two family transactions each, the other transaction, the ordinary writer and an ordinary
/// reader. Answers the tally, every seed's final pair and counts checked unless a configuration
/// is a negative control.
fn seeded(layout: Layout, seeds: std::ops::RangeInclusive<u64>, configs: &[Config]) -> Tally {
    let checked = configs
        .iter()
        .all(|c| !c.control && c.defect == Defect::None);
    let mut total = Tally::default();
    for seed in seeds {
        let mut session = Session::open();
        let pins = Pins::new(&mut session, layout);
        let world = session.world();
        let mut procs: Vec<Proc> = configs
            .iter()
            .enumerate()
            .map(|(n, &config)| {
                let seed = seed ^ (0x5DEE_CE66 * n as u64);
                Proc::Group(Box::new(Group::new(&world, 2, config, seed, n as u32 + 1)))
            })
            .collect();
        procs.extend([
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
        ]);
        let tally = interleave(&mut session, seed, &mut procs, pins);
        if checked {
            let x = moved(&[(1, tally.transfers)], &tally);
            let n = tally.family_commits as i64;
            assert_eq!(
                finals(&session, pins),
                (x, -x, n, n, n),
                "seed {seed}: {tally:?}"
            );
            assert_eq!(
                tally.family_commits,
                2 * configs.len() as u64,
                "seed {seed}"
            );
        }
        total.add(&tally);
    }
    total
}

/// The parallel executor's case over `layout`: a family process per `(configuration, family
/// transactions)`, the other transactions, the ordinary writer, `readers` ordinary readers and a
/// collector, each on a worker thread polling its safepoint between steps with its records lent.
/// Answers the tally, the final pair and counts checked.
fn threaded(layout: Layout, groups: &[(Config, u64)], readers: u32) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    reset(&mut session, pins);
    let (world, tables) = (session.world(), session.tables());
    // Every process but the readers has a budget — finitely many external writes, as the model's
    // (L) assumes —; the readers and the collector go on until every budget is spent.
    let finished = Arc::new(AtomicU32::new(0));
    let mut procs: Vec<Proc> = Vec::new();
    for (n, &(config, rounds)) in groups.iter().enumerate() {
        let group = Group::new(&world, rounds, config, 0xF00D + n as u64, n as u32 + 1);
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
    let x = moved(&transfers, &total);
    let n = committed as i64;
    assert_eq!(
        finals(&session, pins),
        (x, -x, n, n, n),
        "{layout:?}: {total:?}"
    );
    total
}

/// The layouts the harness runs over: cells of one storage, and a `var` binding beside a region-0
/// slot under its stripe (ADR-019 D.1), whose frozen and retained entries and datums' locations
/// hold an oop and none.
const LAYOUTS: [Layout; 2] = [
    Layout::OneStorage,
    Layout::Kinds(Kind::Binding, Kind::Stripe),
];

/// The family processes of the main runs: serial heads (M6a), and candidates one and two ahead
/// of the frontier, under J.3's parking rule and without it.
const CONFIGS: [Config; 4] = [
    Config::new(1, true),
    Config::new(2, true),
    Config::new(3, true),
    Config::new(3, false),
];

#[test]
fn members_never_see_an_inconsistent_view() {
    // R.4's family opacity at the tm level (ADR-020 C.3–C.5, D.2–D.3, J.3; §16.3,
    // §16.7.2–16.7.8, §24.4): members of concurrent families — heads reading D, candidates
    // without it, recording their datums, validated by datum at their establishment or their
    // promotion — check their views before they complete while other transactions transfer, an
    // ordinary writer moves `z` past their read versions and a collector moves every object; no
    // member and no parent after its fold sees a view no state explains, none is established on
    // observations or verdicts its entry state does not give, and every family transaction
    // commits. The parallel executor's case on threads, then the reference executor's over SEEDS
    // seeds per layout.
    for layout in LAYOUTS {
        let groups: Vec<(Config, u64)> = CONFIGS.iter().map(|&c| (c, ROUNDS)).collect();
        let total = threaded(layout, &groups, 0);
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
        let tally = seeded(layout, 1..=SEEDS, &CONFIGS);
        eprintln!("{SEEDS} seeds, {layout:?}: {tally:?}");
        assert_eq!(tally.violations, 0, "{layout:?}: {tally:?}");
        total.add(&tally);
    }
    assert!(total.candidates > 0, "candidates ran: {total:?}");
    assert!(
        total.datum_establishments > 0 && total.candidate_invalidations > 0,
        "candidates established and invalidated by their datums: {total:?}"
    );
    assert!(
        total.promotions > 0 && total.promotion_restarts > 0 && total.parks > 0,
        "candidates promoted, restarted at their turn and parked: {total:?}"
    );
    assert!(
        total.invalidations + total.reexecutions + total.dooms > 0,
        "the recovery paths ran: {total:?}"
    );
    assert!(total.collections > 0, "{total:?}");
}

#[test]
fn with_the_parking_rule_off_item_3_invalidates_the_candidates_that_ran_on() {
    // ADR-020 D.2 item 3 and its last paragraph, J.3, E.1 (S's T4.2 row; the model's
    // `NoParking`, which must hold): with J.3's parking rule off, a candidate whose access meets
    // a preceding position's grant is denied, records the verdict entry with its decider and runs
    // on — promoted at its turn, or completing before it —, and its establishment finds the entry
    // decided by a preceding position: it re-executes as the head, under the authority E_i
    // gives, and is established with E_i's verdicts. On threads and over SEEDS seeds per layout.
    let configs = [Config::new(2, false), Config::new(3, false)];
    let mut total = Tally::default();
    for layout in LAYOUTS {
        let groups: Vec<(Config, u64)> = configs.iter().map(|&c| (c, ROUNDS)).collect();
        let tally = threaded(layout, &groups, 0);
        assert_eq!(tally.violations, 0, "{layout:?}: {tally:?}");
        total.add(&tally);
        let tally = seeded(layout, 1..=SEEDS, &configs);
        assert_eq!(tally.violations, 0, "{layout:?}: {tally:?}");
        total.add(&tally);
    }
    eprintln!("the parking rule off: {total:?}");
    assert_eq!(total.parks, 0, "{total:?}");
    assert!(
        total.denials > 0 && total.verdict_failures > 0,
        "candidates ran on past a preceding grant and item 3 refused them: {total:?}"
    );
}

#[test]
fn the_view_harness_finds_violations_when_members_read_the_base_without_the_view() {
    // The negative control: members that read `x`, `y`, `w` and the lent cells from the base
    // without their view — no D, no P, no per-read validation — see what no entry state
    // explains, which the same checks count.
    let control = Config {
        control: true,
        ..Config::new(1, true)
    };
    let total = seeded(Layout::OneStorage, 1..=4, &[control]);
    eprintln!("the control: {total:?}");
    assert!(
        total.violations > 0,
        "the harness must see a member that reads without its view: {total:?}"
    );
}

#[test]
fn the_harness_finds_candidates_established_without_their_datums() {
    // The negative control of D.2's item 2 (the model's `ByVersion`): candidates validated by
    // their base reads' versions alone, at their establishment and their promotion, are
    // established on views their entry states contradict — a read of `x` before its predecessor
    // moved it —, which the establishment's check of E_i counts.
    let by_version = Config {
        defect: Defect::ByVersion,
        ..Config::new(3, true)
    };
    let total = seeded(Layout::OneStorage, 1..=SEEDS, &[by_version]);
    eprintln!("validated by version: {total:?}");
    assert!(
        total.violations > 0,
        "the harness must see a candidate established without its datums: {total:?}"
    );
}

#[test]
fn the_harness_finds_candidates_that_ran_on_when_item_3_is_skipped() {
    // The negative control of D.2's item 3 (the model's `NoParking` with `NoVerdictCheck`, S's
    // T4.0 row): with the parking rule off and item 3 skipped, a candidate denied by a preceding
    // position's grant is established with a verdict its entry state does not give (V).
    let skipped = Config {
        defect: Defect::NoVerdictCheck,
        ..Config::new(3, false)
    };
    let total = seeded(Layout::OneStorage, 1..=SEEDS, &[skipped]);
    eprintln!("item 3 skipped: {total:?}");
    assert!(
        total.violations > 0,
        "the harness must see a verdict E_i does not give: {total:?}"
    );
}

#[test]
fn readers_never_see_a_family_in_part() {
    // R.4's strong isolation with families (ADR-020 C.6–C.7; §3.4, §20.1, §20.3): a family's
    // writes — a transfer split over two members — reach the heap only with its outer commit, all
    // at once, so ordinary readers never see a member's or a fold's write before it, or part of
    // one after it; the final pair counts every committed transfer.
    let configs = [Config::new(1, true), Config::new(3, false)];
    for layout in LAYOUTS {
        let groups: Vec<(Config, u64)> = configs.iter().map(|&c| (c, ROUNDS)).collect();
        let total = threaded(layout, &groups, 4);
        assert_eq!(total.torn, 0, "{layout:?}: torn pairs: {total:?}");
        assert!(total.pairs > 0, "{layout:?}: {total:?}");
        assert_eq!(total.violations, 0, "{layout:?}: {total:?}");
        eprintln!("threads with readers, {layout:?}: {total:?}");
    }
    let total = seeded(Layout::OneStorage, 1..=SEEDS, &CONFIGS);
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
            false,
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

/// The speculation windows of the executor-level legs (ADR-020 J.2; slice WS-F4.2): 0, M6a's serial
/// readiness, every member the head; and the default, 16, which lets every later position of the
/// workload's three run ahead as a candidate.
const WINDOWS: [u32; 2] = [0, mt_interp::DEFAULT_SPECULATION_WINDOW];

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
                       answers = #(0 1 2) asArray \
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
    // the parallel executor (and under collector stress with `MANYTALK_GC_STRESS`), each under a
    // window of 0 (heads only) and the default window (slice WS-F4.2: candidates run ahead, their
    // reads recording datums, validated at their turn or their establishment). No member's
    // established outcome and no parent after its fold rests on a view no state explains — a
    // candidate's failed check is discarded with it, never established —, no read-only transaction
    // sees a family or a transfer in part, every family commits once with its answers in logical
    // order, and the members ran as attempts of their own, some of them more than once.
    let (families, rounds) = (2, scaled(3));
    let (transferers, commits) = (2, scaled(10));
    let (readers, reads) = (2, scaled(10));
    let ticks = scaled(20);
    let mut again = 0;
    for (executors, window) in EXECUTORS
        .into_iter()
        .flat_map(|executors| WINDOWS.into_iter().map(move |window| (executors, window)))
    {
        let mut s = ExecSession::open(executors);
        s.interp.world.set_speculation_window(window);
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
        assert_eq!(
            seen[0], 0,
            "{executors:?}, window {window}: a check failed: {seen:?}"
        );
        let x = (families * rounds) as i64 * (D + E) + (transferers * commits) as i64;
        assert_eq!(
            (seen[1], seen[2]),
            (x, -x),
            "{executors:?}, window {window}: every transfer and every family committed once"
        );
        assert_eq!(
            seen[3],
            (families * rounds) as i64,
            "{executors:?}, window {window}: w"
        );
        assert_eq!(seen[4], ticks as i64, "{executors:?}, window {window}: z");
        let transactions = families * rounds * (1 + POSITIONS as u64) + transferers * commits;
        assert!(
            attempts >= transactions + readers * reads,
            "{executors:?}, window {window}: the members ran as attempts of their own: {attempts}"
        );
        again += attempts - transactions - readers * reads;
        eprintln!(
            "{executors:?}, window {window}: {attempts} attempts for {transactions} transactions"
        );
    }
    assert!(again > 0, "retries, re-executions or dooms ran");
}
