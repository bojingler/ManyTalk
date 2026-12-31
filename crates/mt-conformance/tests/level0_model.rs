//! The model check of ADR-022's slot protocol, hand-over H10 (C.3; K.3; ADR-015 §6 asks a model
//! check of every new hand-over primitive): one owner — the continuation that issues its candidate
//! sends' attempts and resolves them —, its attempt table, helper workers that pop the attempts'
//! tokens, claim them and run them, and the token queue between them, over the slot words of
//! `mt_process::level0` (`Level0Table`, slice M8.0) as slice WS-L1.1 builds on them. Checked
//! against the record and the protocol, not against the code, which `level0_rows.rs` and
//! `mt-interp`'s Level 0 tests test (K.3); written first, the model decided the one step of the
//! protocol the code then changed (the abandonment's order, below). An exit test of milestone M8
//! that is not a row (K.3, K.4 step 5).
//!
//! # The model
//!
//! The [`State`]: each slot's word — its generation and its [`SlotState`], every transition one
//! compare-and-swap of both (H10; `Level0Slot.word`) —, its `waiting` flag (C.5), its `cause` (a
//! drop's, or the owner's drop request while the attempt runs, H10 step 6), whether it holds a
//! result, how many shells it holds, and the chunks of each of its attempts (undecided — open on
//! the runner that runs the attempt, closed otherwise —, committed or discarded); the owner's
//! phase, its `wake_pending` (the scheduler's `ProcessSlot.wake_pending`, ADR-011 A.1), the issue
//! order of its slots (C.6) and the slots it abandoned and has not freed yet; each helper's phase;
//! the token queue, a multiset of tokens `(slot, generation)`, ordinary or a released hold's
//! (F.4); and the hold list.
//!
//! The [`Action`]s, named in ADR-022's terms in every trace:
//!
//! - the owner's program (C.3, C.5–C.8). It **issues** an attempt into the lowest free slot under
//!   the slot's next generation (the shell into the slot, `waiting`, the cause and the result
//!   reset, the token offered), at most [`Bound::issues`] per slot, so that a slot freed by its
//!   acceptance or by a rewind is issued again and its old tokens are stale. It **resolves** its
//!   live slots in issue order (C.6), one observation each: `Done` is accepted (the chunks
//!   committed, `Done → Resolved → Free`: since slice WS-L1.5 the acceptance frees the slot at
//!   once, D.5 amended, so that it may be issued again while another slot is live and while its
//!   helper's second look is still to come); `Dropped` is rewound (`Dropped → Free`, every later
//!   live slot abandoned, and the replay may issue again); `Issued` or `Preempted` is **helped**
//!   (the owner's claim, H10 step 5: it runs the attempt itself to `Done`, to a guard's `Dropped`,
//!   to a preemption or — since slice WS-L1.2 — to a held checkpoint, whose hold it lists and whose
//!   shell it hands back `Held` as a helper does, below; then it observes again); `Running` or
//!   `Held` is waited for by C.5's protocol in three steps — `waiting := true`; the **re-read**,
//!   which clears `waiting` and observes again when the slot has moved on; the **park**, which a
//!   remembered wake answers with `WokenMeanwhile` —, and a woken owner observes again. It may be
//!   **cancelled** in its frame or at its park (C.8): every live slot is abandoned and the process
//!   ends. An **abandonment** takes two steps, C.8's "first marks every live slot dropped
//!   (`Level0Slot.cause = Cancelled`)": the drop request stored, then the CAS that drops an
//!   `Issued`, `Preempted`, `Done` or — since slice WS-L1.2 — `Held` attempt at once and discards
//!   its chunks, a `Running` one left to its runner. The owner **looks again** at the slots a
//!   rewind abandoned — the abandonment's CAS once more, now that their shells are back, then the
//!   free —, and **ends**, which leaves an abandoned attempt still out to its runner ("its
//!   `Level0Table` is freed with it after the last helper's hand-back"). A frame's **return**
//!   resolves the slots it issued first (D.5): the model's `Return` observes the later of two live
//!   slots alone — an inner frame's —, the earlier one's frame running on, so that, the acceptance
//!   freeing the slot (slice WS-L1.5), the owner issues it again while the earlier slot is live.
//!   Until slice WS-L1.5 an accepted slot stayed `Resolved` until its frame returned, and `Return`
//!   freed the resolved slots, enabled only once no slot was pending; a return frees nothing
//!   resolved any more, and the step is the partial resolution.
//! - a helper's loop (C.4; H10 steps 2–4). It pops any token and drops it on the floor unless the
//!   slot has the token's generation and is `Issued` or `Preempted` (or `Held`, for a released
//!   hold's token); **claims** by the CAS to `Running`, the shell out and the chunks open on it —
//!   a failed CAS drops the token —; at a safepoint finds the drop request and drops; is
//!   **preempted** (the shell back, `Running → Preempted`, the token requeued); **holds** at a
//!   checkpoint in three steps (F.4's reading, slice WS-L1.2) — the hold **listed** with its
//!   entry, the shell still out and its chunks closed; the **hand-back**: the shell back,
//!   `Running → Held`, the helper's own token retired; then its **second look** at the drop
//!   request, which drops the held attempt when the owner abandoned it while it ran (C.8's
//!   Dekker pair, as the publication's second re-check: whoever wins `Held → Dropped`
//!   discards), and the hold's entry parked in the hold list, or, when the hold was released
//!   meanwhile, its token offered at once —; meets a **guard** and drops
//!   (the chunks closed and discarded, the cause stored, the shell back, `Running → Dropped`, then
//!   `waiting` read and the owner woken when it is set); or **returns**: the chunks closed and the
//!   first re-check of the drop request (set: a drop instead), the result stored, the shell back
//!   and `Running → Done`, then `waiting` read and the wake, then the **second re-check**, which
//!   drops a `Done` attempt whose drop request came while it ran — whoever wins that `Done →
//!   Dropped` CAS discards the chunks. A second look that won, this one or the hold's, takes two
//!   steps more: its **effects** on the slot (the cause stored, the result cleared, the shell
//!   emptied), then the **discard** of its own attempt's chunks. The owner sees the slot `Dropped`
//!   from the CAS on, and its `free` waits for the effects: the look holds the shell's lock over
//!   both, and `free` takes it before it returns.
//! - the **release** of a held checkpoint (F.4): a parked hold's entry is woken, which offers the
//!   hold's token — the one token that claims `Held → Running` —; a hold released before its
//!   hand-back is remembered (the scheduler's `wake_pending` of the entry) and the hand-back
//!   offers the token.
//!
//! **Abstractions.** Each compare-and-swap and each sequentially consistent load or store is one
//! step, and so are the plain stores that follow a compare-and-swap whose slot nobody else may take
//! from there on; a second look's may be taken, so they are a step of their own (until 0.11 the
//! model had them in one step with the CAS, and so could not find what was wrong with them, below).
//! A hand-back's two writes — the shell into the slot, then the state's CAS — are one: only
//! the collector reads the shell between them, and it roots the shell wherever it lies (D.7). The
//! token queue is a multiset — any helper pops any token —, which covers the issuing worker's
//! deque, a thief's steal and the reference executor's seeded pick. A held attempt has one token,
//! the hold's (F.4's reading: "the entry goes to the checkpoint's hold list … and is re-offered
//! when released"): its runner's own token is retired at the hold, and an ordinary token still
//! queued — the one the owner's help left behind — finds `Held` and is dropped on the floor, so
//! every claim from `Held` is the released hold's, which the claim's CAS makes safe whatever the
//! number of tokens. Slice WS-L1.1's model requeued the holding helper's token besides (two
//! tokens), which the pick arm then dropped; the one token of F.4 is the code's. A wake goes to the
//! owner's process: a parked owner becomes runnable, a running one remembers it in `wake_pending`
//! for its next park (`Scheduler::wake`; a wake that completes nothing is a spurious one, ADR-011
//! B.2). A generation is a slot's (the table counts them for all its slots; only one slot's are
//! ever compared), and a guard stands for every cause a runner finds itself (C.4: a guard, a
//! signal, the epoch, a resource refusal). The owner takes a cancellation request at its
//! cancellation points (C.8): its frame's safepoints and its park, never inside an observation.
//! Two reductions keep the search small and lose no behaviour: idle helpers are interchangeable,
//! so only the first one pops and a state hashes as its helpers' multiset (symmetry; a trace still
//! replays the actual states); and a token of an older generation can only be dropped on the floor
//! when popped, a step independent of every other, so the re-issue that makes it stale drops it
//! (unless `TokenWithoutGeneration` is switched on).
//!
//! # The properties
//!
//! In every reachable state, by stateright's breadth-first search:
//!
//! - **(W)** no wake is lost (C.5): the owner never sleeps on a slot whose outcome is published —
//!   `Done` or `Dropped` — while no helper is still to wake it, nor anywhere only a cancellation
//!   could move it again;
//! - **(A)** a stale wake completes no other wait (C.5): the owner accepts a slot only when it is
//!   `Done` and rewinds it only when it is `Dropped`; a wake only makes it look again;
//! - **(G)** no stale token claims (H10 step 2): every runner that holds a shell runs its slot's
//!   current attempt — the slot is `Running` under the runner's generation;
//! - **(H)** only a released hold's token claims from `Held` (H10 step 2, F.4);
//! - **(R)** the shell of every slot ever issued is rooted by exactly one party, the slot or one
//!   runner, and it is the slot unless the slot is `Running` (D.7) — so a dropped attempt's shell
//!   returns;
//! - **(C)** every attempt's chunks are decided exactly once and never while a runner has them
//!   open: committed only by the acceptance of a `Done` slot, discarded only closed, and decided
//!   before their slot is freed (C.4, C.5, H10 step 7) — or by a second look that won and has its
//!   discard still to do, which names its own attempt and no later one of the slot;
//! - **(V)** an accepted attempt has its result (C.5, H10 step 4): the owner never accepts a `Done`
//!   slot whose result somebody cleared;
//! - **(T)** nothing leaks at the end (C.8): in every terminal state the owner has ended, every
//!   attempt's chunks are decided, every shell is in its slot and every slot is `Free` — or
//!   `Dropped`, abandoned by an owner that ended without looking at it again ("its `Level0Table`
//!   is freed with it after the last helper's hand-back");
//! - **(O)** no held attempt outlives its owner (slice WS-L1.2, D.7): once the owner has ended, no
//!   slot is `Held` but one whose runner has still to take its second look — a held shell lies in
//!   its slot, which only the owner's process traces, so a hold's token claiming it after the
//!   owner's end would run a shell no collection traced. The runner's step between its hand-back
//!   and its second look is no safepoint, so no collection comes between them.
//!
//! Every step decreases the model's progress measure ([`SlotModel::progress`]: issues left, the
//! attempts' preemptions and holds, listed holds, queued tokens, the helpers' phases, the owner's
//! live and abandoned slots, its pending wake and its phase, in that order), which every
//! step the search takes asserts; so the state graph is acyclic and every behaviour ends in a
//! terminal state. (T) is therefore the protocol's liveness, checked at every terminal state as an
//! `always` property: stateright 0.31 judges its `eventually` properties at terminal states too,
//! and is blind at the joins of the graph (its own `FIXME`). A state that breaks a property ends
//! its behaviour there.
//!
//! # Seeded defects
//!
//! Each [`Defect`] is a switch in the model, and `every_seeded_defect_is_found` finds a
//! counterexample with each switched on, naming the property it breaks; every other test runs
//! with all of them off:
//!
//! - `ParkWithoutReread` — the owner parks right after setting `waiting`, without the re-read
//!   (C.5): breaks (W);
//! - `TokenWithoutGeneration` — a token's pre-check and claim compare the state alone, not the
//!   generation (H10 step 2): breaks (G);
//! - `HelperReadsWaitingFirst` — a returning helper reads `waiting` before its publishing CAS
//!   (C.5's Dekker pair reversed): breaks (W);
//! - `OwnerFreesRunning` — the abandonment frees a `Running` slot at once, its shell still out
//!   (C.8: "the slot's generation protects the shell from reuse until the helper has handed it
//!   back"): breaks (R);
//! - `NoSecondRecheck` — a returning helper does not re-check the drop request after its `Done`
//!   CAS (H10 step 4): an abandoned `Done` attempt of an owner that ended keeps its chunks
//!   undecided, breaking (T);
//! - `HeldClaimableByAnyToken` — an ordinary token claims `Held` (H10 step 2, the review's N2):
//!   breaks (H);
//! - `WakeTakenAsOutcome` — a woken owner takes the wake for its slot's outcome and proceeds
//!   without looking again (C.5): a stale wake breaks (A);
//! - `WakeForgotten` — a wake that finds the owner running between its re-read and its park is
//!   lost, not remembered (ADR-011 A.1's `WokenMeanwhile`): breaks (W);
//! - `RequestAfterRead` — the abandonment's order reversed: its CAS tried first and the drop
//!   request stored only after finding the slot `Running` or `Held`, the order of slice M8.0's
//!   `Level0Table::abandon` followed by `request_drop`: breaks (T), the check's finding (below);
//! - `ReleaseWithoutHoldToken` (slice WS-L1.2) — a release that re-offers the held attempt with an
//!   ordinary token instead of the hold's (F.4): the ordinary token finds `Held` and is dropped on
//!   the floor, nobody may claim the attempt any more, and the owner waiting on it sleeps for
//!   ever: breaks (W);
//! - `ReleaseLostBeforeHandBack` (slice WS-L1.2) — a release that comes between the hold's
//!   listing and its hand-back is lost instead of remembered for the hand-back (the scheduler's
//!   `wake_pending` of the hold's entry): the entry is parked after its release, nobody releases
//!   it again, and the owner sleeps for ever: breaks (W);
//! - `AbandonLeavesHeld` (slice WS-L1.2's first reading) — the abandonment leaves a `Held` slot to
//!   its hold's token, as it leaves a `Running` one to its runner: a cancelled owner ends with its
//!   attempt held, breaking (O) — the reading `MANYTALK_GC_STRESS=7` found wanting, F-34.3-192's
//!   leg (a) reading a collected `Process` object through the held shell once its hold was
//!   released;
//! - `NoHoldLook` (slice WS-L1.2) — the hand-back parks the hold's entry without its second look:
//!   an owner that abandoned the attempt while it ran and then ended leaves it held, breaking (O);
//! - `SecondLookAtCurrentGeneration` (slice WS-L1.5) — a helper's second look, after its
//!   publication or after its hold's hand-back, reads the slot's drop request and drops the slot's
//!   current attempt, whatever its generation, instead of its own (`(g, Done) → (g, Dropped)`, H10
//!   step 4): once the owner has accepted the helper's attempt, freed the slot at the acceptance
//!   (D.5 as slice WS-L1.5 amends it), issued it again and requested the new attempt's drop, the
//!   stale look drops the new attempt and discards only its own chunks, decided already, so that
//!   nobody decides the new attempt's: breaks (T). It is the code's form from slices WS-L1.1 and
//!   WS-L1.2 until slice WS-L1.5 (below);
//! - `LookClearsAfterTheFree` — the owner's `free` does not wait for a second look that won its CAS
//!   and has its effects still to store: the slot is issued again, its new attempt is done, and the
//!   late store clears the new attempt's result: breaks (V). It is the code's form from slice
//!   WS-L1.5 until 0.11 (below).
//!
//! `WakeTakenAsOutcome` and `WakeForgotten` are the model's own additions: they show that (A) is
//! not vacuous and that the park's window — between the re-read and the scheduler's park — is in
//! the model; `ReleaseLostBeforeHandBack` does the same for the hold's window — between the
//! listing, which a release can follow at once, and the hand-back.
//!
//! # What the check found
//!
//! The abandonment must store the drop request before its CAS, as C.8 words it ("first marks
//! every live slot dropped"). In the other order — M8.0's `abandon`, then `request_drop` — a
//! helper may return, publish `Done` and pass its second re-check between the owner's failed CAS,
//! which saw `Running`, and its store of the request: the request comes after the helper's last
//! look, and an owner that ends without looking at the slot again (a cancellation, the end of its
//! process) leaves the attempt's chunks undecided for ever (`RequestAfterRead`'s trace, ten steps).
//! With the request first, the owner's store and CAS and the helper's CAS and second re-check are
//! a Dekker pair: whichever comes second sees the other (all four sequentially consistent), and
//! one of them drops the attempt. Slice WS-L1.1's `Interpreter::level0_abandon` stores the
//! request first (`Level0Table::request_drop`, then `Level0Table::abandon`), and the helper's
//! second look drops a `Done` attempt with the cause requested.
//!
//! Slice WS-L1.5's extension (D.5 amended: the acceptance frees the slot, and an inner frame's
//! return accepts the later slot alone) finds H10 as recorded holding: no property breaks, and the
//! search reaches the slot issued again while the other slot is live and a helper's second look
//! finding its slot accepted, freed and issued again. The freed slot makes one order matter that
//! the frame's return had kept rare. A second look must try its compare-and-swap at the helper's
//! own generation, as H10 step 4 words it (`(g, Done) → (g, Dropped)`): at the slot's current
//! one, the look reads the drop request the owner stored for the slot's next attempt and drops
//! that attempt, whose chunks nobody then decides (`SecondLookAtCurrentGeneration`'s trace).
//! The code's two second looks — `Executor::run_level0_attempt`'s after the publication,
//! `Executor::level0_hold`'s after the hand-back — had that form since slices WS-L1.1 and
//! WS-L1.2: they called the owner's `Level0Table::abandon`, which moves the slot's current
//! attempt. Lever 2 made the window likelier — before it, the slot came free only at the issuing
//! frame's return and the next candidacy's sweep. Since slice WS-L1.5 they call
//! `Level0Table::abandon_at`, bound to the runner's own generation, which the model's correct
//! configuration now matches.
//!
//! 0.11's release gate found what this model had left out: on Windows, once in a soak of 1,000
//! seeds, an accepted attempt answered the null word ("oop without a class").
//! `Level0Table::abandon_at` stored the cause and cleared the result after its CAS, and its caller
//! emptied the shell after that, while the owner, which sees the slot `Dropped` from the CAS on,
//! might free it, issue it again and have the new attempt done (`LookClearsAfterTheFree`'s trace).
//! The model had the CAS and its effects in one step. Now they are steps of their own, and the
//! look holds the shell's lock, which `Level0Table::free` takes, over both.
//!
//! # Bounds
//!
//! - **Bounded** (`cargo test`, so `scripts/check.sh`): [`BOUNDED`], two slots, two helpers, the
//!   first slot issued once and the second twice — since slice WS-L1.5, so that the later of two
//!   live slots, which an inner frame's return accepts and frees, is issued again while the first
//!   is live (the first slot issued twice and the second once before) —, one preemption and one
//!   hold per attempt (a helper's or the owner's help's): 2 491 706 states, about 1 s in a
//!   release build (on sixteen threads), and every seeded defect searched in it. The run also
//!   asserts that it reaches every [`Kind`] of step but the seeded defects' own
//!   ([`DEFECT_KINDS`], which it must not reach) — 74 of the 88 —, so that no property holds
//!   vacuously. Slice WS-L1.2's bound read 2 290 479 states, 69 of 80 kinds (2 347 460 with
//!   WS-L1.1's requeued token at a hold).
//! - **Full** (`the_slot_protocol_holds_at_its_full_bound`, ignored; for the stage-7 gate's exit
//!   tests, K.4 step 5: `cargo test --release -p mt-conformance --test level0_model --
//!   --include-ignored`): [`FULL`], both slots issued twice — 15 524 696 states since the
//!   second look has its steps (13 497 285 since slice WS-L1.5, 9 806 599 since slice WS-L1.2,
//!   7 577 753 before), about 8 s in a release build; there a
//!   released hold's token can outlive its attempt, dropped and its slot issued again, and is
//!   dropped on the floor when popped.
//!
//! A trace prints the configuration and, step by step, the action and what it did, in ADR-022's
//! terms, then the state it ends in; `-- --nocapture` prints every seeded defect's.
//!
//! # What the model leaves out
//!
//! The checkpoints' names and the script's orders: a hold is any one held checkpoint per attempt,
//! released at any time after its listing, which covers every order a script can give (slice
//! WS-L1.2); the hold's entry's scheduler slot and its count among the held entries, which the
//! deadlock report reads; the continuation's own holds, which park its process as any checkpoint
//! does; the help's second look after its hand-back, which finds nothing (the owner, helping,
//! requests no drop). The result's value and the epoch's validation at acceptance (hook 8: a stale
//! result is treated as dropped, which the guard's drop covers); the rewind's frame, `pc` and
//! temporaries (C.7) and the replay's inline send; the collector and the world stop, whose roots
//! (R) and (O) state; the deque's mutex, the wake's latency and the scheduler's bands and pools
//! (H.1, H.4); a helper's own attempts (depth one in M8, C.4) and more than one owner; the code
//! epoch, the barriers (E) and the predictor (H.2), which decide whether a send is issued at all.

