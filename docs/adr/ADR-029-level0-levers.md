# ADR-029: The Level 0 levers' round — the bound study and its stop rule; what would open the corpus's loops and collections to Level 0; heap-slot deferred references with block-value candidates and a sliding window; owned and borrowed reads under validation; adaptive precision and cluster-aware helpers; the form and the flag, the idle costs, the oracle, the keep rules and the hand-overs

Status: Proposed (2026-11-10); defaults apply until the owner decides. Written as the design round
of the Level 0 levers' round by the owner's decision D78 ("the first of the rounds ADR-028 places
after 0.3.0", 2026-11-10); this round is to ManyTalk 0.3 what ADR-027 was to 0.2.1 and ADR-028 to
0.2.2. Documents only, no code changed. Level 0 stays a flagged experiment (decision D3; ADR-006
"Level 0 staging"; the battle plan's M9): nothing here changes the reference language's behaviour
with the flag off, and the flag-off rows and D39's checks must hold. In one sentence: **what would
open the corpus's loops and collections to Level 0, whether that pays, and if so how much of it to
build**. This record decides how the question is answered first (a measuring slice, its numbers and
its stop rule, A), what the honest expectation is (B), how the levers would be built if the numbers
ask for them (C, D, E), and the form, the idle costs, the invariance, the oracle, the keep rules,
the hand-overs, the streams, the release, the machines and the documents (F to O). It leaves Level 0
inside transactions, the platform round and M10 where ADR-028 left them. Date: 2026-11-10. Spec:
§3.4.1; §4.15.5, §4.15.6, §4.16 (§4.16.7); §16.7.2–16.7.7, §16.7.14; §21.1–21.6; §22; §23 entirely,
§23.3–23.5 above all; §24 entirely (§24.6); §25 entirely; §26 entirely; §27.4, §27.5; §28.1, §28.3;
§30; §34.2; §34.3's stage-8 bullets; §34.4; §35 items 18–20, 29; §36; Companion §2.2, §5.6; ADR-001
to ADR-028 with their amendments; roadmap decisions D1–D78.

## Context

**The state of main (020b87b7, 2026-11-10), verified.** ManyTalk 0.3.0 is released (tag `v0.3.0`;
the macOS arm64 and Windows x86_64 archives; D77); `Cargo.toml`'s workspace version is `0.3.0`;
image format 1, bytecode 2 and runtime layout 10; ADR-001 to ADR-028 accepted with their amendments.
`conformance/matrix.toml` holds 311 rows: 300 `passing`, 10 `withdrawn` and stage 9's `F-34.3-199`
`missing`; `tools/spec_matrix.py --check` answers "311 requirements consistent". Both Level 0 forms
are off by default. `--level0` (`restricted`) runs a send whose static candidacy summary admits it
on a helper as a speculative attempt, its result a deferred reference on the issuing frame's stack;
`--level0=broad` (ADR-028) runs the continuation on as a chain of at most eight segments
(`LEVEL0_SLOTS`, `crates/mt-process/src/level0.rs:64`), owned stores logged in place, shared writes
buffered, validated whole and released segment by segment. `--level0=wide` is a usage error that
tests pin (`crates/manytalk/tests/statement.rs:106`, `crates/manytalk/src/cli.rs:1622`).

**What it gains and does not.** On 0.3.0's candidate, on 15 workers (`RESULTS.md`, "ManyTalk 0.3:
the go/no-go rows on the release candidate", WS-P6.3): `broad` 3.05× for four and 4.84× for eight
independent 100 µs sends separated by stores, `restricted` about 1.0× on that shape. On loops and
collections nothing: G.1's `collect` row, `(1 to: 1000) collect: [ :x | bench body: x ]` with 100 µs
bodies, read 0.99× and 1.00× ("`collect:`", RESULTS.md: 2 030 candidates, 56 attempts, 1 964
suppressed). The corpus's own tests run 1.08× and 1.09× longer under `broad`, 1.07× and 1.09× under
`restricted`, the soak's selection 1.44× and 1.32× ("`corpus`: the corpus's own work under the
flag", WS-P6.2's section); the composed pass counts 36 964 candidates, 13 463 attempts and 2 616
drops under `broad`. C9.1's review found the corpus's long pure work to be a chain — the compiler's
parse, generation and verification, each step consuming the last —, a loop over owned collections,
or already explicitly parallel, and it found no method issuing several independent pure sends of 100
µs (ADR-022's notes of C9.1, F10 and "Target 1").

**Why `collect:` gains nothing, in the code.** Verified at the source, the causes are eight, and
heap slots (M row 1a) are one of them:

1. A block frame's return resolves its live slots (`crates/mt-interp/src/exec.rs:1017–1037`,
   `has_live_issuer_from`; ADR-022 D.5): `collect:`'s block issues `bench body: x` and returns the
   deferred reference at once, so the attempt resolves at zero overlap — the row above.
2. `aBlock value: x` is a send resolved to a primitive, `blockValue`, and only a send resolved to a
   compiled method's body is a candidate (`crates/mt-interp/src/send.rs`, `resolved ==
   Resolved::Body`).
3. A deferred operand of a send is observed before the lookup (`exec.rs`, `level0_operands` at
   `Send`; ADR-022 D.3), so `result at: i put: x` resolves `x` — and `Array >> at:put:` is a
   compiled method that sends `basicAt:put:` (`corpus/Kernel-Collections/Array.class.st:22`), so it
   would be observed once more even if the first send let it through.
4. A heap store of a deferred reference resolves (`exec.rs`, `chain_store`; ADR-028 H.1).
5. A full table runs the next candidate send inline (`level0_consider`, `table.free_slot()?`;
   ADR-022 C.2): the chain has eight segments, and in a `collect:` of a thousand elements the first
   eight are all that could overlap.
6. A callee cannot read owned storage (ADR-022 B.2; the guard), so a `collect:` over owned objects
   drops at each element's first slot read.
7. An operand an unreleased segment allocated never reaches an attempt (`level0_chain_admits`,
   `crates/mt-interp/src/level0_chain.rs:190`).
8. `CreateBlock` and every non-inlined block literal end the chain (ADR-028 C.1, I.1 row 11, L.2).

So a design that only adds a holder for heap slots does not open `collect:`. What opens it is the
first five together; the sixth and seventh are the owned reads (G.4), the eighth a lever of its own
(E.3). The corpus's `collect:` itself, `SequenceableCollection >> collect:`
(`corpus/Kernel-Collections/SequenceableCollection.class.st:95`), allocates its result with `species
new:` before its loop and stores into it from the loop's frame, inlined: the shape is already
straight-line code once a block's value can stay in that frame.

**The hand-overs** (verified at their sources, decided one by one in K): ADR-028 M rows 1a, 1c, 1f
and 1h, with G.4 and C.3; D75 item 2; ADR-028 "Verification at the release"'s follow-ups; D76 item
4; the notes of WS-P6.2, P6.3 and P6.4; and the rows that stay deferred (1d, 2, 3b, 4a to 4c, M10).

**Vocabulary.** ADR-022 A.5 and ADR-028's stand: `level0` in every flag, field, selector, checkpoint
and diagnostic. The new words: **holder** (a heap slot that holds a deferred reference, and the
record of it), the **window** (the live slots of a chain that overlap, at most `LEVEL0_SLOTS`), an
**advance** (a partial resolution that releases a chain's prefix to free a slot), a **soft guard**
(the bound study's name for a guard that records and does not end the attempt; a word of the
measuring build alone), the **lever** (a separately built, separately kept change; ADR-026's word).

## Decision

### A. The evidence first: the bound study (slice WS-P7.1; §34.4)

**A.1 What it is and why it comes first.** The largest lever is size L, the corpus today loses 8 to
9 % under the flag, and "no conformance requirement promises that Level 0 improves performance"
(§34.4). Before any of it is built a measurement says what each lever could give at best. It is a
**limit study on the reference executor**: the program's execution is fixed, sequential and the
reference execution's; the instrument asks, of that one execution, how far each continuation could
have run ahead of each send under the rules each lever would allow. Its numbers are step counts, so
they are deterministic and independent of the machine; it needs no quiet machine, no hold and no
measuring lock (A.7). Its calibration rows reuse numbers `RESULTS.md` already has.

**A.2 The instrument: the cargo feature `level0-bound`**, never shipped, as `level0-stats` and
`level0-trace` are not: every statement is `#[cfg(feature = "level0-bound")]`, `scripts/check.sh`
lints the feature (clippy over `mt-interp` and `manytalk` with it, the shape of the `level0-stats`
line), and the default build's `__TEXT,__text` is byte for byte the same (C9.1's check). Under
`manytalk test` or `manytalk run` with `--reference` and `--level0=broad` (or `--level0`, the
calibration scenario) and `MANYTALK_LEVEL0_BOUND=FILE`, `MANYTALK_LEVEL0_BOUND_SCENARIO=NAME` (a
name of A.3), it changes four things, each off the default path:

1. **Eager issue.** At its issue, every attempt is run to completion by the owner, before the
   continuation's next instruction — the helping path of ADR-022 H.1, taken at the issue instead of
   at the observation (`Executor::run_level0_attempt` from `level0_issue`), so no attempt ever
   overlaps anything physically. The whole run is therefore in the reference order: the callee's
   steps first, then the continuation's. Its outcomes must equal the oracle's, and
   `tools/level0_diff.py results` checks that over the study's runs: a difference voids the run.
2. **No predictor.** `level0_consider`'s predictor is replaced by "yes"; every send the static
   summary and the operand rules admit is issued. The bound is what an oracle predictor could reach.
3. **The scenario's soft rules** (A.3). A *soft guard* — a read of owned or lent storage in a shell
   — does not drop the attempt: it reads the datum, which is sound because the run is sequential,
   and sets a bit in the attempt's record. A *soft barrier* — a heap store of a deferred reference,
   a return with a live slot, `CreateBlock`, a full table — does not resolve what the scenario
   allows it not to, in the way each scenario's row says. Every other guard and barrier stays what
   it is, a hard guard dropping the attempt (its steps recorded as wasted) and a hard barrier
   resolving.
4. **The virtual clock.** Per process, one integer `c`, advanced by the continuation's own steps
   (`Process.steps`: 1 per bytecode or native transition, exact under the reference executor;
   ADR-022's notes of C9.1). The attempt's duration `D` is its shell's steps from issue to `Done`.

   - At an issue: `start = max(c + h, W.next_free())`, `done = start + D·σ`, the slot's `ready` is
     `done`, and `c += i` (the issue's own cost). `W` is the helpers' list (14 helpers on 15 workers
     in the achievable bound B1, unbounded in the ceiling B0; a greedy list schedule). `h`, `i`, `a`
     and `σ` are the cost model of A.5.
   - At a resolution of a slot: `c = max(c, ready) + a`. What resolves is what the real mechanism
     would resolve: the deferred reference's first observation or barrier (the existing paths of
     `Level0Chain`), an advance (C.6), or the frame's return (unless the scenario relaxes it).
   - A process's `T` is its final `c`, a program's `ΣT` the sum over its processes (the reference
     executor runs them one after another, so the same sum stands for every scenario and the
     flag-off run).
   - **The speed-up bound of scenario *s* on program *p*** is `B(s, p) = W₀ / ΣT` where `W₀` is the
     program's reference steps under the flag off (`Process.steps` summed over every process).

   A hard-guarded attempt's steps count nothing on the clock (an oracle would not have issued it);
   they are reported as "wasted under today's predictor" (A.5). A hard-guarded attempt re-executes
   inline, as the real mechanism does.

**A.3 The scenarios.** Each is one run per program, in the feature build. A scenario's soft rules
are exactly the admissions the corresponding lever would make; `heap` is a simulation of C's rules,
not their code (its soft holders are A.2's side table, C.7's list is not built by this slice).

| Name | Adds to `broad` (ADR-028) | The lever it bounds |
|---|---|---|
| `restricted` | the flag `--level0`: a store is a barrier (calibration only) | calibration, ADR-022's form |
| `broad` | nothing | calibration and the base every lever is read against |
| `window` | a full table advances the chain's prefix (C.6) | the sliding window alone |
| `heap` | `window` + a deferred reference stored into a slot C.2 admits, the store recorded as a soft holder | heap holders without C.5 |
| `heap-blocks` | `heap` + `value` sends as candidates (C.5) | C's lever: `collect:` and kin |
| `heap-return` | `heap` + D.5 relaxed: a frame's return does not resolve its own slots, the deferred reference returned to the caller | the alternative to C.5 (C.9) |
| `owned` | `window` + callees read owned storage as a soft guard | owned reads (D.1) |
| `heap-owned` | `heap-blocks` + `owned` | the two together |
| `borrowed` | `window` + callees read lent read-only storage as a soft guard | borrowed reads (D.4) |
| `block-barrier` | `window` + `CreateBlock` and a materialised frame's temporary store no barrier | E.3's lever |
| `all` | the union of the above but `restricted` | the ceiling of everything designed here |

The soft holder of `heap`: the store writes the attempt's already-known result (eager issue) and
records, in a side table keyed by the object's identity hash and the slot, the slot number that
stands there; a read of that slot by `PushReceiverVariable` or `basicAt` hits the table and is the
observation; every primitive outside C.4's allowlist with a holder live observes all (C.4's
default-deny, simulated); and a deferred third operand of a send resolved to `Array >> at:put:` or
`basicAtPut` is the soft store (C.4's operand rule, simulated). The bound therefore never reads a
heap word holding a deferred tag: the measuring build keeps the invariant of the release it is built
on.

**A.4 The programs.** Under the reference executor, seed 1, on the release machine (any machine
gives the same counts; the release machine because the images and sizes are its).

| Group | Program | Why | Scenarios |
|---|---|---|---|
| corpus | the suite's common tests (`manytalk test --reference`, the 1 727 tests the forms have in common) | what the corpus's own work is | all |
| corpus | `manytalk verify corpus <image> --fixpoint`, the reference executor, the compiler's chain | the corpus's largest compute-bound program | all |
| corpus | the stage-6 soak's selection, one pass, seed 1 | the program the flag costs most on | all |
| corpus | `Level0Workload seed:` over seeds 1 to 5 | the fixtures' own shapes | all |
| calibration | G.1's `kernels` (n = 2, 4, 8, 100 µs) and L.1's `segment` (s = 1, 10), `level0_costs`' sources | the instrument against WS-P6.3's numbers | `restricted`, `broad` |
| target | K1 `collect`: G.1's `collect` row (1 000 × 100 µs) | heap-blocks | all |
| target | K2 `to:do: store`: `1 to: 1000 do: [ :i \| r at: i put: (self f: i) ]` (an inlined loop), 100 µs | heap | all |
| target | K3 `collect, owned`: K1 over an owned Array of owned objects whose body reads each element's slots | heap-owned | all |
| target | K4 `sorted:`: `(1 to: 4096) asArray sorted: [ :a :b \| a <= b ]` | owned | all |
| target | K5 `owned tree`: a pure recursive walk over a process-owned tree, the results combined on the stack | owned | all |
| target | K6 `block in chain`: the 4-way `segment` kernel with a non-inlined block (`ifNil:`) between the sends | block-barrier | all |
| target | K7 `lent read`: a `TaskScope` child that sends a long pure method to an Array it borrows read-only | borrowed | all |
| control | C1 `inject:into:` with 100 µs bodies; C2 `select:` with 100 µs predicates; C3 `OrderedCollection add:` of 100 µs results | shapes no lever opens; each must bound within 1.1× of 1× under every scenario | all |

The kernels are the study's own, generated by the bench as `level0_costs` generates its bodies
(`crates/mt-conformance/benches/level0_bound.rs`, a `harness = false` target of its own that runs
the program and scenario matrix and writes one results file per run; K2 to K7 and C1 to C3 are new;
K1 reuses G.1's source).

**A.5 What each number is, and what it bounds.**

- `W₀` and `B(s, p)`: as A.2. Two values per scenario, by the cost model: **B0, the ceiling** — `h =
  i = a = 0`, `σ = 1`, the helpers unbounded, no floor: no implementation of the scenario's rules
  could exceed it (the argument below) — and **B1, the achievable bound** — the measured costs: `i +
  a` = 1.37 µs and `h` = 7 µs (the attempt's and a wake's costs, WS-P2.2's and A11.6's; ADR-022
  H.5), `σ` the `Speculative` mode's measured slowdown (the kernels' own ratio, taken once by the
  slice from one `level0_costs` row of 15 workers, to be verified by the slice), 15 workers (14
  helpers), the eight slots (`window` advancing them), and `D` under the floor (15 µs,
  `LEVEL0_FLOOR_NS`) treated as inline. Steps convert to µs by the program's own measured rate,
  taken once by the slice from a flag-off timed run of it (no hold: a few runs, its number
  recorded).
- *The census*: `W_s(p)`, the share of `W₀` in attempts the scenario admits, split by `D` under 1
  µs, 1–15 µs, 15–100 µs and over 100 µs (how long they are), and the histogram of live slots at
  each issue (how many could overlap: 1, 2, up to the eight slots).
- *What is lost to overlap that never occurs*: `zero(s, p)`, the share of the admitted attempts'
  count and of `W_s` whose continuation ran less than 1 % of `D` between the issue and the
  resolution (issue and accept paid for nothing — the corpus's 97 % of C9.1); `wait(s, p)`, the
  continuation's total time waiting for `ready` (the serialisation the bound already charges).
- *The conflict count*: under `owned`, a store by the continuation to a location a live attempt read
  (an attempt's read set kept as a small hash set during the run, a set full counted as a conflict);
  a real run would recover or re-execute there, the bound charges a wait to `done` and counts it.
- *The hard guards*: per guard kind (owned read, lent read, shared read, primitive gate, store into
  older storage, signal, thisContext, epoch), the steps of attempts that ended on it —
  `level0-stats`' `steps_dropped`, extended by the kind (the census of ADR-022 C9.1's "by
  primitive"; F8's per-site drops, which ADR-028's notes of WS-P6.2 left unseparated, also
  reported).
- *No-record candidacies* (K row 6): candidacies refused because the predictor has no record of the
  method on the worker (`predictor.find` answering `None`, `place` failing), per method.

*Why B0 is an upper bound on what the scenario's lever could reach.* (1) Admissibility: a real
mechanism's admission is a subset of the scenario's, since the scenario is the rule as designed and
a real implementation may refuse more. (2) Overlap: every send is issued by a perfect predictor, at
zero cost; the real one pays and mispredicts. (3) Observation: the clock resolves no earlier than
the real mechanism would (the same observation and barrier code; a scenario's relaxations only move
a resolution later). (4) Validation and recovery are free and never happen. So any real execution
under the rule takes at least `ΣT` of B0, up to the unmodelled interactions the slice must name (GC
pauses, the code cache's effect on steps, and any send whose eager completion changes a later send's
admissibility, e.g. by reordering its first observation); each named, none assumed away. B1 is the
same with the measured costs; it is the number a lever's owner should plan with.

*Calibration, before anything is read.* `B1(broad)` on `kernels` and `segment` must lie at or above
WS-P6.3's measured speed-ups (3.05×, 4.84×, and `kernels`' 3.1×, 5×) and within 25 %; `B1(broad)` on
K1 must read 1.0× to 1.05× (D.5: the mechanism's known no-gain); `B0(restricted)` on `segment` must
read about 1.0× (its first store resolves). A calibration failure is a defect of the instrument,
fixed before any number is used.

**A.6 The stop rule** (the owner's to decide, open question 1; the integrator reads it mechanically
and reports). For each lever *L* ∈ {`heap-blocks` (C), `owned` (D.1), `borrowed` (D.4),
`block-barrier` (E.3)}, on B1 (a speed-up bound over the flag off, the base scenario `broad`'s
beside it):

- **Do not build *L*** when (a) on every target program of *L* (A.4) `B1(L)` is below **2×** — it
  cannot pay where it was designed to pay —, or (b) on every program of the corpus group `B1(L)` is
  below **1.10×** over the flag off: below that the flag's own 8 to 9 % cost on the corpus cannot be
  recovered, and the lever's best case does not reach break-even.
- **Narrow** when (a) passes (`B1(L)` ≥ 2× on at least one target) and the best corpus program reads
  from **1.10× to 1.25×**: the kernels pay, the corpus barely. The default is **do not build** —
  `parallelCollect:` already reaches 10× by name on these shapes (D39's check), so an implicit win
  on shapes nobody in the corpus writes is not worth a size-M mechanism and its idle cost —, and the
  owner may choose to build it for its kernels' sake (open question 2).
- **Confirm *L*** when (a) passes and at least one corpus program reads at least **1.25×**.
- **The union rule**: a lever is read also by its marginal on the scenario it would be added to
  (`heap-owned` against `heap-blocks`; `all` against the confirmed levers' union). A lever whose
  marginal B1 is below **1.05×** on every program it would add to is not built, whatever its
  stand-alone number says.

*Why 1.10× and 1.25×.* `B1` is a speed-up bound over the flag off, before the flag's fixed costs on
the corpus (the candidacy tests and the mode's overhead, the 1.08× to 1.09× of the suite's tests). A
mechanism reaches about 0.84× of a bound like this one (the `kernels`' 3.1× of an ideal 3.7×). A B1
of 1.25× would realise about 1.21× there, 1.21 / 1.09 ≈ 1.11× net, the smallest gain the rows'
spread (5 to 10 %, ADR-022 G.5's reason) would show as a win; a B1 of 1.10× realises about 1.085×,
and 1.085 / 1.09 ≈ 1.0: the corpus would pay for nothing.

*The rule's outcomes for the round* (L.6): every lever **do not build** → the stop off-ramp; at
least one **confirm** → round 2 builds what the owner confirms, in A.6's order and with C.12's and
D.1 to D.3's details decided then; only **narrow** → the owner's choice, default the stop off-ramp.

*The rule is mechanical for "do not build"*; everything above it goes to the owner beside the table
of A.5, and the owner decides (ADR-022 G.5's manner).

**A.7 What it costs.** Size M. A feature build of the interpreter under the reference executor, one
scenario per process, deterministic, so the matrix (eleven scenarios × about twenty programs, each
from seconds to a few minutes in release; the no-predictor eager mode re-executes the corpus's drops
inline and is expected at a few times the flag-off run, to be verified by the slice) runs in
parallel on the release machine's cores with no measuring lock; no Windows machine. Its output:
`RESULTS.md`'s section "ManyTalk 0.3: the Level 0 levers' bound study (WS-P7.1)" (its heading does
not name the §34.4 baseline, ADR-022 G.1's rule), the tables of A.5 per scenario and program, the
calibration, the verdict per lever by A.6's rule, and a per-method attribution of the top sends by
`W_s` (the corpus's review's input, as C9.1's was).

### B. The honest expectation (ADR-028 L.2's form; for the README and the CHANGELOG)

**B.1 What each lever could speed up.** Named before the numbers:

- *heap-blocks* (C): a long pure computation over values or read-only data inside a `collect:` — the
  block a pure long send of its element — or inside `1 to: n do: [ :i | array at: i put: (… long
  pure …) ]`, whose results land in owned storage read only after the loop. At best eight
  overlapping sends per chain (the window), 15 workers beyond that.
- *owned* (D.1): a callee that reads the process's own data, unchanged while it runs — `sorted:`'s
  recursive halves over its own Arrays, the elements of a `do:` over an owned collection.
- *block-barrier* (E.3): a chain that today ends at a non-inlined block (`ifNil:`, `at:ifAbsent:`),
  so that its next independent sends do not overlap.

**B.2 What none of them can speed up**, each a dependence in the program, not a limitation of a
lever: a fold (`inject:into:`: each step needs the last), a filter or a search (`select:`,
`detect:`: the next step depends on the predicate), an accumulator in a captured `var`, appending
with `OrderedCollection add:` (a send's argument is observed), work under the floor (a send of under
about 15 µs cannot repay a hand-off), work inside a transaction (the transactions' round), anything
observed at once, and the compiler's parse → generate → verify chain, each step consuming the last.

**B.3 What would count as opening the corpus.** *Opened*: at least one of the corpus's own programs
(A.4) runs at least **1.10× faster under the flag than with the flag off**, measured over two
layouts on 15 workers, and no other corpus program runs slower than today's `broad` (1.09× on the
suite's tests). *Not opened*: the kernels gain and the corpus does not, whatever `B1` read; the
README then says so in those words (an honest "narrow" outcome is not an opening). The README's
sentence, should the corpus stay closed: "the levers speed up long independent pure work inside
`collect:` over values; the corpus has almost none of that and gains nothing from them".

**B.4 The expected outcome, stated before the numbers.** The bound study is expected to report
`heap-blocks` and `owned` paying on their target kernels and the corpus group reading low: C9.1
found 3 % of accepted attempts overlapping anything and no corpus method of G.3's shape.
*Heap-blocks on the corpus* is most likely under 1.10× (a `collect:` of long pure bodies over values
is rare); *owned* is the likeliest to reach the corpus (most guard drops in C9.1 are reads of owned
storage). This record says so now so that a "do not build" is not read as a surprise, and so that
the study is not designed to confirm.

### C. Heap-slot deferred references, if built (M row 1a; §25; ADR-022 D.2; ADR-028 H.2)

**C.1 What is built, and the size.** One lever, `heap-blocks`, of four parts that only together open
`collect:` (Context): holders in owned slots (C.2–C.4, C.7), block-value candidates (C.5), the
sliding window (C.6), and the store's operand rule with `Array >> at:put:` as a primitive (C.4). Its
target rows are K1 and K2 (A.4) and G.1's `collect` row. **No syntax** (D6; ADR-022 A.5): a
`collect:` is unchanged, the holder is an execution strategy. Details beyond what A.6's rule needs
wait for the study's result (C.12).

**C.2 Which stores may hold a deferred reference.** A store of a deferred reference in the
`Level0Chain` mode may stand as a **holder** instead of resolving when all hold: the store is
`StoreReceiverVariable`, `PopStoreReceiverVariable` or the primitive `basicAtPut` (C.4), into an
**owned, mutable object of the process's home tag** (the barrier's verdict `Owner`, not a value, not
tag 1, not region 0 or a shared region, not a `Context` or other runtime object, not a weak or
ephemeron object, not actor-owned state of another turn) in a **pointer slot** — a named or indexed
slot holding oops; never a byte or word unit. **Owned, not fresh**: ADR-028 H.2's wording, "fresh
owned storage of the chain", would exclude `collect:` itself, whose result Array is allocated before
the chain's first issue (Context); the safety does not need freshness. Ownership gives it: only the
process can reach the slot (§4), every other process's reach goes through an authority operation
that is a barrier, and the store is under the chain's undo log, or its object is in the innermost
segment's label (C.11). Every other store of a deferred reference resolves first, as today
(`chain_store`): `StoreOuterTemporary`, a `var` cell or a global, `instVarAtPut`, `at:put:` on
anything but an array-like owned object.

**C.3 The check at a slot read: in `Level0Chain` alone.** Deferred words in heap slots exist only
while their chain is open: a chain closes when no live slot remains (ADR-028 B.3), and a closed
chain has forwarded or discarded all its holders (C.7, C.11). So the read side's tag test lives only
where a chain is open: in the `Level0Chain` mode, on `PushReceiverVariable` and `basicAt`, as a test
of the value already loaded (`v.is_deferred()`). A hit is an observation: the chain resolves first
and the instruction executes again (the existing `chain_barrier` shape). The `Level0` mode needs no
test: under `broad` it has no live slot, and under `restricted` no holder ever exists (a holder is a
`broad`-only store path). `Plain` never meets a holder: every chain is closed before a process
leaves the mode (transaction entry is a barrier, ADR-028 I.1 row 6; the process's shells run only
`Speculative`). `InAttempt` likewise. This is less than ADR-022 D.2 and ADR-028 H.2 feared ("a tag
test in every slot read of the `Level0` and `Level0Chain` modes"): one mode, and the cold path of
`read_slot`'s callers there. **`Speculative`** never reads a holder without D.1 (a callee reads no
owned storage); with D.1 a holder read by a callee is a guard (D.1).

**C.4 Primitives: default-deny, not a hundred-row audit.** While a process has a live holder (one
counter of the chain's record), its `Level0Chain` send path treats **every primitive as a barrier**
— the chain resolved first and the send issued again (`level0_chain_park_send`, the existing path) —
**except an allowlist audited by hand**: `Pure` rows that touch no heap object beyond their operands
(a deferred operand is resolved by C.4's rule below; arithmetic and comparison), `LEVEL0_BLOCK_ROWS`
(control flow: `blockValue` and its kin, `level0.rs:801`), `basicSize`, `basicAt` (read with C.3's
test, a hit resolving) and `basicAtPut` (the store of C.2). So the 104 rows L1.1 classified are not
audited one by one for reading a deferred word: the audit is the allowlist, five kinds of row, each
with a test (I.5), and a primitive outside it only resolves sooner, which §24.6 and §25.2 allow.
Should a measurement ask, more rows join the list one at a time, each with its test; the list's
table sits beside `LEVEL0_BLOCK_ROWS` in `level0.rs`.

*The operand rule of the store* (cause 3). `Array >> at:put:` is today a compiled method whose body
sends `basicAt:put:`: a deferred value would be an argument of a compiled send and observed there.
So the one corpus change of this lever, in slice WS-L3.1: **`Array >> at:put:` becomes the primitive
`basicAtPut`** (the pragma `<primitive: #basicAtPut>` above its present body, `^ self basicAt: index
put: anObject`, as fallback; `corpus/Kernel-Collections/Array.class.st:22`), the fixpoint and
`Array`'s tests verifying that nothing else moves. Then `result at: i put: x` is a send resolved to
the primitive `basicAtPut`, and in the `Level0Chain` mode `Send`'s deferred-operand test runs after
the lookup for it: when the only deferred operand is the third (the value) the send proceeds to
C.2's store, a holder; a deferred receiver or index resolves first, and any other selector's
deferred operand resolves first, as today. The test sits in `M::CHAIN`'s branch of `send_in`,
compiled away in every other mode; the corpus change is flag-off too, on `Plain`'s path (`at:put:`
one frame shorter), and is carried by the guard rows of J.3, expected if anything to help them.

**C.5 Block-value candidates (cause 2).** A send resolved to one of `blockValue`,
`blockValueWithArguments` (`level0.rs:802–803`) with a receiver that is a `BlockClosure` admitted by
ADR-022 B.2's manifest rule (`level0_admissible_block`: no mutable capture, no non-local return, a
readable `self`) and operands admitted by C.1 is a candidate, under `broad` only (`restricted` is
unchanged). The attempt's shell starts by activating the block (`activate_block`, the path
`blockValue` itself takes; the slice's), the deferred reference stays **on the `value:` caller's
stack** — in `collect:`'s own frame (the corpus's collect:) — so no frame boundary is crossed: no
relaxation of D.5 is needed for the shape this lever exists for (C.9). The predictor's key is the
compiled block (its identity hash, ADR-022 H.2's key with the compiled block in the method's place);
its static summary is `summary::candidacy` over the block's own bytecodes (B.3), the block's sends
counted for the cost hint; the first test on the send path (`LEVEL0_BLOCK_ROWS` membership) is one
compare on a primitive id in `Level0` and `Level0Chain`, never in `Plain`.

**C.6 The sliding window: an advance (cause 5; §23.7.4; ADR-028 D.1, B.4).** A full table
(`LEVEL0_SLOTS` live slots) at a candidate send, under the chain: instead of running the send inline
at once, the owner first **advances** the chain — D.1's resolution over the longest prefix of its
live slots that are `Done`, in issue order, each accepted and its segment released (D.3, the
existing step), its slot freed — and only then, if no slot is free, runs the send inline (ADR-022
C.2's fallback). An advance is one more place a resolution may stand (ADR-028 B.7: "a resolution is
permitted at any instruction boundary"): it releases a prefix of the chain and the rest stays open
(`Level0Table.frontier` moves past the released slots; the chain's logs keep the released segments'
entries below the marks until the chain closes, ADR-028 D.3). It never waits (the send runs inline
if the oldest is not `Done`): §26.2's "successors starving predecessors" has no path here, and §26.1
is advanced by every release.

So a `collect:` of a thousand 100 µs elements runs with a sliding window of eight live attempts: at
most eight overlap (the bound of the kernels' section's K1). The window is the slot table. Widening
the table (`LEVEL0_SLOTS`, a stream default) is a separate question the study's `window` runs answer
for free.

**C.7 Forwarding: a holder list per slot, without a heap-wide rewrite (§25.3).** Each `Level0Issue`
gains `holders: Vec<(Oop, u32)>` (the object and the slot; reserved before the store it records,
`try_reserve`, a failed reservation making the store a barrier, ADR-028 B.4), a root traced with the
slot (ADR-022 I's rule), its capacity kept up to `KEPT_ENTRIES`. At the acceptance of a slot,
forwarding: for each holder, if the slot still holds this very deferred word (generation included),
it is overwritten with the result; a holder overwritten since by the continuation's later store (a
stale entry) is skipped. The rewrite is the process's own store into its own owned storage; it goes
through the same accessor as the store (the barrier's `Owner` verdict is unchanged since the store,
since a grant is a barrier). Resolution forwards and exchanges nothing else: §25.3's "forwards to
the result reference" — no replacement identity, no exchange, no copy into a placeholder, no
publication, no heap-wide rewriting — is exactly this list (ADR-022 D.4's scan of the frame region
is unchanged for the stack and temporary slots).

**C.8 The resolution points, boundaries, completion, reflection.** A holder is an observation point
waiting to be reached; everything that needs the value finds a barrier or the read check. Under
default-deny every operation that walks or copies an object's slots is a primitive that resolves
first or a bytecode that resolves first. So: **boundary validation, transfer, completion** — their
primitives are not on the allowlist, so a chain with holders resolves before them, and a completed
value or a transfer never sees a holder (`CompletionError::DeferredReference`'s assertion stands as
proof); **`asReadOnlyCopy`, `copyFrom:to:`, `replaceFrom:to:with:startingAt:`, `hash`, `=`,
`printOn:`** (where they reach a primitive: resolve first; where they are Smalltalk loops over
`at:`, each `at:` hits C.3's check); **`instVarAt:`, the inspector, `RuntimeDiagnostics`** —
reflection (§28.1) is a barrier (`Diagnostics`, `ProcessState`: `level0_chain_barrier` refuses);
**another process's reach** — none, by ownership. The list of the operand kinds in §25.2 —
receivers, arguments, identity comparisons, primitive operands, collection elements, reflection — is
covered by C.3 (a read of a holder is the observation) and C.4; a holder is never an operand without
having been read first.

**C.9 D.5 is not relaxed: the rewind points are as they were.** ADR-022 D.5 ("a deferred reference
never outlives its frame") stands in this form: C.5 keeps the deferred reference in `collect:`'s own
frame, whose loop's iterations are its segments, and C.2 keeps holders in owned slots of a process
whose rewind points are unchanged (every slot's issuing frame is live until the chain resolves, and
the frame's return resolves as today). `collect:` returning its result resolves the chain first (the
slots' issuer is the returning frame), so the caller of `collect:` receives an ordinary Array. The
alternative — D.5 relaxed so that a block frame's return carries a deferred reference to its caller
— needs a frame-pop log over the rewind points and the `Context` questions of E.3; the study's
`heap-return` scenario measures what it would add over `heap-blocks`. Default: not built (C.12).

**C.10 ADR-001's tag, the collector, the image.** The deferred pattern (`TAG_DEFERRED`, `110`) is
unchanged; the payload stays `(generation << 11) | (slot << 3) | TAG_DEFERRED` (ADR-022 D.1). In
`mt-heap`, `Heap::set_slot`'s debug assertion against a deferred word
(`crates/mt-heap/src/lib.rs:960`) keeps its meaning by a single new accessor beside it, used only by
C.2's store, which asserts the holder's preconditions (object owned, pointer slot) instead; the
collector already passes a deferred word (`fwd` over `OopKind::Deferred`, verified:
`crates/mt-heap/src/lib.rs:758`); the holder list is traced with the slot (C.7). **The image:**
`Heap::save` refuses while an attempt is attached and no run-time image save exists (A7): no
deferred word reaches an image; the loader's `ImageError::Corrupt` and completion's assertion stand.
**Runtime layout 10 unchanged**: no header bit is needed, the holder needs no mark on its object
(ADR-028 P.2's "would be layout 11" does not apply: the check is on the value read, not the object).

**C.11 The chain's undo log, recovery and the invariant.** A deferred word of slot *k* can only
enter a heap slot in segment *k* or later, because the deferred reference does not exist before slot
*k*'s issue. The holder's store is logged in the undo log of its own segment (`log_owned` when the
object is older than the innermost layer's label, the label alone otherwise; ADR-028 C.1). Hence
**invariant H-1: every heap slot that holds a deferred word of slot *k* lies in the undo range of
segment *k* or later, or in a label of segment *k* or later**. So: if slot *k* is accepted and its
segment released, forwarding (C.7) reaches every such slot, whichever segment stored into it; if
segment *k* is recovered, the undo replay restores the slot's old value (a deferred word of an
earlier slot *j* < *k*, or `nil`) and discards the labels, so no stale word remains; a later slot's
recovery cannot strand a word of an earlier one, since the holder list of each slot is its own and
each word's own segment's undo entry governs it. The recovery of ADR-028 D.4 runs as before, and
drops the slot's holders with the slot. A holder word never reaches a released segment's frontier in
unforwarded form: a slot is accepted before its segment releases (D.1), forwarding runs at the
acceptance (C.7). `level0_holder_model` checks this (I.4).

**C.12 What waits for the study's result.** On "confirm": the slice's choice of how
`Level0Issue.holders` is reserved and capped (a stream default, `LEVEL0_CHAIN_ENTRIES`'s kin);
whether C.6 needs a partial validation beside each release (the releases already validate); whether
the owned-slot store of a holder may include `instVarAtPut`; whether the window should widen. On
"narrow" or "do not build": none of it is built, this section stands as the record of the design,
and ADR-022 D.2's sentence "stack-only" stands. Size: M for the holders, block-value candidates and
the window together, the primitives' audit reduced by default-deny; ADR-028's "size L of primitive
audits" was the price of the per-row audit, which this design avoids.

### D. Owned reads and borrowed read-only storage under validation

**D.1 Owned reads under validation, if built (ADR-028 G.4; ADR-022 B.2's "in under validation";
§23.3, §24.3).** A callee's read of the owning process's **owned, not-lent, not-actor** storage (tag
equal to the owner's home tag, verdict `Owner`) is admitted in the `Speculative` mode as a
**recorded read**: the helper loads the slot (a relaxed atomic load, ADR-015 §1's access class,
every owned load already being one; the owner's stores in place are relaxed atomic stores, so the
concurrent access is race-free under ADR-015 §1, H6's discipline unchanged) and appends `(object,
slot-or-unit, datum)` to the attempt's `owned_reads` log (bounded, reserved first; a full log a
guard). A callee reading a holder — a deferred word — is a guard: the value does not exist yet, and
§24.3's relevant-execution validation cannot tolerate an unjustified read. The callee's writes to
owned storage stay guards.

*Validation at acceptance (§24.5, §23.5), the owner's thread, the helper done (no concurrency
left):* the callee's logical position is before the continuation's stores made after slot *k*'s
issue, so each recorded read must be justified by the value the location had at the issue. For each
entry: if an undo entry of segment *k* or later names the location, the entry's **old value** is the
value at the issue; otherwise the current value is; the datum must equal that value (a field's old
value compared, as ADR-028 G.4 says). A mismatch drops the attempt as a guard does: the send
re-executes inline after the segment's recovery, the lesson teaches the site. The undo log's filter
makes the lookup one probe per location only within its deduplication horizon; the slice decides the
cost of that lookup (a small per-acceptance hash of the undo entries' locations, or the sorted
merge; a "to be verified by the slice" cost). A read made by a callee whose owner has not yet stored
there needs no entry beyond the current compare.

**D.2 What a read of storage the continuation may write costs.** In the `Speculative` mode, a load,
an append and a verdict (the shell has no authority of its own: its `SpeculativeAccess` admits,
under `GUARDED`, an object of the owner's home tag as a recorded read, read through the owner's tag
recorded in the shell at the issue; the barrier's dispatch and the guarded-owns path are WS-L's). In
the continuation's `Level0Chain` mode, nothing new: its owned stores are the logged in-place stores
they are, and its own reads are plain. At acceptance: `n` compares, against the undo log. So the
price is on the callee and on acceptance, not on the idle path: an idle `Level0` send pays nothing
it did not pay, and `Plain` nothing.

**D.3 The operands of a chain's callee (`level0_chain_admits`, cause 7).** Without this, `sorted:`
cannot gain: each half's receiver is an Array the continuation allocated in the chain. D.1 relaxes
the rule: an operand in an **unreleased segment's label** may reach an attempt when the owned-reads
lever is on, under a new obligation, the reason the check exists (ADR-028 B.2; ADR-019 B.7): a
recovery that discards that label must first stop every attempt that can reach it. So a recovery
waits for (or abandons, and waits for the helper to acknowledge) every later live attempt before
discarding labels, the ordering `level0_chain_recover` already has for chunks of attempts (C.7 of
ADR-022), and the design note is the slice's on "confirm": the alternative is to keep refusing such
operands and accept that `sorted:` stays closed (a target-shape the study measures both ways, K4
under `owned` with and without the relaxation).

**D.4 Borrowed read-only storage under validation (M row 1c; ADR-028 I.3; ADR-022 B.2, F.5).** Not
built by default. *If built*: a callee's read of a slot of a lease's read-only footprint (§4.15.5:
immutable while the lease is active) would be recorded as a **witness** — the lease's identity, its
state version, the object and the slot — and validated at acceptance against the lease being active
at that version (§4.15.6: "must not publish a write using authority that ceased to be valid"; the
attempt publishes nothing, but its result rests on a read a revocation would invalidate); a
revocation between the read and acceptance drops the attempt (the F-34.3-192 stance). The barrier
would admit, under `GUARDED`, an object whose tag the owner holds a read-only grant for; a grant's
state version would need a read-side atomic in the lease record (ADR-018 D.1's order: the lease lock
is below the child shard's, taken nowhere on the read side, which reads a version instead). Its
price: a witness per borrowed read (one more log), an acceptance step, and reopening stage 7's
accepted stance on `F-34.3-192`, a change to its ambiguity entry (`docs/conformance.md`), the
owner's.

**D.5 Is either worth it without the other?** They are independent in mechanism (a record against
the undo log, a witness against the lease) and in target: owned reads open a process's own data —
the corpus's most-seen guard (C9.1: "reads and writes of storage the process owns") —, borrowed
reads open only children's reads of lent input, a shape the explicit forms already parallelise and a
corpus review counted at no significant share ("by primitive" and by cause, C9.1's table). The
study's scenarios measure each alone and together (`owned`, `borrowed`, `all`). **Default: owned
reads confirm or not by A.6; borrowed reads are not built** unless the study reads them above A.6's
"confirm" threshold on their own K7 and at least one corpus program; the record states they are
independent and neither needs the other.

### E. Adaptive precision, cluster-aware helpers and the block barrier

**E.1 Adaptive precision (C.3; §23.4): not built; the finest unit stays.** A chain's owned storage
is at the slot (the undo log's unit), its shared storage at the orec, metadata at the epoch (ADR-028
C.3). §23.4's adaptive precision is a "should". Precision matters when false conflicts recover
segments; on the evidence it does not: the composed pass recorded 48 recoveries by interference of
13 463 attempts under `broad` and none named as false sharing (WS-P6.2's `corpus`), the
`thrash-broad` workload is suppressed by the per-site predictor (J.4's item 2), and the corpus's
Level 0 work is single-process. A per-location orec or a field-range precision would add a table and
a lookup to `Tx::read` and the release for no measured gain; `Tx::read` carries the transactions'
costs too. If a later workload shows interference recoveries above 1 % of segments due to a stripe's
false sharing, the question returns with the trace of which stripe: the record's stance is a
"should" not taken, with its reason, and §23.4's obligations (dependencies not missed, conservative
conflicts) are already met.

**E.2 Cluster-aware helpers (M row 1f; ADR-022 H.5; ADR-025): not built here.** The evidence: P2.2's
and P2.3's kernels met G.5 without them (ADR-028 M row 1f); P6.2's and P6.3's `segment` rows read
3.05× of an ideal 3.7× and 4.84× of an ideal near 7 on 15 workers; and P2.2 saw its 4-way kernel's
flag-on runs fall in two groups by a helper's placement on an efficiency core (about 305 and 355 ms;
ADR-022's notes of P2.2), still above G.5's 2×. A placement policy could recover part of the 8-way's
gap, but: (i) the release machine is macOS on Apple Silicon, where a process can set no thread's
cluster, only its QoS, so there is no control to build with on the machine where the checks bind
(D39). (ii) Stealing with cluster knowledge needs the thread's cluster, which macOS does not expose
to a process. (iii) The bound study's calibration (A.5) gives the gap by program: `B1(broad)`
against measured, should it be above 25 % on the kernels, the gap is the scheduler's place to look,
not Level 0's. So: deferred, with the Windows processor groups, to the platform round (M row 3b),
which is where a machine with control exists and where hand-off latency is largest (its numbers then
ask); the record keeps H.5's numbers.

**E.3 The block barrier (ADR-028 C.1, I.1 row 11, O.6; the Context's cause 8), if the study asks.**
`CreateBlock` ends a chain because it materialises the frame, and a materialised frame's temporaries
are heap slots with no undo entry; ADR-028 C.1 recorded the lift as "logging the first path through
`log_owned` on the `Context`'s slot instead would lift one barrier". The lever (size M) is: (a) a
`StoreTemporary` into a materialised frame logged through `log_owned` on its `Context` slot,
restored by replay; (b) `CreateBlock` and materialisation in the chain, the materialised frame
recorded in the layer so that a recovery un-materialises it — copying the temporaries back from the
`Context` to the stack and clearing `frames[i].context` — before the issuing frame's region is
rebuilt (`level0_restore` otherwise never looks at `context`). It is not in the brief's list of M
rows, and it is included because the Context's eighth cause is the most frequent barrier on real
code (`ifNil:`, `at:ifAbsent:`, `detect:ifNone:` are not inlined). Its value depends on the bound
study (`block-barrier` scenario); if the study shows `block-barrier`'s B1 above A.6's rule on K6 and
the corpus, it joins the confirmed levers; otherwise the barrier stays, and the record says so.

**E.4 What a JIT would change** (the owner, 2026-11-08: "JIT will probably still change things"; no
JIT is designed here). Of each lever's value and cost:

| Lever | Its value under a JIT | Its cost under a JIT |
|---|---|---|
| Window and block-value candidates, holders (C) | survive: overlap is a property of the program; bodies get faster, so fewer sends clear the floor (15 µs), the fraction by the JIT's own gain | the interpreter's checks (C.3, C.4) are re-expressed in compiled code; the bookkeeping survives |
| Owned reads (D.1) | survives | the log's append and the barrier verdict are interpreter-cost; a JIT can make them cheap inline |
| Borrowed reads (D.4) | survives | as owned reads |
| The block barrier (E.3) | survives | materialisation is the interpreter's: a JIT could avoid materialising, so the lever's value shrinks |
| The idle costs (G) | the interpreter's alone | gone with a JIT's dispatch |

### F. The form and the flag

**F.1 `broad` widened in place; no new value.** If any lever is kept, `--level0=broad` is that
mechanism: no `--level0=wide` (it stays a usage error and tests pin it). `RuntimeDiagnostics
levelZeroMode` and `StagedConformance current levelZero` still answer `#broad`; `printOn:`
unchanged. Why this and not a new value:

- A lever is not a new stage or a new form of §21: it refines how stage 8's segments are run, under
  the same §23–§25 obligations and the same stage-8 rows. A new value would need its own gate leg
  (the stage-8 gate adds about 1 h 20 min to the release gate on the release machine: ADR-028
  Consequences) and a form nobody asked for.
- D49's and ADR-028 A.2's reason against changing a form under its own name — "D49's numbers
  describing a form nobody can select" — does not apply: `broad`'s numbers are re-measured at each
  release (L.3, and this record's J), and a lever is only merged once its keep rule and the stage-8
  gate have passed.
- A lever is *kept* or *not* (J): one not kept never reaches `broad`; there is no period in which
  `broad` carries an unjustified lever on main.
- The bound study (A) and the keep rules (J) measure the levers one at a time; no second flag value
  is needed for that, a lever's branch is measured against the base.

Rejected: `--level0=wide`/`--level0=levers` beside `broad` (a fourth form to gate and to explain,
and in the statement); a lever selected by a runtime flag inside `broad` (`--level0=broad,heap`: a
test matrix with nothing to gain at this size, §34.4 promising nothing). **Whether bare `--level0`
moves to `broad` stays where D74 item 1 left it**: not in this round.

**F.2 The statement.** If any lever is kept the statement of the next release
(`docs/conformance.md`, ADR-028 A.4's form) gains one clause on `broad` ("…and, with
`--level0=broad`, deferred references may stand in slots of owned objects while their chain is
open…") and the Level 0 row's cell is unchanged; `StagedConformance`'s fields are unchanged. If none
is kept the statement is unchanged. Level 0 adds no syntax (D6): no selector, no pragma, no
annotation (ADR-022 A.5; D51 stands); a standard Smalltalk program is unchanged, so there is no
standard form to show and no desugaring.

### G. The idle costs (D76 item 3, D77 item 2)

**G.1 What stands.** D76 item 3: the G.5 (ii) limit of 2 % on `restricted`'s idle cost on the
`Plain` loop "stands for later releases"; D77 item 2 accepted `broad`'s +2.03 % and +2.72 % on two
of G.1's twelve kernel rows against L.5's 2 %, and a second reading of G.5 (ii) of +2.90 to +4.72 %,
"for this release alone". On 0.3.0's candidate `restricted`'s idle cost on the `Plain` loop is +2.72
%, the median of five placements, each the median of three environment sizes (G1's method: WS-P6.3;
+2.07 to +4.17 % over the 15 readings); `broad` within 2 % of `restricted` on the `Plain` loop
(−1.23 to +0.42 %) and on ten of the twelve kernel rows.

**G.2 What the next release must meet** (the owner's: open question 3):

- *The reading is fixed before the number*: `restricted`'s idle cost on the `Plain` loop is read as
  **the median of five placements (L0, L1, `placement-2`, `-3`, `-4`), each placement the median of
  the three environment sizes**, medians of 5 alternating runs, WS-P6.3's Hold G1 method, one
  reading per commit: "the integrator's second reading" of 0.3.0 was a different reading of the same
  rule, and that ambiguity is removed. `idle-broad` on the kernels: the median over the twelve rows
  of `broad` over `restricted` within 2 %, no row beyond 3 %, the bench reporting µs not ms (below).
- *The limits*: 2 % for each (G.5 (ii) and L.5 (ii) as they stand) is the default.

**G.3 A bounded look, one slice (WS-P7.2, size S; D75's form).** Before the next release, one look
at where `Level0`'s idle cost sits: `step::<Level0>` and `send_at::<Level0>` beside `Plain`, by
machine code and by the idle row over five placements; the suspects are the `Level0` mode's
per-`Send` byte test, its `level0_live` loads, and what WS-L2.1's merge did to `exec`'s reshaped
outcome tree (WS-P6.4's finding, which moved the flag-off cost but not the idle cost). One fix
attempt, kept only if the idle median improves by at least 1 point and the flag-off rows hold
(ADR-026 A.1's rule, two layouts). No open-ended root-causing (the owner's 2026-11-08 word; D75).
The bench's `idle-broad` rows report µs (WS-P6.3's departure: 5 ms of 184 ms is the resolution of
the bench's ms rows).

**G.4 If the limits cannot be met.** It is likely they cannot be, by a bounded look: 0.3.0's
readings are at +2.7 % and +2.9 to 4.7 % before any lever, and the fix WS-P6.4 tried moved the
flag-off path and not the idle cost. Then the owner's choice (open question 3): **(a) recommended:
raise the limit of both to 3.5 % for an off-by-default flag**, published, with the JIT's change of
this path as the reason (the owner's own word on transient interpreter costs, D76 item 3's clause);
(b) keep 2 % binding and hold the release until a fix or `restricted`'s and `broad`'s idle numbers
meet it; (c) another per-release exception as D76/D77 made. Recommendation (a) because the flag is
off by default, costs nothing flag off, and the cost is a dozen bytes of branch in an interpreter
loop a JIT would remove.

**G.5 What each lever may add.** Every lever lives in `Level0Chain` or `Speculative` (H) but one
test of C.5, on the `blockValue` path of the `Level0` mode under the form `broad` — so
`restricted`'s idle cost is that one test at most (re-read on its idle rows, H.2; should it read
above 0.2 % the slice moves the test off the send path). Each lever may add **at most 0.5 percentage
point** to `idle-broad`'s `Plain`-loop median and to its kernels' median, measured by J's rule, on
top of the limit G.2 settles; `Plain` gains nothing.

### H. Flag-off invariance (ADR-022 D.6, F.6; ADR-028 C.6, L.3, L.4; ADR-026 A.1)

**H.1 How each lever is kept out of `Plain`, and all but one test out of `Level0`.** Every arm of C,
D and E.3 sits behind `M::CHAIN` or `M::SPECULATIVE`, or in `level0.rs`, `level0_chain.rs` and
`primitives/speculative.rs`, reached only from those modes; compiled away in `Plain` and
`InAttempt`. Concretely: C.3's test only in `Level0Chain`'s read paths; C.4's gate only in
`send_in`'s `M::CHAIN` branch; C.5's candidacy test only where `M::LEVEL0` (never `Plain`) and, in
`Level0`, only on the `blockValue` path and under the form `broad`; C.6 in `level0_consider`; D.1
only in `SpeculativeAccess`; D.3 in `level0_chain_admits`. **The WS-P6.4 rule, written down**: no
new variant of `Exec` or `Step`, no new arm in `exec`'s or `step`'s match reachable from `Plain` —
the one step at WS-L2.1's merge cost +1.79 % flag off because `Exec` gained a variant (D76 item 2's
fix moved it behind `M::CHAIN`). A lever that cannot obey this is reworked before it is measured.

**H.2 How it is shown** (ADR-028's method, the two-layout rule): (i) machine code:
`send_at::<Plain>`, `step::<Plain>` and `step::<Level0>` compared with the base's by the instruction
listing (`Plain`'s identical in size and instruction count, `Level0`'s changed only by C.5's test,
as WS-P6.4 compared them; a difference beyond that is explained or fixed before the keep rule is
read); (ii) the guard rows of ADR-026 A.1 (`platform_costs --only interp`, the suite, `tx_costs
--only plain,rollback`, `family_costs --only scaling --workers 1,15`) at L0 and L1, four builds
alternating run by run, the lever's ρ₀ and ρ₁ below 1 + σ; (iii) D39's three checks at L0 on the
release machine, `tools/baseline_check.py`; (iv) the suite's flag-off outcomes and the scripted
tests' pass traces under `--reference` without the flag the release tree's (ADR-022 F.6),
`tools/level0_diff.py` against `v0.3.0`'s binary.

**H.3 The bound study's feature (A.2) is shown the same way**, by the text section's byte equality.

### I. Soundness and the oracle (§21.2–21.4, §34.2; ADR-028 K)

**I.1 The stage-8 rows keep passing and the gate needs no new step for that**: with `broad` widened
in place (F.1), the stage-8 gate (`scripts/stage8-gate.sh`), the release gate's step 1c and every
differential and trace check run the lever by construction; a lever merges only after its branch has
passed `scripts/check.sh` and a 100-seed rehearsal of the stage-8 gate (M9's precedent).

**I.2 The differential oracle (ADR-028 K.3).** `tools/level0_diff.py workloads --form broad` gains
kinds in `Level0Workload` (the corpus's digests against the oracle, in one process through
`withoutLevelZeroDo:` and across sessions): **`holders`** (results kept in Arrays and instance
variables, read after the loop); **`collect`** (block-value candidates over a value `collect:`);
**`recovered-holders`** (a chain with live holders recovered by a callee's drop and by interference,
every holder gone or restored); **`advance`** (a window sliding over a longer loop than eight, the
first segments released while later ones are open; a recovery of a later segment leaves the earlier
releases standing); and **`owned-reads`** (on "confirm" of D: a callee reading owned data the
continuation writes, the digest under both orders: the store after the callee's read and before it).
The workloads' seeds and checks are as ADR-028 K.3's.

**I.3 The trace check (ADR-028 K.2).** Holders are owned storage, outside §21.2's shared projection,
so the recorder needs no new event for them; K.2's checker runs unchanged. A callee's owned read
validated at acceptance is also owned: a scripted interleaving tests it (below). The deterministic
form gains two runtime-internal checkpoints (corpus choices; ADR-011 A.1 rule 5):
**`#level0Forwarded`** (after a slot's holders are forwarded, before the segment's release) and
**`#level0Advanced`** (after an advance's last release), both arrival-only, with ADR-028 R.2's
rules.

**I.4 The model check** (`level0_chain_model`'s precedent; ADR-015 §6): **`level0_holder_model`**,
`stateright`, of one owner, two slots, two owned locations and a third that a store overwrites: a
store of a deferred reference as a holder, an overwrite of it, the callee's completion and its
acceptance with forwarding, a recovery of a later or an earlier slot, an advance. Invariants: H-1
(C.11); no location holds a deferred word after its slot was accepted and its segment released, or
freed; forwarding writes only a location still holding the very word; a recovered segment's
locations hold exactly their pre-segment values; nothing is forwarded twice. Seeded defects (a
skipped undo entry, a holder recorded in the wrong slot's list, forwarding without the stale check,
an advance that frees a slot before its segment's release) each found, as `level0_chain_model`'s
nine were. On "confirm" of D it gains the owned-read validation's interleavings (a continuation
store before and after a recorded read; the undo log's first-entry old value compared; a holder read
as a guard).

**I.5 The tests the levers add where no specification row asks** (`Conformance-LevelZero`, skeletons
in the round's slices; corpus choices; §25.2's list as the guide, as F.6 and ADR-028 N.3's were):
`LevelZeroHolderTest` — a holder's read observes it (the operand coverage of §25.2: a receiver, an
argument, `==`, `identityHash`, a primitive operand reached through C.3); a store of an overwrite
leaves no forwarding effect; a `printOn:`, an `asReadOnlyCopy`, a value completion, a transfer and a
fork capture over a holder resolve first; a weak or byte object refuses a holder; a collection
during a chain with live holders (the list traced, the objects moved, the words passed); the
allowlist's rows each with one test. `Level0AdvanceTest` — a `collect:` longer than the window, its
prefix released with the rest open; a recovery of a later segment after an advance retains the
earlier releases; `#level0Advanced` scripted. Block-value candidacy's operand tests beside F.6's. On
"confirm" of D: `Level0OwnedReadTest` (each conflict order, a holder read as a guard, `sorted:`'s
halves on fresh Arrays). All under both executors, over the runner's seeds, with `Level0Case >>
forgetPredictions` first.

**I.6 An independent soundness review is a step of the plan.** After WS-L3.1 and before its merge
(the one on WS-L2.1 found three blocking findings): an independent agent, given the code and C, D,
H, I, reviews the holder lifecycle against §25, the undo log's ordering against H-1, default-deny
against §25.2, the model's seeded defects, and the absence of any path by which a deferred word
reaches `Plain`, an image, another process or a `Context`. Its findings are applied or ruled on by
the integrator before the merge, as M9's were; its findings and rulings are recorded in this record.

**I.7 What the deterministic form and the parallel executor each check.** Reference seeds interleave
the writer against the chain as K.2/K.3 do, the scripted tests pin orders (`#level0Forwarded`,
`#level0Advanced`, `#level0Published`); the parallel executor runs the digests' invariants (K.3's)
under stress, `--workers 63` over 100 seeds on the release machine before the merge (M9's finding:
an endpoint race showed only at 63 workers).

### J. The measurement and each lever's keep rule (ADR-022 G.5, ADR-028 L.5, ADR-026 A.1; D39)

**J.1 The method** is ADR-028 L.3's: the release machine (D39 binds there), a quiet machine before
every section, the measuring lock, medians of 5, the base and the lever alternating run by run, the
flag-off rows at L0 and L1 (`-C metadata=placement-1`), each table naming the commit, the binary and
the command. Every lever is measured as four builds (the base and the lever at L0 and L1, ADR-026
A.1), its base the round's merged tree before it. Numbers go into `RESULTS.md`'s "ManyTalk 0.3: the
Level 0 levers" sections, none naming the §34.4 baseline (ADR-022 G.1's rule).

**J.2 The new bench rows** (`level0_costs`, WS-P7's file), each alternating the flag off,
`restricted` and `broad`: **`collect`** (G.1's row, with bodies 10 and 100 µs, 15 workers: the
target); **`store`** (K2's shape); **`collect-owned`** and **`sorted`** (D's, on "confirm");
**`block-chain`** (K6, on E.3's "confirm"); and the existing `segment`, `kernels`, `release`,
`recover`, `thrash-broad`, `idle-broad`, `corpus` rows as guards.

**J.3 The keep rule, per lever** (ADR-026 A.1's form: kept when (i) its threshold holds at both
layouts, below 1 − σ; (ii) no ρ above 1 + σ on its target rows or the guard rows; (iii) its price
holds). Unlike ADR-028 L.5, **the win is required**: stage 8's rows do not need a lever, so a
lever's only reason is its measured gain (ADR-006's "measured §34.4 win", in its original form, for
levers).

| Lever | Target rows, 15 workers, both layouts | Guards | Price |
|---|---|---|---|
| heap-blocks (C) | `collect` 100 µs ≥ **4×** (window 8, ideal 8; half is G.5's reason), `store` ≥ 4× | ADR-026 A.1's guard rows; `segment`, `kernels`, `release`, `recover` within spread; `thrash-broad` ≤ 1.5×; `corpus`'s suite under `broad` no worse than the base by 1 % | G.5's 0.5 point; no flag-off cost; the code it adds compiled out of `Plain` (H.2 i); `collect` 10 µs no loss (≤ 1.05× of flag off) |
| owned reads (D.1) | `sorted` ≥ **2×** (4096 elements), `collect-owned` ≥ **2×** | as above, `corpus` no worse by 1 % | the same; the callee's cost per recorded read below 20 ns (measured) |
| borrowed (D.4), if the study asks | K7's row ≥ 2× | as above; `F-34.3-192`'s row and its legs | the same |
| block barrier (E.3), if the study asks | `block-chain` ≥ **2×** | as above; `release`, `recover` no worse | the same |

**J.4 On kept**: the lever merges, its section recorded in `RESULTS.md` and this record's notes;
**on not kept**: the branch stays (`ws-l3.N`), `RESULTS.md` records "not kept" with the numbers
(ADR-022's L1.3 and WS-L2.2's precedent), main is unchanged; the round goes on with the next lever
or closes (L.6).

**J.5 `restricted`'s and `broad`'s standing rules**: `restricted` must not regress (G.5's four
criteria on the candidate); `broad`'s L.4 and L.5 (ii) stand as G reads them; D39's checks at L0 on
the release machine. The flag-off §34.4 baseline is re-taken on the candidate after the version's
bump (ADR-028 L.3), both layouts, WS-P6.3's method, by WS-P7.5.

### K. The hand-over inventory (every item; none dropped)

| # | Hand-over | Source (verified) | Decision |
|---|---|---|---|
| 1 | Heap-slot deferred references | M row 1a; ADR-022 D.2, open question 10; D74 item 4 | **conditional (C)**: built only on A.6's result and the owner's decision; slices WS-L3.1 and L3.2 |
| 2 | Borrowed read-only storage under validation | M row 1c; ADR-022 B.2, F.5, open question 11; D74 item 5 | **not built by default (D.4)**: built only if A.6 confirms it; otherwise recorded with its reason (M row 1c closed) |
| 3 | Cluster-aware helpers | M row 1f; ADR-022 H.5 | **deferred** to the platform round (E.2): no control on the release machine |
| 4 | What would open the corpus (with G.4, C.3) | M row 1h; C9.1's "what would open the corpus" | **this record** (A, B); G.4 **conditional (D.1)**, C.3 **not built (E.1)** |
| 5 | D75 item 2: the two snapshot observations | ADR-028 D75, WS-L2.1 departure 8, WS-H5.2 note 1 | **folded into WS-L3.0 on "confirm"** (the first lever slice needs a chain's state in the processes view); on the stop path **deferred** with D75's reason unchanged |
| 6 | The predictor record of a method never sent | "Verification at the release", follow-up 1 (`Level0Fixture sumTo:`) | **slice WS-P7.1** counts it (A.5's no-record column); a fix only if it costs ≥ 1 % of candidacies on any corpus program or kernel (a second way or a replacement rule; the fix then joins WS-K13 or the next WS-L slice) |
| 7 | A plan test pinning `planned` for rows its gate records | "Verification at the release", follow-up 2; 36c8d8e2, 700b76a8 | **slice WS-K13**: `test_stage_plan.py` reads a row's status from the matrix (`planned` or `passing`), the third time a gate is failing on the pin |
| 8 | The browser legs before the gates | "Verification at the release", follow-up 3 | **slice WS-K13** (a line in `docs/conformance.md`'s "The release gate"; the integrator's rule, no new code) |
| 9 | D76 item 4: the flag-off rows beyond their spread | D76 item 4; "Rows beyond 0.2.2's range" (RESULTS) | **recorded**: re-read by the next release's baseline (J.5) and named; no fix slice (D75); the `Plain` rows' reading now 0.978–1.014 of 0.2.2's |
| 10 | `resolvedByBound` counts B.7's two cases | WS-P6.2 finding 3 | **slice WS-K13**: the step bound and the pick's end counted apart (`resolvedByStepBound`, `resolvedAtPickEnd`; corpus choices), `RuntimeDiagnostics levelZero`'s field split |
| 11 | The n = 2 kernel's slow mode under `restricted`; `release`'s k = 4 row bimodal | WS-P6.2 watch item 3, finding 2 | **recorded, undug** (the owner's steer at 22:29, D75): interpreter-scheduling transients, read if the JIT changes this |
| 12 | `idle-broad`'s ms resolution | WS-P6.3 departure | **slice WS-P7.2** (the bench reports µs) |
| 13 | `tm_costs`' read-version-extension row beyond 0.2.2's range; the 13 or 14 other `Plain` functions WS-P6.4 did not compare | WS-P6.2 watch item 2; WS-P6.4 Part 2 | **recorded** with D75's stance; read again by the next baseline |
| 14 | M rows 1d, 2 (Level 0 inside transactions) | ADR-028 M | **stay deferred** to the transactions' Level 0 round |
| 15 | M rows 3b, 4a to 4c (the platform round), M10 | ADR-028 M | **stay deferred** |

Fifteen rows: conditional lever designs (rows 1, 2 and G.4 in row 4), not built with the question
closed (row 3, C.3 in row 4), small slices' items (rows 6, 7, 8, 10, 12), a fold (row 5), recorded
(rows 9, 11, 13) and re-confirmed deferred (rows 14, 15). Row 4's question itself is answered by
this record and the study. What stays open after this round: the levers the study turned down
(recorded with their numbers), and the rows that were deferred and remain so.

### L. Streams, rounds and slices (ADR-022 L; ADR-028 O)

**L.1 Size.** The stop path: M (WS-P7.1) and S (WS-K13, P7.2). The confirm path: L in all, the
largest slices M (WS-L3.1, WS-L3.3). Far smaller than M8 or M9. The levers' designs above are
written in full only to the rule's need; the slices fill in.

**L.2 The streams** (`docs/development.md`'s table; the letters numbered on):

- **WS-P7** (performance, the critical path's first slice): WS-P7.1, the bound study
  (`crates/mt-interp`'s `level0-bound` hooks as small changes in WS-L's files, WS-D9.2's and
  WS-P3.7's precedent; the `level0-stats` columns; `crates/mt-conformance/benches/level0_bound.rs`,
  `tools/level0_bound.py`; `RESULTS.md`); WS-P7.2, the idle costs' bounded look and the bench's µs
  rows (`level0_costs.rs`, `RESULTS.md`); WS-P7.3, the levers' measurement (J, `level0_costs`' new
  rows); WS-P7.5, the flag-off baseline on the candidate.
- **WS-K13** (fixes, round 1, size S): K rows 7, 8 and 10, and row 6's fix should WS-P7.1's count
  ask. Files: `tools/` tests (WS-D's), `docs/conformance.md` (WS-H's/WS-D's), `mt-interp`'s counters
  (WS-L's) as small changes.
- **WS-L3** (Level 0, round 2, only on "confirm"): WS-L3.0 (vocabulary, integrator); WS-L3.1 the
  holders and the window (C.2–C.4, C.6, C.7, C.10, C.11, `Array >> at:put:`); WS-L3.2 block-value
  candidates (C.5); WS-L3.3 owned reads (D.1–D.3); WS-L3.4 the block barrier (E.3); WS-L3.5 borrowed
  reads, if the study asks (D.4). Files: as ADR-028 O.2's WS-L (`exec.rs`, `send.rs`, `lib.rs`,
  `transactions.rs`, `level0.rs`, `level0_chain.rs`, `primitives/mod.rs`,
  `primitives/speculative.rs`, `primitives/objects.rs`'s `basicAtPut` path; `mt-process`'s
  `level0.rs`; `mt-heap`'s one accessor; `mt-authority`'s `mode.rs`).
- **WS-D10** (conformance, round 2, only on "confirm"): WS-D10.1 the tests' skeletons (I.5) and
  `level0_holder_model`; WS-D10.2 the workloads and `level0_diff.py` (I.2). Files as ADR-028 O.2's
  WS-D9.
- **WS-H6** (documents): WS-H6.1 (round 1; the plan of O, `docs/development.md`'s rows of the build
  and the stream table, this record's index entry); WS-H6.2 (round 3: the documents of the release,
  on "confirm").

No WS-A, WS-B, WS-E, WS-F, WS-G, WS-N or WS-W slice: the compilers, the image, the scheduler, the
facilities, the web tools and the transactions are untouched (except the K rows named, each a small
change). No syntax, no compiler analysis, no image format change, no new primitive for the corpus.

**L.3 A vocabulary slice WS-L3.0** (integrator, S, only on "confirm"): `Level0Issue.holders`
declared (empty), the two checkpoint names registered and arrived at by nothing (I.3), the
`level0Stats` counters' new fields (`holdersStored`, `holdersForwarded`, `holdersReadObserved`,
`advances`; corpus choices), `level0_costs`' new sections empty, the D75 observations (K row 5) if
the owner keeps them in the round; `manytalk --version` unchanged; the stream's letters in
`docs/development.md`; no behaviour changes. On the stop path no WS-L3.0 is made.

**L.4 The rounds.**

- **Round 1 (the evidence)**, in parallel: **WS-P7.1** (M; the study, the critical path), **WS-K13**
  (S), **WS-P7.2** (S; the idle look), **WS-H6.1** (S). No lever code. The round ends with the
  **go/no-go**: the table of A.5, the verdicts of A.6, G's reading, and the owner's decisions.
- **Round 2 (only on "confirm", the confirmed levers in A.6's order)**: **WS-L3.0**, then
  **WS-L3.1** (M; the holders, the window, `Array >> at:put:`, the allowlist; `level0_costs`'
  `store`; **the independent soundness review, I.6, before its merge**), **WS-L3.2** (S to M;
  block-value candidates, `collect`; `heap-blocks`' keep rule, J.3, read after it), **WS-L3.3** (M;
  owned reads; D's details, its own review if the owner keeps the lever), **WS-L3.4** (M; the block
  barrier, if confirmed) and **WS-L3.5** (M; borrowed reads, if confirmed); **WS-D10.1** (M, merged
  first, skeletons skip until their slice), **WS-D10.2** (M); **WS-P7.3** (M; J's measurement per
  lever, one hold each, in merge order). At the round's end, **the Windows check** (the integrator;
  N).
- **Round 3 (the release)**: the integrator's merges; WS-H6.2; WS-P7.5 (the baseline); the gates;
  the acceptance; the tag. On any stop path, round 2 and most of round 3 do not exist (L.6).

**L.5 The critical path**: this record → the owner's decisions → **WS-P7.1** → the go/no-go → (only
on "confirm") WS-L3.0 → WS-L3.1 (the review) → WS-L3.2 → WS-D10.2 → WS-P7.3 → the Windows check →
the owner's keep/not-kept decisions → WS-P7.5 → the release gates → the release. The other chains:
WS-K13, WS-P7.2, WS-H6.1 independent; WS-L3.3, WS-L3.4 and WS-L3.5 after WS-L3.1.

**L.6 The off-ramps**, named before the work:

1. **The stop.** The study says "do not build" for every lever (or "narrow" and the owner chooses
   not to): round 1 ends the round's code; WS-K13, WS-P7.2 and WS-H6.1 merge, the record is accepted
   with the study's results and "not built" for every lever, the owner decides G's limit for the
   next release. **Nothing ships** (M.1): `broad` stays as 0.3.0 built it.
2. **A lever not kept** (J.3): its branch stays, the round goes on; the last kept lever defines the
   release; if none is kept, off-ramp 1.
3. **The soundness review finds something not fixable in the round** (I.6): the lever is not merged,
   as off-ramp 2.
4. **The idle limit not met and no choice of the owner reached** (G): no release until the owner
   decides; levers already merged stay on main, off by default.
5. **Should WS-L3.1 grow past size M** (the allowlist found insufficient, the forwarding's stale
   rule not holding, the soundness review asking for more than a fix), the lever is dropped, as
   off-ramp 2; the window alone is not kept without holders (it earns nothing on the `segment`
   shapes).

**L.7 The session rules** (the owner's) apply to every slice as ADR-022 L.10 lists them: no fixed
`sleep` waits, a quiet machine below 5 % total CPU for a measurement (never for WS-P7.1's counts),
the measuring lock for holds, the owner's servers never touched, one worktree per slice, the
worktree's git commands through `git -C` with an absolute path.

### M. Versions and the release (ADR-022 M; D45; the owner's, open question 4)

**M.1 What the round produces.** Recommended: **ManyTalk 0.4.0** if at least one lever is kept — the
statement changes (F.2), which by ADR-022 M.1's reason is a minor version — through the extended
gate on both platforms; **no release** on the stop path (K13's fixes change no answer and no reader
of a release needs them; the idle-cost decision is recorded and binds the next release). A **0.3.1**
is the alternative for the stop path if the owner wants WS-K13 and G's numbers shipped; default:
none. D45's single-supported-series rule holds: if 0.4.0 ships, `SECURITY.md` names 0.4.x alone.

**M.2 Versions.** Image format 1 unchanged; bytecode 2 unchanged; **runtime layout 10 unchanged**
(no header bit: C.10). So `manytalk 0.4.0 (image format 1, bytecode 2, runtime layout 10)`. What
would change a layout: a header mark for holder-carrying objects, which C.3's value-side test makes
unnecessary; nothing in D.1 or E.3 needs one.

**M.3 Both platforms' release gates**, on keep: the release machine's (binding, D39) and the owner's
Windows machine's from a `git clone` (D52's "verified"), both over 1000 seeds with step 1c's stage-8
gate as widened, both archives (`manytalk-0.4.0-macos-arm64.tar.gz`,
`manytalk-0.4.0-windows-x86_64.zip`).

### N. The machines

- **The release machine** binds every check (D39): WS-P7.1's runs (no hold), WS-P7.2 and WS-P7.3's
  holds, WS-P7.5 and the release gate.
- **The owner's Windows machine** is needed **only on "confirm", twice**, the owner told a day ahead
  each time (they have been told they may disconnect it): at the end of round 2, for a Windows check
  as M9's (a `git clone` of a bundle, `scripts/stage8-gate.sh --seeds 50` at 63 workers, about 1 h
  30 min), and on the release candidate's gate day, the release gate over 1000 seeds (about 5 h 30
  min). On the stop path it is not used at all.
- **The owner's Linux machine** is not used.

### O. The documents (the owner's standing rule)

| Document | Change | Who | When |
|---|---|---|---|
| `README.md` | the status block; B's words; the honest "opened / not opened" sentence | integrator | at the go/no-go (the study's outcome) and the release |
| `CHANGELOG.md` | the round's entry | integrator | at the merges |
| `CONTRIBUTING.md` | the releases' list; `level0-bound` beside the measuring builds | WS-H6.2 | at the release, on "confirm" |
| `SECURITY.md` | "Supported versions" 0.4.x, on "confirm" | WS-H6.2 | at the release |
| `docs/architecture.md` §7 | a pointer now (below); on "confirm" a paragraph per kept lever, its mechanism and its measured gain | WS-H6.2, WS-L3.x send rows | at each merge |
| `docs/getting-started.md` §11 | the honest expectation (B), on "confirm" | WS-H6.2 | at the release |
| `docs/glossary.md` | holder, window, advance, lever, on "confirm" | WS-H6.2 | at the release |
| `docs/conformance.md` | the release gate's line (K row 8), "The Level 0 harness" and the workloads on "confirm" | WS-K13, WS-D10 | round 1, round 2 |
| `docs/development.md` | the `level0-bound` build's row; the streams' row; `--level0=wide` stays a usage error | WS-H6.1, WS-P7.1 | round 1 |
| `docs/web-tools.md` | the processes view's new fields, only if D75's observations are built | WS-H6.2 | at the release, on "confirm" |
| `docs/roadmap.md` | the bullet now (below); the decision rows; the round's outcome | integrator | at the go/no-go and the close |
| `docs/adr/README.md` | the row (below) | this record; then the integrator | now; at acceptance |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | only if a lever adds a corpus-visible primitive or a `RuntimeDiagnostics` field | WS-L3.0 | on "confirm" |

`docs/history.md` is the owner's and unchanged.

## Consequences

- With the flag off nothing of this runs, and the study's feature build aside, no code changes in
  the stop path; the flag-off rows hold by not being touched (H).
- The round's first output is a measurement, not a mechanism; "do not build" is a designed outcome,
  and the honest expectation is written before the numbers (B), which is the record's main check on
  itself.
- Where a lever is built it costs nothing in `Plain` and nothing under `restricted`, by mode
  specialisation (H), and is merged only with a measured win and a soundness review (J, I.6): unlike
  stage 8, a lever does not earn its place by conformance.
- The levers narrow what ADR-022 and ADR-028 said they would cost: heap slots need one check in one
  mode (C.3) and an allowlist instead of a hundred-row audit (C.4); no D.5 relaxation (C.9); no
  layout version (C.10). Should the study say "do not build" these remain a design on the shelf.
- `broad`'s numbers move if a lever is kept; they are re-measured at the release, as every number
  is.
- The costs: one measuring feature (the study), one model check, two checkpoints, four new counters
  and a handful of tests on "confirm"; on the stop path only the study.

## Amendments to earlier ADRs (for the integrator; each applied when its condition holds)

- **ADR-001**: on a kept heap-slot lever, "`110`, a deferred reference, reserved": a heap slot may
  hold one while the chain that holds it is open (C.2, C.3, C.10).
- **ADR-006** ("Level 0 staging"): for levers a measured win is required (J.3); ADR-028's amendment
  is for stage 8. Hooks used on "confirm": as ADR-028's list, plus the holder's store (hook 4's
  store hooks).
- **ADR-015** §1's `Level0Chain` row: on a kept lever, a holder's store is a logged in-place owned
  store of a deferred word; on a kept owned-read lever, a callee's owned read is a recorded relaxed
  load validated at acceptance (D.1), §6 gaining `level0_holder_model` (I.4).
- **ADR-022**: D.2's "nowhere else" (a holder, on a kept lever, C.2); D.5 stands (C.9); H.5 and J
  row 1f point here (E.2); F.5's stance on `F-34.3-192` unchanged unless D.4 is built.
- **ADR-023** C.3: a weak object refuses a holder (C.2).
- **ADR-028**: H.2 and M rows 1a, 1c, 1f and 1h are decided here; A.2's "whether bare `--level0`
  moves" stays; I.1 row 11's block barrier stands unless E.3 is kept; L.2's expectation is refined
  by B; C.1's "recorded for after the conservative form" points to E.3; B.4's full table runs
  inline, with C.6's advance on a kept lever; D.1's "every live slot" with the advance's prefix on a
  kept lever.
- **ADR-026** (D60's "revisit when a JIT compiler arrives"): recorded here as the reason for G.4's
  recommendation.

## Open questions (defaults apply until decided)

The owner's:

1. **The stop rule's thresholds** (A.6; the go/no-go for the levers): default — target shapes 2×,
   corpus 1.10× (do not build) and 1.25× (confirm), the marginal 1.05×. Alternatives: a corpus
   threshold set after seeing the table (not recommended: the point of the rule is that it stands
   before the numbers); a kernel-only criterion (below).
2. **A lever that pays only on kernels** (A.6 "narrow"). Default: **do not build**, because
   `parallelCollect:` already gives 10× by name on these shapes and the lever costs idle time and
   size. Alternative: build the `heap-blocks` lever (size M) for its `collect:` kernels alone, as an
   implicit convenience.
3. **The idle costs' limit for the next release** (G.2, G.4). Default: the reading rule of G.2, with
   **a limit raised to 3.5 % for both forms**, published. Alternatives: 2 % binding (the release
   waits); another per-release exception.
4. **The release** (M.1): default — 0.4.0 if a lever is kept, none on the stop path, 0.3.1 only if
   the owner wants the fixes shipped.
5. **The form** (F.1): default — `broad` widened in place. Alternative: a new value `--level0=wide`
   for the levers (a fourth form to gate; the tests' pin changes).

The stream's, with their defaults, standing unless a slice's numbers say otherwise: the window of
eight (`LEVEL0_SLOTS`; C.6), `holders` capped with `LEVEL0_CHAIN_ENTRIES`' cousins (C.7),
`owned_reads`' bound 256 entries (D.1), the bound study's kernel sizes and the cost model's inputs
(A.4, A.5), the checkpoint names `#level0Forwarded`, `#level0Advanced`, the counters' names (L.3),
the test classes' names (I.5) — all corpus choices, open to the owner's taste. **No specification
ambiguity blocks this design**: §25.2's "collection elements" is read as a store not observing and a
read observing (C.2, C.8), §25.3's "does not require heap-wide rewriting" is the holder list (C.7),
§23.7.4's two justifications stay ADR-028 D.3's, and §26's obligations are kept by the existing
helps and the fallback to inline (C.6).
