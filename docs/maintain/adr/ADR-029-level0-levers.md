# ADR-029: The Level 0 levers' round — a two-stage study and its stop rules; what would open the corpus's loops and collections to Level 0; heap-slot deferred references with block-value candidates and a sliding window; owned and borrowed reads under validation; adaptive precision and cluster-aware helpers; the form and the flag, the idle costs, the oracle, the keep rules and the hand-overs

Status: Accepted with the study and "not built" (2026-11-10, D81; L.6's off-ramp 2): no lever is
built and nothing ships. Proposed 2026-11-10; its five open questions decided on 2026-11-10 (D79, "The administrator's
decisions" at the end), reviewed independently ("Review and revision"). Written as the design round
of the Level 0 levers' round by the administrator's decision D78 ("the first of the rounds ADR-028
places after 0.3.0", 2026-11-10); this round is to ManyTalk 0.3 what ADR-027 was to 0.2.1 and
ADR-028 to 0.2.2. Documents only, no code changed. Level 0 stays a flagged experiment (decision D3;
ADR-006 "Level 0 staging"; the battle plan's M9): nothing here changes the reference language's
behaviour with the flag off, and the flag-off rows and D39's checks must hold. In one sentence:
**what would open the corpus's loops and collections to Level 0, whether that pays, and if so how
much of it to build**. This record decides how the question is answered first (a two-stage
measurement, its numbers and its stop rules, A), what the honest expectation is (B), how the levers
would be built if the numbers ask for them (C; D undesigned; E what stays out), and the form, the
idle costs, the invariance, the oracle, the keep rules, the hand-overs, the streams, the release,
the machines and the documents (F to O). It leaves Level 0 inside transactions, the platform round
and M10 where ADR-028 left them. Date: 2026-11-10. Spec: §3.4.1; §4.15.5, §4.15.6, §4.16 (§4.16.7);
§16.7.2–16.7.7, §16.7.14; §21.1–21.6; §22; §23 entirely, §23.3–23.5 above all; §24 entirely (§24.6);
§25 entirely; §26 entirely; §27.4, §27.5; §28.1, §28.3; §30; §34.2; §34.3's stage-8 bullets; §34.4;
§35 items 18–20, 29; §36; Companion §2.2, §5.6; ADR-001 to ADR-028 with their amendments; roadmap
decisions D1–D78.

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
6. A callee cannot read owned storage (ADR-022 B.2): an owned argument's first read is a guard and,
   since slice WS-L1.6, a method that reads or sends to `self` is refused at candidacy for a
   receiver of the process's home tag (`crates/mt-interp/src/level0.rs:1398`).
7. An operand an unreleased segment allocated never reaches an attempt (`level0_chain_admits`,
   `crates/mt-interp/src/level0_chain.rs:190`).
8. `CreateBlock` and every non-inlined block literal end the chain (ADR-028 C.1, I.1 row 11, L.2).

So a design that only adds a holder for heap slots does not open `collect:`. What opens it is the
first five together; the sixth and seventh are the owned reads (G.4); the eighth is outside D78's
rows and stays (E.3). The corpus's `collect:` itself, `SequenceableCollection >> collect:`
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
(stage 2's name for a guard that records and does not end the attempt; a word of the measuring build
alone), the **lever** (a separately built, separately kept change; ADR-026's word).

## Decision

### A. The evidence first: a two-stage study (slices WS-P7.1 and WS-P7.4; §34.4)

**A.1 What it is, and what it does not bound.** The largest lever is size M to L, the corpus today
loses 8 to 9 % under the flag, and "no conformance requirement promises that Level 0 improves
performance" (§34.4). So a measurement comes first, in two stages: **a census** (stage 1, A.2, A.3)
that needs no prototype and can close a lever by itself, and, only for the levers it leaves open,
**an eager prototype** (stage 2, A.5, A.6) that measures what the census cannot: how much of the
admitted work actually overlaps. Both are limit studies of one fixed execution under the reference
executor and count **interpreter steps**: deterministic, independent of the machine, needing no
quiet machine, no hold and no measuring lock. **What they do not bound**, stated once and binding on
every number below: a primitive is one step however long it runs
(`crates/mt-interp/src/exec.rs:118`) and a collection is none; processes interleave in seeded
quanta; and a program whose processes overlap (the fixpoint's `parallelCollect:`, whose workers
leave no helper free) has no elapsed-time reading here. So every number is a ceiling **in steps over
a program's work**, never a bound on elapsed time. A ceiling low enough can say "do not build"; no
ceiling can promise a win, which only J's measurement can. The word "bound" is used for nothing more
than that.

**A.2 Stage 1, the census (slice WS-P7.1, size S to M).** Cargo feature **`level0-bound`**, never
shipped, as `level0-stats` and `level0-trace` are not: every statement is `#[cfg(feature =
"level0-bound")]`, `scripts/check.sh` lints the feature, and the default build's `__TEXT,__text` is
byte for byte the same (C9.1's check). It instruments a **flag-off reference run** — `manytalk test`
or `run` with `--reference` and `MANYTALK_LEVEL0_BOUND=FILE`: no attempt issues and no Level 0 mode
runs, so it is no prototype — and records, at the return of every activation of a compiled method or
of a block evaluated by `value:` (a side stack of per-activation records, feature-only):

- `D`, the activation's inclusive steps: `Process.steps` at its return minus at its entry;
- `E`, the effect bits of its extent, set at each access: `w` (a store into storage older than the
  extent), `o` (a read of a slot of an object of the process's home tag older than the extent), `l`
  (a read of lent read-only storage), `s` (a shared read or write) and `g` (a primitive an attempt
  cannot run — no `Speculative` column or outside `L0Class::Admitted` —, `thisContext`, a signal, or
  a non-local return out of the extent). *Older than the extent*: the object's address below the
  worker's allocation mark taken at the entry of **that** activation, within one collection cycle
  (chunks come off the active space's bump pointer, `crates/mt-heap/src/alloc.rs`, and the reference
  executor has one worker). So `w` and `o` are per activation: at each access they are set on
  exactly the activations on the side stack whose mark lies above the object's address, and are
  never OR-ed from a callee into its caller. The Array a `collect:` allocates is older for the
  `at:put:` inside it and fresh for the `collect:`, as `Attempt::owns` tests against the attempt's
  root. Marks grow with depth, so one search finds the outermost such activation. `l`, `s` and `g`
  are set on every activation on the side stack. After a collection during the extent everything
  older reads "fresh", which over-admits and so keeps the census a ceiling (to be verified by the
  slice);
- `N`, the class of the caller's next bytecode at the return `pc`, an unconditional `Jump` followed
  to its target: `store` (`StoreReceiverVariable`, or the last operand of an `at:put:` or
  `basicAt:put:` send), `temp` (a temporary store), `push` (another operand is pushed first), `drop`
  (popped), `ret` (returned at once), `seen` (observed at once: any other send, a conditional jump).
  A `Dup` and any bytecode this list does not name count as `temp`, so that an unlisted shape
  over-admits.

Per lever *L*, **`F(L)` is the steps inside at least one activation *L* admits, at any depth** (the
maximal admitted activations' inclusive steps; Level 0 does not nest, shells never issue,
`crates/mt-interp/src/level0.rs:1083`, so a step is counted once whichever activation covers it):

| Lever | Admits an activation with |
|---|---|
| `broad` (today) | a method, `E` empty, `N` in {`temp`, `push`, `drop`} |
| `heap` | `broad`'s, and a method with `E` empty and `N` = `store` |
| `heap-blocks` | `heap`'s, and a block by `value:` with `E` empty and `N` in {`store`, `temp`, `push`, `drop`} |
| `owned` | `broad`'s, and a method with `E` = {`o`}, `N` in {`temp`, `push`, `drop`} |
| `heap-owned` | `heap-blocks` and `owned`, `o` also admitted for `N` = `store` |
| `borrowed` | `broad`'s, and a method with `E` = {`l`} |

Every simplification only over-admits, and nothing is subtracted: the static candidacy summary, the
operand rules, the predictor, the floor and the eight slots are ignored; a result that a temporary
carries (`temp`) counts for every lever, whatever later happens to the temporary, so `t := self f:
i. r at: i put: t` counts under `heap` as a store would; after a collection older objects read
fresh. `seen` and `ret` are left out because a result observed at the next bytecode, or returned at
once under ADR-022 D.5, can gain nothing however it is run. The one thing that could under-admit is
the fresh test, and the slice must test it: an object allocated inside the extent and read there,
also through a callee's accessor, never sets `o` on that activation. The window (C.6) admits
nothing new and has no row; stage 2 measures it. `broad`'s
row is printed for information and enters no rule.

**A.3 What the census reports, and its close rule** (open question 1). Per program *p*: `W(p)`, its
steps; **`f(L,p) = ΣF(L) / W(p)`**; **the census ceiling `C(L,p) = 1 / (1 − f(L,p))`**; the
distribution of admitted `D` (how long: under 200 steps, 200 to 2 000, more), the `N` classes'
shares (how much pure work is `seen` at once, which no lever opens), the effect bits' histogram,
no-record candidacies (K row 6), and from one timed run **`π(p)`**, the share of the program's time
inside primitives and collections (A.1's limit, printed per program).

*What `C` is.* A step outside `F(L)` stays on the continuation's own timeline under *L*, so the
steps of *p* under *L* are at least `(1 − f)·W` whatever the workers: **`C(L,p)` is the most *L*
could give *p* against the flag off at any number of workers**, in steps (A.1's limits apply). A
primitive is one step however long it runs, so `f` can understate the time inside an admitted
activation heavy in primitives; the close rule therefore adds `π`. `C` is read against the flag off
and nothing else: a flag-off run cannot see what `broad` overlaps (C9.1: 3
% of its accepted attempts overlapped anything), and a lever may also shorten waits for sends
`broad` admits (holders, the window) or save a drop's waste (`owned`), so `broad`'s admissions are
not subtracted anywhere.

*The programs the rule reads.* The suite's common tests and the soak's selection. The fixpoint stays
in the census for information only: its `ρ` is measured under `--parallel` while the census runs
`--reference`, and it has no elapsed-time reading (A.1).

**The census's close rule.** *L* is **closed** when **`1 / (1 − f(L,p) − π(p)) < 1.10`** on both
programs, the time inside primitives and collections counted as if *L* admitted all of it: then no
overlap, however perfect, could make either run the 1.10× faster than the flag off that B.3 asks.
Nothing else closes a lever. Against `broad` as built (`T_b = ρ(p)·W`, RESULTS "`corpus`": `ρ` 1.09×
on the suite's tests and 1.44× on the soak's selection) the same statement reads: *L*'s gain over
`broad` is at most `ρ` times that ceiling, which is below `1.10·ρ`, the gain the opening would
need: `ρ` cancels, so the rule can only close a lever that cannot pay. `broad`'s `f` and its
measured overlap are printed
beside `C` and enter no threshold.

**What the census can close, said before its numbers.** Every `f(L)` contains everything `broad`
admits (any effect-free send whose result is not observed at once, whatever its length), which on
the suite and the soak is expected to exceed 9.1 % (`C = 1.10`), so **the census will probably close
no lever**. A weak true rule is preferred to a strong false one: then stage 1 **reports** (where the
work is, how long the admitted sends are, how much is observed at once, by lever) and **stage 2
decides every lever**. A lever the census does close has no stage-2 numbers and stays closed unless
the administrator asks for its stage 2 (open question 2). If every lever is closed, stage 2 is not
built and the round ends by the stop off-ramp (L.6).

**A.4 The programs.** Under the reference executor, seed 1 (any machine gives the same counts).

| Group | Program | Read by |
|---|---|---|
| verdict (the rules read these) | the suite's common tests (`manytalk test --reference`, the 1 727 the forms have in common); the stage-6 soak's selection, one pass | both stages |
| information | `manytalk verify corpus <image> --fixpoint` (no verdict: A.3) | census |
| calibration (stage 2) | G.1's `kernels` (n = 2, 4, 8, 100 µs), L.1's `segment` (s = 1, 10), `Level0Workload seed:` over seeds 1 to 5 (F.3's independent sends) | stage 2's calibration; reported, never a verdict |
| target | K1 `collect` (G.1's row, 1 000 × 100 µs): `heap-blocks`; K2 `to:do: store` (`1 to: 1000 do: [ :i \| r at: i put: (self f: i) ]`, an inlined loop, 100 µs): `heap`; K3 K1 over an owned Array of owned objects, the body reading each element: `heap-owned`; K4 owned fan-out (the 4- and 8-way kernels over ordinary receivers whose bodies read their slots): `owned`; K5 a `TaskScope` child making eight independent long pure sends to an Array it borrows read-only: `borrowed` | stage 2 |
| control | C1 `inject:into:`, C2 `select:` and C3 `OrderedCollection add:` with 100 µs bodies: shapes no lever opens, each to read within 1.1× of 1× | both |

**A.5 Stage 2, the eager prototype (slice WS-P7.4, size M, only for levers the census leaves
open).** It measures overlap, in the same feature, under `--reference` and `--level0=broad`, one
scenario per run: every attempt runs to completion on the owner before the continuation's next
instruction (the owner-side path is the slice's: `run_level0_attempt` is private to the executor, so
the issue returns to the executor first), so the whole run keeps the reference order and
`level0_diff.py results` checks it against the oracle (a difference voids the run); no predictor;
the static summary and operand rules stay, with each scenario's admissions, soft guards that read
instead of dropping and soft barriers that do not resolve what the scenario allows. Scenarios, for
open levers only: `broad`, `window` (C.6), `heap` (`window`, soft holders in A.2's stores),
`heap-blocks` (`heap` and C.5's block candidates), `heap-return` (`heap` with a frame's return not
resolving, against C.9),
`owned` (the receiver rule lifted, `level0.rs:1398`, callees reading owned storage softly, without
the window), `owned-window`, `heap-owned`, `borrowed`.

*The clock.* Per process one integer `c`, advanced by the continuation's own steps. At an issue:
`start = max(c + h, H.next_free())`, `done = start + D·σ`, the slot's `ready = done`, `c += i`. At a
resolution: `c = max(c, ready) + a`. An advance (C.6) takes the prefix of live slots with `ready ≤
c`. `H` is a list of 14 helpers per process (all helpers assumed free for that process: the study
does not share them across processes, one more reason no number is elapsed time); eight slots.
**B1(L,p)** is `W(p) / Σ_processes c` under the costs below: `h` = 7 µs (a wake, A11.6's cheap end),
`i + a` = 1.37 µs (WS-P2.2), `D` under the floor (15 µs) inline, `σ` the `Speculative` mode's
slowdown taken from a **one-worker mode ratio** (one `level0_costs` run of a pure body on one
worker, flag on against off: never from a calibration row), steps converted through the program's
own rate.

*Calibration, one conclusion per outcome.* On the calibration rows, against WS-P6.3's measured
speed-ups: (1) a row where `B1(broad)` lies below the measured speed-up is **a defect of the
instrument**, fixed before any number is used; (2) measured / `B1(broad)` at least 0.6 on every row:
calibrated; (3) below 0.6 on some rows, not all: the model omits a machine cost of those rows (a
wake chain on a sleeping pool, efficiency cores; the 8-way's 0.69 is near), **the rows are named and
the verdicts' ratios read as usual**, no absolute B1 is quoted for those shapes and no conclusion
about the scheduler is drawn; (4) below 0.6 on every row: the model does not describe the machine,
**stage 2 decides nothing**, its numbers go to the administrator as information and the default is
the stop off-ramp (L.6).

**A.6 Stage 2's rules** (open question 1). Per lever *L* open after the census, with the ratio
**`r(L,p) = B1(L,p) / B1(broad,p)`** (every verdict reads this ratio, per program; `broad`'s own
gains cancel), the bar of a verdict program being **`b(p) = 1.10·ρ(p)·1.15`** (the suite's 1.38×,
the soak's 1.82×; the 1.15 a judgement, not a derivation: a real mechanism falls below any ceiling,
and the ceiling must clear the opening by more than the rows' spread):

- **Do not build *L*** when `r < 2×` on every target program of *L* (A.4): it cannot pay even where
  it was designed to.
- **Confirm *L*** when `r ≥ 2×` on a target and `r ≥ b(p)` on at least one verdict program.
- **Otherwise the administrator's** (open question 2), which takes precedence over everything else
  in this list: a target pays and no verdict program reaches its bar, whether it falls short by a
  little or by everything. **The administrator decided it (D79): such a lever is deferred**, not
  built now and not rejected, and re-measured later with a larger corpus ("The administrator's
  decisions" at the end).
- **The marginal rule**: a lever added to another (`heap-owned` to `heap-blocks`, `owned-window` to
  `owned`) is built only if its `r` over the scenario it adds to reaches 1.05× on a program, and
  separately on a target by the rule above.

**A.7 What it costs.** Stage 1, size S to M: per-activation records in a measuring build, one run
per corpus program, a few runs per kernel, deterministic, in parallel on the release machine's
cores; no Windows machine. Stage 2, size M, only if needed. Output: `RESULTS.md`'s section "ManyTalk
0.3: the Level 0 levers' two-stage study" (its heading names no §34.4 baseline, ADR-022 G.1's rule),
A.3's and A.5's tables, the calibration's outcome, the verdict per lever by A.3's and A.6's rules
and a per-method attribution of the census's admitted work (the corpus's review's input, as C9.1's
was).

### B. The honest expectation (ADR-028 L.2's form; for the README and the CHANGELOG)

**B.1 What each lever could speed up.** Named before the numbers:

- *heap-blocks* (C): a long pure computation over values or read-only data inside a `collect:` — the
  block a pure long send of its element — or inside `1 to: n do: [ :i | array at: i put: (… long
  pure …) ]`, whose results land in owned storage read only after the loop. At best eight
  overlapping sends per chain (the window), 15 workers beyond that.
- *owned* (D.1, undesigned): a callee that reads the process's own data, unchanged while it runs — a
  wide fan-out over owned receivers, the elements of a `do:` over an owned collection; a recursive
  `sorted:` at most about 1.85× at the top (shells never issue).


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
README then says so in those words (an outcome in which only kernels pay is not an opening). The
README's sentence, should the corpus stay closed: "the levers speed up long independent pure work
inside `collect:` over values; the corpus has almost none of that and gains nothing from them".

**B.4 The expected outcome, stated before the numbers.** The study is expected to report
`heap-blocks` and `owned` paying on their target kernels and the corpus group reading low: C9.1
found 3 % of accepted attempts overlapping anything and no corpus method of G.3's shape.
*Heap-blocks on the corpus* is most likely under 1.10× (a `collect:` of long pure bodies over values
is rare); *owned* is the likeliest to reach the corpus (most guard drops in C9.1 are reads of owned
storage). This record says so now so that a "do not build" is not read as a surprise, and so that
the study is not designed to confirm.

### C. Heap-slot deferred references, if built (M row 1a; §25; ADR-022 D.2; ADR-028 H.2)

**C.1 What is built, and the size.** Three separately sliced parts that only together open
`collect:` (Context): the window (C.6, WS-L3.1), holders in owned slots with the store's operand
rule (C.2–C.4, C.7, C.10, C.11, WS-L3.2) and block-value candidates (C.5, WS-L3.3). **No syntax**
(D6; ADR-022 A.5): a `collect:` is unchanged. Details beyond what A.3 and A.6 need wait for their
result (C.12).

**C.2 Which stores may hold a deferred reference.** A store of a deferred reference in the
`Level0Chain` mode may stand as a **holder** instead of resolving when it is
`StoreReceiverVariable`, `PopStoreReceiverVariable` or C.4's store, into an **owned, mutable object
of the process's home tag** (verdict `Owner`; not a value, not tag 1, not region 0 or a shared
region, not a `Context` or other runtime object, not a weak or ephemeron object, not another turn's
actor state) in a **pointer slot**. **Owned, not fresh**: `collect:`'s result Array predates the
chain (Context), and the safety needs no freshness: only the process can reach the slot (§4), every
other reach is an authority operation, which is a barrier. Every other store of a deferred reference
resolves first, as today (`chain_store`).

**C.3 The check at a slot read: in `Level0Chain` alone.** A deferred word in a heap slot exists only
while its chain is open (a closed chain has forwarded or discarded them, C.7, C.11), so the read
side's test lives only where a chain is open: on `PushReceiverVariable` and on the store's and the
read's primitives, as a test of the value already loaded. A hit is an observation: the chain
resolves first and the instruction executes again (`chain_barrier`). `Level0` needs no test (no live
slot under `broad`, no holder under `restricted`); `Plain` and `InAttempt` never meet one (every
chain closes first). **The primitives keep the transactions' code untouched**: the chain's
primitives run the `fun_in_attempt` column (`send.rs`: `M::IN_ATTEMPT || M::CHAIN`), so the chain
gains **a column of its own, `fun_in_chain`, for `basicAt` and `basicAtPut` alone** (C.4), read only
under `M::CHAIN`; every other row keeps `fun_in_attempt` and `tx_costs` are guard rows (J.3).
`Speculative` never reads a holder (a callee reads no owned storage).

**C.4 Primitives: default-deny, not a hundred-row audit.** While a process has a live holder (a
counter of the chain's record), its `Level0Chain` send path treats **every primitive as a barrier**
— `level0_chain_park_send`, the existing path — **except an allowlist audited by hand**: `Pure` rows
touching no heap object beyond operands the send path resolves; `blockValue` alone (the other
`LEVEL0_BLOCK_ROWS` read an Array's elements: `primitives/blocks.rs:66`, `performWithArguments`, the
safe callables); `basicSize`; `basicAt` (C.3's test) and `basicAtPut` (C.2). `instVarAt`, which
`level0_chain_barrier` admits, is caught by this gate and resolves. So the 104 rows L1.1 classified
are not audited for reading a deferred word: the audit is the allowlist, each row with a test (I.5),
and a primitive outside it only resolves sooner (§24.6, §25.2).

*The store's operand rule* (cause 3). `Array >> at:put:` stays a compiled method; nothing in the
corpus or the image changes (`Plain`'s path is untouched, H.1). In the `Level0Chain` mode, `send_in`
recognises the send resolved to **that method's identity**, the image's `Array >> at:put:` looked up
once per code epoch (a redefinition stops matching and its operand is observed as today), and to
`basicAtPut`, and when the only deferred operand is the value it runs C.2's store directly, skipping
the wrapper's frame: a deferred receiver or index resolves first, and any other send's deferred
operand resolves first, as today. All in `M::CHAIN`'s branch of `send_in`, compiled away elsewhere.

**C.5 Block-value candidates (cause 2).** A send resolved to `blockValue` with a receiver admitted
by ADR-022 B.2's manifest rule (`level0_admissible_block`) and operands admitted by C.1 is a
candidate under `broad` only. The attempt's shell starts by activating the block; the deferred
reference stays on the `value:` caller's stack, in `collect:`'s own frame, so no frame boundary is
crossed (C.9). The predictor's key is the compiled block, and **the block's own static cost hint
does not apply** (`level0.rs:923`'s `HAS_LOOP || sends >= 4` would refuse `[ :x | bench body: x ]`,
the row this lever exists for): the predictor's floor and zero-overlap lessons decide, per block.
**Its cost is a per-block lookup on every `value:` under `broad`** (the method cache's summary byte
is per class and selector, the same for every block), a probe of the predictor's two-way set, in
`Level0` and `Level0Chain` only, under the form `broad`; `restricted` pays one form test on
`blockValue`'s path. Measured in J.3's price.

**C.6 The sliding window: an advance (cause 5; §23.7.4; ADR-028 D.1, B.4).** At a candidate send
with a full table, under the chain, the owner first **advances**: D.1's resolution over the longest
prefix of live slots that are `Done`, accepted and released (D.3's step) and freed; only then, if no
slot is free, the send runs inline. A resolution may stand at any instruction boundary (ADR-028
B.7), and an advance never waits (§26.2 has no path; §26.1 advances with every release). **The
window's bound: the chain's segment index is a byte** (`Level0Issue.layer`, `ChainMarks.released`)
and layers clear only at close, so a window that never empties would overflow them, and its released
entries still count against `LEVEL0_CHAIN_ENTRIES`: **an issue that would take the layer index past
`255 − LEVEL0_SLOTS` (247), tested at the layer's push, or the chain's entries past their cap,
resolves the chain whole first** — a bounded, short wait for the live slots, the eight slots an
advance frees being the reason the test is not at the advance — and the next issue reopens it. A
full retirement of released layers is the alternative, should WS-L3.1's numbers ask. The window is a
lever of its own (WS-L3.1): the `owned` lever without holders needs it (A.5, L.2). In `collect:` of
a thousand elements at most eight overlap.

**C.7 Forwarding: a holder list per slot, no heap-wide rewrite (§25.3).** Each `Level0Issue` gains
`holders: Vec<(Oop, u32)>`, reserved before the store it records (`try_reserve`, ADR-028 B.4), a
root traced with the slot. At a slot's acceptance: for each holder still holding this very deferred
word (generation included), the result is written; an overwritten holder is skipped; **and the old
values of the undo entries of this and every later segment are scanned, each that holds the very
word replaced by the result** (`level0_accept_slot` already substitutes into later slots' snapshots,
`level0.rs:1625`; C.11). So resolution forwards and exchanges nothing else, as §25.3 asks.

**C.8 Resolution points, boundaries, completion, reflection.** Under default-deny every operation
that walks or copies an object's slots resolves first, or is a Smalltalk loop whose `at:` hits C.3's
test. Boundary validation, transfer and completion: their primitives are not on the allowlist, so a
value or a transfer never sees a holder (`CompletionError::DeferredReference` stands as the proof).
Reflection (§28.1) is a barrier. Another process reaches none, by ownership. §25.2's list is covered
by C.3 and C.4.

**C.9 D.5 is not relaxed: the rewind points are as they were.** C.5 keeps the deferred reference in
`collect:`'s frame, whose loop's iterations are its segments; holders are owned slots under rewind
points that do not move; and `collect:`'s return resolves the chain first, so its caller receives an
ordinary Array. The alternative — a block frame's return carrying a deferred reference across frames
— needs a frame-pop log over the rewind points; stage 2's `heap-return` scenario measures what it
would add. Default: not built.

**C.10 ADR-001's tag, the collector, the image.** The pattern (`TAG_DEFERRED`) and the payload
(ADR-022 D.1) are unchanged. `Heap::set_slot`'s debug assertion against a deferred word
(`crates/mt-heap/src/lib.rs:960`) keeps its meaning by one new accessor used by C.2's store and by
`replay_undo`'s `Undone::Oop` arm (`transactions.rs:895`, whose old values may hold a deferred word
of a slot not yet accepted: H-1). The collector passes a deferred word (`fwd`,
`crates/mt-heap/src/gc.rs:380`: `!w.is_reference()`). The holder lists and the undo log are roots
already. `Heap::save` refuses while an attempt is attached: no deferred word reaches an image.
**Runtime layout 10 unchanged**: the test is on the value read, not a header bit.

**C.11 The chain's undo log, recovery and the invariant.** A deferred word of slot *k* exists only
after slot *k*'s issue, so it can enter a heap slot, or an undo entry's old value, only in segment
*k* or later. **H-1: at every instant, every occurrence of a deferred word of a live slot *k* — in a
heap slot, in an undo entry's old value, in a later slot's snapshot, in the issuing frame's region —
is in the reach of *k*'s acceptance and of the recovery that discards *k*.** Its acceptance reaches
heap slots through the holder list, undo old values through C.7's scan (of segment *k* and later: an
older segment's log cannot name it), snapshots and frames through ADR-022 D.4's substitution. A
recovery from slot *j* (any cause: a drop, a failed release, cancellation, the frontier) replays the
undo log from *j*'s mark, ending with slots at their pre-segment-*j* values; those can hold a
deferred word only of a slot before *j*, which is accepted, its word long substituted in every live
old value, so no dead word comes back. The case of a later segment logging *d_j* as an old value,
*j* accepted and the later segment dropping, is thus closed. `level0_holder_model` checks it (I.4).

**C.12 What waits for the result.** On a confirm: the holders' reservation and cap, whether C.6
releases as today (the releases already validate), and the window's retirement of released layers.
On any other outcome none of it is built and this section stands as the record of the design. Size:
M for holders with the allowlist, S for the window and S to M for block-value candidates, far from
ADR-028's "size L of primitive audits".

### D. Owned reads and borrowed read-only storage under validation

**D.1 Owned reads under validation (ADR-028 G.4; §23.3, §24.3): undesigned here.** This record
**does not design them**, because the obligations below were not met by the proposal and could not
be met soundly in this round: the census and stage 2 measure the lever; **if a study confirms
`owned`, a design amendment and a question for the administrator come before any slice.** The
obligations a design must meet: (i) a **hand-over**: an owned slot the owner writes after the issue
is read by the helper with no synchronization, so the referent's header and length may be stale on
arm64 (ADR-015 §2 needs a row for it; a per-word relaxed load is not enough); (ii) **the view**:
§23.5 calls acceptance-only validation insufficient unless another mechanism keeps the tentative
view and memory safety: a callee on an incoherent view must not fault or fabricate; (iii) a
**recovery that discards a label a callee can reach** (`level0_chain_admits` exists for that reason,
ADR-019 B.7): today a recovery discards labels before it abandons later slots
(`crates/mt-interp/src/level0_chain.rs:938`, `:952`) and does not wait, so a design adds an
abandon-and-acknowledge before the discard, for every read of a slot, not operands alone; (iv)
**divergence**: an attempt on an incoherent view can loop for ever and its owner parks on it for
ever (`Wait(slot)`, `:484`), so a step budget or a drop while the owner waits (§26.1). The sketch of
ADR-028 G.4 (a read record compared at acceptance against the undo log's old values) stands as the
validation it would use. The admission foreclosure stands too: since WS-L1.6 a home-tag receiver
whose method pushes `self` is refused at candidacy (`level0.rs:1398`, cause 6): the `owned` scenario
of A.5 lifts it, and a `sorted:` is at most 2-way at the top (shells never issue, `:1083`), so the
target is K4, a wide fan-out, not `sorted:`.

**D.2 Borrowed read-only storage under validation (M row 1c; ADR-028 I.3; ADR-022 B.2, F.5):
undesigned here, as D.1 is.** Not built by default, and **if a study confirms it, a design amendment
and a question for the administrator come before any slice** (WS-L3.5 is gated the same way). The
obligations are those of D.1 in the lent case: acceptance-only validation is insufficient without
another mechanism (§23.5); a helper's read of a slot written through a lease needs a hand-over
(ADR-015 §2); a callee can diverge on an incoherent view, for instance after a revocation (§26.1),
and its owner parks on it; a recovery's discard must wait for what a callee can still reach; and a
read recorded as a witness (the lease, its state version) validated at acceptance reopens
`F-34.3-192`'s accepted stance, the administrator's.

**D.3 Is either worth it without the other?** Independent in mechanism and target: owned reads open
the process's own data, the corpus's most-seen guard (C9.1); borrowed reads open only children's
reads of lent input, a shape the explicit forms already parallelise. The study measures each alone
and together.

### E. Adaptive precision, cluster-aware helpers, and what stays out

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
to a process. (iii) No slice's numbers ask for it (A.5's calibration, should it read a gap on an
8-way row, names a gap in the model, not a verdict on the scheduler). So: deferred, with the Windows
processor groups, to the platform round (M row 3b), which is where a machine with control exists;
the record keeps H.5's numbers.

**E.3 The block barrier stays (ADR-028 C.1, I.1 row 11, O.6; the Context's cause 8).** A lever that
lifts it (a store into a materialised frame logged, materialisation recorded per layer and undone)
is not in D78's rows, and a deferred word in a `Context` would contradict C.2, so it would have to
resolve there. It is left out of this round and recorded here, for a later round that wants to ask.

**E.4 What a JIT would change** (the administrator, 2026-11-08: "JIT will probably still change
things"; no JIT is designed here). Of each lever's value and cost:

| Lever | Its value under a JIT | Its cost under a JIT |
|---|---|---|
| Window and block-value candidates, holders (C) | survive: overlap is a property of the program; bodies get faster, so fewer sends clear the floor (15 µs), the fraction by the JIT's own gain | the interpreter's checks (C.3, C.4) are re-expressed in compiled code; the bookkeeping survives |
| Owned reads (D.1) | survives | the log's append and the barrier verdict are interpreter-cost; a JIT can make them cheap inline |
| Borrowed reads (D.2) | survives | as owned reads |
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
- The study (A) and the keep rules (J) measure the levers one at a time; no second flag value is
  needed for that, a lever's branch is measured against the base.

Rejected: `--level0=wide`/`--level0=levers` beside `broad` (a fourth form to gate and to explain,
and in the statement); a lever selected by a runtime flag inside `broad` (`--level0=broad,heap`: a
test matrix with nothing to gain at this size, §34.4 promising nothing). **Whether bare `--level0`
moves to `broad` stays where D74 item 1 left it**: not in this round.

**F.2 The statement.** If any lever is kept the statement of the next release
(`docs/maintain/conformance.md`, ADR-028 A.4's form) gains one clause on `broad` ("…and, with
`--level0=broad`, deferred references may stand in slots of owned objects while their chain is
open…") and the Level 0 row's cell is unchanged; `StagedConformance`'s fields are unchanged. If none
is kept the statement is unchanged. Level 0 adds no syntax (D6): no selector, no pragma, no
annotation (ADR-022 A.5; D51 stands); a standard Smalltalk program is unchanged, so there is no
standard form to show and no desugaring.

### G. The idle costs (D76 item 3, D77 item 2)

**G.1 What stands: two limits against different bases.** G.5 (ii): `restricted`'s idle cost
**against the flag off** at most 2 % on the `Plain` loop, "stands for later releases" (D76 item 3).
L.5 (ii): `broad` **against `restricted`** at most 2 % on G.1's kernels and on the `Plain` loop. On
0.3.0's candidate `restricted`'s reads +2.72 % (the median of five placements, each the median of
three sizes: WS-P6.3's Hold G1; +2.07 to +4.17 % over the 15 readings) and `broad`'s against
`restricted` +2.03 % and +2.72 % on two of the twelve kernel rows, the other ten and the `Plain`
loop within 2 %. D77 item 2 accepted those for that release alone.

**G.2 What the next release must meet (the default, open question 3): the two limits as they stand,
2 % and 2 %.** The method is fixed before the number, for each reading alone and with no limit
changed: `restricted`'s idle cost is read as **the median of five placements** (L0, L1,
`placement-2`, `-3`, `-4`), each placement the median of the three sizes, medians of 5 alternating
runs, one reading per commit (WS-P6.3's method), which removes the "second reading" ambiguity 0.3.0
had; `broad` against `restricted` is read **per kernel row and on the `Plain` loop, each within 2
%**, at the bench's µs resolution (WS-P7.2; 0.3.0's two rows over the limit stay over it: this
reading passes nothing retroactively).

**G.3 One bounded look (WS-P7.2, size S; D75's form).** Where `restricted`'s `Level0`-mode idle cost
sits: `step::<Level0>` and `send_at::<Level0>` beside `Plain`, by machine code and by the idle row
over five placements; suspects are the per-`Send` byte test, the `level0_live` loads and `exec`'s
outcome tree (the step WS-P6.4 found moved the flag-off cost, not the idle cost). One fix attempt,
kept only if the idle median improves by at least 1 point with the flag-off rows holding (ADR-026
A.1). No open-ended root-causing (the administrator, 2026-11-08; D75). The bench's `idle-broad` rows
report µs.

**G.4 If the limits cannot be met** (likely by a bounded look: the readings are 0.7 to 2.7 points
over, and the fix WS-P6.4 tried moved the flag-off path and not the idle cost), **the
administrator's choice, and until then 2 % stands**. Options, each stated with its cost (open
question 3, in full, with what still waits under each): (a) keep both limits; a release with the
flag waits for a fix; (b) raise `restricted`'s limit against the flag off (only that limit;
`broad`'s against `restricted` stays 2 % per row) to the measured median plus one spread, at most
3.5 %, recommended, because the flag is off by default, the cost is the interpreter's loop and the
JIT will change it (the administrator's word, D76 item 3's clause), and a limit the engine cannot
reach buys a yearly exception; (c) a per-release exception, as D76 and D77 made. A default never
overrides an administrator's decision: (a) holds until they choose.

**G.5 What the levers may add: one cumulative ceiling, on one method.** All levers kept in the round
together may raise `broad`'s idle cost on the `Plain` loop (against the flag off, by G.2's
five-placement method) by **at most 1.0 point over the round's base**, the base and the candidate
measured side by side in one hold, and a breach reads only when at least four of the five
placements' paired differences exceed the 1.0 point (WS-P6.3 read about a point of spread between
placements and readings; a smaller threshold is noise). `restricted`'s reading must not move beyond
its own spread on the same method (the levers add at most C.5's form test to it, H.1). J.3's
two-layout rule binds the flag-off guard rows; this ceiling is read by G.2's five placements, as
J.3's price column says.

### H. Flag-off invariance (ADR-022 D.6, F.6; ADR-028 C.6, L.3, L.4; ADR-026 A.1)

**H.1 How each lever is kept out of `Plain`, and all but one test out of `Level0` and of
`InAttempt`.** Every arm of C and D sits behind `M::CHAIN` or `M::SPECULATIVE`, or in `level0.rs`,
`level0_chain.rs` and `primitives/speculative.rs`, reached only from those modes, compiled away in
`Plain`. `InAttempt` shares one code with the chain's primitives (`send.rs`: `M::IN_ATTEMPT ||
M::CHAIN` picks `fun_in_attempt`), so C.3's test and C.2's store live in `fun_in_chain`'s two
functions, never in `fun_in_attempt`'s, and `tx_costs` is a guard row (J.3). Concretely: C.3's test
only in `Level0Chain`'s read paths; C.4's gate and the store's operand rule only in `send_in`'s
`M::CHAIN` branch; C.5's candidacy test only where `M::LEVEL0` (never `Plain`) and, in `Level0`,
only on the `blockValue` path and under the form `broad`; C.6 in `level0_consider`. **The WS-P6.4
rule, written down**: no new variant of `Exec` or `Step`, no new arm in `exec`'s or `step`'s match
reachable from `Plain` — the one step at WS-L2.1's merge cost +1.79 % flag off because `Exec` gained
a variant (D76 item 2's fix moved it behind `M::CHAIN`). A lever that cannot obey this is reworked
before it is measured.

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

**H.3 The study's feature (A.2) is shown the same way**, by the text section's byte equality.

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
releases standing); and **`owned-reads`** (once D.1 is designed: a callee reading owned data the
continuation writes, the digest under both orders: the store after the callee's read and before it).
The workloads' seeds and checks are as ADR-028 K.3's.

**I.3 The trace check (ADR-028 K.2).** Holders are owned storage, outside §21.2's shared projection,
so the recorder needs no new event for them; K.2's checker runs unchanged. A callee's owned read
validated at acceptance is also owned. The deterministic form gains two runtime-internal checkpoints
(corpus choices; ADR-011 A.1 rule 5): **`#level0Forwarded`** (after a slot's holders are forwarded,
before the segment's release) and **`#level0Advanced`** (after an advance's last release), both
arrival-only, with ADR-028 R.2's rules.

**I.4 The model check** (`level0_chain_model`'s precedent; ADR-015 §6): **`level0_holder_model`**,
`stateright`, of one owner, two slots and owned locations: a store of a deferred reference as a
holder, an overwrite of it (its old value logged), the callee's completion and acceptance with
forwarding and the scan of later undo entries, a recovery of a later or an earlier slot, an advance.
Invariants: H-1 over the log (C.11); no location or undo entry holds a deferred word of a freed
slot; forwarding writes only a location still holding the very word; a recovered segment's locations
hold exactly their pre-segment values; nothing forwarded twice. Seeded defects each found: a skipped
undo entry; a holder in the wrong slot's list; forwarding without the stale check; an advance that
frees a slot before its segment's release; the acceptance's undo-entry scan omitted (a replayed dead
word). It covers no weak-memory publication and no divergence, which only D.1 would need and D.1 is
undesigned.

**I.5 The tests the levers add where no specification row asks** (`Conformance-LevelZero`, skeletons
in the round's slices; corpus choices; §25.2's list as the guide, as F.6 and ADR-028 N.3's were):
`LevelZeroHolderTest` — a holder's read observes it (the operand coverage of §25.2: a receiver, an
argument, `==`, `identityHash`, a primitive operand reached through C.3); an overwrite leaves no
forwarding effect, and a recovery after one leaves no dead word; a `printOn:`, an `asReadOnlyCopy`,
a value completion, a transfer and a fork capture over a holder resolve first; a weak or byte object
refuses a holder; a collection during a chain with live holders; each allowlist row with one test.
`Level0AdvanceTest` — a `collect:` longer than the window, its prefix released with the rest open; a
recovery of a later segment after an advance retains the earlier releases; `#level0Advanced`
scripted. Block-value candidacy's operand tests beside F.6's. All under both executors, over the
runner's seeds, with `Level0Case >> forgetPredictions` first.

**I.6 An independent soundness review is a step of the plan, unconditional** for every slice that
changes what a speculative read or a slot may hold (WS-L3.2 holders, WS-L3.3 block-value candidates,
and WS-L3.4 owned reads and WS-L3.5 borrowed reads once designed): before the slice's merge, which a
blocking finding stops, an independent agent, given the code and C, D, H, I, reviews the holder
lifecycle against §25, the undo log's ordering against H-1, default-deny against §25.2, the model's
seeded defects, and the absence of any path by which a deferred word reaches `Plain`, `InAttempt`,
an image, another process or a `Context`, and for a callee's reads the obligations of D.1 and D.2.
Findings are applied or ruled on by the integrator before the merge, as M9's were, and recorded
here.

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
target); **`store`** (K2's shape); and the existing `segment`, `kernels`, `release`, `recover`,
`thrash-broad`, `idle-broad`, `corpus` rows as guards.

**J.3 The keep rule, per lever** (ADR-026 A.1's form: kept when (i) its threshold holds at both
layouts, below 1 − σ; (ii) no ρ above 1 + σ on its target rows or the guard rows; (iii) its price
holds). Unlike ADR-028 L.5, **the win is required**: stage 8's rows do not need a lever, so a
lever's only reason is its measured gain (ADR-006's "measured §34.4 win", in its original form, for
levers).

| Lever | Target rows, 15 workers, both layouts | Guards | Price |
|---|---|---|---|
| window + heap-blocks (C) | `collect` 100 µs ≥ **4×** (window 8, ideal 8; half is G.5's reason), `store` ≥ 4× | ADR-026 A.1's guard rows, `tx_costs` among them; `segment`, `kernels`, `release`, `recover` within spread; `thrash-broad` ≤ 1.5×; `corpus`'s rows no worse than the base beyond its paired range | G.5's cumulative ceiling, on its five-placement method; no flag-off cost; compiled out of `Plain` and out of `InAttempt`'s `fun_in_attempt` (H); `collect` 10 µs no loss |
| window alone, for an `owned` lever | the targets of the lever it serves (its own target rows are that lever's) | the same | the same |
| owned reads, once designed (D.1) | K4's row ≥ **2×** | the same | set by the design amendment |
| borrowed, once designed (D.2) | K5's row ≥ 2× | the same; `F-34.3-192`'s rows | set by the design amendment |

A lever's keep rule is only for a lever the study confirmed and the administrator took. **If a lever
keeps on its kernels alone** — its target rows met, B.3's corpus row not reached — J.3 does not
decide it: the numbers go to the administrator, the lever deferred by D79 unless they decide
otherwise, and is not merged. A lever's kept/not-kept binds on the numbers above; a confirmed
lever's corpus row (B.3's) is reported either way.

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
| 1 | Heap-slot deferred references | M row 1a; ADR-022 D.2, open question 10; D74 item 4 | **conditional (C)**: built only on the study's result and the administrator's decision; slices WS-L3.1 to L3.3 |
| 2 | Borrowed read-only storage under validation | M row 1c; ADR-022 B.2, F.5, open question 11; D74 item 5 | **undesigned (D.2)**, as G.4's owned reads: built only if the study confirms it and after a design amendment and a question for the administrator; otherwise recorded with its reason (M row 1c closed) |
| 3 | Cluster-aware helpers | M row 1f; ADR-022 H.5 | **deferred** to the platform round (E.2): no control on the release machine |
| 4 | What would open the corpus (with G.4, C.3) | M row 1h; C9.1's "what would open the corpus" | **this record** (A, B); G.4 **undesigned, a design amendment and a question for the administrator on a confirm (D.1)**, C.3 **not built (E.1)** |
| 5 | D75 item 2: the two snapshot observations | ADR-028 D75, WS-L2.1 departure 8, WS-H5.2 note 1 | **folded into WS-L3.0 on "confirm"** (the first lever slice needs a chain's state in the processes view); on the stop path **deferred** with D75's reason unchanged |
| 6 | The predictor record of a method never sent | "Verification at the release", follow-up 1 (`Level0Fixture sumTo:`) | **slice WS-P7.1** counts it (A.3); a fix only if it costs ≥ 1 % of candidacies on any corpus program or kernel (a second way or a replacement rule; the fix then a separate small slice after WS-P7.1). **Met on 2026-12-08, fixed by slice WS-K69** (the replacement rule; the notes at the end) |
| 7 | A plan test pinning `planned` for rows its gate records | "Verification at the release", follow-up 2; 36c8d8e2, 700b76a8 | **slice WS-K13**: `test_stage_plan.py` reads a row's status from the matrix (`planned` or `passing`), the third time a gate is failing on the pin |
| 8 | The browser legs before the gates | "Verification at the release", follow-up 3 | **slice WS-K13** (a line in `docs/maintain/conformance.md`'s "The release gate"; the integrator's rule, no new code) |
| 9 | D76 item 4: the flag-off rows beyond their spread | D76 item 4; "Rows beyond 0.2.2's range" (RESULTS) | **recorded**: re-read by the next release's baseline (J.5) and named; no fix slice (D75); the `Plain` rows' reading now 0.978–1.014 of 0.2.2's |
| 10 | `resolvedByBound` counts B.7's two cases | WS-P6.2 finding 3 | **slice WS-K13**: the step bound and the pick's end counted apart (`resolvedByStepBound`, `resolvedAtPickEnd`; corpus choices), `RuntimeDiagnostics levelZero`'s field split |
| 11 | The n = 2 kernel's slow mode under `restricted`; `release`'s k = 4 row bimodal | WS-P6.2 watch item 3, finding 2 | **recorded, undug** (the administrator's steer at 22:29, D75): interpreter-scheduling transients, read if the JIT changes this |
| 12 | `idle-broad`'s ms resolution | WS-P6.3 departure | **slice WS-P7.2** (the bench reports µs) |
| 13 | `tm_costs`' read-version-extension row beyond 0.2.2's range; the 13 or 14 other `Plain` functions WS-P6.4 did not compare | WS-P6.2 watch item 2; WS-P6.4 Part 2 | **recorded** with D75's stance; read again by the next baseline |
| 14 | M rows 1d, 2 (Level 0 inside transactions) | ADR-028 M | **stay deferred** to the transactions' Level 0 round |
| 15 | M rows 3b, 4a to 4c (the platform round), M10 | ADR-028 M | **stay deferred** |
| 16 | The block barrier (lifting it) | ADR-028 C.1, I.1 row 11, O.6 | **left out**: outside D78's rows; recorded (E.3) |

Sixteen rows: conditional lever designs (rows 1, 2; G.4 in row 4), not built with the question
closed (row 3, C.3 in row 4), small slices' items (rows 6, 7, 8, 10, 12), a fold (row 5), recorded
(rows 9, 11, 13) and re-confirmed deferred or left out (rows 14, 15, 16). What stays open after the
round: the levers the study closed (recorded with their numbers) and the rows that remain deferred.

### L. Streams, rounds and slices (ADR-022 L; ADR-028 O)

**L.1 Size.** The stop path after stage 1, which A.3 says is unlikely: S to M (WS-P7.1) with S
(WS-K13, WS-P7.2). The likely stop, after stage 2: M more, so M in all. The confirm path: L in all,
the largest slice M (WS-L3.2). The levers' designs above are
written only to the rules' need; the slices fill in.

**L.2 The streams** (`docs/maintain/development.md`'s table; the letters numbered on):

- **WS-P7** (performance): WS-P7.1 the census (`level0-bound` hooks as small feature-gated changes
  in WS-L's files, WS-D9.2's and WS-P3.7's precedent;
  `crates/mt-conformance/benches/level0_bound.rs`, `tools/level0_bound.py`; `RESULTS.md`); WS-P7.2
  the idle costs' bounded look and the bench's µs rows; WS-P7.3 the confirmed levers' measurement
  (J); WS-P7.4 stage 2 (only for levers the census leaves open); WS-P7.5 the flag-off baseline on
  the candidate.
- **WS-K13** (fixes, round 1, size S): K rows 7, 8 and 10 (files: `tools/`' tests,
  `docs/maintain/conformance.md`, `mt-interp`'s counters, as small changes).
- **WS-L3** (Level 0, round 2, only for confirmed levers): WS-L3.0 vocabulary (integrator); WS-L3.1
  the window (C.6); WS-L3.2 the holders and the store's operand rule (C.2 to C.4, C.7, C.10, C.11);
  WS-L3.3 block-value candidates (C.5); WS-L3.4 owned reads and WS-L3.5 borrowed reads (D.1, D.2;
  each only after its design amendment and the administrator's question). Files as ADR-028 O.2's
  WS-L (`exec.rs`, `send.rs`, `lib.rs`, `transactions.rs`, `level0.rs`, `level0_chain.rs`,
  `primitives/mod.rs`, `primitives/objects.rs`'s `fun_in_chain` pair; `mt-process`'s `level0.rs`;
  `mt-heap`'s one accessor).
- **WS-D10** (conformance, round 2): WS-D10.1 skeletons (I.5) and `level0_holder_model`; WS-D10.2
  the workloads and `level0_diff.py`.
- **WS-H6** (documents): WS-H6.1 (round 1: O's plan, `docs/maintain/development.md`'s rows of the build and
  the streams); WS-H6.2 (round 3).

No WS-A, B, E, F, G, N or W slice; no syntax, no compiler analysis, no image format change; the
corpus is untouched but for K row 10's split field.

**L.3 The vocabulary slice WS-L3.0** (integrator, S, only on a confirm): `Level0Issue.holders`
empty, the `fun_in_chain` column empty, `level0Stats`' new fields and the two checkpoint names (I.3)
declared, and K row 5's diagnostics observations added; no execution behaviour changed. On the stop
path none is made.

**L.4 The rounds and their orders.**

- **Round 1 (the evidence)**: **WS-K13** first (smallest; `level0.rs`'s counters), then **WS-P7.1**
  (the census, its feature-gated hooks in `exec.rs` and `level0*.rs`), then **WS-P7.2** (the idle
  look; its one fix attempt, if kept, on P7.1's tree); **WS-H6.1** any time. Each later slice
  rebases. **The first go/no-go** reads A.3 (it may report only: A.3).
- **Stage 2 (WS-P7.4)**, built only if a lever is open after the census: then **the second
  go/no-go** reads A.6, and G's reading goes to the administrator beside it (open question 3).
- **Round 2 (only confirmed levers; the order is fixed)**: WS-L3.0, then, as the confirmed levers
  ask, **WS-L3.1** (the window), **WS-L3.2** (holders; **the review I.6 before its merge**),
  **WS-L3.3** (block-value candidates, with its review), **WS-L3.4** and **WS-L3.5** only after
  D.1's and D.2's design amendments and their questions for the administrator; WS-D10.1 first
  (skeletons skip until their slice), WS-D10.2 with the levers; **WS-P7.3** per lever, in merge
  order; at the end **the Windows check** (N). A confirmed `owned` lever without `heap-blocks`
  builds WS-L3.1 and WS-L3.4 alone: the window is its own slice, and A.5's `owned` and
  `owned-window` scenarios bound it with and without it.
- **Round 3 (the release)**: WS-P7.5, WS-H6.2, the gates, the acceptance, the tag (M).

**L.5 The critical path**: this record → the administrator's decisions → **WS-P7.1** → the census's
verdict → (if a lever is open) WS-P7.4 → the verdicts → (on a confirm) WS-L3.0 → WS-L3.1 → WS-L3.2 →
WS-L3.3 → WS-D10.2 → WS-P7.3 → the Windows check → the administrator's keep decisions → WS-P7.5 →
the release gates. The other chains: WS-K13 and WS-H6.1 independent; K row 6's small fix depends on
WS-P7.1's count, WS-P7.2 on the census's tree.

**L.6 The off-ramps.**

1. **The census closes every lever**: stage 2 is not built; WS-K13 and WS-P7.2 merge; ADR-029
   accepted with the study and "not built"; **nothing ships** (M.1; G's limit is the
   administrator's).
2. **Stage 2 confirms nothing** (or only D79's deferred case): the same, the deferred levers named
   with their numbers for the re-measurement.
3. **A confirmed lever fails its keep rule** (J.3): not merged, branch kept, the round goes on or
   closes as 1.
4. **The soundness review finds something not fixable in the round** (I.6): as 3.
5. **WS-L3.2 grows past size M** (the allowlist insufficient, the forwarding not holding): dropped,
   as 3.
6. **The idle limit not met and no choice by the administrator**: no release until the
   administrator decides.

### M. Versions and the release (ADR-022 M; D45; the administrator's, open question 4)

**M.1 What the round produces.** Recommended: **ManyTalk 0.4.0** if at least one lever is kept — the
statement changes (F.2), which by ADR-022 M.1's reason is a minor version — through the extended
gate on both platforms; **no release** on the stop path (K13's fixes change no answer and no reader
of a release needs them; the idle-cost decision is recorded and binds the next release). A **0.3.1**
is the administrator's alternative for the stop path, if they want the fixes shipped; it would need
both release gates, so the administrator's Windows machine (N). Default: none. D45's
single-supported-series rule holds: if 0.4.0 ships, `SECURITY.md` names 0.4.x alone.

**M.2 Versions.** Image format 1 unchanged; bytecode 2 unchanged; **runtime layout 10 unchanged**
(no header bit: C.10). So `manytalk 0.4.0 (image format 1, bytecode 2, runtime layout 10)`. What
would change a layout: a header mark for holder-carrying objects, which C.3's value-side test makes
unnecessary; nothing in D needs one.

**M.3 Both platforms' release gates**, on keep: the release machine's (binding, D39) and the
administrator's Windows machine's from a `git clone` (D52's "verified"), both over 1000 seeds with
step 1c's stage-8 gate as widened, both archives (`manytalk-0.4.0-macos-arm64.tar.gz`,
`manytalk-0.4.0-windows-x86_64.zip`).

### N. The machines

- **The release machine** binds every check (D39): WS-P7.1's runs (no hold), WS-P7.2 and WS-P7.3's
  holds, WS-P7.5 and the release gate.
- **The administrator's Windows machine** is needed **only if a lever is kept, twice**, the
  administrator told a day ahead each time (they have been told they may disconnect it): at the end
  of round 2, for a Windows check as M9's (a `git clone` of a bundle, `scripts/stage8-gate.sh
  --seeds 50` at 63 workers, about 1 h 30 min), and on the release candidate's gate day, the release
  gate over 1000 seeds (about 5 h 30 min). On the stop path it is not used unless the administrator
  asks for a 0.3.1 (open question 4), and then only for that release's gate, the administrator told
  first; the two-stage study never needs it.
- **The administrator's Linux machine** is not used.

### O. The documents (the administrator's standing rule)

| Document | Change | Who | When |
|---|---|---|---|
| `README.md` | the status block; B's words; the honest "opened / not opened" sentence | integrator | at the go/no-go (the study's outcome) and the release |
| `CHANGELOG.md` | the round's entry | integrator | at the merges |
| `CONTRIBUTING.md` | the releases' list; `level0-bound` beside the measuring builds | WS-H6.2 | at the release, on "confirm" |
| `SECURITY.md` | "Supported versions" 0.4.x, if a lever is kept | WS-H6.2 | at the release |
| `docs/understand/architecture.md` §7 | a pointer now (below); a paragraph per kept lever, its mechanism and its measured gain | WS-H6.2, WS-L3.x send rows | at each merge |
| `docs/learn/getting-started.md` §11 | the honest expectation (B), if a lever is kept | WS-H6.2 | at the release |
| `docs/use/glossary.md` | holder, window, advance, lever, if kept | WS-H6.2 | at the release |
| `docs/maintain/conformance.md` | the release gate's line (K row 8), "The Level 0 harness" and the workloads, if a lever is built | WS-K13, WS-D10 | round 1, round 2 |
| `docs/maintain/development.md` | the `level0-bound` build's row; the streams' row; `--level0=wide` stays a usage error | WS-H6.1, WS-P7.1 | round 1 |
| `docs/use/web-tools.md` | the processes view's new fields, only if D75's observations are built | WS-H6.2 | at the release, on "confirm" |
| `docs/maintain/roadmap.md` | the bullet now (below); the decision rows; the round's outcome | integrator | at the go/no-go and the close |
| `docs/maintain/adr/README.md` | the row (below) | this record; then the integrator | now; at acceptance |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | only if a lever adds a corpus-visible primitive or a `RuntimeDiagnostics` field | WS-L3.0 | on "confirm" |

`docs/understand/history.md` is the administrator's and unchanged.

## Consequences

- With the flag off nothing of this runs. The stop path builds no Level 0 mechanism: its code
  changes are WS-K13's small fixes and WS-P7.2's one kept attempt (and the census's feature-gated
  build), and the flag-off rows hold by not being touched (H); the `Array >> at:put:` method is
  unchanged (C.4).
- The round's first output is a measurement in two stages, not a mechanism; "do not build" is a
  designed outcome at each stage, and the honest expectation is written before the numbers (B).
- Where a lever is built it costs nothing in `Plain` and is reviewed (I.6) and kept only with a
  measured win (J): unlike stage 8, a lever does not earn its place by conformance.
- Heap slots need one check in one mode (C.3), an allowlist instead of a hundred-row audit (C.4), no
  D.5 relaxation (C.9), no layout version (C.10), and H-1 over the undo log (C.11). Owned and
  borrowed reads are undesigned (D.1, D.2): a confirm leads to a design amendment and
  a question for the administrator, not a slice.
- `broad`'s numbers move if a lever is kept; they are re-measured at the release, as every number
  is.
- The costs: one measuring feature (one or two stages), and on a confirm one model check, two
  checkpoints, a chain column in the primitive table and a handful of tests.

## Amendments to earlier ADRs (for the integrator; each applied when its condition holds)

- **ADR-001**: on a kept heap-slot lever, "`110`, a deferred reference, reserved": a heap slot and
  an undo entry's old value may hold one while its chain is open (C.2, C.3, C.10).
- **ADR-006** ("Level 0 staging"): for levers a measured win is required (J.3); ADR-028's amendment
  is for stage 8. Hooks: as ADR-028's, the holder's store (hook 4's store hooks).
- **ADR-015** §1 (a `Level0Chain` row: a holder's store is a logged in-place owned store of a
  deferred word), §2 (no new hand-over for holders; a row would be needed for owned reads: D.1), §4
  and §6 (`level0_holder_model`, I.4), on a kept lever.
- **ADR-019** B.7 (`level0_chain_admits`' obligation): unchanged unless D.1 is designed, then to be
  restated.
- **ADR-022**: B.2 and F.5 stand unless D.2 is built; C.1 (candidates on `value:` under `broad`,
  C.5), C.2 (an advance before inline, C.6), D.2 ("nowhere else": a holder, C.2), D.3 (the store's
  operand rule, C.4), D.5 stands (C.9), G.5 (ii) (G), H.5 and J row 1f point here (E.2).
- **ADR-023** C.3: a weak object refuses a holder (C.2).
- **ADR-028**: A.2's bare `--level0` stays; B.2 (`level0_chain_admits`) unchanged unless D.1; B.3
  and D.1 (an advance resolves a prefix, C.6, on a kept window); B.4 (a full table: an advance
  first); C.1's and I.1's block barrier stands (E.3); H.1 and H.2, M rows 1a, 1c, 1f, 1h decided
  here; L.2's expectation refined by B; L.5 (ii)'s reading (G).
- **ADR-026** (D60's "revisit when a JIT compiler arrives"): cited in G.4's recommendation.

## Open questions (defaults apply until decided)

Each is the administrator's and stands alone.

1. **The stop rules of the two-stage study.** Nothing stands today: these thresholds are this
   record's proposal, and the default applies only until the administrator decides. The study has
   two stages, and each compares a number measured in interpreter steps (never elapsed time) with a
   bar. *Stage 1, a census of a flag-off run, needs no prototype*: for each lever it counts the
   share `f` of a program's work inside sends the lever would admit (at any depth, over-admitting,
   nothing subtracted), and its ceiling `C = 1/(1 − f)` is the most the lever could give that
   program against the flag off at any number of workers. It **closes a lever** when that ceiling,
   with the program's time inside primitives and collections counted as if the lever admitted it,
   stays under 1.10× on both the suite's tests and the soak's selection, i.e. when the lever could
   not make either 1.10× faster than the flag off; a closed lever gets no stage 2. Because `f`
   contains everything `broad`
   already admits, it will probably close nothing, in which case it only reports. *Stage 2, an eager
   prototype of the levers left open*, reads the ratio `r` of the lever's overlap ceiling to
   `broad`'s on the same program and asks three things of each lever: **do not build** when `r < 2×`
   on every kernel the lever targets; **confirm** when `r ≥ 2×` on a target and `r ≥ 1.10 × ρ ×
   1.15` on the suite (1.38×) or the soak (1.82×), `ρ` being `broad` over the flag off (1.09×,
   1.44×); **otherwise it comes to you** (question 2). What each leads to: closed or do-not-build,
   nothing is built; confirm, the lever is built in the next round and kept only by its measured
   win (for owned and borrowed reads, which are not designed yet, a design amendment and a question
   to you come first). *Default*: these thresholds. *Alternative*: set them after seeing the table.
   *Recommendation*: the default, since a rule fixed before its numbers is what lets it say "do not
   build".
2. **A lever whose own target programs pay and whose corpus does not.** A study (or the later
   measurement of a built lever) can show that a lever speeds up the kernels written for it (a
   `collect:` over long pure bodies, for instance) while no program of the corpus reaches the bar of
   question 1. `parallelCollect:` already reaches about 10× on such shapes by name, and the lever
   costs code and idle time; nothing shows the corpus would gain. Should it be built or kept all the
   same, on the kernels' numbers alone, as an implicit convenience? A lever the census closed has no
   stage-2 numbers: it stays closed unless you ask for its stage 2. *Default*: not built, not kept.
   *Alternative*: build it, the keep rule then reading the kernels' target rows and guards, the
   corpus reported and not required. *Recommendation*: the default.
3. **The idle costs' limit for the next release.** Today `restricted` may add at most 2 % against
   the flag off on the `Plain` loop (0.3.0's reading, by a fixed five-placement method, +2.72 %; D76
   kept 2 % "for later releases"), and `broad` at most 2 % against `restricted` per row (0.3.0: two
   of twelve kernel rows over, a reading near the rows' own noise). A bounded look may not reach 2
   %. *Default (a)*: both limits as they stand; a release with the flag waits until both are met.
   *Alternative (b)*: raise only `restricted`'s limit against the flag off to its measured median
   plus one spread, at most 3.5 %; `broad`'s per-row 2 % stands, so a release may still wait on
   those rows. *Alternative (c)*: a per-release exception, as D76 and D77 made: nothing waits, and
   you are asked again each release. *Recommendation*: (b), since the flag is off by default, the
   cost lives in the interpreter's loop and a JIT would remove it, and a limit the engine cannot
   reach only buys exceptions.
4. **The release.** *Default*: ManyTalk 0.4.0 if a lever is kept (the statement changes, a minor
   version) through both platforms' 1000-seed release gates; no release otherwise. *Alternative*: a
   0.3.1 of the round's fixes on the stop path, which needs both release gates and so the
   administrator's Windows machine for about 5 h 30 min. *Recommendation*: the default; K13's fixes
   change no answer anyone is waiting for.
5. **The form.** Should a kept lever change `--level0=broad` in place, or arrive behind a new value
   such as `--level0=wide`? *Default*: in place (`--level0=wide` stays a usage error); a lever is
   only merged after its measured win and the stage-8 gate, so `broad` never carries an unjustified
   lever, and a new value would add a fourth form to gate (about 1 h 20 min per release gate) and to
   the statement. *Alternative*: a new value. *Recommendation*: the default.

The stream's, with their defaults, standing unless a slice's numbers say otherwise: the window of
eight (`LEVEL0_SLOTS`, C.6), the chain's bound of 255 layers (C.6), `holders` capped with the
chain's entry limit (C.7), the census's activations recorded feature-only (A.2), the kernel sizes
and the cost model's inputs (A.4, A.5), the checkpoint names `#level0Forwarded`, `#level0Advanced`
and the counters' names (L.3, I.5), all corpus choices. **No specification ambiguity blocks this
design**: §25.2's "collection elements" is read as a store not observing and a read observing (C.2,
C.8), §25.3's "does not require heap-wide rewriting" is the holder list (C.7), §23.7.4's two
justifications stay ADR-028 D.3's, and §26's obligations are kept by the existing helping and the
fallback to inline (C.6).

## Review and revision (2026-11-10)

The independent, read-only review of this record as committed (8a447c76) made twenty findings, four
blocking, ten major and six minor, and the integrator's nine rulings on them, R1 to R9, bind the
revision; every finding was verified against the code and the specification and every one is applied
here, none rejected. Finding 17 needed no change once R7 left E.3 out. What changed, by class:

- *Blocking*: the study is two-staged (R1): a census-only Amdahl stage with its own stop rule
  (`Level0Workload` moved to calibration, the corpus's verdicts read per program), then an eager
  prototype only for levers it leaves open, every stage-2 verdict the ratio `B1(L) / B1(broad)`; σ
  from a one-worker mode ratio, one conclusion per calibration outcome (A.3 to A.6). H-1 is restated
  over the undo log and the acceptance substitutes into later segments' undo old values (R3; C.7,
  C.11). D.1 is marked undesigned, with its four obligations named (R2): a confirm leads to a design
  amendment and a question for the administrator before any slice.
- *Major*: the block's hint decided (C.5); `owned`'s candidacy refusal stated and lifted in its
  scenario, `sorted:` replaced by a fan-out target; the bound's claims cut to steps over a program's
  work, A.1; C.3's test and store in a chain column so `InAttempt` is untouched; the allowlist's
  `blockValue` alone; the window's eight-segment invariant bounded (C.6) and the window a slice of
  its own (R7); `Array >> at:put:` unchanged, a chain-mode test on that method's identity instead
  (R4), "no code changes in the stop path" corrected; the idle section rewritten (R5: 2 % the
  default, the choices fair, a cumulative ceiling above the noise on one method, against-off and
  against-`restricted` apart); J.3's kernels-only outcome sent to the administrator (R6); L's orders
  and the round-1 integration order stated; E.3 left out (R7).
- *Minor*: the amendments completed; `fwd`'s and `replay_undo`'s citations and the accessor
  corrected; C.5's per-block lookup stated; the review unconditional for every slice that changes
  what a read or slot may hold (R8); N's and L.3's contradictions removed; A.5's executor path and
  A.1's interleaving corrected.

Not taken: none. The open questions are five and each stands alone (R9); the Decision part stays
near its former size, the two-stage study having replaced the study's prototype detail.

**Second pass (the same day).** The re-check of 740ff195 found findings 1 to 9, 11, 13 to 18 and 20
resolved and made six more, one blocking, three major, two minor, with the integrator's rulings R10
to R15, each verified and applied, none rejected:

- *Blocking*: the census's number is now a true ceiling, read against the flag off: `F(L)` counts
  every step inside an activation the lever admits, at any depth, every simplification
  over-admitting and nothing subtracted, and `C = 1/(1 − f)` is the most a lever could give at any
  number of workers; a lever closes only below 1.10×, and the record says beforehand that this may
  close nothing, so that stage 2 decides (A.2, A.3).
- *Major*: the fixpoint leaves the verdicts (A.3, A.4); borrowed reads are undesigned as owned reads
  are, WS-L3.5 gated and named in I.6 (D.2); precedence stated, a paying target with no corpus
  program at the bar going to the administrator, not built by default, with what "built" would rest
  on (A.6, question 2).
- *Minor*: question 1 stands alone and says nothing stands today; G.4's labels and question 3 match
  and say what still waits; C.6's layer test sits at the push; calibration's outcome when every row
  is under 0.6; the stale references and the tidying.

Not taken in this pass: none.

**Third pass (the same day).** The re-check of 47cf162f found findings 21 to 26 resolved and the
residuals closed, R11 to R15 honoured, every combination of stage 2's results leading to exactly one
outcome, and made four more, applied by the integrator: *blocking*, an activation's `E` bits are
per activation, set at each access against that activation's own mark and never OR-ed into the
caller, so that a method building or reading a fresh collection through a wrapper stays admitted
(A.2); *major*, the close rule adds the program's time inside primitives and collections, a
primitive being one step however long it runs (A.3); *minor*, `N` made exhaustive, K5 a fan-out, a
`heap` scenario in stage 2, the likely stop's size in L.1, and question 1's confirm naming the
design amendment that owned and borrowed reads need.

## The administrator's decisions (D79, 2026-11-10)

The administrator answered the five open questions on 2026-11-10; they stand as this record's rules.

1. **The two-stage rules** (question 1): "Fix them now". The thresholds of A.3 and A.6 are fixed as
   written, before any number exists.
2. **A lever whose own targets pay and whose corpus does not** (question 2): the administrator's own
   answer, "Defer and recheck later with larger corpus." Such a lever is neither built now nor
   rejected. Its numbers are recorded in `RESULTS.md` with the corpus they were read on; the
   census's feature and its tool stay in the tree, never shipped, and stage 2's prototype stays on
   its branch, so that the study can be read again. When the corpus has grown substantially the
   integrator proposes the re-measurement to the administrator, at the latest when the next Level 0
   round is planned. A lever the census closes has no stage-2 numbers and stays closed unless the
   administrator asks for its stage 2.
3. **The idle limits** (question 3): "Keep 2 %, decide later". ADR-022 G.5 (ii)'s and ADR-028 L.5's
   2 % stand; the administrator decides, should a release actually come, with WS-P7.2's reading in
   view. The design author's alternative (raise `restricted`'s limit against the flag off to at most
   3.5 %) stays on record, not taken.
4. **The release** (question 4): as proposed, ManyTalk 0.4.0 through both platforms' 1000-seed release
   gates if a lever is kept, and no release otherwise.
5. **The form** (question 5): as proposed, a kept lever changes `--level0=broad` in place;
   `--level0=wide` stays a usage error.

## Implementation notes of slice WS-K13 (ADR-029, 2026-11-10)

K rows 7, 8 and 10, on main 6e34711b; three commits, one an item, and this note.

- **K row 7, the plan tests.** The four pins of a status a gate rewrites — `test_stage_plan.py`'s
  stages 6, 7 and 8 and `test_spec_matrix.py`'s stage-7 rows — read the status from the matrix and
  accept `planned` or `passing` (`helpers.GATE_STATUSES`). What they check about the plan stands,
  and a row reading `failing` still fails them. `WhatAGateRecordsTests` runs the committed-plan
  tests over the matrix with the statuses rewritten to each of the two. Before the fix, the base's
  tests over its matrix with `passing` rewritten to `planned` failed four times, the shape that
  failed the gates of 0.2.0 and 0.3.0; after it, none. The stage gates' own tests read a status
  only to leave out `withdrawn`, which no gate writes, and are left as they were.
- **K row 8, the browser legs.** A paragraph in `docs/maintain/conformance.md`'s "The release gate"; no code.
- **K row 10, `resolvedByBound`.** `Level0Counters` counts `resolved_by_step_bound` and
  `resolved_at_pick_end` (`resolvedByStepBound`, `resolvedAtPickEnd`, fields 29 and 30 of the
  record, 30 fields in all), in `level0_chain_bound` where the one count stood. The step bound is
  both of B.7's limits in steps, `LEVEL0_CHAIN_STEPS` on a buffered write and four times as many on
  any chain; a resolution both a step bound and the pick's end would make is the step bound's,
  which makes it whatever the pick does. No execution changes: the same resolutions at the same
  places, and with the flag off every count is 0 (ADR-022 F.6; `statement.rs`).
- **The field goes; it does not stay as the sum** (the brief's question, decided with the code).
  Every resolution counts in exactly one of the two, so the sum is a reader's addition, and a third
  counter would keep the name whose ambiguity is WS-P6.2's finding 3. `dropped` and `recovered` are
  totals beside causes because the causes partition an outcome each reader wants whole; here the
  two cases are what a reader asks for. The field was last, so no other field moved:
  `tools/level0_diff.py` reads fields 2, 4, 5 and 16 and needed no change. `level0_costs` prints
  both columns; an older image's 29-field record answers its sum in the first and nothing in the
  second.
- **Tests.** `level0_chain::tests::the_step_bound_and_the_picks_end_are_counted_apart` drives each
  case, the one both make and the three that resolve nothing, each executor where it differs. With
  every resolution counted as the step bound's, as the single count did, it fails at the pick's end
  row. `manytalk`'s `the_step_bound_and_the_picks_end_are_counted_apart_on_the_handshake` runs B.7's
  handshake: the reference executor reads the step bound alone (1 and 0), one parallel worker the
  pick's end alone (0 and 14; 12 runs of 12), without a chain 0 and 0. `Level0ProgressTest` asserts
  the sum, which holds under both executors. The default parallel run read 0 and 1 in 6 runs of 6.

**Departures.** ADR-028 R.1's row names the field, so it carries a one-clause amendment here,
though the list of amendments above does not name one for this slice.

**Finding, for reading the counts.** Both fields count the bound asked and due, not chains: the
increment comes before the resolution, and one that parks for a callee is asked and counted again.
So the one-worker handshake reads 14 for its one chain, about the quanta its callee's loop takes.
The old count did the same; the split changes no reading's sum.

## Implementation notes of slice WS-P7.1 (ADR-029, 2026-11-10)

**What was built.** The census of A.2, the Cargo feature `level0-bound`, never shipped: the module
`mt_interp::level0_bound`, the barrier's access events (`mt_authority::bound`, a registered hook),
the heap's allocation mark, the hooks in `exec`, `send`, `unwind`, `primitives::blocks` and
`level0`'s predictor, the `manytalk` feature that reports as the command returns, and
`tools/level0_bound.py` (`run`, A.4's programs; `report`, A.3's tables and rule). No Rust bench was
needed (A.2 "if it needs it"): the controls and K1, K2 are doits in the tool, so that the census
stays one tool. `scripts/check.sh` lints the feature, and runs the census's unit tests and its end
to end test (`crates/manytalk/tests/level0_bound.rs`). The default build's machine code is the same:
`__TEXT,__text` of main's and of this tree's binary, built from archives at paths of the same
length, 3 318 524 bytes, SHA-256 of `otool`'s dump 229e4c13…, equal on d0b9922a against main's
6e34711b, and on the merged tree d6f0cb2d against main's 57f653af (3 319 100 bytes, 9987f6c5…). The
numbers are in `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.3: the Level 0 levers'
two-stage study".

**How the extent is followed.** A record per activation is pushed at the first step after its frame
appeared, by comparing the frames with the side stack by frame generation, so that every way a frame
can appear is covered by one check; a normal return pops it from `return_from_top`, with `N` read
from the caller's next bytecode there; a frame an unwind dropped is popped, never admitted, as stale
(it has no `N`). A block counts as "by `value:`" when the `value` primitives (`blockValue`,
`valueWithArguments:`) pushed its frame. The sides of A.2's rule that are the slice's:

- `E`'s `w` and `o` are set by the object's word index against each record's mark, one binary search
  finding the outermost record the object is older for, the bit applied lazily to that suffix (a
  bit's start index kept on the top record, handed down at each pop): exactly the per-activation
  rule of D79's third pass, and one search per access.
- The mark is the worker's bump pointer in the current allocation frame, the lowest of its frames'
  when an attempt is open (an allocation outside the attempt lands below the attempt's chunk), the
  active space's top after a collection or with no chunk. Object placement can only make an older
  object read fresh (a large object in a chunk of its own, above the mark), never the reverse, so
  nothing under-admits; see the first answer below.
- A primitive's row is `g` by `L0Class::of_entry` at the send, a signal at the signal's funnel
  (`signal_class`, `doesNotUnderstand:`, `mustBeBoolean`), `thisContext` at its bytecode, a
  non-local return on the activations above its home frame only.
- A store or a read of a `var` binding, a region-0 object or a shared region is `s`; a `var`
  class-side slot too, a sealed one nothing (ADR-022 B.2). A read of any other tag than the
  process's home tag, tag 1 and the runtime's is `l`, on every activation, as A.2 lists `l`: read
  from another subdivision of the process itself it over-admits only into `borrowed`, the one lever
  that takes `l`. A store of any non-shared storage older than the extent is `w`.
- A read of a captured variable from a context older than the extent is `o`, unless the block's
  manifest names it an immutable binding (ADR-022 B.2's rule, `level0_outer_readable`); a captured
  store into such a context is `w`. Without that test the block of `collect: [ :x | bench body: x
  ]`, which reads the immutable `bench`, would be refused the lever designed for it.

**The answers A.2 asks the slice for.**

1. *After a collection during the extent everything older reads "fresh", which over-admits.*
   Verified: a record keeps the collection count of its mark and reads every object fresh once the
   count has moved (`a_collection_during_the_extent_over_admits`, end to end: a method that reads an
   older object after `collectGarbage` keeps no `o`, its twin that does not collect gets `o`; the
   record entered after the collection reads it older, as it is). The opposite outcome cannot occur:
   a mark taken from a stale TLAB or the wrong space is prevented by the same count.
2. *The fresh test*, the one thing that could under-admit: an object allocated inside the extent and
   read there, also through a callee's accessor, never sets `o` on that activation
   (`an_object_allocated_inside_the_extent_never_sets_o_on_that_activation`): the allocating method
   keeps `E` empty of `o` and `w` while its accessors get them, and a `collect:`'s result Array is
   older for its `at:put:` (`w`) and fresh for the `collect:` (the test asserts `w` alone there: the
   receiver's own reads are not what it is about). The block's `N` is `store`.
3. *`Dup` and a `Jump` followed*, checked end to end
   (`a_jump_is_followed_and_a_dup_counts_as_temp`).

**Readings the ADR leaves open** (each stated so that a reader can undo it, and the rule's verdict
does not depend on any of them):

- `N` for a root activation (no caller): `root`, admitted by no lever. A root is no send, and
  counting it as `temp` would admit a process's whole run; `pure`'s row counts it, for information.
- `N` under a native frame's return: `temp` (A.2's unlisted shape). `JumpBackward`: `temp`.
  `CreateBlock`: `push`. `ReturnNonLocal`: `ret` ("returned at once"; ADR-022 E.1 row 9 resolves
  it). A store into an outer temporary or a global: `temp`.
- `borrowed`: A.2's table gives no `N` set for its added row, and the sentence on `seen` and `ret`
  is general: read as `temp`, `push`, `drop`, with `borrowed-any-n` printed for information; the two
  differ by 0.12 of a point at most on the verdict programs (3 points on the fixpoint).
- `heap-owned`: `o` admitted for every `N` of `heap-blocks` and for a block as well as a method:
  K3's body is a block reading each element, so the lever's own target needs it. Over-admits.
- A block not evaluated by `value:` (a handler block, a cleanup block, a process's root block) has
  no record, so that its callees simply belong to the nearest record below it.

**π.** One timed run per verdict program, in one hold (the slice's only one, the integrator's
approval; 02:47:06 to 02:50:01, both lock files, 60 s of quiet readings, none marked): the suite
0.111 (30.4 s), the soak's selection 0.280 (2.1 s). A clock around every primitive would slow the
run and put part of the clock inside `π`, so the build raises two relaxed flags (inside a
primitive's function, inside a collection) and a sampling thread reads them about 6 500 times a
second; `π` is the share of samples with either flag, a collection counted once even inside a
primitive.

**K row 6** is reported as two cases, the literal one and its neighbour (`RESULTS.md`): (a) a
candidate method classified without a record, (b) a record replaced after the classification. The 1
% bar is reached by (a) on no corpus program (0.32 % of the suite's candidacies, 0.09 % of the
soak's, 0.00 % of the fixpoint's under `broad`) and by (b) on the suite (2.79 %) and the fixpoint
(18.58 %). On the kernel doits (a) reads 7.8 to 16.7 %, the constant 147 sends of
`OrderedCollection>>at:` in the doit's own class definition and in-image compilation. No fix here.

**The verdict** by A.3's rule as it reads (the value of `1 / (1 − f − π)`, suite then soak, closed
only below 1.10 on both): `heap` 2.16, 4.67; `heap-blocks` 2.55, 5.03; `owned` 3.64, 10.21;
`heap-owned` 4.39, 20.58; `borrowed` 2.15, 4.74. **No lever closes.** Stage 2 (WS-P7.4) therefore
decides every lever, as A.3 said beforehand it probably would.

**Departures.** None from the rules or the thresholds. Findings for the next slices:

- A kernel's census reading is a ceiling and not a prediction: C1 (`inject:into:`) reads
  `heap-blocks` 0.988 because a block's result carried by a temporary counts as `temp` whatever
  later happens to it, A.2's explicit over-admission; C3 reads 0.015. The controls' "within 1.1×" is
  stage 2's reading.
- The suite's `W` moves by 0.014 % between identical runs (its tests that wait on the clock); every
  other program agrees to the step between runs.
- The measuring binary's report names no method for the no-record sends; the 147 were named by a
  scratch diagnostic, not committed.

## The administrator's decisions (D80, 2026-11-10)

Stage 2's calibration (A.5), fixed in advance, read below the measured speed-ups on all seven of its
rows, by 1.25 to 1.68×: the clock counts interpreter steps, a primitive is one step, and the
benchmark's Float bodies (about 600 steps against 7 700 for an Integer body of the same duration)
are under-counted. A.5 has such a defect fixed before any number is used. The administrator, asked
which fix: "Weight primitives by cost". **A.5's clock counts each primitive by its measured cost**,
from a table taken once in a short timed run and recorded with its binary's SHA-256. A.4's programs
and every threshold of A.3 and A.6 stay as D79 fixed them; the calibration applies as written on the
weighted clock and can still fail; the runs stay deterministic given the table.

## The first go/no-go: the integrator's reading of the census (2026-11-10)

A.3's rule, fixed by D79, closes no lever: its value is at least 2.15 on the suite and 4.67 on the
soak's selection against 1.10, as A.3 said it probably would. **Stage 2 (WS-P7.4) decides all five
levers.** Two readings the census's numbers called for, neither of which touches a threshold:

- **A.4's controls** are stage 2's to hold "within 1.1× of 1×". The census over-admits by design (a
  result a temporary carries counts for every lever), so `inject:into:` reads `heap-blocks` at an `f`
  of 0.988. That number is the measure of how loose a census ceiling is, not of what the lever could
  do, and A.3's rule reads the verdict programs alone. A.4's "both" is read as: reported by the
  census, held to its figure by stage 2.
- **K row 6.** The row's own case, a method classified with no predictor record, is 0.32 % of the
  suite's candidacies, 0.09 % of the soak's and none of the fixpoint's, below the 1 % bar. On the
  kernel doits it is the same 147 sends of `OrderedCollection >> at:`, which a doit of the prelude
  alone also shows: start-up, not the kernels' work. **No fix slice follows.** The other case, a record
  replaced by another method's after classification (2.79 % of the suite's candidacies, 18.58 % of
  the fixpoint's), is outside the row's wording and is recorded for any later predictor work; a
  lost record only runs a send inline.

## Implementation notes of slice WS-P7.2 (ADR-029, 2026-11-10)

**What was built.** G.2's reading, G.3's bounded look with its one fix attempt, and K row 12: the
`idle-broad` rows of `level0_costs` report µs. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.3: the Level 0 levers' idle costs". The
measurement base is main 43c3adea, kept for every hold so that the image under measurement did not
change mid-round. The branch merges main's 972b8d5e afterwards. No code of the runtime changed on
the slice's final tree: only the bench.

**The readings against the limits.** `restricted`'s idle cost on the `Plain` loop, by G.2's method:
**+3.65 %** (+2.58 to +4.40 per placement; 15 readings +2.57 to +4.72), against the limit of 2 % and
0.3.0's +2.72 %. The limit is not met. By D79 the 2 % stands and the administrator decides should a
release come. `broad` against `restricted`, in µs: 2 of 12 kernel rows over 2 % (n = 8, class, L0
+2.19 %; n = 8, instance, L0 +2.88 %), where 0.3.0 had two others; the `Plain` loop −0.76 to +0.84
%, within.

**What the look found (G.3).** Two of the suspects are real calls where ADR-022 D.6 speaks of one
load. `Level0Table::live` is not inlined across the crate (13 call sites in `step::<Level0>`), and
`MethodCache::level0_byte` stays out of line with its first-call allocation (one call on every send
resolved to a method body). Beyond them `send_at::<Level0>` takes a larger result through memory
and reads its `SendSite` from the stack; `exec`'s outcome tree was not timed. The rest of the cost
is not divided among the suspects: the look stopped there, by D75.

**The attempt and the verdict.** 746afeff (`#[inline]` on `live`, in `mt-process`, a commit of its
own as WS-L's file) and b366171a (`level0_byte`'s load inline, its allocation `#[cold]`). Side by
side over five placements and three sizes (Hold F) the idle cost goes from **+3.37 % to +1.93 %**,
1.43 points; from the unmarked runs alone (94 of the 300 runs were kept marked, 43 of them in the
hold's first sixth, base and attempt alike) from **3.35 to 2.27 %**, 1.08 points. So the first half
of G.3's rule holds. The second does not: ADR-026 A.1's guard rows, base against attempt at L0 and
L1, read 14 lines above 1 + σ on holds G1 and G2, about 8 distinct rows, the worst `interp` on one
worker's `1 to: n do:` loop at ρ₀ 1.040 and ρ₁ 1.035 (σ 0.018). `interp`'s geometric mean (1.014,
1.014; σ 0.020) and the reference suite (1.012, 1.009; σ 0.015) lie within their spread. **By G.3's
rule the attempt is not kept**, and aa3ec5b2 reverts it; both commits stay in the branch's history
for the administrator, should a release make them weigh it. Such a reading would be taken again on
that release's own base.

*Inference, not tested*: the flag-off cost is the binary's layout. `step::<Plain>` and
`send_at::<Plain>` have the same instructions at all five placements but for 22 and 3 `add`
immediates, the low halves of string addresses, while 17 other functions changed size and
`step::<Plain>` moved 156 bytes down in its page.

**Departures, each with its reason.**

1. *The µs rows are a vernier* (the integrator's ruling of 2026-11-10): the image has only a
   millisecond clock and L.2 leaves the corpus untouched, so the doit counts clock reads across the
   ticks around its body, about 5 µs of resolution, in the bench alone. The integrator's condition
   was that it agree with the millisecond reading on rows the clock resolves. `--clock-twins` shows
   the vernier within 0.11 to 0.36 % of its own doit's millisecond reading (separate runs of one
   doit), below the rows' spread of 0.97 to 3.00 %. The plain millisecond doit reads 0.4 to 1.4 %
   higher on the 3 s loop; the vernier's doit read by that clock shows the same gap, so that gap is
   the doit's text. On `restricted` in Hold F it equals the larger range, 41.1 ms against 41.0 ms.
2. *G3R was not run* (the integrator, 2026-11-10 08:13). The third guard hold, the suite and the
   scaling at 15 workers and a quiet reading of the attempt alone, could not change a rule (ii)
   already false, and it would have held WS-P7.4 back. So the guard rows at 15 workers are not read.
3. *The reference suite's statuses were read over a copy.* Every suite run of G1 exits 1 on one
   test, `StagedConformanceTest>>testLevelZeroIsOffByDefaultAndHasOneEntryPoint` (`Expected 29 but
   was 30`), a pin WS-K13's 408f06f0 left stale and main's 972b8d5e has fixed. `keep` drops a run
   with status 1, so it read a copy of the records with those twelve statuses set to 0, each checked
   to have that failure alone; the original records stand.
4. *Holds.* Five holds (R, B, F, G1, G2). The plan's one guard hold became three because the guard
   rows project 90 minutes; G2 took 52 minutes against 34 projected, under the 60-minute bound.

**Findings.**

- `scripts/check.sh` does not run the whole image suite, which is how the stale pin above passed it.
- `hold.py`'s "sections marked" does not count runs a bench kept marked; each bench's own "timed
  runs" line does, and those are the counts in `RESULTS.md`.
- The `broad` reading is on the base; it was not re-read with the attempt, which is not kept.

No process of the slice is left running and no lock of it is held.

## Implementation notes of slice WS-P7.4 (ADR-029, 2026-11-10)

**The state first.** A.5's calibration reads outcome (1) on the clock of D80: `B1(broad)` is below
the measured speed-up on all eight rows that have one. So every `r` and verdict of this slice is
computed on an instrument A.5 calls defective, and the next step is the administrator's. The numbers
are in `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.3: the Level 0 levers' two-stage
study", stage 2.

**What was built.** The eager prototype of A.5, on the branch `ws-p7.4` (head b1cec493), which never
merges (D79): the module `mt_interp::level0_eager` (the scenarios, the clock, the holders' shadow,
the report), hooks in `exec`, `send`, `level0`, `level0_chain`, the executor, `mt-authority`'s
guarded dispatch and `mt-process` behind the feature `level0-bound`, and `tools/level0_eager.py`. An
issue returns to the executor, which runs the attempt's shell to completion on the owner's worker,
the owner lent to the roots and its chain's label closed, before the continuation's next
instruction. The default build's machine code is main's: `__TEXT,__text` SHA-256 9987f6c5…, 207 444
lines of `otool`'s dump, equal between b1cec493 and main 972b8d5e and between 01cca539, the commit
of the measuring binary, and main 23b3e2c5.

**D80's table.** Per primitive its sampled time over its calls, over the time of a plain step, from
one timed run of each of A.4's programs in the holds of 2026-11-10 (05:53:47 to 06:15:42 and a
disturbance's restart, 06:20:14 to 06:33:59); a primitive under 3 samples stays one step. The table
and the rates were committed (2e662635) before any calibration was read, and hold per-primitive
costs alone. Measuring binary SHA-256 1268bacc…, table aa117d4f…, rates 6ffec5ed….

**Readings of A.5 and departures**, each stated so that a reader can undo it:

1. *`N` at the issue* (the integrator's ruling, 2026-11-10). A.5's "each scenario's admissions" are
   read as A.2's table, `N` included, tested at the issue in every scenario, `broad` too: a perfect
   predictor's, and A.3 says a `seen` or `ret` result can gain nothing. Read literally (no `N` test,
   a switch of the prototype), the doit's own `collect:` is one attempt and shells never issue: K1
   reads about 0.92 under every lever; K2 reads 0.87 under `broad` and `window` and 4.24 under
   `heap`.
2. *`E` at the issue* (the same ruling's principle; the integrator asked that the verdicts also be
   printed without it). An attempt the eager run found dropped counts as never issued, with no wait
   and no replay: its frame is restored to the send and its segment popped, before the continuation
   has moved. The verdict programs are printed four ways: this reading, drops charged in `broad`'s
   denominator alone, `1/ρ`, and like for like.
3. *The costs.* `i` and `a` are half of 1.37 µs each; `h`, `i`, `a` and the floor are converted by
   the program's weighted steps over its timed run; `D` under the floor runs inline on the clock but
   still holds a table slot in the run.
4. *Holders.* A store the scenario allows writes the attempt's real result, the attempt having run,
   and remembers the location in a shadow (object identity hash and physical slot); a read of it is
   an observation (C.3), and C.4's default-deny applies while one lives. `Array >> at:put:` is not
   skipped as C.4 would skip it: the send runs with the real value, a few more continuation steps. A
   callee's soft read of a holder location reads the real value with no dependency: it over-admits.
5. *Soft guards* read only what the owner's own read would be admitted to (its verdict `Owner` or
   `Lease`), since a suspended owner's storage must stay a guard for the reference outcome to hold.
6. *`heap-return`.* A return does not resolve when every live slot issued from the frame up is done
   in the current code epoch; the root frame's return, a dropped attempt and a stale one go the real
   way; an accepted slot whose frame has gone is substituted over the whole stack. The frame-pop log
   of C.9 is not modelled: a stale slot whose frame has gone is not rewound; no run differed from
   the oracle.
7. *No Level 0 checkpoint passes* under a scenario: with no predictor the attempts' passes
   overflowed the trace's Level 0 budget and moved the indices a test reads (`checkpointTrace`), a
   difference from the oracle that was the prototype's own.
8. *The cost hint* stays for methods (H.2) and does not apply to blocks (C.5).

**Findings.**

- The sensitivity pass (information only): with `h`, `σ`, `i + a` and the floor all set aside, seven
  of the eight calibration rows stay below their measured speed-ups: the gap is on the work side.
  The kernels' weighted rate, 53 steps per µs against 68 for K1 and K2 with Integer bodies alone,
  says the Float bodies still weigh less in the clock than in time.
- K5 never issues: every candidacy in its `TaskScope` child is refused at C.1 item 3 (no home
  region, a default allocation lease), which A.5's `borrowed` does not lift; a variant with
  `AllocationRequest private` reads the same. The doit realises A.4's K5, so `borrowed`'s "do not
  build" is A.6's rule on a target the lever cannot reach as C.1 stands.
- The controls C1 (0.867) and C2 (1.877) fall outside 1.1× under `heap-blocks` and `heap-owned`. A.6
  has no rule for it; they are limits of those levers' readings. C2's cause fits the counts (504
  block attempts, about half the work on helpers) and was not traced attempt by attempt.
- `Conformance-Statement.StagedConformanceTest>>testLevelZeroIsOffByDefaultAndHasOneEntryPoint`'s
  `29` failed flag-off in every run of this study: a pin WS-K13 left, fixed on main since. It fails
  alike in the oracle and in every scenario.
- Like for like, three of the suite's runs are void (one test under `heap-blocks`, five under
  `owned` and `heap-owned`, the step budget exhausted).

**Not measured.** How `borrowed` does on its own target (above). Elapsed time (A.1). `heap-return`
with a rewind over a frame that has gone (reading 6). The verdict is not this slice's: the
denominators disagree and A.5's outcome (1) stands.

## The administrator's decisions (D81, 2026-11-10)

Stage 2 read A.5's outcome (1) on D80's clock: `B1(broad)` below the measured speed-up on all eight
rows that have one, by 1.07 to 1.40×, seven of them still below with every overhead set aside. The
verdicts differed with the denominator of `r`, the "confirm"s appearing only where drops were
charged to `broad` and not to the lever. The administrator, given those readings and the choice of
closing, one more fix to the instrument or building a lever regardless: "We close the study and
build nothing. Anyway, the JIT compiler will likely still shift measurements."

- **L.6's off-ramp 2 applies.** No lever is built, nothing ships (M.1), the Windows machine is not
  used (N), and this record is accepted with the study and "not built". The amendments to earlier
  ADRs that wait on a kept lever do not apply; C's and D's designs stay as written for a later round.
- **A.5's outcome (1) stands unfixed, so stage 2 decides nothing.** Its numbers are information. A.6
  is not applied and no denominator is chosen; the column that charges drops to the denominator
  alone confirms nothing.
- **Deferred (D79), with their numbers** (`r` against `broad` under the `E` reading, `RESULTS.md`):
  `heap` K2 4.25, suite 1.00, soak 1.00; `heap-blocks` K1 4.17, suite 1.00, soak 1.00; `owned` K4
  2.58 and 4.61, suite 0.97, soak 0.99; `heap-owned` K3 3.70, suite 0.98, soak 0.98. C1 and C2 stay
  outside A.4's 1.1× under `heap-blocks` and `heap-owned`, a stated limit of K1's and K3's readings.
- **`borrowed` is not measured.** K5's sends never issue: C.1 item 3 refuses every candidacy in the
  `TaskScope` child, which A.5's `borrowed` does not lift. A.6's "do not build" is that rule's
  reading of an empty target, not a finding about the lever.
- **A re-measurement** begins by fixing A.5's calibration, whose gap is on the work side. The
  integrator proposes it when the corpus has grown substantially and at the latest when the next
  Level 0 round is planned (D79); the administrator expects a JIT compiler to shift these numbers,
  so a reading taken before one does not carry over to it. The prototype stays on `ws-p7.4`
  (b1cec493).
- **The idle costs are not changed by this.** `restricted` reads +3.65 % against the limit of 2 %
  (WS-P7.2); D79's "decide later" binds the next release (M.1).

*A ceiling from the runs' own counts* (the integrator's reading, on the administrator's question why
the predictor's learning does not help). The predictor chooses among the sends the rules admit; it
cannot give a continuation other work to do while an attempt runs, and the `E` reading already
grants it perfect foresight of drops. With `x` the share of `W` in attempts above the floor,
`1/(1−x)` bounds `B1` for a perfect predictor at no cost with every such attempt fully overlapped.
The bar `b(p)` is `1.10 · 1.15 = 1.265×` over the flag off where `B1(broad) = 1/ρ`. These shares use
D80's weights, so they carry the calibration's defect. `B1` below 1× on the verdict programs is not
a ceiling of this kind: the prototype, having no predictor, issues attempts that gain nothing.

| lever | suite: `x` | suite: `1/(1−x)` | soak: `x` | soak: `1/(1−x)` |
|---|---:|---:|---:|---:|
| `broad` | 0.096 | 1.11 | 0.287 | 1.40 |
| `heap` | 0.099 | 1.11 | 0.294 | 1.42 |
| `heap-blocks` | 0.158 | 1.19 | 0.296 | 1.42 |
| `owned` | 0.298 | 1.42 | 0.401 | 1.67 |
| `heap-owned` | 0.412 | 1.70 | 0.529 | 2.12 |
| `borrowed` | 0.096 | 1.11 | 0.290 | 1.41 |

## The administrator's decisions (D82, 2026-11-10)

The administrator, on having the JIT's references consolidated into [a plan](../archive/engine-plan.md): "We
then defer idle cost to later tuning steps." **G's idle costs are no longer a condition of the next
release.** `restricted`'s +3.65 % against the limit of 2 % and `broad` against `restricted` on 2 of
12 kernel rows (WS-P7.2) are read again in the tuning steps after the concurrent collector and the
JIT (the plan's section 4). This replaces
D81's bullet on the idle costs, M.1's clause that the idle-cost decision binds the next release and
L.6's off-ramp 6. WS-P7.2's reverted fix (746afeff, b366171a) stays in the history as a candidate for
those steps.

## Implementation notes of slice WS-K69 (K row 6's replacement rule, 2026-12-08)

**K row 6's condition was met.** At 654 classes the record of `Level0Fixture class >> slowPure:`
cost all of its candidacies in `Conformance-LevelZero` under `--level0=broad`. The record's set
comes from a hash of the class index and the selector, and a metaclass's index is the class count
plus its class's. At that count the set was the one where two lessons the suite's harness teaches
after `forgetPredictions` sat: `SequenceableCollection >> do:` refused, and `ArrayedCollection
class >> with:with:with:with:` with four zero-overlap acceptances. The method got no record and
was never a candidate. Seven scripted tests waited forever for a checkpoint of its chain, so
`scripts/check.sh` failed on a class count. The integrator chose the replacement rule over a
change to the tests.

**The rule** is in ADR-022's amendment of the same slice. A full set gives a new method that may
be a candidate the way whose record keeps least that nothing else keeps: a lasting suppression
first, then the shorter countdown, then the shorter zero-overlap run. The evicted lesson's
exponent and lasting bit stay in ADR-028 J.4 item 3's shared table. Two consequences for the
census:

- Case (a), a candidate method classified without a record, cannot happen any more. The census's
  `no_record_classified` and `no_record_sends` stay 0, and they remain in the report only to keep
  its shape.
- Case (b), a record gone since the classification, is placed afresh at the candidacy instead of
  running the send inline. `no_record_consider` counts it as before.

The measuring build `level0-stats` counts the evictions per placed method in its last column,
`evictions`.

**The counts before and after** (untimed, the integrator's request). The figures are the
`level0-stats` totals of release builds of the slice's base (313ea6f1) and of the slice. Under the
reference executor they repeat run after run. Under the parallel executor they move with timing,
and those runs agreed in outcome and differed in counts by about as much as two runs of one binary
do. First `Conformance-LevelZero` with Example 20, 86 tests. The 654- and 655-class images come
from the bisection of the WS-L1c review: an earlier state of that slice's corpus with one and two
empty classes added. The slice's base corpus has 654 classes as well:

| Image, form (reference) | Outcome before → after | Candidacies | Attempts | Suppressed | Evictions |
|---|---|---|---|---|---|
| 654, `--level0` | 51 passed, 35 skipped → the same | 7 226 → 7 142 | 2 537 → 2 569 | 3 216 → 3 084 | 27 |
| 654, `--level0=broad` | 7 errors → 86 passed | 11 963 → 12 282 | 3 527 → 3 667 | 6 292 → 6 357 | 42 |
| 655, `--level0` | 51 passed, 35 skipped → the same | 7 213 → 7 129 | 2 527 → 2 554 | 3 206 → 3 085 | 31 |
| 655, `--level0=broad` | 86 passed → 86 passed | 12 184 → 12 280 | 3 598 → 3 668 | 6 337 → 6 353 | 31 |
| base corpus, `--level0` | 51 passed, 35 skipped → the same | 7 226 → 7 120 | 2 549 → 2 563 | 3 201 → 3 068 | 27 |
| base corpus, `--level0=broad` | 7 errors → 86 passed | 11 970 → 12 272 | 3 537 → 3 660 | 6 285 → 6 354 | 42 |

Under the parallel executor `--level0=broad` went from 5 errors (654), 0 (655) and 3 (base corpus)
to none; `--level0` passed before and after.

Then `tools/level0_diff.py`'s workloads on the base corpus, seeds 1 to 10 summed. Every run
answered, and `tools/level0_diff.py workloads` found the slice's digests equal to the oracle's
(below):

| Workload, form (reference) | Candidacies | Attempts | Suppressed | Evictions |
|---|---|---|---|---|
| the families (default), `--level0` | 2 283 → 2 381 | 743 → 745 | 1 048 → 1 114 | 14 |
| the families, `--level0=broad` | 2 283 → 2 381 | 743 → 745 | 1 048 → 1 114 | 14 |
| the chain kinds, `--level0` | 1 000 → 1 030 | 329 → 360 | 491 → 490 | 10 |
| the chain kinds, `--level0=broad` | 1 010 → 1 040 | 337 → 367 | 493 → 493 | 10 |

Candidacies, attempts and suppressions moved by a few per cent. Methods that other methods'
lessons had shut out now speculate, and the chain kinds' extra attempts (31 and 30) were all
accepted. The fewer candidacies under `--level0` fit case (b): a record replaced after its
classification used to count a suppressed candidacy at every send until its entry was filled
again, while it is now placed afresh, learns, and a lasting lesson stops the counting.

**The suppression still works.** The `thrash` family's `Level0Kernels class >>
sumTo:thenDatumOf:` counted the same before and after, seeds 1 to 10, under both forms and both
executors: 110 candidacies, 30 attempts, 30 guard drops, 30 back-offs (three lessons a seed, the
last lasting) and 60 suppressed candidacies, with no eviction.

**The review round** (2026-12-08, 13:44). The independent review of the slice's first commit,
69685983, found nothing blocking, and the integrator asked for these changes, which ADR-022's
amendment describes:

- A record not used since its set's last eviction goes first (a second chance), so a record whose
  method is no longer sent cannot pin its way.
- The evicted record's zero-overlap run goes to the shared table, so three live methods in one set
  still reach their suppression, each after at most 44 zero-overlap attempts.
- A placement reads the shared lesson first, and a method whose lesson lasts evicts nothing; an
  observation evicts nothing either.
- A candidacy whose record has gone places it from the entry's byte, with no second walk of the
  bytecodes.
- A countdown that finds its record lasting ends the entry's candidacy, and it computes one
  identity hash, not two.
- `tools/level0_bound.py` no longer counts case (b) as lost.

The counts of the round, untimed, `level0-stats` totals as above (69685983 → the round). The
outcomes did not change: every leg passed on every image under both executors.

| Image, form, executor | Candidacies | Attempts | Suppressed | Evictions |
|---|---|---|---|---|
| 654, `--level0`, reference | 7 142 → 7 110 | 2 569 → 2 538 | 3 084 → 3 082 | 27 → 21 |
| 654, `--level0=broad`, reference | 12 282 → 12 292 | 3 667 → 3 683 | 6 357 → 6 350 | 42 → 36 |
| 655, `--level0`, reference | 7 129 → 7 128 | 2 554 → 2 574 | 3 085 → 3 062 | 31 → 20 |
| 655, `--level0=broad`, reference | 12 280 → 12 272 | 3 668 → 3 663 | 6 353 → 6 349 | 31 → 25 |
| base corpus, `--level0`, reference | 7 120 → 7 118 | 2 563 → 2 559 | 3 068 → 3 069 | 27 → 21 |
| base corpus, `--level0=broad`, reference | 12 272 → 12 270 | 3 660 → 3 663 | 6 354 → 6 348 | 42 → 36 |
| 654, `--level0=broad`, parallel | 11 555 → 11 168 | 4 166 → 4 118 | 4 798 → 4 488 | 27 → 20 |
| 655, `--level0=broad`, parallel | 10 752 → 11 081 | 4 140 → 4 043 | 4 032 → 4 498 | 29 → 8 |
| base corpus, `--level0=broad`, parallel | 10 981 → 10 992 | 4 065 → 4 045 | 4 373 → 4 365 | 21 → 17 |

Under the reference executor, candidacies, attempts and suppressions moved by about 1 % or less,
and evictions fell by 14 to 35 %: the second chance gives the way of a stale record first, which
has nothing left to lose. The parallel runs moved by what two runs of one binary differ by.
On `tools/level0_diff.py`'s workloads, seeds 1 to 10, the round changed no count under the
reference executor, the evictions included (14 for the families, 10 for the chain kinds), and the
parallel runs again moved within their spread. Every digest was the oracle's.

The `thrash` family's method counted exactly as before under both forms and both executors: 110
candidacies, 30 attempts, 30 guard drops, 30 back-offs and 60 suppressed candidacies, no eviction.

## Implementation notes of slice WS-K82 (Level 0's tables at size, 2026-12-10)

**The findings.** The size audit (`docs/maintain/archive/size-sensitivity-audit.md`, slice WS-K70) found Level 0's
three predictor tables fixed at build time. Each worker kept 1 024 method records and 1 024 site
records, in 512 two-way sets each. The workers shared 4 096 direct-mapped words. With W live
candidate methods the share whose set holds at most two, so that they never evict one another, was
74 % at 500, 42 % at 1 000, 10 % at 2 000 and under 1 % from 4 000 on (F3). A site whose set's two
ways held lasting suppressions got no record (F4). A collision in the shared table overwrote
another key's lesson: 78 % of 1 000 live keys kept their word, 38 % of 4 000, 9 % of 10 000 (F5).
All of it is advice: a lost lesson costs attempts, never an answer.

**The sizes** (`level0_predictor::Level0Sizes::for_methods`). `Interpreter::new` counts the image's
methods (`level0_predictor::image_methods`: the method dictionaries' sizes over the class table,
as `ImageView::method_count` counts them) and builds the world with these sizes, kept for the
session:

- each worker's method records and site records: a record per four methods, rounded up to a power
  of two, at least 1 024 (the sizes until the slice, `PREDICTOR_ENTRIES` and `PREDICTOR_SITES`)
  and at most 2^18 (`PREDICTOR_RECORDS_MAX`);
- the shared table's words: a word per method, rounded up, at least 4 096 (`LESSON_ENTRIES`) and
  at most 2^20 (`LESSON_ENTRIES_MAX`).

| Image | Methods | Records and site records | Shared words |
|---|---|---|---|
| a bare heap (unit tests) | 0 | 1 024 | 4 096 |
| today's | 9 884 | 4 096 | 16 384 |
| Pharo-sized | 150 000 | 65 536 | 262 144 |
| an application | 300 000 | 131 072 | 524 288 |
| the caps | from 524 289 | 262 144 | 1 048 576 |

The same image gives the same sizes, so a seed's trace is the same run after run, and a fresh
session the test runner opens (slice WS-K77) has its first session's sizes. The sizes are fixed
when the session opens: an application loaded into the image at run time keeps the sizes of the
image its session opened on, and only a session opened on an image that already holds the
application counts its methods. Growing them on evictions instead, the audit's
other proposal, would have kept memory to the working set, but needed a rehash and the method
cache's record indices remapped, and a reset back to the floor for each test's seed.

**Memory per worker** (records 24 bytes, site records 20, both sizes as before; the site records
allocated at the worker's first site lesson, so only under `broad` after a recovery): today 96 KiB
and 80 KiB (24 and 20 before); at Pharo size 1.5 MiB and 1.25 MiB; at application size 3 MiB and
2.5 MiB, 88 MiB at 16 workers under `broad`. The shared table, 8 bytes a word per session: 128 KiB
today (32 before), 2 MiB and 4 MiB. It is allocated at its first lesson, so a session without the
flag allocates none, where it held 32 KiB before. The method cache's record index is a `u32` (a
`u16` before, ADR-022's amendment): 8 KiB a worker where it was 4.

**What the first use costs** (untimed). A worker's first Level 0 use allocates and fills its
records (3 MiB at application size, 96 KiB today; 24 KiB before) and its first site lesson its
site records (2.5 MiB; 80 KiB). The shared table's first lesson, read or published, allocates and
zero-fills its words (4 MiB at application size, 128 KiB today) inside `OnceLock::get_or_init`,
and another worker's first lesson waits on the `OnceLock` while it fills; before the slice the
32 KiB were filled when the world was made. At memset speed, some 10 GB/s, 4 MiB is about 0.4 ms,
once a session. Each later `lesson` and `teach` passes the `OnceLock`'s initialised check, an
acquire load and a branch, and reads the table's generation once more to drop a stale generation's
read or publication (below); a publication that wrote a word fences once (`SeqCst`) before reading
the generation again.

**The shared table is two-way** (`SharedLessons::teach`). A key's word is found among the two of
its set by its tag and generation, as before. A key without a word there takes a word that holds no
lesson of the current generation, else the one whose lesson is worth least: a countdown before a
lasting suppression, then the smaller exponent, the sites' bit, the shorter run; the first of two
equal ones. A lasting lesson costs the most attempts to learn again, and a worker's record gives it
up first (slice WS-K69's rule), so the table gives a countdown's word before a lasting one's. The
new lesson is always written, as the direct-mapped table wrote it, so a third key, a countdown
too, takes a set whose two words both last from one of them: the table keeps a lasting lesson
against countdowns of its set's other key, not against every newcomer. An empty lesson is written over nothing. Two workers publishing one
key at once may each take a way; the reads and merges use the first, and the other is a lesson
taught for that key, lost or late.

**The section 4 shares at the new sizes**, the share of W live keys whose set holds at most two, by
the audit's Poisson model and by the tables' own set functions over random keys
(`the_image_sized_tables_keep_what_the_size_audit_counts`; the second figure):

| W | Before: records | Before: shared | Today: records | Today: shared | Pharo: records | Pharo: shared | Application: records | Application: shared |
|---|---|---|---|---|---|---|---|---|
| 1 000 | 42 % | 78 % | 91.3 / 91.2 % | 99.3 / 99.4 % | 99.95 / 100 % | 100 / 100 % | 99.99 / 100 % | 100 / 100 % |
| 4 000 | 0.4 % | 38 % | 41.9 / 42.6 % | 91.3 / 92.4 % | 99.3 / 99.2 % | 99.95 / 100 % | 99.8 / 99.9 % | 99.99 / 100 % |
| 10 000 | 0 | 9 % | 4.5 / 4.7 % | 65.5 / 64.4 % | 96.2 / 96.2 % | 99.7 / 99.7 % | 98.9 / 98.9 % | 99.93 / 100 % |

Today's image cannot have 10 000 live candidate methods on a worker: it has 9 884 methods. The site
records are sized as the method records and have their shares.

**F4** keeps its policy: a site's lasting suppression never yields its way. The tables at the
image's size make a full set rare. A site left without a record still reaches its lasting
suppression through the shared table, which is two-way now: its recoveries' lessons are published
there, the third lasts, and its candidacies are suppressed from then on (`Predictor::teach_site`,
`Predictor::site_suppressed`, moved from the interpreter so that a unit test drives them). Only
its two countdowns are lost on that worker.

**The reset costs the same at every size** (the integrator's request). It emptied every record of
every worker at its next quantum and every shared word, which at application size would have been
5.5 MiB a worker and 4 MiB a session at each test's seed. A record and a site record now carry
their predictor's stamp, a `u16` in place of the `valid` flag (the records' sizes unchanged), and
`Predictor::forget` moves the stamp: a record of another stamp is an empty way. The tables are
emptied when the stamp comes round, once in 65 535 resets. A shared word keeps 15 bits of its
generation, in the bits 9–15 the lesson left free and the 8 bits it had (ADR-028's amendment), and
`SharedLessons::forget` moves the generation and empties the words only when the new one is a
multiple of 2^14 (`LESSON_CLEAR_PERIOD`). A word written under generation g is emptied by one of
the two clears after it, before generation g + 2^15 could read it. A publication racing with a
reset, under the old generation, is one quantum's. A worker that has not seen 2^14 resets (its
predictor's generation that far behind, as an idle worker's may be) neither reads nor publishes:
`teach` drops a publication of a generation `LESSON_CLEAR_PERIOD` or more behind the table's,
which a clear may have run since and whose word would keep its stamp past the next clear, and
`lesson` answers no lesson for one. A reset that passes that point between the check and the write
takes the word back after it (a release fence orders the clear's stores after the new
generation, so that a publisher whose compare-and-swap read a cleared word reads that generation
after its own fence). Only a publication stopped twice — between its check and its write
while the generation passes a clear, then between its write and taking it back for most of 2^14
resets — could still be read under the generation 2^15 later: a wrong lesson, advice. The method cache's 2 048 summary bytes are still
cleared at each reset. The send's path is unchanged: a lookup compares the stamp where it tested the
flag, and the countdown reads the predictor's stamp beside the record.

**Tests.** New, independent of the image's size:

- `the_tables_are_sized_from_the_images_methods`: the rule, the caps, and every set function inside
  its table at each size.
- `a_set_filled_past_two_ways_at_the_image_sized_table_still_places_every_candidate` (F3): three
  methods of one set at an application's size, past index 65 535.
- `a_site_whose_set_lasts_twice_over_learns_its_lasting_lesson_through_the_shared_table` (F4).
- `a_collision_in_a_two_way_set_loses_the_weaker_lesson_and_makes_none_up` (F5): six keys of one
  set, each newcomer taking the way worth least, the old generation's words first.
- `the_reset_costs_the_same_at_every_size_and_no_word_outlives_its_stamp`: 65 537 resets of a
  predictor and 2^15 of the shared table, with a publication racing with a clear.
- `a_publication_a_clear_period_behind_is_dropped` and
  `a_reset_racing_with_publishers_and_readers_makes_no_lesson_up` (the review's): a reset thread
  passing four clears or more while four publishers — one current, three 2^14 - 1, 2^14 and 2^15
  generations behind — and two readers run; every lesson read is its key's and of the reader's
  generation, told apart from one 2^15 away by the run it carries. A read during which 2^14
  resets or more went by, the documented window, gets no verdict; with the drop disabled the test
  fails at every run.
- `a_countdown_finds_its_record_past_65_535_through_the_widened_slot` (`level0`'s unit tests).
- `the_sessions_predictor_tables_follow_the_images_methods` (`tests/level0.rs`): today's image
  above the floor, the count equal to `ImageView`'s, two sessions the same sizes.
- WS-K69's `a_race_on_the_shared_table_only_loses_or_delays_a_lesson` runs at the floor and at
  65 536 words with two threads publishing each key;
  `a_sites_record_is_kept_apart_from_the_methods_other_sites` and the other predictor tests are
  unchanged at the floor.

`Level0Issue::cache_index` stays a `u16`: it holds the method cache's set (1 024), which the slice
does not resize. The audit's slice 8 widens it with the cache. No process record changes, so
ADR-011 stands.

**The counts on today's suite** (the `level0-stats` build, untimed, `--reference --seed 1`, main
86b8e677 against the slice on one image). `Conformance-LevelZero` with Example 20, deterministic
over two runs each:

| Form | Candidacies | Suppressed | Attempts | Evictions |
|---|---|---|---|---|
| restricted, before | 6 815 | 3 093 | 2 216 | 25 |
| restricted, after | 6 822 | 3 104 | 2 215 | 1 |
| broad, before | 11 924 | 6 299 | 3 349 | 28 |
| broad, after | 11 924 | 6 307 | 3 345 | 1 |

The one eviction left is `Level0Case >> count:in:`'s, which the harness's crowding primitive
forces. Besides the evictions, 17 methods under `--level0` and 21 under `--level0=broad` moved,
each by one to six candidacies, suppressions or attempts, or in its zero-overlap runs, as lessons
an eviction had lost or delayed were kept. The whole suite moves by run-to-run spread on either
side (two runs of each, about 0.1–0.4 %), but not in evictions: 5 759 and 5 786 before, 324 and 324
after under `--level0`; 5 801 before and 324 after under `--level0=broad`. Every outcome is as
before: 2 348 passed and 82 skipped under `--level0`, 2 383 and 47 under `--level0=broad`.

**Checks.** `Conformance-LevelZero` with Example 20 under `--level0` and `--level0=broad`, the
reference executor at seed 1 and the parallel executor at seeds 1..3 with `--jit off` and
`--jit on` (accepted beside the flag, nothing compiled): 52 passed and 35 skipped, and 87 passed.
`tools/level0_diff.py results --traces --require-passing Level0WorkloadTest` over the whole
suite's reference runs at seed 1, each form against the run without the flag: 4 860 outcomes and
130 traces, none disagreeing. `tools/level0_diff.py workloads` over seeds 1..10, both forms: 70
runs, every digest the oracle's. No timed reading was taken. The send's path reads what it read
before, a stamp where it read a flag; a shared lookup reads its set's two adjacent words where
it read one. Records spread over a larger table may miss the cache more often.