use std::collections::BTreeSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use stateright::{Checker, HasDiscoveries, Model, Path, Property};

// ───────────────────────────────── the vocabulary ─────────────────────────────────

/// The slots of the modelled table (C.2 has eight): two, an earlier and a later one (C.6).
const SLOTS: usize = 2;
/// The most helper workers.
const HELPERS: usize = 2;
/// The most attempts one slot carries: its generations are `1..=GENERATIONS`, and 0 before its
/// first issue.
const GENERATIONS: usize = 2;
/// The token queue's counters: one per slot, generation and kind (ordinary, a released hold's).
const TOKENS: usize = SLOTS * GENERATIONS * 2;

const _: () = assert!(
    SLOTS == 2,
    "the issue order of the live slots is one slot index (C.6)"
);

/// A slot's state (`mt_process::Level0State`, C.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SlotState {
    /// No attempt: the owner may issue one.
    Free,
    /// Issued and offered; nobody runs it.
    Issued,
    /// A runner — a helper, or the owner helping — has the shell.
    Running,
    /// Handed back at a quantum's end, its token requeued.
    Preempted,
    /// Handed back at a held checkpoint (F.4); only a released hold's token claims it.
    Held,
    /// The result is published.
    Done,
    /// Dropped with its cause; the owner rewinds or frees it.
    Dropped,
    /// Accepted (`Level0Table::resolve`). Since slice WS-L1.5 the acceptance frees the slot at
    /// once (D.5 amended): the model's acceptance takes `Done → Resolved → Free` in one owner step,
    /// and no slot rests here.
    Resolved,
}

impl SlotState {
    /// Neither `Free` nor `Resolved` (`Level0State::is_live`, D.6).
    fn is_live(self) -> bool {
        !matches!(self, SlotState::Free | SlotState::Resolved)
    }
}

/// A drop's cause, or the owner's drop request while the attempt runs (H10 step 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Cause {
    None,
    /// Every cause a runner finds itself (C.4).
    Guard,
    /// The owner abandoned the attempt (C.7's later slots, C.8).
    Cancelled,
}

/// What became of an attempt's chunks (C.4, C.5; `Heap::commit_attempt`, `discard_attempt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Chunks {
    /// The attempt was never issued.
    Unissued,
    /// Neither committed nor discarded: open while a runner runs the attempt, closed otherwise.
    Undecided,
    /// Relabelled into committed state at the acceptance (H10 step 7).
    Committed,
    Discarded,
}

/// An attempt: its slot and the generation it was issued under (`Level0Ref` without the pid).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Attempt {
    slot: u8,
    generation: u8,
}

impl Attempt {
    /// Its bit in the hold list.
    fn bit(self) -> u8 {
        1 << (usize::from(self.slot) * GENERATIONS + usize::from(self.generation) - 1)
    }
}

impl fmt::Debug for Attempt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}g{}", self.slot, self.generation)
    }
}

/// A helper entry (C.3's `SlotKind::Helper(Level0Ref)`): an attempt, and whether a released hold
/// offers it (F.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Token {
    attempt: Attempt,
    release: bool,
}

impl Token {
    fn index(self) -> usize {
        let attempt =
            usize::from(self.attempt.slot) * GENERATIONS + usize::from(self.attempt.generation) - 1;
        attempt * 2 + usize::from(self.release)
    }

    fn at(index: usize) -> Token {
        Token {
            attempt: Attempt {
                slot: (index / 2 / GENERATIONS) as u8,
                generation: (index / 2 % GENERATIONS + 1) as u8,
            },
            release: index % 2 == 1,
        }
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.release {
            write!(f, "{:?} (a released hold's)", self.attempt)
        } else {
            write!(f, "{:?}", self.attempt)
        }
    }
}

/// A configuration's bounds.
#[derive(Clone, Copy, Debug)]
struct Bound {
    name: &'static str,
    /// The helper workers, at most [`HELPERS`].
    helpers: usize,
    /// The most issues of each slot, at most [`GENERATIONS`].
    issues: [u8; SLOTS],
    /// The preemptions one attempt may take, the owner's help's included.
    preempts: u8,
    /// The held checkpoints one attempt may reach on a helper.
    holds: u8,
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "configuration {:?}: {SLOTS} slots, {} helpers, issues per slot {:?}, {} preemption \
             and {} hold per attempt",
            self.name, self.helpers, self.issues, self.preempts, self.holds
        )
    }
}

/// The configuration `cargo test` checks: a slot issued again, so stale tokens, beside a second
/// slot, so the issue order, the rewind's abandonment and wakes for another slot. Since slice
/// WS-L1.5 the slot issued again is the second: the later of two live slots, which an inner
/// frame's return accepts and frees (D.5 amended) while the first is live.
const BOUNDED: Bound = Bound {
    name: "bounded",
    helpers: 2,
    issues: [1, 2],
    preempts: 1,
    holds: 1,
};

/// The full bound: both slots issued twice.
const FULL: Bound = Bound {
    name: "full",
    helpers: 2,
    issues: [2, 2],
    preempts: 1,
    holds: 1,
};

// ───────────────────────────────── seeded defects ─────────────────────────────────

/// A deliberate departure from H10, switched on in the model to show that the checker finds it
/// (K.3: "with seeded defects … as `family_model` has them").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Defect {
    /// C.5: the owner parks right after setting `waiting`, without re-reading the state.
    ParkWithoutReread,
    /// H10 step 2: a token carries no generation — its pre-check and its claim's CAS compare the
    /// state alone.
    TokenWithoutGeneration,
    /// C.5: a returning helper reads `waiting` before its publishing CAS, not after.
    HelperReadsWaitingFirst,
    /// C.8: the abandonment frees a `Running` slot at once, as it frees an unstarted one, with
    /// the shell still out on its runner.
    OwnerFreesRunning,
    /// H10 step 4: a returning helper does not re-check the drop request after its `Done` CAS.
    NoSecondRecheck,
    /// H10 step 2, F.4: an ordinary token may claim `Held`.
    HeldClaimableByAnyToken,
    /// C.5 (the model's own): a woken owner takes the wake for its slot's outcome and proceeds
    /// without looking again.
    WakeTakenAsOutcome,
    /// ADR-011 A.1 (the model's own): a wake that finds the owner running — between its re-read
    /// and its park — is lost instead of remembered for the park.
    WakeForgotten,
    /// C.8 (the check's finding): the abandonment tries its CAS first and stores the drop request
    /// only after finding the slot `Running` or `Held`, the order of slice M8.0's
    /// `Level0Table::abandon` followed by `request_drop`.
    RequestAfterRead,
    /// F.4 (slice WS-L1.2): the release re-offers the held attempt with an ordinary token, not
    /// the hold's.
    ReleaseWithoutHoldToken,
    /// F.4 (slice WS-L1.2): a release between the hold's listing and its hand-back is lost, not
    /// remembered for the hand-back.
    ReleaseLostBeforeHandBack,
    /// C.8, F.4 (slice WS-L1.2's first reading): the abandonment leaves a `Held` slot to its
    /// hold's token, as it leaves a `Running` one to its runner.
    AbandonLeavesHeld,
    /// C.8, F.4 (slice WS-L1.2): the hand-back parks the hold's entry at once, without its
    /// second look at the drop request.
    NoHoldLook,
    /// H10 step 4, F.4, D.5 amended (slice WS-L1.5): a helper's second look — after its
    /// publication, after its hold's hand-back — reads the slot's drop request and drops the
    /// slot's current attempt at whatever generation it has, discarding its own attempt's chunks.
    SecondLookAtCurrentGeneration,
    /// H10 step 4, D.5 amended (0.11's release gate): the owner's `free` does not wait for a second
    /// look that won its CAS and has its effects still to store, which then fall into the slot's
    /// next attempt.
    LookClearsAfterTheFree,
}

