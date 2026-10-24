## Implementation notes of slice P1.1 (the §34.4 baseline's first pass, 2026-10-24)

Slice WS-P1.1 (K "WS-P1", P1.1; E.1–E.5, E.4 h; D37 questions 3 and 10) on main 4ff745d (round 1
merged but WS-A11.1), merged with main MERGE-COMMIT (WS-A11.1) for the rows that read A11.1's
counters. It measures and decides nothing: no runtime, heap, authority or compiler code, no
`Cargo.toml` profile changed; `crates/mt-conformance/Cargo.toml` gains the two `[[bench]]` entries.
What landed, and where:

- **`sched_costs`** (`crates/mt-conformance/benches/sched_costs.rs`, `harness = false`; E.1's
  "explicit scheduling overhead", "context establishment", "result and failure publication", E.4 h):
  `futures-demo` (ADR-011's futures demo as the M2 exit ran it, 10 µs / 100 µs / 1 ms bodies, the
  reference executor and 1 to 15 workers, medians of 3), `futures-loops` (an actor request, `Task
  execute:`, a future, a scope of one fork, the forks of one scope, one at a time; `--only futures`
  runs both), `contexts` (what the creator pays per child on 4 workers: a future with no capture,
  `childCreate` alone, an empty plan, 1 and 8 snapshot entries, 8 captured bindings,
  `asSafeCallable`, a turn's start, forks with and without a read-only borrow, `TransferResult
  build:`, and the plans alone), `publication` (a result, an outcome, a value, a transfer claim, a
  failure typed and as data, per round trip on one worker), `horizon` (the tags `RuntimeDiagnostics
  tagBudget` counts issued by G.5's program, its allocating variant and the futures demo on 1 and
  15 workers, and by one pass of the stage-6 soak's selection, read from `scripts/stage6-gate.sh`;
  gated on `respondsTo: #tagBudget`).
- **`gc_costs`** (`benches/gc_costs.rs`; E.1's "garbage collection", §29.1): `heap` (pauses over
  graphs of 10 MB, 100 MB and 1 GB of 144-byte objects held by the invoker, 1, 4 and 15 workers; the
  wall clock per forced collection, the runtime's pause, live words and roots from `RuntimeDiagnostics
  collections` where the image has it), `roots` (in-process: the root set of children, endpoints,
  leases with their grants, actors and regions at a burst's peak and after its release, each shared
  root source's trace timed apart, the pause from `Heap::stats`), `rate` (collections against
  allocating callbacks and futures on 1 to 15 workers), `serial` (the pauses' share of G.5's run,
  gated on `respondsTo: #collections`).
- **`support`**: `support/image.rs`, the image runner both benches share (`Cli::locate`, `run`,
  `run_padded`, `try_run`, `responds`; `flags`, `rounds`, `worker_counts`); `support::settle`, which
  every bench's header now calls — the readings polled until one is below 5 %, at most 60 s — so that
  a bench's first section stops reading its own start (below, departure 6).
- **`RESULTS.md`**: the section "The §34.4 baseline, pass 1 (M7.0 base 4ff745d)" — the method, the
  runs with every section's readings, one part per category of E.1, the two ratified numbers and the
  target's gap, the horizon, what moved —, the benches' rows in its table, the commands, the threats.
- **Documents**: `docs/development.md`'s two bench rows; `CHANGELOG.md`; `docs/roadmap.md`'s M7
  progress; these notes.

**Departures from E.1 and E.2, decided conservatively:**

1. `sched_costs --only futures` holds two sections, `futures-demo` and `futures-loops` (the actor
   request round trip and the `Task execute:` and `TaskScope fork:` + `join` loops the brief lists
   with it), so that the demo's scaling rows and the round trips can be repeated apart; `--only
   futures` runs both, as the brief's command reads.
2. Context establishment is the creator's loop on 4 workers, the children running and settling on
   the other three: what the creator pays under that contention. "The capture and boundary work
   apart (`childCreate`'s share)" is read from variants — `childCreate` called alone (the wrapper's
   0.3 µs), an empty plan, 1 and 8 snapshot entries, 8 captured bindings, a fork with and without a
   read-only borrow — and from the plans built alone, which the measurement added once it showed
   the plan dominating (a departure from E.1's list, an addition).
3. A turn's start is measured pipelined: n one-way messages and one request awaited, per message —
   an actor's turns follow each other, so a turn's start alone is not observable from Smalltalk.
4. `gc_costs`' heaps: pages of 1 000 Arrays of 16 slots (144 bytes), built by the invoker alone —
   `manytalk run`'s step budget (200 million) bounds a one-worker build to about 12 million
   objects, so 1 GB of 80-byte objects did not fit —, and collected with the other workers idle,
   their roots lent: the rows show the pause against the live heap and the worker count without a
   stop under load (ADR-011's 4.9 µs).
5. `gc_costs`' roots are measured in-process (the kernel image booted under the reference executor,
   so that nothing runs between two evaluations), each shared root source traced alone with a
   counting visitor outside a collection, the pause from `Heap::stats`; 4 000 actors, not 10 000 (the
   in-process ledger's actor table holds 4 096). `RuntimeDiagnostics collections`' roots visited is
   read in `heap` where the image has it.
6. E.2's quiet machine at a section's first reading: the readings showed every bench's first
   section marked again and again by its own start — `cargo bench`'s checks and an image just written
   —, so the repeats passed the image already built (`--image`) and `support::settle` makes every
   bench wait for a quiet reading (at most 60 s) before its first section; `gc_costs`' heap runs its
   largest graph first so that its closing reading does not meet the kernel reclaiming a gigabyte.
   The benches' numbers are not affected; their CPU readings are.
7. E.2's environment sizes: `tx_costs` and `tm_costs` pad nothing, so the rows that moved were rerun
   with the bench's own environment grown (`P11_PAD`, 0 to 3 584 bytes in steps of 512, which every
   `manytalk run` child inherits), eight separate runs of the bench, the median of the eight sizes'
   medians and their range reported (`family_costs`' `reads` keeps its own `MT_PAD`).
8. E.4 (h)'s soak: `manytalk test` has no hook to read a diagnostic after its last test, so the
   soak's tags are one pass of its selection composed in `manytalk run --workers 15`, a run per test
   class, every selected test a `Task` of its own (as `manytalk test` runs a test in a process of its
   own), three passes; the soak's own wall time per seed (`manytalk test --parallel --seeds 1..100`
   with the gate's filters) is the denominator. HORIZON-DEPARTURE.
9. E.4 (b)'s `sched_costs --only strings` is P1.2's experiment and is not built here.

**What moved, and why** (RESULTS.md, "What moved beyond noise"): five rows moved beyond noise, each measured again over eight environment sizes before it was
believed. (1) `tx_costs`' `Plain` loop, +9.4 % against e4b4bfb where 78b3f1b measured +0.8 %: the
image's, not the code's — this binary runs it 8.4 % faster over an image of C8.0's corpus (442
classes, 4 294 methods against 538 and 5 830), within 1 % of e4b4bfb; M7.0's method-cache finding
(the cache indexes by the selector Symbol's address) grown with round 1's corpus. (2) A
transactional read in the TM, +1.7 to 3.4 ns (`tm_costs`; `commit_clock`'s single-threaded commits
over stripes 8.5 % slower with it): the family view's lookup and the witness's test every `Tx::read`
makes since M6 (WS-T4.1 part 2, WS-T4.2). (3) A `var` class variable's and a class-side slot's read
inside an attempt, +8 to 10 ns at the image level: (2)'s share and more, not located. (4) An
exported failure at a transaction's boundary, +2 to 3 µs, also against M6's round 1: not located,
the image the suspect. (5) G.5's 10 µs bodies inside a transaction on one worker, +1.6 to 2.3 %
while M4's rows are 2 % faster and empty-bodied members unchanged: the bodies' in-attempt work. The
first run's in-attempt `SharedStorage` read, 91 ns, was the environment trap WS-F4.2 found on that
row (20.8 ns over eight sizes against 17.8). Everything else is within its noise of the records.

**The horizon** (E.4 h; D37, question 10): HORIZON-SUMMARY

**The target's gap** (D37, question 3): G.5's 10 µs bodies inside one transaction on 15 workers reach
1.79× (window 16; 0.54× under window 0) against the owner's 8× — 573 ms against the 128 the target
asks, a factor of 4.5 —; the gap A11.2 closes with the levers E.4 (d) names. The two ratified checks
hold: 10.17× (at least 8×) and 7.86× (at least 7×).

**Verification.** VERIFICATION

**For P1.2, A11.2, D7 and H1:**

- *P1.2*: the five moved rows above are E.4 (c)'s material, measured over eight environment sizes
  each; the `Plain` loop's 9 % is the image's object placement (the same binary 8.4 % faster over
  C8.0's corpus), so a build experiment on `Plain` holds the image fixed and an image experiment
  holds the binary — M7.0's integrator found the same, and any corpus change moves it again. The
  in-attempt rows (`rollback`, `detection`), the failures' 2–3 µs and the 10 µs members' 2 % on one
  worker are the bisection's candidates. E.4 (a)'s miss rate needs `barrier-stats` (the ownership
  checks' line of the glance table waits for it); E.4 (b) adds `sched_costs --only strings` (not
  built here); E.4 (f)'s allocating callbacks are `gc_costs --only rate` and the horizon's E.4 (f)
  variant of G.5 (one small object a callback); E.4 (g)'s roots are `gc_costs --only roots`: after
  bursts of 10 000 children, endpoints, grants and regions and 4 000 actors the peak-following roots
  cost at most 1.7 µs a collection against 3 ms pauses (below 0.06 %). The method: every bench now
  settles before its first section; pass `--image` to repeats; `pads.sh`'s loop (RESULTS.md's
  commands) for the environment sizes; groups under the lock waited up to 25 minutes for quiet.
- *A11.2*: the owner's target stands at 1.79× against 8× (573 ms against 128 on 15 workers, a factor of
  4.5), its curve falling past 4 workers (2.47× on 4, 2.15× on 8) where M4's rises: E.4 (d)'s
  levers. Beside E.4's list, this pass found **the `under:` plan built in Smalltalk at every
  establishment** — 343 bytecodes for an empty plan, 712 for one name, 8 432 for eight; 14 to 263 µs,
  ten to a hundred times `childCreate`'s 1.7 µs, and 37 µs of a fork's 49 under a read-only borrow
  (`sched_costs --only contexts`) —: a literal plan is a constant whose value could be built once
  (by the compiler, or cached by the literal); not E.4's to decide, the owner's to place.
- *D7*: `tools/baseline_check.py` (D7.2) reads P1.3's section ("ManyTalk 0.1: the §34.4 baseline");
  this pass's section names its commit in its title and keeps one line per category in "The
  categories at a glance", the form P1.3 can keep. The release gate's `--with-benches` rerun of
  `family_costs --only scaling --runs 3` stands at 10.17× and 7.86× today. The statement's known
  limits take the horizon's sentence (below).
- *H1*: `docs/development.md` carries the two bench rows (`sched_costs`, `gc_costs`) after
  `family_costs`'; the CHANGELOG's known limits take the horizon's sentence (below); the README's and
  `docs/architecture.md`'s baseline pointer stays P1.3's.