/// A set of defects.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
struct Defects(u32);

impl Defects {
    const NONE: Defects = Defects(0);

    fn with(self, defect: Defect) -> Defects {
        Defects(self.0 | 1 << defect as u32)
    }

    fn has(self, defect: Defect) -> bool {
        self.0 & 1 << defect as u32 != 0
    }
}

// ───────────────────────────────── the state ─────────────────────────────────

/// One slot of the owner's table (`mt_process::Level0Slot`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Slot {
    /// The generation of its current (or last) attempt: its issues so far.
    generation: u8,
    state: SlotState,
    /// The owner waits on the slot (C.5).
    waiting: bool,
    cause: Cause,
    /// It holds a result (`Level0Slot.result`).
    result: bool,
    /// The shells it holds: one from its first issue on, none while a runner has it.
    home: u8,
    /// What its current attempt may still spend.
    preempts: u8,
    holds: u8,
    /// Each attempt's chunks, by generation.
    chunks: [Chunks; GENERATIONS],
}

const EMPTY_SLOT: Slot = Slot {
    generation: 0,
    state: SlotState::Free,
    waiting: false,
    cause: Cause::None,
    result: false,
    home: 0,
    preempts: 0,
    holds: 0,
    chunks: [Chunks::Unissued; GENERATIONS],
};

/// What a helper does next.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Helper {
    /// It pops a token.
    Idle,
    /// It popped this token and found the slot claimable: next, the claim's CAS.
    Popped(Token),
    /// It runs the attempt, the shell out and the chunks open.
    Running(Attempt),
    /// It reached a held checkpoint (F.4; slice WS-L1.2): the hold is listed with its entry, the
    /// shell still out, the chunks closed; next, the hand-back.
    Holding(Attempt),
    /// It returned: the chunks closed and the first re-check passed; next the publishing CAS —
    /// with `HelperReadsWaitingFirst`, `waiting` read first and kept here.
    Completing(Attempt, Option<bool>),
    /// It published: next, `waiting` read and the owner woken when it is set (`decided`: the
    /// wake decided before the CAS); then the second re-check when `recheck`.
    Waking {
        attempt: Attempt,
        recheck: bool,
        decided: bool,
    },
    /// Next, the second re-check of the drop request (H10 step 4).
    Rechecking(Attempt),
    /// It handed a held attempt's shell back, `Running → Held` (F.4; slice WS-L1.2): next, its
    /// second look at the drop request — C.8's Dekker pair, as the publication's —, then the
    /// hold's entry parked, or, released meanwhile, its token offered.
    Looking(Attempt),
    /// Its second look won the CAS to `Dropped`: next, its effects on the slot — the cause stored,
    /// the result cleared, the shell emptied —, for which the owner's `free` waits. `held`: the
    /// look after a hold's hand-back, whose entry is still to be parked.
    Clearing { attempt: Attempt, held: bool },
    /// Next, the discard of its own attempt's chunks, by the attempt's name.
    Discarding { attempt: Attempt, held: bool },
}

/// What the owner does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    /// It runs its frame: it issues, resolves, looks at an abandoned slot or ends.
    Frame,
    /// It observes the slot (an observation in issue order, C.5–C.6).
    Observe(u8),
    /// It runs the slot's attempt itself (C.5's help).
    Helping(u8),
    /// Its help reached a held checkpoint (F.4; slice WS-L1.2): the hold is listed with its
    /// entry; next, the hand-back, then it observes the slot again.
    HelpHolding(u8),
    /// The slot was `Running` or `Held`: next, `waiting := true`.
    SetWaiting(u8),
    /// Next, the re-read.
    Reread(u8),
    /// The re-read found `Running` or `Held`: next, the park.
    Park(u8),
    /// Parked on the slot until a wake (or a cancellation request) comes.
    Parked(u8),
    /// It abandons the slot (C.7–C.8) in two steps — the drop request stored, then the CAS —,
    /// `second` the next; then the further slots of `Owner::abandoning`, then its frame (after a
    /// rewind) or its end (after a cancellation).
    Abandon { slot: u8, second: bool, end: bool },
    /// The process ended.
    Ended,
}

/// The owner: the continuation, a process of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Owner {
    phase: Phase,
    /// A wake that came while it ran, for its next park (ADR-011 A.1).
    wake_pending: bool,
    /// Of two live slots, the one issued first (C.6).
    first: u8,
    /// The slots it abandoned and has not freed yet (its own bookkeeping, C.7–C.8).
    abandoned: [bool; SLOTS],
    /// The slots a cancellation still has to abandon after the current one, a bit each.
    abandoning: u8,
}

/// The transition properties a step broke.
const BROKE_A: u8 = 1;
const BROKE_H: u8 = 2;
const BROKE_C: u8 = 4;
const BROKE_V: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
struct State {
    owner: Owner,
    slots: [Slot; SLOTS],
    helpers: [Helper; HELPERS],
    /// How many of each token the queue holds ([`Token::index`]).
    queue: [u8; TOKENS],
    /// The holds listed and not yet released, by [`Attempt::bit`] (F.4).
    holds: u8,
    /// Of the listed holds, those whose entry is parked in the hold list: the shell handed back.
    parked: u8,
    /// The holds released before their hand-back (slice WS-L1.2: the entry's `wake_pending`),
    /// whose token the hand-back offers.
    early: u8,
    /// The properties a transition broke: (A), (H), (C), (V).
    broken: u8,
}

/// The helpers are interchangeable workers, so a state hashes as its helpers' multiset: equal
/// states hash alike, and stateright's fingerprints identify the states that differ only by the
/// helpers' names (symmetry reduction; a path still replays the actual states, so a trace keeps
/// its names).
impl Hash for State {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.owner.hash(state);
        self.slots.hash(state);
        let mut helpers = self.helpers;
        helpers.sort_unstable();
        helpers.hash(state);
        self.queue.hash(state);
        self.holds.hash(state);
        self.parked.hash(state);
        self.early.hash(state);
        self.broken.hash(state);
    }
}

impl State {
    fn initial() -> State {
        State {
            owner: Owner {
                phase: Phase::Frame,
                wake_pending: false,
                first: 0,
                abandoned: [false; SLOTS],
                abandoning: 0,
            },
            slots: [EMPTY_SLOT; SLOTS],
            helpers: [Helper::Idle; HELPERS],
            queue: [0; TOKENS],
            holds: 0,
            parked: 0,
            early: 0,
            broken: 0,
        }
    }

    fn slot(&self, p: u8) -> &Slot {
        &self.slots[usize::from(p)]
    }

    fn slot_mut(&mut self, p: u8) -> &mut Slot {
        &mut self.slots[usize::from(p)]
    }

    /// The slot's current (or last) attempt.
    fn current(&self, p: u8) -> Attempt {
        Attempt {
            slot: p,
            generation: self.slot(p).generation,
        }
    }

    fn chunks(&self, a: Attempt) -> Chunks {
        self.slot(a.slot).chunks[usize::from(a.generation) - 1]
    }

    fn abandoned(&self, p: u8) -> bool {
        self.owner.abandoned[usize::from(p)]
    }

    /// A live slot the owner has not abandoned: one its resolution observes.
    fn pending(&self, p: u8) -> bool {
        self.slot(p).state.is_live() && !self.abandoned(p)
    }

    /// The pending slot issued first.
    fn earliest_pending(&self) -> Option<u8> {
        let first = self.owner.first;
        if self.pending(first) {
            Some(first)
        } else {
            (0..SLOTS as u8).find(|&p| self.pending(p))
        }
    }

    /// The pending slot issued after `p`, if any.
    fn later_pending(&self, p: u8) -> Option<u8> {
        let other = 1 - p;
        (self.pending(other) && self.owner.first == p).then_some(other)
    }

    fn push(&mut self, token: Token) {
        self.queue[token.index()] += 1;
    }

    /// How many runners hold the shell of slot `p`: a helper running, holding or returning its
    /// attempt, the owner helping or holding its help's.
    fn holding(&self, p: u8) -> u8 {
        let helpers = self
            .helpers
            .iter()
            .filter(|h| {
                matches!(h, Helper::Running(a) | Helper::Holding(a) | Helper::Completing(a, _)
                    if a.slot == p)
            })
            .count();
        helpers as u8
            + u8::from(matches!(
                self.owner.phase,
                Phase::Helping(q) | Phase::HelpHolding(q) if q == p
            ))
    }

    /// Whether a second look won slot `p`'s drop and has its effects still to store.
    fn clearing(&self, p: u8) -> bool {
        (self.helpers.iter())
            .any(|h| matches!(h, Helper::Clearing { attempt, .. } if attempt.slot == p))
    }

    /// Whether a runner has the attempt's chunks open.
    fn open(&self, a: Attempt) -> bool {
        self.helpers.contains(&Helper::Running(a))
            || (self.owner.phase == Phase::Helping(a.slot) && self.current(a.slot) == a)
    }
}

// ───────────────────────────────── the actions ─────────────────────────────────

/// One step of the protocol, named in ADR-022's terms (C.3–C.8, H10).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    // The owner (the continuation).
    Issue(u8),
    Resolve,
    Return,
    Observe(u8),
    HelpReturns(u8),
    HelpGuard(u8),
    HelpPreempted(u8),
    SetWaiting(u8),
    Reread(u8),
    Park(u8),
    HelpHolds(u8),
    HelpHandBack(u8),
    Cancel,
    Abandon(u8),
    LookAgain(u8),
    End,
    // A helper, by its index.
    Pop(u8, Token),
    Claim(u8),
    Preempt(u8),
    Hold(u8),
    HandBack(u8),
    Guard(u8),
    Poll(u8),
    Complete(u8),
    ReadWaitingEarly(u8),
    Publish(u8),
    Wake(u8),
    Recheck(u8),
    HoldLook(u8),
    LookClears(u8),
    LookDiscards(u8),
    // A held checkpoint's release (F.4).
    ReleaseHold(Attempt),
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Issue(p) => write!(f, "owner issues an attempt into slot {p} (C.3)"),
            Action::Resolve => write!(f, "owner resolves its live slots in issue order (C.6)"),
            Action::Return => write!(
                f,
                "the frame that issued the later live slot returns: it resolves first (D.5)"
            ),
            Action::Observe(p) => write!(f, "owner observes slot {p} (C.5)"),
            Action::HelpReturns(p) => write!(f, "owner's help of slot {p} returns (C.5)"),
            Action::HelpGuard(p) => write!(f, "owner's help of slot {p} meets a guard (C.4)"),
            Action::HelpPreempted(p) => write!(f, "owner's help of slot {p} is preempted"),
            Action::HelpHolds(p) => {
                write!(
                    f,
                    "owner's help of slot {p} reaches a held checkpoint (F.4)"
                )
            }
            Action::HelpHandBack(p) => write!(f, "owner hands slot {p}'s shell back held (F.4)"),
            Action::SetWaiting(p) => write!(f, "owner sets slot {p}'s waiting (C.5)"),
            Action::Reread(p) => write!(f, "owner re-reads slot {p} (C.5)"),
            Action::Park(p) => write!(f, "owner parks on slot {p} (C.5)"),
            Action::Cancel => write!(f, "owner accepts a cancellation request (C.8)"),
            Action::Abandon(p) => write!(f, "owner abandons slot {p} (C.7, C.8)"),
            Action::LookAgain(p) => write!(f, "owner looks again at abandoned slot {p} (C.7)"),
            Action::End => write!(f, "owner's process ends"),
            Action::Pop(h, t) => write!(f, "H{h} pops token {t:?} (H10 step 1)"),
            Action::Claim(h) => write!(f, "H{h} claims by CAS (H10 step 2)"),
            Action::Preempt(h) => write!(f, "H{h}'s quantum ends (H10 step 3)"),
            Action::Hold(h) => write!(f, "H{h} reaches a held checkpoint (F.4)"),
            Action::HandBack(h) => write!(f, "H{h} hands the shell back held (F.4)"),
            Action::Guard(h) => write!(f, "H{h} meets a guard (C.4)"),
            Action::Poll(h) => write!(f, "H{h} polls the drop request at a safepoint (H10 step 6)"),
            Action::Complete(h) => write!(f, "H{h}'s attempt returns: the first re-check"),
            Action::ReadWaitingEarly(h) => write!(f, "H{h} reads waiting"),
            Action::Publish(h) => write!(f, "H{h} publishes by CAS (H10 step 4)"),
            Action::Wake(h) => write!(f, "H{h} reads waiting (C.5)"),
            Action::Recheck(h) => write!(f, "H{h} re-checks the drop request again (H10 step 4)"),
            Action::HoldLook(h) => {
                write!(
                    f,
                    "H{h} looks at the drop request after its hand-back (F.4, C.8)"
                )
            }
            Action::LookClears(h) => {
                write!(f, "H{h}'s look clears what it dropped (H10 step 4, C.8)")
            }
            Action::LookDiscards(h) => write!(f, "H{h}'s look discards its chunks (H10 step 7)"),
            Action::ReleaseHold(a) => write!(f, "the hold of {a:?} is released (F.4)"),
        }
    }
}

// ───────────────────────────────── the model ─────────────────────────────────

struct SlotModel {
    bound: Bound,
    defects: Defects,
    /// The kinds of step the search took (by [`Kind`]'s index), and the terminal states it met.
    reached: Vec<AtomicBool>,
    terminals: AtomicUsize,
}

impl SlotModel {
    fn new(bound: Bound, defects: Defects) -> SlotModel {
        assert!(
            bound.helpers <= HELPERS && bound.issues.iter().all(|&n| usize::from(n) <= GENERATIONS),
            "{bound}"
        );
        SlotModel {
            bound,
            defects,
            reached: Kind::ALL.iter().map(|_| AtomicBool::new(false)).collect(),
            terminals: AtomicUsize::new(0),
        }
    }

    fn has(&self, defect: Defect) -> bool {
        self.defects.has(defect)
    }

    fn reach(&self, kind: Kind) {
        let reached = &self.reached[kind as usize];
        if !reached.load(Ordering::Relaxed) {
            reached.store(true, Ordering::Relaxed);
        }
    }

    fn was_reached(&self, kind: Kind) -> bool {
        self.reached[kind as usize].load(Ordering::Relaxed)
    }

    /// Whether a token claims from `state` (H10 step 2).
    fn claims_from(&self, state: SlotState, release: bool) -> bool {
        match state {
            SlotState::Issued | SlotState::Preempted => true,
            SlotState::Held => release || self.has(Defect::HeldClaimableByAnyToken),
            _ => false,
        }
    }

    /// The pre-check at a pop (`Level0Table::claimable`, the pick's `Helper` arm): the slot has
    /// the token's generation and a state the token claims from.
    fn claimable(&self, s: &State, token: Token) -> bool {
        let sl = s.slot(token.attempt.slot);
        (sl.generation == token.attempt.generation || self.has(Defect::TokenWithoutGeneration))
            && self.claims_from(sl.state, token.release)
    }

    fn running(s: &State, h: u8) -> Attempt {
        match s.helpers[usize::from(h)] {
            Helper::Running(a) => a,
            _ => unreachable!("H{h} runs an attempt"),
        }
    }

    /// Whether the owner may free the dropped slot `p` now: not while a second look that dropped it
    /// has its effects still to store (`Level0Table::free` waits for the look's lock).
    fn may_free(&self, s: &State, p: u8) -> bool {
        self.has(Defect::LookClearsAfterTheFree)
            || s.slot(p).state != SlotState::Dropped
            || !s.clearing(p)
    }

    /// Every action the protocol enables in `s`, whether or not `s` broke a property.
    fn enabled(&self, s: &State, out: &mut Vec<Action>) {
        let pending = (0..SLOTS as u8).any(|p| s.pending(p));
        match s.owner.phase {
            Phase::Frame => {
                // `Level0Table::free_slot`: the lowest free slot (that the bound lets issue again).
                if let Some(p) = (0..SLOTS as u8).find(|&p| {
                    let sl = s.slot(p);
                    sl.state == SlotState::Free && sl.generation < self.bound.issues[usize::from(p)]
                }) {
                    out.push(Action::Issue(p));
                }
                if pending {
                    out.push(Action::Resolve);
                    out.push(Action::Cancel);
                }
                // D.5: an inner frame's return resolves the slots it issued — the later ones —
                // first, and the outer frame runs on with its earlier slot live; with the slot
                // freed at its acceptance (slice WS-L1.5), the owner may issue it again at once.
                if s.later_pending(s.owner.first).is_some() && s.pending(s.owner.first) {
                    out.push(Action::Return);
                }
                for p in 0..SLOTS as u8 {
                    let state = s.slot(p).state;
                    if s.abandoned(p)
                        && self.may_free(s, p)
                        && (matches!(
                            state,
                            SlotState::Preempted | SlotState::Done | SlotState::Dropped
                        ) || (state == SlotState::Held && !self.has(Defect::AbandonLeavesHeld)))
                    {
                        out.push(Action::LookAgain(p));
                    }
                }
                if !pending {
                    out.push(Action::End);
                }
            }
            Phase::Observe(p) if self.may_free(s, p) => out.push(Action::Observe(p)),
            Phase::Observe(_) => {}
            Phase::Helping(p) => {
                out.push(Action::HelpReturns(p));
                out.push(Action::HelpGuard(p));
                if s.slot(p).preempts > 0 {
                    out.push(Action::HelpPreempted(p));
                }
                if s.slot(p).holds > 0 {
                    out.push(Action::HelpHolds(p));
                }
            }
            Phase::HelpHolding(p) => out.push(Action::HelpHandBack(p)),
            Phase::SetWaiting(p) => out.push(Action::SetWaiting(p)),
            Phase::Reread(p) => out.push(Action::Reread(p)),
            Phase::Park(p) => out.push(Action::Park(p)),
            Phase::Parked(_) => {
                if pending {
                    out.push(Action::Cancel);
                }
            }
            Phase::Abandon { slot, .. } => out.push(Action::Abandon(slot)),
            Phase::Ended => {}
        }
        let mut popper = true;
        for h in 0..self.bound.helpers as u8 {
            match s.helpers[usize::from(h)] {
                Helper::Idle => {
                    // Idle helpers are interchangeable: the first one pops.
                    if popper {
                        popper = false;
                        for (k, &queued) in s.queue.iter().enumerate() {
                            if queued > 0 {
                                out.push(Action::Pop(h, Token::at(k)));
                            }
                        }
                    }
                }
                Helper::Popped(_) => out.push(Action::Claim(h)),
                Helper::Running(a) => {
                    let sl = s.slot(a.slot);
                    out.push(Action::Complete(h));
                    out.push(Action::Guard(h));
                    if sl.cause == Cause::Cancelled {
                        out.push(Action::Poll(h));
                    }
                    if sl.preempts > 0 {
                        out.push(Action::Preempt(h));
                    }
                    if sl.holds > 0 {
                        out.push(Action::Hold(h));
                    }
                }
                Helper::Holding(_) => out.push(Action::HandBack(h)),
                Helper::Completing(_, early) => {
                    out.push(
                        if self.has(Defect::HelperReadsWaitingFirst) && early.is_none() {
                            Action::ReadWaitingEarly(h)
                        } else {
                            Action::Publish(h)
                        },
                    );
                }
                Helper::Waking { .. } => out.push(Action::Wake(h)),
                Helper::Rechecking(_) => out.push(Action::Recheck(h)),
                Helper::Looking(_) => out.push(Action::HoldLook(h)),
                Helper::Clearing { .. } => out.push(Action::LookClears(h)),
                Helper::Discarding { .. } => out.push(Action::LookDiscards(h)),
            }
        }
        for p in 0..SLOTS as u8 {
            for g in 1..=GENERATIONS as u8 {
                let a = Attempt {
                    slot: p,
                    generation: g,
                };
                if s.holds & a.bit() != 0 {
                    out.push(Action::ReleaseHold(a));
                }
            }
        }
    }

    fn step(&self, s: &mut State, action: Action) {
        match action {
            Action::Issue(p) => self.issue(s, p),
            Action::Resolve => {
                let p = s.earliest_pending().expect("a live slot to resolve");
                s.owner.phase = Phase::Observe(p);
            }
            Action::Return => {
                let p = s
                    .later_pending(s.owner.first)
                    .expect("a later live slot to resolve");
                s.owner.phase = Phase::Observe(p);
            }
            Action::Observe(p) => self.observe(s, p),
            Action::HelpReturns(p) => {
                s.owner.phase = Phase::Observe(p);
                let sl = s.slot_mut(p);
                sl.result = true;
                sl.home += 1;
                sl.state = SlotState::Done;
            }
            Action::HelpGuard(p) => {
                s.owner.phase = Phase::Observe(p);
                let a = s.current(p);
                self.decide(s, a, Chunks::Discarded);
                let sl = s.slot_mut(p);
                sl.cause = Cause::Guard;
                sl.home += 1;
                sl.state = SlotState::Dropped;
            }
            Action::HelpPreempted(p) => {
                s.owner.phase = Phase::Observe(p);
                let sl = s.slot_mut(p);
                sl.preempts -= 1;
                sl.home += 1;
                sl.state = SlotState::Preempted;
            }
            Action::HelpHolds(p) => {
                // F.4 (slice WS-L1.2): the help's arrival is held — the hold listed with its
                // entry, the shell still the owner's, its chunks closed.
                s.owner.phase = Phase::HelpHolding(p);
                s.slot_mut(p).holds -= 1;
                s.holds |= s.current(p).bit();
            }
            Action::HelpHandBack(p) => {
                // The owner had no token: the hold's entry is the attempt's one token.
                s.owner.phase = Phase::Observe(p);
                let a = s.current(p);
                self.hand_back_held(s, a);
            }
            Action::SetWaiting(p) => {
                s.slot_mut(p).waiting = true;
                s.owner.phase = if self.has(Defect::ParkWithoutReread) {
                    Phase::Park(p)
                } else {
                    Phase::Reread(p)
                };
            }
            Action::Reread(p) => {
                if matches!(s.slot(p).state, SlotState::Running | SlotState::Held) {
                    s.owner.phase = Phase::Park(p);
                } else {
                    s.slot_mut(p).waiting = false;
                    s.owner.phase = Phase::Observe(p);
                }
            }
            Action::Park(p) => {
                if s.owner.wake_pending {
                    s.owner.wake_pending = false;
                    self.woken(s, p);
                } else {
                    s.owner.phase = Phase::Parked(p);
                }
            }
            Action::Cancel => {
                // C.8: every live slot is to be abandoned, and then the process ends.
                s.owner.abandoning = (0..SLOTS as u8)
                    .filter(|&p| s.pending(p))
                    .fold(0, |mask, p| mask | 1 << p);
                Self::abandon_next(s, true);
            }
            Action::Abandon(p) => self.abandon_step(s, p),
            Action::LookAgain(p) => {
                s.owner.abandoned[usize::from(p)] = false;
                if matches!(
                    s.slot(p).state,
                    SlotState::Preempted | SlotState::Done | SlotState::Held
                ) {
                    let a = s.current(p);
                    self.decide(s, a, Chunks::Discarded);
                    let sl = s.slot_mut(p);
                    sl.state = SlotState::Dropped;
                    sl.result = false;
                }
                self.free(s, p);
            }
            Action::End => s.owner.phase = Phase::Ended,
            Action::Pop(h, token) => {
                s.queue[token.index()] -= 1;
                if self.claimable(s, token) {
                    s.helpers[usize::from(h)] = Helper::Popped(token);
                }
            }
            Action::Claim(h) => self.claim(s, h),
            Action::Preempt(h) => {
                let a = Self::running(s, h);
                s.helpers[usize::from(h)] = Helper::Idle;
                let sl = s.slot_mut(a.slot);
                sl.preempts -= 1;
                sl.home += 1;
                sl.state = SlotState::Preempted;
                s.push(Token {
                    attempt: a,
                    release: false,
                });
            }
            Action::Hold(h) => {
                // F.4's first step: the arrival held, the hold listed with its entry; the shell
                // is still the helper's, the slot `Running`, the chunks closed.
                let a = Self::running(s, h);
                s.helpers[usize::from(h)] = Helper::Holding(a);
                s.slot_mut(a.slot).holds -= 1;
                s.holds |= a.bit();
            }
            Action::HandBack(h) => {
                // F.4's second step: the helper's own token retired (not requeued), the shell
                // back `Held`; then its second look (slice WS-L1.2), unless seeded without.
                let Helper::Holding(a) = s.helpers[usize::from(h)] else {
                    unreachable!("H{h} holds an attempt");
                };
                if self.has(Defect::NoHoldLook) {
                    s.helpers[usize::from(h)] = Helper::Idle;
                    self.hand_back_held(s, a);
                } else {
                    s.helpers[usize::from(h)] = Helper::Looking(a);
                    Self::set_held(s, a);
                }
            }
            Action::HoldLook(h) => {
                // The second look (C.8's Dekker pair): the CAS `(g, Held) → (g, Dropped)` when the
                // owner's drop request is there, whoever wins discarding; then the entry parked.
                let Helper::Looking(a) = s.helpers[usize::from(h)] else {
                    unreachable!("H{h} handed a held attempt back");
                };
                s.helpers[usize::from(h)] = Helper::Idle;
                let sl = *s.slot(a.slot);
                if self.has(Defect::SecondLookAtCurrentGeneration) {
                    self.look_at_current(s, a);
                } else if sl.cause == Cause::Cancelled
                    && sl.generation == a.generation
                    && sl.state == SlotState::Held
                {
                    s.slot_mut(a.slot).state = SlotState::Dropped;
                    s.helpers[usize::from(h)] = Helper::Clearing {
                        attempt: a,
                        held: true,
                    };
                    return;
                }
                Self::park_entry(s, a, !self.has(Defect::ReleaseWithoutHoldToken));
            }
            Action::Guard(h) => self.drop_attempt(s, h, Cause::Guard),
            Action::Poll(h) => self.drop_attempt(s, h, Cause::Cancelled),
            Action::Complete(h) => {
                let a = Self::running(s, h);
                if s.slot(a.slot).cause == Cause::Cancelled {
                    self.drop_attempt(s, h, Cause::Cancelled);
                } else {
                    s.helpers[usize::from(h)] = Helper::Completing(a, None);
                }
            }
            Action::ReadWaitingEarly(h) => {
                let Helper::Completing(a, None) = s.helpers[usize::from(h)] else {
                    unreachable!("H{h} returned and has not read waiting yet");
                };
                let waiting = s.slot(a.slot).waiting;
                s.helpers[usize::from(h)] = Helper::Completing(a, Some(waiting));
            }
            Action::Publish(h) => {
                let Helper::Completing(a, early) = s.helpers[usize::from(h)] else {
                    unreachable!("H{h} returned");
                };
                let sl = s.slot_mut(a.slot);
                sl.result = true;
                sl.home += 1;
                sl.state = SlotState::Done;
                s.helpers[usize::from(h)] = match early {
                    None => Helper::Waking {
                        attempt: a,
                        recheck: true,
                        decided: false,
                    },
                    Some(true) => Helper::Waking {
                        attempt: a,
                        recheck: true,
                        decided: true,
                    },
                    Some(false) => self.after_publication(a, true),
                };
            }
            Action::Wake(h) => {
                let Helper::Waking {
                    attempt,
                    recheck,
                    decided,
                } = s.helpers[usize::from(h)]
                else {
                    unreachable!("H{h} published");
                };
                s.helpers[usize::from(h)] = self.after_publication(attempt, recheck);
                if decided || s.slot(attempt.slot).waiting {
                    self.deliver_wake(s);
                }
            }
            Action::Recheck(h) => {
                let Helper::Rechecking(a) = s.helpers[usize::from(h)] else {
                    unreachable!("H{h} published a completion");
                };
                s.helpers[usize::from(h)] = Helper::Idle;
                let sl = *s.slot(a.slot);
                // The CAS `(g, Done) → (g, Dropped)` at the helper's own generation: since slice
                // WS-L1.5 the slot may have been accepted, freed and issued again before this look
                // (D.5 amended), and then the CAS fails on the new generation.
                if self.has(Defect::SecondLookAtCurrentGeneration) {
                    self.look_at_current(s, a);
                } else if sl.cause == Cause::Cancelled
                    && sl.generation == a.generation
                    && sl.state == SlotState::Done
                {
                    s.slot_mut(a.slot).state = SlotState::Dropped;
                    s.helpers[usize::from(h)] = Helper::Clearing {
                        attempt: a,
                        held: false,
                    };
                }
            }
            Action::LookClears(h) => {
                // The slot's fields have no generation: whatever attempt the slot has now.
                let Helper::Clearing { attempt, held } = s.helpers[usize::from(h)] else {
                    unreachable!("H{h}'s look dropped its attempt");
                };
                s.helpers[usize::from(h)] = Helper::Discarding { attempt, held };
                let sl = s.slot_mut(attempt.slot);
                sl.cause = Cause::Cancelled;
                sl.result = false;
            }
            Action::LookDiscards(h) => {
                let Helper::Discarding { attempt, held } = s.helpers[usize::from(h)] else {
                    unreachable!("H{h}'s look cleared what it dropped");
                };
                s.helpers[usize::from(h)] = Helper::Idle;
                self.decide(s, attempt, Chunks::Discarded);
                if held {
                    Self::park_entry(s, attempt, !self.has(Defect::ReleaseWithoutHoldToken));
                }
            }
            Action::ReleaseHold(a) => {
                // F.4: the release wakes the hold's entry. Parked, it is offered: the hold's
                // token. Not parked yet — its runner has still to hand the shell back —, the wake
                // is remembered (`wake_pending`) for the hand-back.
                let bit = a.bit();
                s.holds &= !bit;
                if s.parked & bit != 0 {
                    s.parked &= !bit;
                    s.push(Token {
                        attempt: a,
                        release: !self.has(Defect::ReleaseWithoutHoldToken),
                    });
                } else if !self.has(Defect::ReleaseLostBeforeHandBack) {
                    s.early |= bit;
                }
            }
        }
    }

    /// `SecondLookAtCurrentGeneration`'s second look by the runner of `own`: the slot's drop
    /// request read and the CAS tried at the slot's current generation, from any state the
    /// abandonment drops (`Issued`, `Preempted`, `Done`, `Held`); won, the slot's current attempt
    /// is dropped and its result cleared, and the runner discards its own attempt's chunks — a
    /// discard of an attempt already decided changes nothing (`Heap::discard_attempt` finds no
    /// chunk of it), so the current attempt's chunks stay undecided when it is another one.
    fn look_at_current(&self, s: &mut State, own: Attempt) {
        let sl = *s.slot(own.slot);
        let droppable = matches!(
            sl.state,
            SlotState::Issued | SlotState::Preempted | SlotState::Done | SlotState::Held
        );
        if sl.cause != Cause::Cancelled || !droppable {
            return;
        }
        let sl = s.slot_mut(own.slot);
        sl.state = SlotState::Dropped;
        sl.result = false;
        if s.chunks(own) == Chunks::Undecided {
            self.decide(s, own, Chunks::Discarded);
        }
    }

    /// F.4's hand-back of the held attempt `a` (slice WS-L1.2): the shell back, `Running →
    /// Held`; then the hold's entry parked in the hold list — or, released meanwhile, its token
    /// offered at once (the entry's park finding its `wake_pending`).
    fn hand_back_held(&self, s: &mut State, a: Attempt) {
        Self::set_held(s, a);
        Self::park_entry(s, a, !self.has(Defect::ReleaseWithoutHoldToken));
    }

    /// The hand-back proper: the shell back in its slot, `Running → Held`.
    fn set_held(s: &mut State, a: Attempt) {
        let sl = s.slot_mut(a.slot);
        sl.home += 1;
        sl.state = SlotState::Held;
    }

    /// The hold's entry parked in the hold list — or, released meanwhile, its token offered at
    /// once (`release`: the hold's token, not an ordinary one).
    fn park_entry(s: &mut State, a: Attempt, release: bool) {
        let bit = a.bit();
        if s.early & bit != 0 {
            s.early &= !bit;
            s.push(Token {
                attempt: a,
                release,
            });
        } else {
            s.parked |= bit;
        }
    }

    /// C.3 (a)–(c): the slot under its next generation, the shell into it — the kept one, or a
    /// new one where the slot has none —, the token offered.
    fn issue(&self, s: &mut State, p: u8) {
        let other = 1 - p;
        s.owner.first = if s.pending(other) { other } else { p };
        let sl = s.slot_mut(p);
        sl.generation += 1;
        let g = sl.generation;
        sl.state = SlotState::Issued;
        sl.waiting = false;
        sl.cause = Cause::None;
        sl.result = false;
        sl.home = 1;
        sl.preempts = self.bound.preempts;
        sl.holds = self.bound.holds;
        sl.chunks[usize::from(g) - 1] = Chunks::Undecided;
        if !self.has(Defect::TokenWithoutGeneration) {
            // A token of an older generation is now stale for good: popped, it can only be dropped
            // on the floor, a step independent of every other — so the model drops it here.
            for old in 1..g {
                for release in [false, true] {
                    let token = Token {
                        attempt: Attempt {
                            slot: p,
                            generation: old,
                        },
                        release,
                    };
                    s.queue[token.index()] = 0;
                }
            }
        }
        s.push(Token {
            attempt: Attempt {
                slot: p,
                generation: g,
            },
            release: false,
        });
    }

    /// C.5's observation of slot `p`, and what its state asks.
    fn observe(&self, s: &mut State, p: u8) {
        match s.slot(p).state {
            SlotState::Done => {
                s.owner.phase = s.later_pending(p).map_or(Phase::Frame, Phase::Observe);
                let a = s.current(p);
                if !s.slot(p).result {
                    s.broken |= BROKE_V;
                }
                self.decide(s, a, Chunks::Committed);
                s.slot_mut(p).state = SlotState::Resolved;
                // D.5 as slice WS-L1.5 amends it: the slot is freed at its acceptance, so the owner
                // may issue it again at once, while a later slot is live and while the helper that
                // published its outcome is still to take its second look.
                self.free(s, p);
            }
            SlotState::Dropped => {
                // C.7: the rewind frees the slot and abandons every later live slot.
                s.owner.abandoning = s.later_pending(p).map_or(0, |q| 1 << q);
                self.free(s, p);
                Self::abandon_next(s, false);
            }
            SlotState::Issued | SlotState::Preempted => {
                let sl = s.slot_mut(p);
                sl.state = SlotState::Running;
                sl.home -= 1;
                s.owner.phase = Phase::Helping(p);
            }
            SlotState::Running | SlotState::Held => s.owner.phase = Phase::SetWaiting(p),
            SlotState::Free | SlotState::Resolved => {
                unreachable!("the owner observes live slots only")
            }
        }
    }

    /// The woken owner (C.5): it looks again — or, with `WakeTakenAsOutcome`, proceeds as if the
    /// outcome were in.
    fn woken(&self, s: &mut State, p: u8) {
        if !self.has(Defect::WakeTakenAsOutcome) {
            s.owner.phase = Phase::Observe(p);
            return;
        }
        if matches!(s.slot(p).state, SlotState::Done | SlotState::Dropped) {
            self.observe(s, p);
        } else {
            s.broken |= BROKE_A;
            s.owner.phase = Phase::Frame;
        }
    }

    /// `Scheduler::wake` of the owner's process.
    fn deliver_wake(&self, s: &mut State) {
        match s.owner.phase {
            Phase::Parked(p) => self.woken(s, p),
            Phase::Ended => {}
            _ => {
                if !self.has(Defect::WakeForgotten) {
                    s.owner.wake_pending = true;
                }
            }
        }
    }

    /// The next slot to abandon, or what follows the abandonment: the frame after a rewind, the
    /// end after a cancellation.
    fn abandon_next(s: &mut State, end: bool) {
        let mask = s.owner.abandoning;
        s.owner.phase = if mask == 0 {
            if end { Phase::Ended } else { Phase::Frame }
        } else {
            let slot = mask.trailing_zeros() as u8;
            s.owner.abandoning = mask & !(1 << slot);
            Phase::Abandon {
                slot,
                second: false,
                end,
            }
        };
    }

    /// C.7–C.8: a step of the abandonment of slot `q` — C.8's order, the drop request stored and
    /// then the CAS; with `RequestAfterRead`, the CAS tried and then the request stored.
    fn abandon_step(&self, s: &mut State, q: u8) {
        let Phase::Abandon { second, end, .. } = s.owner.phase else {
            unreachable!("the owner abandons a slot");
        };
        let state = s.slot(q).state;
        let finished = if !self.has(Defect::RequestAfterRead) {
            if second {
                self.drop_unrun(s, q);
            } else {
                s.slot_mut(q).cause = Cause::Cancelled;
            }
            second
        } else if second {
            s.slot_mut(q).cause = Cause::Cancelled;
            s.owner.abandoned[usize::from(q)] = true;
            true
        } else if (state == SlotState::Running && !self.has(Defect::OwnerFreesRunning))
            || (state == SlotState::Held && self.has(Defect::AbandonLeavesHeld))
        {
            false
        } else {
            self.drop_unrun(s, q);
            true
        };
        if finished {
            Self::abandon_next(s, end);
        } else {
            s.owner.phase = Phase::Abandon {
                slot: q,
                second: true,
                end,
            };
        }
    }

    /// The abandonment's CAS (`Level0Table::abandon`): an attempt no runner has — `Issued`,
    /// `Preempted`, `Done`, and since slice WS-L1.2 `Held`, its shell back in the slot — is
    /// dropped at once and its chunks discarded (a held one's token, its hold's, then fails its
    /// claim); one a runner has is left to it with the drop request; either way the owner records
    /// the slot as abandoned.
    fn drop_unrun(&self, s: &mut State, q: u8) {
        let held = s.slot(q).state == SlotState::Held && !self.has(Defect::AbandonLeavesHeld);
        match s.slot(q).state {
            SlotState::Issued | SlotState::Preempted | SlotState::Done => self.drop_now(s, q),
            SlotState::Held if held => self.drop_now(s, q),
            SlotState::Running if self.has(Defect::OwnerFreesRunning) => {
                let sl = s.slot_mut(q);
                sl.state = SlotState::Free;
                sl.cause = Cause::None;
                sl.waiting = false;
                sl.result = false;
            }
            SlotState::Running | SlotState::Held => {
                s.owner.abandoned[usize::from(q)] = true;
                s.slot_mut(q).cause = Cause::Cancelled;
            }
            SlotState::Dropped => s.owner.abandoned[usize::from(q)] = true,
            SlotState::Free | SlotState::Resolved => {}
        }
    }

    /// The abandonment's successful CAS: dropped at once, the chunks discarded.
    fn drop_now(&self, s: &mut State, q: u8) {
        s.owner.abandoned[usize::from(q)] = true;
        let a = s.current(q);
        self.decide(s, a, Chunks::Discarded);
        let sl = s.slot_mut(q);
        sl.state = SlotState::Dropped;
        sl.cause = Cause::Cancelled;
        sl.result = false;
    }

    /// `Level0Table::free`: `Dropped` or `Resolved → Free`, the shell kept for reuse.
    fn free(&self, s: &mut State, p: u8) {
        let a = s.current(p);
        let to_discard = (s.helpers.iter()).any(|h| {
            matches!(h, Helper::Clearing { attempt, .. } | Helper::Discarding { attempt, .. }
                if *attempt == a)
        });
        if s.chunks(a) == Chunks::Undecided && !to_discard {
            s.broken |= BROKE_C;
        }
        let sl = s.slot_mut(p);
        sl.state = SlotState::Free;
        sl.cause = Cause::None;
        sl.waiting = false;
        sl.result = false;
    }

    /// The chunks of `a` decided (H10 step 7, C.4), after the decider closed its own.
    fn decide(&self, s: &mut State, a: Attempt, to: Chunks) {
        if s.chunks(a) != Chunks::Undecided || s.open(a) {
            s.broken |= BROKE_C;
        }
        s.slot_mut(a.slot).chunks[usize::from(a.generation) - 1] = to;
    }

    /// H10 step 2: the CAS of the popped token, the shell out under it.
    fn claim(&self, s: &mut State, h: u8) {
        let Helper::Popped(token) = s.helpers[usize::from(h)] else {
            unreachable!("H{h} popped a token");
        };
        let a = token.attempt;
        let sl = *s.slot(a.slot);
        let generation_matches =
            sl.generation == a.generation || self.has(Defect::TokenWithoutGeneration);
        if !(generation_matches && self.claims_from(sl.state, token.release)) {
            s.helpers[usize::from(h)] = Helper::Idle;
            return;
        }
        if sl.state == SlotState::Held && !token.release {
            s.broken |= BROKE_H;
        }
        let sl = s.slot_mut(a.slot);
        sl.state = SlotState::Running;
        sl.home -= 1;
        s.helpers[usize::from(h)] = Helper::Running(a);
    }

    /// A runner's drop (C.4, H10 step 4): the chunks closed and discarded, the cause stored, the
    /// shell back, `Running → Dropped`; then `waiting` read.
    fn drop_attempt(&self, s: &mut State, h: u8, cause: Cause) {
        let a = Self::running(s, h);
        s.helpers[usize::from(h)] = Helper::Waking {
            attempt: a,
            recheck: false,
            decided: false,
        };
        self.decide(s, a, Chunks::Discarded);
        let sl = s.slot_mut(a.slot);
        sl.cause = cause;
        sl.home += 1;
        sl.state = SlotState::Dropped;
    }

    /// What a helper does once its wake is out of the way.
    fn after_publication(&self, a: Attempt, recheck: bool) -> Helper {
        if recheck && !self.has(Defect::NoSecondRecheck) {
            Helper::Rechecking(a)
        } else {
            Helper::Idle
        }
    }

    /// The progress measure, compared lexicographically: every step decreases it — issues left;
    /// the current attempts' preemptions and holds (an issue resets them); the holds not released,
    /// each counting two while listed and one once released before its hand-back (a release
    /// before the hand-back, then the hand-back's offer, each lower it); the queued tokens; the
    /// helpers' phases, each its distance from `Idle`; the owner's live slots it has not
    /// abandoned and its abandoned slots; its pending wake; and its phase's rank,
    /// which for an observation depends on the slot's state, a `Running` one ranked above the
    /// waiting protocol's steps and a resolvable one below them, and a held help's hand-back above
    /// the observation it goes on to.
    fn progress(&self, s: &State) -> [u8; 9] {
        let issues_left = (0..SLOTS)
            .map(|p| self.bound.issues[p] - s.slots[p].generation)
            .sum();
        let budgets = s.slots.iter().map(|sl| sl.preempts + sl.holds).sum();
        let holds = 2 * s.holds.count_ones() as u8 + s.early.count_ones() as u8;
        let tokens = s.queue.iter().sum();
        let helpers = s
            .helpers
            .iter()
            .map(|h| match h {
                Helper::Popped(_) => 9,
                Helper::Running(_) => 8,
                Helper::Holding(_) => 7,
                Helper::Completing(_, None) => 6,
                Helper::Completing(_, Some(_)) => 5,
                Helper::Waking { .. } => 4,
                Helper::Rechecking(_) | Helper::Looking(_) => 3,
                Helper::Clearing { .. } => 2,
                Helper::Discarding { .. } => 1,
                Helper::Idle => 0,
            })
            .sum();
        let count = |f: &dyn Fn(u8) -> bool| (0..SLOTS as u8).filter(|&p| f(p)).count() as u8;
        let rank = match s.owner.phase {
            Phase::Frame => 20,
            Phase::Observe(p) => match s.slot(p).state {
                SlotState::Running | SlotState::Held => 18,
                SlotState::Issued | SlotState::Preempted => 12,
                _ => 10,
            },
            Phase::SetWaiting(_) => 17,
            Phase::Reread(_) => 16,
            Phase::Park(_) => 15,
            Phase::Parked(_) => 14,
            Phase::Helping(_) => 11,
            Phase::HelpHolding(_) => 19,
            Phase::Abandon { second: false, .. } => 3,
            Phase::Abandon { second: true, .. } => 2,
            Phase::Ended => 0,
        };
        [
            issues_left,
            budgets,
            holds,
            tokens,
            helpers,
            count(&|p| s.pending(p)),
            count(&|p| s.abandoned(p)),
            u8::from(s.owner.wake_pending),
            rank,
        ]
    }

    // ─── the properties ───

    /// (W)'s first half: the slot the owner sleeps on whose outcome is published while no wake is
    /// on its way.
    fn lost_wake(&self, s: &State) -> Option<u8> {
        let Phase::Parked(p) = s.owner.phase else {
            return None;
        };
        let published = matches!(s.slot(p).state, SlotState::Done | SlotState::Dropped);
        let coming = s.helpers.iter().any(|h| {
            matches!(*h, Helper::Waking { attempt, decided, .. }
                if decided || s.slot(attempt.slot).waiting)
        });
        (published && !coming).then_some(p)
    }

    /// (W)'s second half: the owner is parked and only a cancellation request could move it.
    fn stuck(&self, s: &State) -> bool {
        if !matches!(s.owner.phase, Phase::Parked(_)) {
            return false;
        }
        let mut actions = Vec::new();
        self.enabled(s, &mut actions);
        actions.iter().all(|&a| a == Action::Cancel)
    }

    fn no_lost_wake(&self, s: &State) -> bool {
        self.lost_wake(s).is_none() && !self.stuck(s)
    }

    /// (G): a runner holding a shell whose slot does not run its attempt.
    fn stale_runner(&self, s: &State) -> Option<String> {
        for (h, helper) in s.helpers.iter().enumerate() {
            if let Helper::Running(a) | Helper::Holding(a) | Helper::Completing(a, _) = *helper {
                let sl = s.slot(a.slot);
                if sl.generation != a.generation || sl.state != SlotState::Running {
                    return Some(format!(
                        "H{h} runs {a:?} with the shell while slot {} is g{} {:?}",
                        a.slot, sl.generation, sl.state
                    ));
                }
            }
        }
        if let Phase::Helping(p) | Phase::HelpHolding(p) = s.owner.phase {
            let sl = s.slot(p);
            if sl.state != SlotState::Running {
                return Some(format!(
                    "the owner helps slot {p} while it is g{} {:?}",
                    sl.generation, sl.state
                ));
            }
        }
        None
    }

    /// (O) (slice WS-L1.2): once the owner has ended, a slot still `Held` — its shell in the slot,
    /// which only the owner's process traces (D.7), so that the hold's token would run a shell no
    /// collection traced — but one whose runner has still to take its second look, a step no
    /// collection comes between (the runner is at no safepoint).
    fn orphaned_hold(&self, s: &State) -> Option<String> {
        if s.owner.phase != Phase::Ended {
            return None;
        }
        for p in 0..SLOTS as u8 {
            let sl = s.slot(p);
            let looking = s.helpers.iter().any(
                |h| matches!(h, Helper::Looking(a) if a.slot == p && a.generation == sl.generation),
            );
            if sl.state == SlotState::Held && !looking {
                return Some(format!(
                    "slot {p} (g{}) is Held after its owner ended: its hold's token would run a \
                     shell no collection traced",
                    sl.generation
                ));
            }
        }
        None
    }

    /// (R): a slot whose shell is not rooted by exactly one party, or out of a slot not `Running`.
    fn unrooted(&self, s: &State) -> Option<String> {
        for p in 0..SLOTS as u8 {
            let sl = s.slot(p);
            let held = s.holding(p);
            let fine = if sl.generation == 0 {
                sl.home == 0 && held == 0
            } else {
                sl.home + held == 1 && (sl.state == SlotState::Running || sl.home == 1)
            };
            if !fine {
                return Some(format!(
                    "slot {p} (g{} {:?}) holds {} shell(s) and its runners {held}",
                    sl.generation, sl.state, sl.home
                ));
            }
        }
        None
    }

    /// (C) in a state: no transition broke it (a slot is freed — since slice WS-L1.5 at its
    /// acceptance too — only with its chunks decided, which [`free`](Self::free) checks).
    fn chunks_hold(&self, s: &State) -> bool {
        s.broken & BROKE_C == 0
    }

    /// Whether nothing can happen any more in `s`.
    fn terminal(&self, s: &State) -> bool {
        if s.helpers.iter().any(|h| *h != Helper::Idle)
            || s.queue.iter().any(|&n| n > 0)
            || s.holds != 0
            || s.early != 0
        {
            return false;
        }
        let mut actions = Vec::new();
        self.enabled(s, &mut actions);
        actions.is_empty()
    }

    /// (T): what the terminal state `s` leaves behind, or `None`.
    fn leftovers(&self, s: &State) -> Option<String> {
        let mut wrong = Vec::new();
        if s.owner.phase != Phase::Ended {
            wrong.push(format!("the owner is {:?}", s.owner.phase));
        }
        for p in 0..SLOTS as u8 {
            let sl = s.slot(p);
            for g in 1..=sl.generation {
                let c = sl.chunks[usize::from(g) - 1];
                if !matches!(c, Chunks::Committed | Chunks::Discarded) {
                    wrong.push(format!("the chunks of {p}g{g} are {c:?}"));
                }
            }
            if sl.generation > 0 && sl.home != 1 {
                wrong.push(format!("slot {p} holds {} shells", sl.home));
            }
            let settled =
                sl.state == SlotState::Free || (sl.state == SlotState::Dropped && s.abandoned(p));
            if !settled {
                wrong.push(format!(
                    "slot {p} is left g{} {:?}",
                    sl.generation, sl.state
                ));
            }
        }
        (!wrong.is_empty()).then(|| wrong.join("; "))
    }

    fn settled(&self, s: &State) -> bool {
        if !self.terminal(s) {
            return true;
        }
        self.terminals.fetch_add(1, Ordering::Relaxed);
        self.leftovers(s).is_none()
    }

    /// Whether `s` broke a safety property, which ends its behaviour.
    fn broke_safety(&self, s: &State) -> bool {
        s.broken != 0
            || self.lost_wake(s).is_some()
            || self.stale_runner(s).is_some()
            || self.unrooted(s).is_some()
            || !self.chunks_hold(s)
    }
}

impl Model for SlotModel {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State::initial()]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        if !self.broke_safety(s) {
            self.enabled(s, out);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = *last;
        self.step(&mut s, action);
        assert!(
            self.progress(&s) < self.progress(last),
            "{action:?} does not progress from {last:?} to {s:?}"
        );
        let (kind, also) = self.kinds(last, action, &s);
        self.reach(kind);
        if let Some(also) = also {
            self.reach(also);
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_W, |m: &SlotModel, s: &State| m.no_lost_wake(s)),
            Property::always(PROPERTY_A, |_, s: &State| s.broken & BROKE_A == 0),
            Property::always(PROPERTY_G, |m: &SlotModel, s: &State| {
                m.stale_runner(s).is_none()
            }),
            Property::always(PROPERTY_H, |_, s: &State| s.broken & BROKE_H == 0),
            Property::always(PROPERTY_R, |m: &SlotModel, s: &State| {
                m.unrooted(s).is_none()
            }),
            Property::always(PROPERTY_C, |m: &SlotModel, s: &State| m.chunks_hold(s)),
            Property::always(PROPERTY_T, |m: &SlotModel, s: &State| m.settled(s)),
            Property::always(PROPERTY_O, |m: &SlotModel, s: &State| {
                m.orphaned_hold(s).is_none()
            }),
            Property::always(PROPERTY_V, |_, s: &State| s.broken & BROKE_V == 0),
        ]
    }
}

const PROPERTY_W: &str = "(W) no wake is lost";
const PROPERTY_A: &str = "(A) a stale wake completes no other wait";
const PROPERTY_G: &str = "(G) no stale token claims";
const PROPERTY_H: &str = "(H) only a released hold's token claims from Held";
const PROPERTY_R: &str = "(R) every shell is rooted by exactly one party";
const PROPERTY_C: &str = "(C) chunks are decided exactly once, never while open";
const PROPERTY_T: &str = "(T) nothing leaks at the end";
const PROPERTY_O: &str = "(O) no held attempt outlives its owner";
const PROPERTY_V: &str = "(V) an accepted attempt has its result";

// ───────────────────────────────── the kinds of step ─────────────────────────────────

/// Declares [`Kind`] and each kind's words in a trace.
macro_rules! kinds {
    ($($kind:ident => $text:literal,)*) => {
        /// A kind of step, for the coverage check and the traces.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Kind {
            $($kind,)*
        }

        impl Kind {
            const ALL: &'static [Kind] = &[$(Kind::$kind,)*];

            fn text(self) -> &'static str {
                match self {
                    $(Kind::$kind => $text,)*
                }
            }
        }
    };
}

kinds! {
    Issue => "issue: Free → Issued, the shell in, the token offered (C.3)",
    Reissue => "re-issue under the slot's next generation (C.3)",
    ReissueAccepted => "re-issue of a slot its acceptance freed, another slot live (D.5 amended)",
    StaleTokens => "a re-issue makes a queued token stale: dropped on the floor",
    Resolve => "resolution begins at the earliest live slot (C.6)",
    Return => "a frame's return resolves its later slot first, the earlier left live (D.5)",
    Accept => "acceptance: Done → Resolved → Free, the chunks committed (C.5, D.5 amended)",
    Rewind => "rewind: Dropped → Free (C.7)",
    RewindAbandoning => "rewind, a later slot to abandon (C.6, C.7)",
    HelpIssued => "help: the owner claims Issued (C.5, H10 step 5)",
    HelpPreempted => "help: the owner claims Preempted (C.5, H10 step 5)",
    HelpReturns => "the owner's help returns: Running → Done",
    HelpGuard => "the owner's help meets a guard: Running → Dropped",
    HelpPreemptedBack => "the owner's help is preempted: Running → Preempted",
    HelpHolds => "the owner's help reaches a held checkpoint: the hold listed with its entry (F.4)",
    HelpHandBackHeld => "the owner's help hands the shell back: Running → Held, the entry parked",
    HelpHandBackReleased => "the owner's help hands back after an early release: its token offered",
    WaitRunning => "the observation finds Running: the park protocol (C.5)",
    WaitHeld => "the observation finds Held: the park protocol (C.5)",
    SetWaiting => "waiting set (C.5)",
    RereadParks => "the re-read finds it still running: the owner will park (C.5)",
    RereadMovedOn => "the re-read finds it moved on: waiting cleared, no park (C.5)",
    Parks => "the owner parks (C.5)",
    WokenMeanwhile => "woken meanwhile: the park answers WokenMeanwhile (ADR-011 A.1)",
    StaleWake => "a stale wake: the park answers WokenMeanwhile, the owner looks again",
    Cancel => "cancellation: its live slots to abandon (C.8)",
    CancelAtPark => "cancellation at the park: its live slots to abandon (C.8)",
    RequestFirst => "the abandonment stores the drop request first (C.8)",
    AbandonIssued => "abandon of an Issued slot: dropped at once (C.8)",
    AbandonPreempted => "abandon of a Preempted slot: dropped at once (C.8)",
    AbandonDone => "abandon of a Done slot: dropped at once (C.8)",
    AbandonRunning => "abandon leaves a Running slot to its runner (C.8)",
    AbandonHeld => "abandon of a Held slot: dropped at once, its hold's token stale (C.8, F.4)",
    AbandonDropped => "abandon of a slot already Dropped",
    LookAgainDone => "the owner drops an abandoned Done slot itself and frees it (C.7)",
    LookAgainPreempted => "the owner drops an abandoned Preempted slot and frees it (C.7)",
    LookAgainHeld => "the owner drops an abandoned slot handed back Held and frees it (C.7)",
    LookAgainDropped => "the owner frees an abandoned slot its runner dropped (C.7)",
    End => "the process ends",
    EndLeaving => "the process ends, an abandoned attempt left to its runner (C.8)",
    Pop => "a token popped, its slot claimable",
    PopRelease => "a released hold's token popped",
    PopLate => "a token dropped on the floor: its attempt claimed or ended (H10 step 2, F.4)",
    PopHeld => "an ordinary token finds Held: dropped on the floor (F.4)",
    ClaimIssued => "claim: Issued → Running, the shell out (H10 step 2)",
    ClaimPreempted => "re-claim after a preemption: Preempted → Running (H10 step 2)",
    ClaimHeld => "a released hold's token claims Held → Running (F.4)",
    ClaimFails => "the claim's CAS fails: the slot moved on since the pop (H10 step 2)",
    ClaimFailsGeneration => "the claim's CAS fails on another generation: the token dropped",
    Preempt => "preemption: the shell back, Preempted, the token requeued (H10 step 3)",
    Hold => "hold: the arrival held, the hold listed with its entry, the shell still out (F.4)",
    HandBack => "hand-back: Running → Held, the token retired, the second look next (F.4)",
    HoldLookParks => "the second look finds no drop request: the hold's entry parked (F.4)",
    HoldLookReleased => "the second look after an early release: the hold's token offered (F.4)",
    HoldLookDrops => "the second look finds the drop request: Held → Dropped, discarded (C.8)",
    HoldLookLoses => "the second look finds the request, the owner's CAS was first (C.8)",
    ReleaseHold => "a parked hold released: the hold's token offered (F.4)",
    ReleaseEarly => "a hold released before its hand-back: remembered for the hand-back (F.4)",
    Guard => "guard: the chunks discarded, the shell back, Running → Dropped (C.4)",
    Poll => "the drop request seen at a safepoint: dropped (H10 step 6)",
    Returns => "the attempt returns, the first re-check finds no drop request",
    FirstRecheckDrops => "the first re-check finds the drop request: dropped instead",
    Publish => "completion published: the shell back, Running → Done (H10 step 4)",
    NoWake => "waiting not set: no wake",
    WakeParked => "the helper wakes the parked owner (C.5)",
    WakeRemembered => "the wake finds the owner running: remembered for its park",
    WakeEnded => "the wake finds the owner's process ended",
    SecondRecheckDrops => "second re-check: the request raced the completion, Done → Dropped",
    SecondRecheckLoses => "second re-check: the request found, the owner's CAS was first",
    SecondRecheckReissued => "second re-check: its slot accepted, freed and issued again, no CAS",
    SecondRecheckNothing => "the second re-check finds no drop request",
    LookClears => "the look's effects: cause, result and shell, while the slot waits (H10 step 4)",
    LookDiscards => "the look discards its chunks, its slot still dropped (H10 step 7)",
    LookDiscardsLate => "the look discards its chunks, its slot freed meanwhile (H10 step 7)",
    // Only with a seeded defect switched on (`DEFECT_KINDS`).
    PopStale => "a stale token dropped on the floor: another generation (H10 step 2)",
    ClaimHeldOrdinary => "an ordinary token claims Held",
    AbandonFreesRunning => "abandon frees a Running slot",
    WakeLost => "the wake finds the owner running and is lost",
    ReadWaitingEarly => "waiting read before the publication",
    ReadFindsRunner => "the abandonment's read finds a runner: the drop request next",
    RequestAfterRead => "the drop request stored after the read found a runner",
    ReleaseOrdinary => "a parked hold released with an ordinary token",
    ReleaseLost => "a hold released before its hand-back: the release is lost",
    AbandonLeavesHeld => "abandon leaves a Held slot to its hold's token",
    HandBackParksAtOnce => "the hand-back parks the hold's entry without a second look",
    LookDropsAnother => "a second look drops its slot's next attempt, another generation",
    LookClearsAnother => "a look's effects reach its slot's next attempt, another generation",
    LookClearsFreed => "a look's effects reach a slot that was freed",
}

/// The kinds of step only a seeded defect takes: the configurations without defects must not
/// reach them, and must reach every other.
const DEFECT_KINDS: &[Kind] = &[
    Kind::PopStale,
    Kind::ClaimHeldOrdinary,
    Kind::AbandonFreesRunning,
    Kind::WakeLost,
    Kind::ReadWaitingEarly,
    Kind::ReadFindsRunner,
    Kind::RequestAfterRead,
    Kind::ReleaseOrdinary,
    Kind::ReleaseLost,
    Kind::AbandonLeavesHeld,
    Kind::HandBackParksAtOnce,
    Kind::LookDropsAnother,
    Kind::LookClearsAnother,
    Kind::LookClearsFreed,
];

impl SlotModel {
    /// The kind of the step `b → a → t`, and the kind of what it did besides.
    fn kinds(&self, b: &State, a: Action, t: &State) -> (Kind, Option<Kind>) {
        let helper = |h: u8| (b.helpers[usize::from(h)], t.helpers[usize::from(h)]);
        let kind = match a {
            Action::Issue(p) if b.slot(p).generation == 0 => Kind::Issue,
            Action::Issue(p) if b.chunks(b.current(p)) == Chunks::Committed && b.pending(1 - p) => {
                Kind::ReissueAccepted
            }
            Action::Issue(_) => Kind::Reissue,
            Action::Resolve => Kind::Resolve,
            Action::Return => Kind::Return,
            Action::Observe(p) => match b.slot(p).state {
                SlotState::Done => Kind::Accept,
                SlotState::Dropped if matches!(t.owner.phase, Phase::Abandon { .. }) => {
                    Kind::RewindAbandoning
                }
                SlotState::Dropped => Kind::Rewind,
                SlotState::Issued => Kind::HelpIssued,
                SlotState::Preempted => Kind::HelpPreempted,
                SlotState::Running => Kind::WaitRunning,
                SlotState::Held => Kind::WaitHeld,
                SlotState::Free | SlotState::Resolved => unreachable!("an observed slot is live"),
            },
            Action::HelpReturns(_) => Kind::HelpReturns,
            Action::HelpGuard(_) => Kind::HelpGuard,
            Action::HelpPreempted(_) => Kind::HelpPreemptedBack,
            Action::HelpHolds(_) => Kind::HelpHolds,
            Action::HelpHandBack(p) if b.early & b.current(p).bit() != 0 => {
                Kind::HelpHandBackReleased
            }
            Action::HelpHandBack(_) => Kind::HelpHandBackHeld,
            Action::SetWaiting(_) => Kind::SetWaiting,
            Action::Reread(_) if matches!(t.owner.phase, Phase::Park(_)) => Kind::RereadParks,
            Action::Reread(_) => Kind::RereadMovedOn,
            Action::Park(p) if b.owner.wake_pending => {
                if matches!(b.slot(p).state, SlotState::Running | SlotState::Held) {
                    Kind::StaleWake
                } else {
                    Kind::WokenMeanwhile
                }
            }
            Action::Park(_) => Kind::Parks,
            Action::Cancel if matches!(b.owner.phase, Phase::Parked(_)) => Kind::CancelAtPark,
            Action::Cancel => Kind::Cancel,
            Action::Abandon(q) => {
                let Phase::Abandon { second, .. } = b.owner.phase else {
                    unreachable!("the owner abandons a slot");
                };
                let request_first = !self.has(Defect::RequestAfterRead);
                if request_first && !second {
                    Kind::RequestFirst
                } else if !request_first && second {
                    Kind::RequestAfterRead
                } else if matches!(t.owner.phase, Phase::Abandon { slot, second: true, .. }
                    if slot == q)
                {
                    Kind::ReadFindsRunner
                } else {
                    match b.slot(q).state {
                        SlotState::Issued => Kind::AbandonIssued,
                        SlotState::Preempted => Kind::AbandonPreempted,
                        SlotState::Done => Kind::AbandonDone,
                        SlotState::Running if t.slot(q).state == SlotState::Free => {
                            Kind::AbandonFreesRunning
                        }
                        SlotState::Running => Kind::AbandonRunning,
                        SlotState::Held if t.slot(q).state == SlotState::Dropped => {
                            Kind::AbandonHeld
                        }
                        SlotState::Held => Kind::AbandonLeavesHeld,
                        _ => Kind::AbandonDropped,
                    }
                }
            }
            Action::LookAgain(p) => match b.slot(p).state {
                SlotState::Done => Kind::LookAgainDone,
                SlotState::Preempted => Kind::LookAgainPreempted,
                SlotState::Held => Kind::LookAgainHeld,
                _ => Kind::LookAgainDropped,
            },
            Action::End
                if (0..SLOTS as u8)
                    .any(|p| b.abandoned(p) && b.slot(p).state != SlotState::Dropped) =>
            {
                Kind::EndLeaving
            }
            Action::End => Kind::End,
            Action::Pop(h, token) => {
                let sl = b.slot(token.attempt.slot);
                if matches!(helper(h).1, Helper::Popped(_)) {
                    if token.release {
                        Kind::PopRelease
                    } else {
                        Kind::Pop
                    }
                } else if sl.generation != token.attempt.generation && token.release {
                    // A released hold's token whose attempt was dropped and its slot re-issued
                    // (slice WS-L1.2): its attempt ended, as a late token's did.
                    Kind::PopLate
                } else if sl.generation != token.attempt.generation {
                    Kind::PopStale
                } else if sl.state == SlotState::Held {
                    Kind::PopHeld
                } else {
                    Kind::PopLate
                }
            }
            Action::Claim(h) => {
                let (Helper::Popped(token), after) = helper(h) else {
                    unreachable!("H{h} popped a token");
                };
                let sl = b.slot(token.attempt.slot);
                if after == Helper::Idle {
                    if sl.generation != token.attempt.generation {
                        Kind::ClaimFailsGeneration
                    } else {
                        Kind::ClaimFails
                    }
                } else {
                    match sl.state {
                        SlotState::Issued => Kind::ClaimIssued,
                        SlotState::Preempted => Kind::ClaimPreempted,
                        SlotState::Held if token.release => Kind::ClaimHeld,
                        SlotState::Held => Kind::ClaimHeldOrdinary,
                        _ => unreachable!("a claim takes a claimable slot"),
                    }
                }
            }
            Action::Preempt(_) => Kind::Preempt,
            Action::Hold(_) => Kind::Hold,
            Action::HandBack(_) if self.has(Defect::NoHoldLook) => Kind::HandBackParksAtOnce,
            Action::HandBack(_) => Kind::HandBack,
            Action::HoldLook(h) => {
                let Helper::Looking(held) = helper(h).0 else {
                    unreachable!("H{h} handed a held attempt back");
                };
                let (before, after) = (b.slot(held.slot), t.slot(held.slot));
                if before.generation != held.generation && before.state != after.state {
                    Kind::LookDropsAnother
                } else if before.state == SlotState::Held && after.state == SlotState::Dropped {
                    Kind::HoldLookDrops
                } else if before.generation != held.generation || before.state != SlotState::Held {
                    Kind::HoldLookLoses
                } else if b.early & held.bit() != 0 {
                    Kind::HoldLookReleased
                } else {
                    Kind::HoldLookParks
                }
            }
            Action::Guard(_) => Kind::Guard,
            Action::Poll(_) => Kind::Poll,
            Action::Complete(h) => match helper(h).1 {
                Helper::Waking { .. } => Kind::FirstRecheckDrops,
                _ => Kind::Returns,
            },
            Action::ReadWaitingEarly(_) => Kind::ReadWaitingEarly,
            Action::Publish(_) => Kind::Publish,
            Action::Wake(h) => {
                let Helper::Waking {
                    attempt, decided, ..
                } = helper(h).0
                else {
                    unreachable!("H{h} published");
                };
                if !(decided || b.slot(attempt.slot).waiting) {
                    Kind::NoWake
                } else {
                    match b.owner.phase {
                        Phase::Parked(_) => Kind::WakeParked,
                        Phase::Ended => Kind::WakeEnded,
                        _ if self.has(Defect::WakeForgotten) => Kind::WakeLost,
                        _ => Kind::WakeRemembered,
                    }
                }
            }
            Action::Recheck(h) => {
                let Helper::Rechecking(attempt) = helper(h).0 else {
                    unreachable!("H{h} published a completion");
                };
                let (before, after) = (b.slot(attempt.slot), t.slot(attempt.slot));
                if before.generation != attempt.generation && before.state != after.state {
                    Kind::LookDropsAnother
                } else if before.state == SlotState::Done && after.state == SlotState::Dropped {
                    Kind::SecondRecheckDrops
                } else if before.generation != attempt.generation {
                    Kind::SecondRecheckReissued
                } else if before.cause == Cause::Cancelled {
                    Kind::SecondRecheckLoses
                } else {
                    Kind::SecondRecheckNothing
                }
            }
            Action::LookClears(h) => {
                let Helper::Clearing { attempt, .. } = helper(h).0 else {
                    unreachable!("H{h}'s look dropped its attempt");
                };
                let before = b.slot(attempt.slot);
                if before.generation != attempt.generation {
                    Kind::LookClearsAnother
                } else if before.state != SlotState::Dropped {
                    Kind::LookClearsFreed
                } else {
                    Kind::LookClears
                }
            }
            Action::LookDiscards(h) => {
                let Helper::Discarding { attempt, .. } = helper(h).0 else {
                    unreachable!("H{h}'s look cleared what it dropped");
                };
                let before = b.slot(attempt.slot);
                if before.generation == attempt.generation && before.state == SlotState::Dropped {
                    Kind::LookDiscards
                } else {
                    Kind::LookDiscardsLate
                }
            }
            Action::ReleaseHold(held) if b.parked & held.bit() != 0 => {
                if self.has(Defect::ReleaseWithoutHoldToken) {
                    Kind::ReleaseOrdinary
                } else {
                    Kind::ReleaseHold
                }
            }
            Action::ReleaseHold(_) if self.has(Defect::ReleaseLostBeforeHandBack) => {
                Kind::ReleaseLost
            }
            Action::ReleaseHold(_) => Kind::ReleaseEarly,
        };
        let stale = matches!(a, Action::Issue(_))
            && t.queue.iter().sum::<u8>() <= b.queue.iter().sum::<u8>();
        (kind, stale.then_some(Kind::StaleTokens))
    }
}

// ───────────────────────────────── narration ─────────────────────────────────

impl fmt::Debug for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.generation == 0 {
            return write!(f, "never issued");
        }
        write!(f, "g{} {:?}", self.generation, self.state)?;
        if self.waiting {
            write!(f, " waiting")?;
        }
        if self.cause != Cause::None {
            write!(f, " cause {:?}", self.cause)?;
        }
        if self.result {
            write!(f, " result")?;
        }
        write!(f, ", {} shell(s) in the slot, chunks", self.home)?;
        for g in 1..=self.generation {
            write!(f, " g{g} {:?}", self.chunks[usize::from(g) - 1])?;
        }
        Ok(())
    }
}

impl fmt::Debug for Helper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Helper::Idle => write!(f, "idle"),
            Helper::Popped(t) => write!(f, "popped {t:?}"),
            Helper::Running(a) => write!(f, "runs {a:?}"),
            Helper::Holding(a) => write!(f, "holds {a:?}, to hand it back"),
            Helper::Completing(a, None) => write!(f, "returned from {a:?}"),
            Helper::Completing(a, Some(w)) => write!(f, "returned from {a:?}, read waiting {w}"),
            Helper::Waking {
                attempt,
                decided: true,
                ..
            } => write!(f, "published {attempt:?}, to wake the owner"),
            Helper::Waking { attempt, .. } => write!(f, "published {attempt:?}, to read waiting"),
            Helper::Rechecking(a) => write!(f, "to re-check {a:?}'s drop request"),
            Helper::Looking(a) => write!(f, "handed {a:?} back held, to look at its drop request"),
            Helper::Clearing { attempt, .. } => write!(f, "dropped {attempt:?}, to clear its slot"),
            Helper::Discarding { attempt, .. } => {
                write!(f, "dropped {attempt:?}, to discard its chunks")
            }
        }
    }
}

impl fmt::Debug for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.phase)?;
        if self.wake_pending {
            write!(f, ", a wake pending")?;
        }
        let abandoned: Vec<usize> = (0..SLOTS).filter(|&p| self.abandoned[p]).collect();
        if !abandoned.is_empty() {
            write!(f, ", abandoned {abandoned:?}")?;
        }
        if self.abandoning != 0 {
            write!(f, ", to abandon {:#b}", self.abandoning)?;
        }
        Ok(())
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "owner {:?}", self.owner)?;
        for p in 0..SLOTS as u8 {
            write!(f, "; slot {p} {:?}", self.slot(p))?;
        }
        for (h, helper) in self.helpers.iter().enumerate() {
            write!(f, "; H{h} {helper:?}")?;
        }
        let tokens = token_list(self);
        if !tokens.is_empty() {
            write!(f, "; tokens {}", tokens.join(", "))?;
        }
        if self.holds != 0 {
            write!(f, "; holds {:#b}", self.holds)?;
        }
        if self.parked != 0 {
            write!(f, ", parked {:#b}", self.parked)?;
        }
        if self.early != 0 {
            write!(f, "; released before their hand-back {:#b}", self.early)?;
        }
        Ok(())
    }
}

fn token_list(s: &State) -> Vec<String> {
    (0..TOKENS)
        .flat_map(|k| (0..s.queue[k]).map(move |_| format!("{:?}", Token::at(k))))
        .collect()
}

impl SlotModel {
    /// One step of a trace: its kinds, then what it changed.
    fn describe(&self, b: &State, a: Action, t: &State) -> String {
        let (kind, also) = self.kinds(b, a, t);
        let mut parts: Vec<String> = vec![kind.text().to_string()];
        parts.extend(also.map(|k| k.text().to_string()));
        if b.owner != t.owner {
            parts.push(format!("owner {:?} → {:?}", b.owner, t.owner));
        }
        for p in 0..SLOTS as u8 {
            if b.slot(p) != t.slot(p) {
                parts.push(format!("slot {p} {:?} → {:?}", b.slot(p), t.slot(p)));
            }
        }
        for h in 0..HELPERS {
            if b.helpers[h] != t.helpers[h] {
                parts.push(format!("H{h} {:?} → {:?}", b.helpers[h], t.helpers[h]));
            }
        }
        if b.queue != t.queue {
            parts.push(format!("tokens [{}]", token_list(t).join(", ")));
        }
        for (bit, property) in [
            (BROKE_A, PROPERTY_A),
            (BROKE_H, PROPERTY_H),
            (BROKE_C, PROPERTY_C),
            (BROKE_V, PROPERTY_V),
        ] {
            if t.broken & bit != 0 && b.broken & bit == 0 {
                parts.push(format!("breaks {property}"));
            }
        }
        parts.join("; ")
    }

    /// Why `s` breaks `property`.
    fn why(&self, s: &State, property: &str) -> String {
        match property {
            PROPERTY_W => match self.lost_wake(s) {
                Some(p) => format!(
                    "the owner sleeps on slot {p}, which is {:?}, and no helper is to wake it",
                    s.slot(p).state
                ),
                None => "the owner is parked and only a cancellation could move it".into(),
            },
            PROPERTY_A => "the owner proceeded past a slot neither Done nor Dropped".into(),
            PROPERTY_G => self.stale_runner(s).unwrap_or_default(),
            PROPERTY_H => "an ordinary token claimed a Held slot".into(),
            PROPERTY_V => "the owner accepted a Done slot whose result was cleared".into(),
            PROPERTY_R => self.unrooted(s).unwrap_or_default(),
            PROPERTY_C => {
                "chunks decided twice, while open, or not before their slot's free".into()
            }
            PROPERTY_T => self.leftovers(s).unwrap_or_default(),
            PROPERTY_O => self.orphaned_hold(s).unwrap_or_default(),
            _ => format!("{property}?"),
        }
    }
}

/// A trace: the configuration, then each step, then the state it ends in.
fn narrate(model: &SlotModel, steps: &[(State, Action, State)]) -> String {
    let mut out = format!("  {}\n", model.bound);
    for (k, (b, a, t)) in steps.iter().enumerate() {
        out.push_str(&format!(
            "  {:>2}. {:?} — {}\n",
            k + 1,
            a,
            model.describe(b, *a, t)
        ));
    }
    if let Some((_, _, last)) = steps.last() {
        out.push_str(&format!("  and then: {last:?}\n"));
    }
    out
}

fn path_steps(path: Path<State, Action>) -> Vec<(State, Action, State)> {
    let pairs = path.into_vec();
    pairs
        .windows(2)
        .map(|w| (w[0].0, w[0].1.expect("a step has an action"), w[1].0))
        .collect()
}

// ───────────────────────────────── running the checks ─────────────────────────────────

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

/// What one check of a configuration found.
struct Report {
    unique: usize,
    generated: usize,
    depth: usize,
    terminal: usize,
    reached: Vec<Kind>,
    time: Duration,
    failures: Vec<String>,
}

/// Every property over every reachable state, by stateright's breadth-first search.
fn check(bound: Bound, defects: Defects, threads: usize) -> Report {
    let started = Instant::now();
    let checker = SlotModel::new(bound, defects)
        .checker()
        .threads(threads)
        .spawn_bfs()
        .join();
    let time = started.elapsed();
    assert!(checker.is_done(), "the search ran to its end");
    let model = checker.model();
    let mut failures = Vec::new();
    for (property, path) in checker.discoveries() {
        let steps = path_steps(path);
        let last = steps.last().map_or_else(State::initial, |step| step.2);
        failures.push(format!(
            "{property} — {}\n{}",
            model.why(&last, property),
            narrate(model, &steps)
        ));
    }
    Report {
        unique: checker.unique_state_count(),
        generated: checker.state_count(),
        depth: checker.max_depth(),
        terminal: model.terminals.load(Ordering::Relaxed),
        reached: Kind::ALL
            .iter()
            .copied()
            .filter(|&k| model.was_reached(k))
            .collect(),
        time,
        failures,
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} states ({} generated, depth {}), {} terminal, {} of {} kinds of step; {:.2} s",
            self.unique,
            self.generated,
            self.depth,
            self.terminal,
            self.reached.len(),
            Kind::ALL.len(),
            self.time.as_secs_f64()
        )
    }
}

/// The protocol holds, and the search reached every kind of step but the defects' own.
fn assert_holds(report: &Report, what: &str) {
    assert!(
        report.failures.is_empty(),
        "H10 as recorded breaks a property {what} — a design finding:\n{}",
        report.failures.join("\n")
    );
    let missing: Vec<Kind> = Kind::ALL
        .iter()
        .copied()
        .filter(|k| !DEFECT_KINDS.contains(k) && !report.reached.contains(k))
        .collect();
    assert!(
        missing.is_empty(),
        "{what} never reaches {:?}",
        missing.iter().map(|k| k.text()).collect::<Vec<_>>()
    );
    let defective: Vec<&Kind> = DEFECT_KINDS
        .iter()
        .filter(|k| report.reached.contains(k))
        .collect();
    assert!(
        defective.is_empty(),
        "{what} reaches a seeded defect's own step: {defective:?}"
    );
}

#[test]
fn the_slot_protocol_holds_in_the_bounded_configuration() {
    let report = check(BOUNDED, Defects::NONE, threads());
    eprintln!("level0_model, {BOUNDED}: {report}");
    assert_holds(&report, "in the bounded configuration");
}

#[test]
#[ignore = "the full bound: cargo test --release --test level0_model -- --include-ignored"]
fn the_slot_protocol_holds_at_its_full_bound() {
    let report = check(FULL, Defects::NONE, threads());
    eprintln!("level0_model, {FULL}: {report}");
    assert_holds(&report, "at the full bound");
}

/// A seeded defect and the property its counterexample must break.
struct Seeded {
    defect: Defect,
    breaks: &'static str,
}

const SEEDED: &[Seeded] = &[
    Seeded {
        defect: Defect::ParkWithoutReread,
        breaks: PROPERTY_W,
    },
    Seeded {
        defect: Defect::TokenWithoutGeneration,
        breaks: PROPERTY_G,
    },
    Seeded {
        defect: Defect::HelperReadsWaitingFirst,
        breaks: PROPERTY_W,
    },
    Seeded {
        defect: Defect::OwnerFreesRunning,
        breaks: PROPERTY_R,
    },
    Seeded {
        defect: Defect::NoSecondRecheck,
        breaks: PROPERTY_T,
    },
    Seeded {
        defect: Defect::HeldClaimableByAnyToken,
        breaks: PROPERTY_H,
    },
    // The model's own.
    Seeded {
        defect: Defect::WakeTakenAsOutcome,
        breaks: PROPERTY_A,
    },
    Seeded {
        defect: Defect::WakeForgotten,
        breaks: PROPERTY_W,
    },
    // The check's finding: the abandonment's order reversed.
    Seeded {
        defect: Defect::RequestAfterRead,
        breaks: PROPERTY_T,
    },
    // Slice WS-L1.2's holds (F.4): a release without the hold's token, and one lost before the
    // hand-back.
    Seeded {
        defect: Defect::ReleaseWithoutHoldToken,
        breaks: PROPERTY_W,
    },
    Seeded {
        defect: Defect::ReleaseLostBeforeHandBack,
        breaks: PROPERTY_W,
    },
    // Slice WS-L1.2's finding under GC stress: a held attempt that outlives its owner.
    Seeded {
        defect: Defect::AbandonLeavesHeld,
        breaks: PROPERTY_O,
    },
    Seeded {
        defect: Defect::NoHoldLook,
        breaks: PROPERTY_O,
    },
    // Slice WS-L1.5's amended D.5: a slot freed at its acceptance is issued again while the
    // helper that published its outcome has still to take its second look.
    Seeded {
        defect: Defect::SecondLookAtCurrentGeneration,
        breaks: PROPERTY_T,
    },
    // 0.11's release gate: the look's effects after the owner freed the slot and issued it again.
    Seeded {
        defect: Defect::LookClearsAfterTheFree,
        breaks: PROPERTY_V,
    },
];

/// Searches the bounded configuration with the seeded defect switched on for a counterexample to
/// its property, and narrates it.
fn find(seeded: &Seeded) -> Result<String, String> {
    let property = seeded.breaks;
    let checker = SlotModel::new(BOUNDED, Defects::NONE.with(seeded.defect))
        .checker()
        .finish_when(HasDiscoveries::AnyOf(BTreeSet::from([property])))
        .spawn_bfs()
        .join();
    match checker.discovery(property) {
        Some(path) => {
            let steps = path_steps(path);
            let last = steps.last().map_or_else(State::initial, |step| step.2);
            Ok(format!(
                "  {}\n{}",
                checker.model().why(&last, property),
                narrate(checker.model(), &steps)
            ))
        }
        None => Err(format!(
            "not found; found instead {:?}",
            checker.discoveries().keys().collect::<Vec<_>>()
        )),
    }
}

#[test]
fn every_seeded_defect_is_found() {
    let results: Vec<Result<String, String>> = std::thread::scope(|scope| {
        let searches: Vec<_> = SEEDED
            .iter()
            .map(|seeded| scope.spawn(move || find(seeded)))
            .collect();
        searches
            .into_iter()
            .map(|search| search.join().expect("a search ends"))
            .collect()
    });
    let mut missed = Vec::new();
    for (seeded, result) in SEEDED.iter().zip(results) {
        match result {
            Ok(trace) => eprintln!(
                "seeded {:?} breaks {}:\n{trace}",
                seeded.defect, seeded.breaks
            ),
            Err(why) => missed.push(format!("{:?} ({}): {why}", seeded.defect, seeded.breaks)),
        }
    }
    assert!(
        missed.is_empty(),
        "seeded defects not found:\n{}",
        missed.join("\n")
    );
}
