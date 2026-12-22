# Roadmap

Where ManyTalk stands on `main`, what comes next and in which order, and what is done. The
rounds follow [the engine plan](engine-plan.md), each started on the administrator's word. The
administrator's decisions are in [decisions.md](decisions.md), each round's design is its ADR
([adr/](adr/README.md)), each release's changes are in the [CHANGELOG](../CHANGELOG.md), and the
project's background is the administrator's [history](history.md). The text of earlier versions
of this file, milestones M0 to M9 with their scopes and exit criteria among them, is in the
repository's history (`git show v0.4.0:docs/roadmap.md`).

## Where things stand

**ManyTalk 0.8.2** (2026-12-18), the 0.8 series' second patch release (D198), is the current
release: both release gates passed on its tree but for the items D182 and D202 waived, and the
administrator accepted it (D203). It brings the process-local young space behind `--low-latency`
(ADR-037), the idle trigger, the System view's counters and the job slot's fix for an LLVM
miscompile (reported upstream). 0.8.1 (2026-12-09) and 0.8.0 (2026-12-07, the JIT's release, D173)
came before it. The 0.8 series is the one supported series (D45).
- **Platforms and formats:** macOS on Apple Silicon and Windows 11 on x86_64; image format 1,
  bytecode 2, runtime layout 10. Main writes and reads image format 2, runtime layout 12, and
  refuses format 1 (D201): rebuild an image with `manytalk build`.
- **The JIT** ([ADR-036](adr/ADR-036-jit.md)): on by default wherever the parallel executor runs
  (`--parallel`, `--workers N`), `--jit off` the opt-out; every command's default executor, the
  reference executor, stays the interpreter. The §34.4 scaling checks bind with the JIT on from
  0.9.0 (D206), in the 0.8 series with it off (D172).
- **The language:** the reference language, stages 1 to 6 under both executors. Restricted Level 0
  (stage 7) is behind `--level0` and broader Level 0 (stage 8) behind `--level0=broad`, each off by
  default. What it leaves out, stage 9 among it, is refused before effect with a test
  ([the staged-conformance statement](conformance.md)).
- **The collector:** [ADR-032](adr/ADR-032-parallel-copying.md)'s parallel copying, which stops the
  world, with [ADR-034](adr/ADR-034-sliding-compaction.md)'s sliding compaction where a copy would
  not fit under the ceiling, and [ADR-033](adr/ADR-033-zoning.md)'s frozen code region on by
  default.
- **MCP:** `manytalk mcp`, `serve --mcp`, application projects and the Claude Code plugin
  `manytalk` with its guide ([ADR-035](adr/ADR-035-claude-code-mcp.md)).

**Released in 0.8.0** (the CHANGELOG's `[0.8.0]` has each):
- **A cheaper interpreter step** (WS-T0): `Plain` takes 0.70 of its time on the release machine
  and 0.83 on the administrator's Windows machine.
- **`String >> at:` in constant time a character** over a String with characters beyond ASCII
  (WS-K54).
- **The JIT's design round, J0, is done:** [ADR-036](adr/ADR-036-jit.md) is Accepted, its spike
  read go (`Plain` at 0.17 of T0's time on arm64), and the administrator decided go (D167).
- **The JIT's first part, J1a** (WS-J1a), behind `--jit on`, off by default, on arm64 macOS:
  - the crate `mt-jit`, `mt-core`'s stack type, the frame record in C layout and the executable
    region;
  - compiled code between sends, each send an exit to the interpreter.

  With the JIT off, no guard row is above 1.03 at both layouts, on the release machine and on the
  administrator's Windows machine, where the JIT stays off with one notice (WS-W4). With it on,
  loops without sends take about 0.09 of their time; the send-heavy programs ran 5 to 7 % slower
  until J1b.
- **The JIT's second part, J1b** (WS-J1b), behind the same flag:
  - compiled sends with an inline cache per worker, a miss through the interpreter's own send;
  - returns linked to the caller's code, blocks entered compiled;
  - one code table shared by the workers, the region flushed whole when full
    (`MANYTALK_JIT_CODE_BUDGET`).

  With the JIT off, no guard row is above 1.03 at both layouts, on the release machine and on the
  administrator's Windows machine (WS-W5). With it on, on one worker, `Plain` takes 0.29 of its
  time, `send` 0.08, and the compiler and json programs 0.52 and 0.41.
- **The JIT's third part, J1c** (WS-J1c): `scripts/check.sh` runs the image suite, the stage-6 soak
  selection, the Level 0 workloads and the timed rows' final state with the JIT on against the
  reference executor, beside the exit stress, a small code budget, GC stress and the verifying
  build. Each run must show compiled code entered and its settings in force. It adds about 3
  minutes to the check. Read at one worker and at 15, J1b's gains held (`Plain` 0.28 to 0.29, the
  programs 0.40 and 0.50), 15 workers within about 5 % of one; the code takes 128 to 138 bytes per
  bytecode byte and 3.5 to 5.7 µs a method to compile.
- **The JIT's x86-64 half, J2** (WS-J2a, WS-J2b, WS-J2c), behind the same
  flag: an x86-64 encoder checked against the system's assembler, templates for everything J1a
  and J1b compile, Microsoft's x64 convention, Windows' region mapped twice (writable and
  executable) with its unwind data, the Arbitrary Code Guard read at the start; Windows on arm64
  refuses the region with C.1's notice. On the administrator's Windows machine the six crates'
  tests, the image suite with the JIT on against the reference executor, the exit and GC stress,
  the verifying binary and `scripts/check.sh` with the JIT's gates all passed at the first run;
  with the JIT off, no guard row is above 1.03 at both layouts there. The compiled code's unwind
  range begins at an `int3`, and a test unwinds from every instruction of the trampolines and of
  two methods (WS-J2c). With the JIT on, on one worker there, `loop` takes 0.05 of its time,
  `send` 0.07, `Plain` 0.30, and the json and compiler programs 0.40 and 0.52; 15 workers read as
  one, every outcome the reference executor's. The arm64 code and the flag-off path are
  unchanged.
- **J3's first part, the ownership test made cheap** (WS-J3a): a worker keeps an attempt's chunk
  across the attempt's detach, so a long attempt no longer opens a chunk at nearly every
  allocation, and the test inside an attempt tries its last hit before it halves the sorted ranges.
  On the release machine `Plain` inside an attempt takes 0.70 of its time and the compiler inside
  one 0.74; an attempt's own cost over the same loop outside falls from 45 % to 1.6 % on `Plain`
  and from 37 % to 2.6 % on the compiler. Outside attempts the readings are unchanged; the JIT is
  unchanged.
- **The attempt compiled** (WS-J3b1 on arm64, WS-J3b2 on x86-64), behind `--jit on`: a method
  runs compiled inside a transaction's attempt as well, as code of its own for that mode, never
  mixed with the code outside attempts; the code epoch is compared inline, and a store into an
  object the attempt allocated is tested inline against the attempt's current chunk, the rest
  through the interpreter's own path. A `--level0` session still runs no compiled code. On the
  administrator's Windows machine the image suite with the JIT on gives the reference executor's
  every outcome, and `scripts/check.sh` passes. With the JIT off, no guard row is above 1.03 at
  both layouts, on the release machine and on the administrator's Windows machine.
- **J3's gates and readings** (WS-J3b3): `scripts/check.sh` fails if a JIT lane's runs entered no
  compiled attempt, and five attempt rows join the JIT's differential rows under every
  configuration. On the release machine, with the JIT on, `Plain` inside an attempt takes 0.31 of
  its time before J3b and the compiler inside one 0.53, so the JIT gains inside an attempt 3.2×
  and 1.9× against 3.5× and 2.0× outside; outside attempts nothing moved (1.000 and 1.005). An
  empty transaction is 1.07 of its time (an entry into compiled code and an exit each attempt),
  and a shared write outside attempts 1.06, where both builds count the same work; read again
  quietly at both layouts in J5's first hold, it is 1.004 and 1.025, a swing of the layout.
- **The candidate for 0.8.0** (WS-J5a): the JIT on by default wherever the parallel executor runs
  (`--parallel`, `--workers N`), `--jit off` the opt-out; every command's default executor stays
  the reference executor, so a plain `run`, `test`, `serve` or `mcp` stays interpreted, and a
  Level 0 session makes no code region. `scripts/check.sh` and the release gate keep explicit
  interpreter runs (the suite, the verifier, the soaks with and without fault injection, the
  fixpoint, the statement); the version is 0.8.0. On the administrator's Windows machine, with the
  JIT on, `Plain` takes 0.30 of its time, the compiler 0.52, and inside an attempt 0.33 and 0.54
  (WS-W7), as on the release machine.
- **The §34.4 checks' bodies sized by duration** (WS-J5b, D171): the three ratified checks' bodies
  were fixed iteration counts, which T0 and then the JIT shortened (a "10 µs" body took 5.2 µs
  interpreted and 0.5 µs compiled), so the checks read 2.55×, 2.00× and 0.34× with the JIT on in
  J5's first hold, no regression among them. Each body is now sized to its nominal 10 µs or 100 µs
  in the arm being read, the ratified numbers unchanged, and `tools/baseline_check.py` refuses a
  check whose body strays by more than 10 %.
- **J5's go** (D172, WS-J5c): the JIT stays on by default. The §34.4 scaling checks bind with the
  JIT off, `tools/baseline_check.py --with-benches` rerunning them so, and the JIT-on readings
  stand beside them: G.5 7.20× (10.19× off), Q.2 8.31× (8.66×), D38 3.23× (2.93× in the bench row
  step 5 reruns). D38's criterion is 2.5× for the 0.8 series, by its own rule; G.5's JIT-on reading
  and a callback's cost with the JIT (1.2–1.3 of its time) are 0.8.0's known limits.
- **Level 0 stays interpreted under the JIT** (WS-J4, D164 (3)): `--level0` beside `--jit on` runs
  no compiled code, recorded with two tests that read the JIT's own counts at zero.
- **Fixes:**
  - the MCP walkthrough's problems found at 0.7.0 (WS-MC5);
  - a macOS network read (WS-K55);
  - order-dependent ledger tests (WS-K58);
  - a JIT test that depended on where the heap lay (WS-K60);
  - `manytalk test` honours a test class's `isAbstract` and `testSelectors`, as the MCP tool
    `run_tests` does (WS-K64);
  - a primitive told not implemented by its table row, not by its function's address, which
    Windows' linker may fold with another's (WS-K61; confirmed on the administrator's Windows
    machine, where batch AG's `scripts/check.sh` passed too: WS-W6);
  - `manytalk mcp`'s `SIGHUP` test says why it cannot run where `SIGHUP` is ignored (WS-K62);
  - `manytalk mcp`'s supervisor bounds an idle image's stop after the end of its input, and after a
    termination signal there lets queued calls finish while each answers within 5 s (WS-K63);
  - a heap test's check of chunk sizes under GC stress (WS-K65);
  - the web server's listener test binds a port the system picks, so that the release gate's
    simultaneous runs cannot meet on one, and the supervisor's test of a signal after the end of
    the input waits until the end was read (WS-J5a).
- **Documents:** the third-party notice beside `LICENSE` (WS-K52); `docs/web-tools.md` in two parts
  with a screenshot of each tab (WS-K57); the Claude Code guide says that the plugin's server runs
  the reference executor, one worker, and how an entry of one's own gets more workers or the JIT
  (WS-CC4, D170).

**Released in 0.8.1** (the CHANGELOG's `[0.8.1]` has each):
- **The parallel quantum under the JIT** (WS-J6): outside a transaction's attempt, a quantum is
  8 times the scheduler's steps while the JIT is on, about as long in time for compiled code. G.5
  at 15 workers with the JIT on reads 10.06× and 9.92× at the two layouts against 0.8.0's 7.39×
  and 7.14×, and 10.56× against 6.10× on the administrator's Windows machine; nothing moved with
  the JIT off (`RESULTS.md`, WS-J6's section).
- **The scaled quantum inside attempts** (WS-J6b): a member's 8 × 1 024 steps run as sub-quanta
  whose entries poll its doom and turn, so a doomed member still notices within 1 024 steps — a
  member re-executed or restarted outside its attempt too, which ran up to 8 190 steps unpolled
  since WS-J6. G.5 inside a transaction, window 16, per iteration against main: 0.90 and 0.92 at
  1 worker, 0.69 and 0.70 at 8 workers at the two layouts; nothing moved with the JIT off
  (`RESULTS.md`, WS-J6b's section). A litmus test's script race, which the slice made ten times as
  frequent, is closed.
- **Round L's audit** (WS-L0): [library-audit.md](library-audit.md), the corpus against ANSI's
  protocols and the everyday selectors of Pharo and VisualWorks, with the round's scope as the
  administrator decided it (D174).
- **Round L's first library slice** (WS-L1a): the audit's L1a table but `ScaledDecimal` — the
  object, reflection (class metadata, §28.4), exception, number and printing selectors, `assert:`
  with `AssertionFailure`, `deepCopy` within the caller's owned objects, an owned and reproducible
  `Random`, `Point` as a value, and the defects the audit found (a resumable `ZeroDivide`, `//`
  and `rem:` by a float zero, `description`). Three transactional primitives; the image grows by
  1.4 %.
- **`ScaledDecimal`** (WS-L1a2; D175, D176): ANSI's scaled decimal and its literal `1.50s2`, a
  representation of §1.8.4's numeric domain, equal, hashed and ordered by its exact value; the
  value an exact fraction, the scale governing printing only, as in Pharo; a scale bound of 1000.
  No runtime layout changed.
- **Round L's collections, strings and streams** (WS-L1c): `Bag`, `SortedCollection` and `Stack`,
  the audit's L1c selectors, text write streams answering a `StringBuilder` (D174 (6)) and a
  `TextReadWriteStream` that reads back as Pharo's, and `Dictionary >> collect:` answering a
  dictionary.
- **Level 0's predictor gives every candidate a record** (WS-K69; ADR-029 K row 6's replacement
  rule): a full two-way set no longer refuses a method, which made candidacy depend on the class
  count and, at exactly 654 classes, hung seven scripted tests of `--level0=broad`. A record
  unused since its set's last eviction goes first, and an evicted lesson survives in the shared
  table, so suppression still converges (at most 44 attempts per worker for three methods of one
  set). Counters moved by about 1 %.
- **[architecture.md](architecture.md) restructured for reading** (WS-DOCA): 187 headings instead
  of 11 and no paragraph over 120 words; readings, superseded states and history moved out to
  `RESULTS.md` and the ADRs; three statements corrected against the code.
- **A transaction's read set and undo log hold each location once** (WS-K71; ADR-019's amendment):
  their 64-way filters alone let two locations of one way take an entry at every re-read or
  rewrite, so a parallel child re-reading two cells 2^20 times inside `Transaction atomic:` ended
  with `#applicationExhaustion`, and an outer attempt's set and its validation grew by every read.
  An exact index now backs each filter, built only when the 8 entries listed beside it (WS-K74)
  no longer hold a set's collisions. Timed (`RESULTS.md`): transactions whose locations keep to
  distinct ways, re-reads among them, cost what they did; untimed since WS-K74, a set whose
  locations collide by chance — a third of 8-location sets — takes within 1 % of the program's
  instructions it took before WS-K71 (8 and 16 locations), and an access over 1 000 distinct
  locations, about 6–8 ns more with WS-K71's index, 7 % fewer instructions than with it.
- **Copies of shared objects are consistent** (WS-K72; D178): `copy` of a region-0 or shared
  region's object is taken inside `Transaction atomic:` (its `deepCopy` since WS-K75 below).
  `SharedDictionary copy` answers a `Dictionary` snapshot; the other `Kernel-Shared` facilities
  refuse `copy`. An owned object's copy is as before.
- **`deepCopy` copies what it may read, in one moment** (WS-K75; D180): every object of a region the
  walk reaches — the caller's, a lent region's, region 0's, a shared region's — is copied into the
  caller's allocation domain, and once the walk is about to read an object another execution may
  write, the whole graph is read again inside one `Transaction atomic:` (`DeepCopies`); an object
  the caller may not read fails the copy as its read does. `Smalltalk`, `Transcript`, `Processor`,
  `DynamicBinding` and `ProcessLocal` opt out as facilities. The snapshot path of WS-K72 and
  WS-K73's ownership test, never released, are gone.
- **The size-sensitivity audit** (WS-K70; [size-sensitivity-audit.md](size-sensitivity-audit.md)):
  every hashed table, hard limit, size-driven threshold, order and seed, with their headroom at
  Pharo size (10 000 classes) and at application size (30 000 classes, 300 000 methods), forcing
  tests and a size sweep (`tools/size_sweep.py`). Twenty findings; the one runtime fault, F1, is
  WS-K71's fix. An image of 30 000 classes builds in 4.5 s and its fixpoint holds.
- **The globals and the class list at size** (WS-K76; the size audit's F7 and F17): the globals
  table is searched by binary search, `at:ifAbsent:` makes one lookup, and `allClasses`,
  `classNamed:` and the bound classes answer from primitives over a list kept per code epoch. At
  application size `allClasses` takes 1 ms where it took 2.4 s, `sendersOf:` 2.9 s where it took
  37 s. A key not completed is refused, and a completed copy of a name binds the interned Symbol.
- **The test runner at size** (WS-K77; F19, F10): what a settled test began is cancelled (never
  what an actor's turn began), a leftover still alive after the grace ends its session and the
  next tests run in a fresh one; a test that ends at a limit beside an earlier test's live
  leftover, or names it, is rerun once, both runs reported. The
  step budget counts the test's own processes, and the budget, the default limit and the grace
  scale with the image (30.7 times at application size), slow tests reported. At application size
  each leg ends with 1 error where main's runner had 74.
- **The Tonel reader counts a class file's lines in one pass** (WS-K78; F18): a class of 20 000
  methods builds in 0.4 to 0.6 s instead of 10 to 13 s, 200 000 in 1.2 s; images are unchanged.
- **The JIT column on main** (WS-P15; `RESULTS.md`): main's JIT-on arm timed against 0.8.0's
  readings at both layouts. The three §34.4 checks hold with the JIT on: G.5 9.15× (8× asked),
  Q.2 8.60× (7×), D38 3.43× (2.5×); the soak's common tests take 0.84 of 0.8.0's time. Of 720
  times and rates, 32 read above 1.05 of 0.8.0's at both layouts, reported; main's JIT-off arm was
  not read.

**Released in 0.8.2** (the CHANGELOG's `[0.8.2]` has each): the size audit's slices that
D179 ordered after 0.8.1, two test fixes from 0.8.1's release gate, and the first round after the
profiling round PF (D187: the check and the runner faster, no coverage traded), and the measures
of round GC0 that D189 took, and the process-local young space behind `--low-latency` (D195).
- **The JIT's code region grows on its misses** (WS-K80; F9; D185): it starts at 64 MiB and doubles,
  nothing moving, when activations of refused methods and recompilations show that the working set
  does not fit, up to `--jit-code-limit` (1 GiB by default); a full region decides by a census of
  its live and dead code whether to flush now, grow, or flush once its code has paid for itself.
  Today's suite grows once to 128 MiB and no longer flushes; at a 16 KiB budget it takes 73 s with
  no error where it took 1 121 s with 47 timeouts. On Windows (WS-K80W) the suite grows twice, to
  256 MiB, and passes at the default, at 16 KiB and at the 4095M ceiling.
- **Loading classes at run time stays linear** (WS-K81; F20's classes, F21): a class's subclasses
  are appended into an Array with spare room, the global's insertion is one search, and the live
  compiler looks a global up by name. 10 000 classes load in 23 s where they took 62 s, and in the
  application-size image in 62 s where they took 256 s; Symbol interning (F8) is now three quarters
  of what remains there.
- **Level 0's predictor tables follow the image's size** (WS-K82; F3 to F5): sized from the image's
  method count when the session opens, the shared lessons in two-way sets, the reset O(1) by stamps;
  the suite's evictions fall from about 5 800 to 324, every outcome as before.
- **The suite under varied salts** (WS-K83; slice 10): 128 salts with the JIT off and 64 with it on
  found one test that passed by a lucky hash order, now fixed, and no runtime defect;
  `tools/size_sweep.py --rerun` is the form a release gate can run.
- **The test runner's knock-ons** (WS-K79): a turn a passing test left queued behind its actor's
  init turn is a leftover and a knock-on suspect, an actor's turns one entry in the report; the
  failure of 0.8.1's first check after its release came from it. The region retirement's count no
  longer overflows in a debug build beside a forced batch.

- **The build profiles** (WS-K84; D187): the development and test builds at opt-level 1 with
  debug assertions and overflow checks kept (`cargo test` about 105 s where it took 585 s), the
  release build with thin LTO (the interpreter 0.95 to 0.97 of the base's time, the suite 0.93 to
  0.98, on the release Mac, the administrator's Windows machine and the Linux machine at both
  layouts; fat LTO not, November's Windows 0.76 not reproduced). Two tests that assumed the
  unoptimised build measure their premise now; the release gate's step 5 holds with thin LTO.
- **The check's shape** (WS-K85; D187): five lanes side by side, then the solo binaries, the
  reference suite alone and every other form side by side, the exit stress in two shards, one
  kernel image a check. The same tests as before; with the profiles a quiet check takes about
  4.7 minutes where it took 31.
- **`manytalk test --jobs N`** (WS-K86): the suite in N sessions side by side, merged as one job's;
  the plain suite 56 s at one job, 16.5 s at four, 9.4 s at eight.
- **Cheaper verifiers** (WS-K87; ADR-033 G.8, ADR-034 E.4): the same checks after the same
  collections at 0.71 to 0.94 of the verifying forms' wall time.
- **Main on the x86 machines** (WS-AVW, WS-AVL, WS-K88; the administrator's Windows machine and the
  Linux machine, 128 hardware threads each): a panic of the stop's leader with other workers held
  now aborts with its fault printed, where it hung (Linux; the Mac with `--jit off`); the check
  runs on Windows with the temporary directory on another drive, and its interrupt stops every
  process it started there and on POSIX (HUP and the gate's group KILL included); three tests that
  assumed the Mac's 16 threads or an unoptimised build hold on 128. The x86-64 baseline stays at
  Rust's default (D188, after WS-PF5's measurement of v1 to v4).
- **Round GC0, the collector's stops inside requests** (WS-GC1 to WS-GC3, measuring only; D189):
  how often a stop of the world lands inside an MCP request, on the timestamps of 6 601 recorded
  calls and on the suite, and what each measure removes at what cost. The polling fix with an
  idle trigger takes them from 33 to 3.5 a thousand requests at the default heap and to none at
  1 GB; a process-local young space (ADR-030's level one) to 0.15, and with the two to none, a
  heavy evaluation's pauses over 50 ms from 31 % to none. It makes the global stops rarer, not
  shorter: what requests keep escapes by construction. Frame-local allocation and immediate
  floats would reach 0.3 % of the words or less.
- **The MCP endpoint waits for an event** (WS-K89; D189; ADR-011's amendment, ADR-019's note,
  ADR-035's notes): an event count per process and `processAwaitEvent`, watched cells and futures,
  every cell store announced at one choke point after its release, a storage's watched bit keeping
  an unwatched store at one load. The endpoint, the HTTP carrier and a workspace's session wait for
  their inputs, with a backstop of 1 s whose canary names a missed wake. Quiet, an endpoint with a
  workspace wakes 1.2 to 2 times a second instead of 37 to 90 and allocates nothing; the replays'
  median latency falls by 47 to 80 %; no timed row is slower.
- **`ifNil:` and its family inlined** (WS-K90; D189; ADR-004's amendment) by both compilers, with
  the bytecodes there were: the suite carves 32 % fewer words (109 to 72 collections), an MCP edit
  session 40 % fewer, an `ifNotNil:` loop takes 0.60 of its time and the suite's wall 0.98.
- **A safe callable's environment shared** (WS-K91; D189; ADR-011 D.1's amendment): over
  immutable bindings, one read-only environment for every invocation; G.5's operation carves 8.2
  words a body inside a transaction instead of 40.2, and D38's row reads 3.28× where it read 2.89×.
- **The idle trigger** (WS-K92; D189; ADR-032 E.10): `serve` and `mcp` collect in a quiet gap when
  the collection is worthwhile and its predicted pause fits (`--gc-idle`, `MANYTALK_GC_IDLE`), with
  a backstop after minutes of quiet; its counts are in `RuntimeDiagnostics` and the gc-log.
  Replayed with the endpoint waiting for events, no process waited during an idle collection,
  and at 1 GiB the time stopped inside requests fell from 37.8 to 9.5 ms a request (untimed, on
  a machine that slept in parts).
- **Identity is the VM's** (WS-K93; D190; ADR-004's amendment): the runtime answers `==` and `~~`
  before any lookup for every receiver, `perform:` and compiled code included; no class but
  `Object` may define either, and nil, true and false are one instance each, their classes taking
  no subclass and no new version. The `== nil` fast path is back in both executors (`o == nil`
  0.81 of its time interpreted, 0.22 compiled).
- **The architecture in ten parts** (WS-D3): [architecture.md](architecture.md) is an index, each
  part a file of its own, the heap and the collector a part of their own (part 5).
- **The young space's design round done** (WS-Y0; D191 to D193;
  [ADR-037](adr/ADR-037-process-local-young-space.md), Accepted on D193's condition): a prototype
  on a measuring branch that never merges, untimed counts and six holds. A heavy session's
  global stops inside requests go from 3 a run to none and local pauses stay under 0.1 ms; a
  compiled store pays about 2 ns, allocation-heavy compiled code 6 to 8 %, garbage-heavy code runs
  30 to 38 % faster, and the image suite's wall takes 1.03 (reference) to 1.04 (JIT) of its time.
- **The process-local young space** (WS-Y1 to WS-Y6; D193, D195, D196;
  [ADR-037](adr/ADR-037-process-local-young-space.md), built): with `--low-latency`, under the
  reference executor, the interpreter and the JIT (arm64 and x86-64), each process and actor
  allocates into a local space of its own (`--gc-local-budget`, 1 MiB by default), collected by
  itself without stopping the world, its escapes marked in place; `RuntimeDiagnostics
  collectLocalGarbage` and `localSpace`, the System view's counters, `scripts/check.sh`'s
  `--low-latency` legs. Off by default, and off it costs nothing measurable: on the release
  machine at five placements the interpreter reads 0.29 % slower than before, the JIT 0.79 % and
  the reference suite's wall 0.25 % (D196: at most 1 %). On, a heavy 1 GB MCP session's global
  stops inside requests fall from 133 to 33 per 1 000 and those over 50 ms from 3 a run to none,
  none meets a client polling beside it, and the longest stop halves (79 to 41 ms); the price is
  throughput — the suite's wall 2.7 to 3.2 % (reference) and 7.4 % (`--parallel --jit on`),
  allocation 5 to 15 %, a compiled store about 3.3 ns, an actor's turn 15 to 17 %, a big
  evaluation 5 % —, while garbage-heavy code runs 15 to 33 % faster (ADR-037 K.7).
- **The System view's pressure counters** (WS-E11, reviewed by RV-E11; ADR-021, ADR-032 E, ADR-019
  N, ADR-036): the idle trigger's counts, the collections by trigger (threshold, requested, idle,
  save, backstop, the young space full) and by pause (under 1, 1–10, 10–50, 50–100, 100 ms and
  over), the transactions' totals (commits, retries as conflicts and waits, aborts by exception,
  cancellation and exhaustion) and a JIT reading, through `RuntimeDiagnostics` and on the page;
  counted where a collection or a transaction ends, never per store, allocation, send or exit.
- **Applications of tens of thousands of classes build** (WS-K94, reviewed by RV-K94; the size
  audit's F22 and F23, found by WS-S0): the boot's walk for the kernel's classes was quadratic in
  the application's and failed at 4 000 classes; the load step scanned the whole symbol table, and
  walked the class table, for every method. An application of 3 000 classes boots in 0.03 s where
  it took 3.5 s; one of 30 000 classes and 300 000 methods builds in 10.4 s (untimed); `build`
  reports the boot's steps.
- **A process's fatal error is reported, and its out of memory caught where it was created**
  (WS-K96 after WS-K95's look, reviewed by RV-K96; D199; ADR-011 A.1, C.3): a Task, future, fork,
  invocation or actor turn that met a fatal VM error settled silently; it now reports one line
  through the session's reporter. A process's out of memory outside a lease reaches its creator as a
  `ResourceExhausted` — `on: ResourceExhausted do:` catches it at a value, a join, an aggregate, a
  transactional operation's owner, an actor's reply —; the main process's stays fatal.
- **The young space's on form toward the prototype's cost** (WS-Y7; D197): a store's and an
  allocation's primitive paths under the switch no dearer than they must be (the row's class read
  inline, a fast frame for local allocation, the engaged store inlined), arm64's compiled test
  shorter. With the switch, under the JIT: a reference store 1.016 to 1.024 of the off form's time
  (1.053 to 1.057 before), an object 1.015 to 1.038 (1.14), an Array 1.006 to 1.013 (1.12), an
  actor's turn 1.07 (1.17); the off form unchanged (ADR-037 K.8; timed under D150's form).
- **The collector's job slot made sound** (WS-K99 after WS-K98's look; ADR-032 A.3): the slot
  published the address of a fat reference on the leader's stack, whose vtable word the
  heap-verify build's code stored after the publish — a helper entering between the two crashed
  (once in a check's verifying leg on a loaded machine, on main since WS-K87); it now holds the
  job's address and its entry as two words, the job written before a publish that is never inlined.
- **The architecture's parts follow the modules** (D194; WS-D4): each part names its modules, and
  `tools/architecture_check.py` in `scripts/check.sh` fails a change to a module that neither
  updates its part nor says `Architecture: unchanged (reason)`; a bug fix changes the CHANGELOG
  alone.

**On main since 0.8.2** (D204; the CHANGELOG's `[Unreleased]` has each):
- **Low space, the almost-out-of-memory signal** (WS-LS0 to WS-LS2 and WS-LS4, reviewed by RV-LS;
  D200; [ADR-032 E.11](adr/ADR-032-parallel-copying.md)): low when a collection leaves three
  quarters of the heap's bound live, critical when five allocation-driven ones in a row leave under
  2 % free; a line on standard error, `RuntimeDiagnostics lowSpace`, a watcher's
  `awaitLowSpaceAfter:`, a notice to every MCP client and browser tab; never an error. A tight heap
  loses less of its room to chunk tails.
- **Trusted slot reads in one locate** (WS-PF6, reviewed by RV-PF6; round PF's C1): the reference
  suite in 0.89 of its time on the release machine, the interpreter's rows 0.90 to 1.01.
- **Resized objects carry their logical size** (WS-PF6; round PF's C2; D205): the world's table, a
  strong root behind a lock, is gone; the size survives an image save.
- **The stopped workers sleep through a long stop** (WS-PF7, reviewed by RV-PF7; round PF's C3;
  ADR-011 A.2, ADR-032 B.1 amended): the system time of the verifying form at 15 workers down to
  0.13 of its amount on the release machine and 0.08 on the administrator's Windows machine, the
  walls level; at 127 workers there 0.04, the wall 0.975.
- **0.9.0's first batch, image format 2** (D201; WS-S1 and WS-M1, reviewed by RV-S1 and RV-M1):
  the hashed symbol table ([ADR-038](adr/ADR-038-symbol-interning.md)) — a new Symbol moves no other
  entry, where loading one class at application size moved 7 million, and a lookup by name reads
  1.1 to 1.4 slots for 13 to 18 — and the hashed method dictionaries
  ([ADR-039](adr/ADR-039-method-cache-and-hashed-method-dictionaries.md)) — a method cache's miss
  reads 4.5 slots in the reference suite for 43, an installation costs the same in a class of any
  size. The loader checks both and refuses what a lookup could not trust.
- **0.9.0's second batch** (WS-S3, WS-S3b, WS-M2, WS-K100, reviewed by RV-S3, RV-M2 and RV-K100;
  timed by WS-M3, below): a collection's threads share the symbol table's weak pass and no thread
  copies its array any more (28 to 7 % of a global stop at 30 000 classes, 18 to 12 % in today's
  image; ADR-038's notes); the method cache is sized from the image's methods, cleared by an
  increment, or fixed by `--method-cache-sets` (at 30 000 classes 29 % fewer misses in the
  reference suite; ADR-039's notes); a Set or Dictionary filled from another no longer clusters,
  since a table of more than 64 slots is walked in seven lanes, which changes its enumeration order
  ([size-sensitivity-audit.md](size-sensitivity-audit.md), F25).

The [README](../README.md) gives the status in short, a line per release.

## What comes next

Each round starts on the administrator's word. Since D167 the JIT's slices run in D164's order.

**0.9.0, begun 2026-12-22** (D198, D204): ADR-038's and ADR-039's slices (both Accepted by D201:
image format 2, no older format loaded before 1.0):
1. S1 and M1, the hashed symbol table and method dictionaries: done (above);
2. S3 and M2, the shared weak pass and the sized method cache, and WS-K100's walk: done (above);
3. the holds for S2 and M3 (WS-M3, 2026-12-22; `RESULTS.md`), main against main before 0.9.0: read.
   The method cache's hit path reads 1.005 in `Plain` and 1.01 to 1.02 in `ifNotNil`, which the
   cache's size does not cause; at 30 000 classes the working sets take 0.73 to 0.86 of their time
   and a class loads in 0.25. **The collections' pauses decide against a second symbol table**
   (ADR-038 H): p99 1.032 in today's image and 0.920 at 30 000 classes, though today's median pause
   is 7.5 % longer (+0.024 ms) and its p99 pooled over all runs 1.18, the collections planning more
   threads there: slice WS-S3c. Of what earlier rounds left, `storeOld` reads 0.93 and 0.94 of
   0.8.2's time and the parallel suite 0.88, and the seven lanes cost nothing more over a table
   larger than the caches (F25). Read again that evening on the candidate 225bd8ab, with slice
   WS-S3c: today's median pause 5 % longer (+0.018 ms), the runs' p99 level, the pooled p99 1.060,
   flagged against its limit of 1.05 and no bar to the release; the three scaling checks hold with
   the JIT on (G.5 9.38× and 9.80×, Q.2 8.97× and 8.86×, D38's row 3.69× and 3.74×), and WS-MW's
   change of a park costs nothing to be seen. **Open**: ADR-039 H's rows on the administrator's
   Windows machine;
4. the checks' arm and the baseline, decided: the §34.4 checks bind with the JIT on (D206), D38's at
   2.5× (D208), and 0.8.0's baseline stands for 0.9.0, the next full one measured with 0.10.0 (D207).

Then round PF's last item, C4: an index for `sendersOf:` (about 155 ms a query at 10 000 methods,
linear in their number), kept from the change notifications, over M1's dictionaries.

| Order | Item | Design record | Status | What decides it |
|---|---|---|---|---|
| 1 | The JIT's next slices: the cost per entry into compiled code and per callback | ADR-036 B.3 and its notes of WS-J6 and WS-J6b | J6 and J6b done; on main the JIT-on arm meets the three §34.4 checks (WS-P15) | the checks bind with the JIT on from 0.9.0 (D206); the slice by its readings |
| 2 | Round L, the everyday library: L1a (objects, reflection, exceptions, numbers, printing, `assert`, `Random`, `ScaledDecimal`, `Point`), then L1c (`Bag`, `SortedCollection`, `Stack`, collections, strings, streams), L1b (`allInstances` within what the caller may see), L3 (date and time), L6 (encodings, Markdown); files and a network client after the TESSERA branch's merge | [library-audit.md](library-audit.md); an ADR for `allInstances`, one for files | L0, L1a (with `ScaledDecimal`) and L1c done; L1b next, an ADR first | the TESSERA branch's merge for files, the network and moving `SystemClock` |
| 3 | Waiting workers beside the copy | ADR-032 B.3, B.4 | read on the x86-64 machines; nothing built | the administrator's word, any look bounded (D75) |
| 4 | The tuning after the collector and the JIT, D38's 5× among it, an open target bound to no release (D208; an iteration inside a transaction costs what it did at 0.7.0, D172) | the engine plan, section 4 | after J5 | readings after both (D82) |
| 5 | Level 0 inside transactions | ADR-028 M rows 1d and 2 | after the JIT's first release | whether it pays, which depends on the floor |
| 6 | The Level 0 levers' re-measurement | [ADR-029](adr/ADR-029-level0-levers.md) | deferred (D79, D81) | a larger corpus, the calibration fixed first |
| 7 | M10 Extensions (stage 9) | none yet | after the JIT's first release (D164 (4)) | its design round |

### The JIT (item 1)

- **Its constraints:** the engine plan's section 3.
  - The reference executor stays the interpreter and the oracle (`--reference` with `--jit on`
    is a usage error).
  - The JIT is on by default under the parallel executor (D164 (2), J5's go D172); the §34.4
    checks bind with it on from 0.9.0 (D206).
  - `Plain` comes first, transactions (J3) before the default is switched on, and Level 0 stays
    interpreted (D164 (3)).
- **Its sizes:** the next slice S to M (J1 to J5 are done, released in 0.8.0).
- **Its platforms:**
  - arm64 macOS first, x86-64 Windows second (J2);
  - Windows on arm64 keeps compiling;
  - nothing ships for Linux.
- **A release behind the flag** is possible now that J2 is done (D164 (3)'s first part). Whether to
  make one is the administrator's decision.
- **WS-J6, done:** G.5's loss with the JIT on came from the quantum counted in steps, not from
  the entry into compiled code: a compiled body passed through the scheduler 13 times as often.
  The quantum outside an attempt is now 8 times the steps under the JIT; G.5 reads at least 8×
  with the JIT on at both layouts and on x86-64.
- **WS-J6b, done:** the scaled quantum inside an attempt runs as sub-quanta of 1 024 steps, so a
  doomed member still notices within 1 024 steps (ADR-020), a re-executed one included; window 16
  gains 6–31 % per iteration, most at 8 workers. Holds compare per iteration: the bench sizes
  each arm's bodies by its own inline loop (ADR-036's notes of WS-J6).
- **The cost per entry, next:** a callback, `Task execute:` and gc-burst inside a transaction
  still cost more with the JIT; the three levers are the primitive inline cache (A.5), a lighter
  helper boundary and A.4's handshake.
- **Levers after J1, each a bounded look (D75):**
  - the frozen region's addresses in code;
  - the method cache kept across collections for the region's entries (ADR-033 H.7: not taken
    in J1, ADR-036 B.6);
  - the barrier's removal;
  - T2 and T3, after J5's readings.

### Round L, the everyday library (item 2; D168)

- **What the corpus still lacks:** ANSI's `DateAndTime`, `Duration` and file streams;
  `allInstances`; date and time beyond the clocks' milliseconds; files beyond whole ones and a
  network client; Markdown. `Json`, `Base64`, `Hex` and `Sha1` sit in `Web-Server`.
- **L0, the audit, is done** ([library-audit.md](library-audit.md)): of ANSI's 522 entries 291
  are present, 20 different and 211 missing; of 245 everyday selectors 97, 5 and 143. Its
  section 7 gives each slice's selectors, its section 8 the decisions taken as D174.
- **Its slices, in order:**
  - L1a and L1c are done, `ScaledDecimal` with them (D175, D176);
  - L1b, next: `allInstances` within what the caller may see (§28.4), an ADR first;
  - L3, `Date`, `Time`, `DateAndTime` and `Duration` as values, ISO 8601, fixed offsets, reading the
    clock's primitives (`SystemClock` moves out of `Web-Server` only after the TESSERA branch's
    merge, which changes that package);
  - L6, the encodings in a library package, and Markdown;
  - L4, files, and L5, a network client, after the TESSERA branch's merge, on its primitives.
- **Its rules:** the corpus's (ADR-009 P8 to P11, D9). Everything the round adds sees only what the
  caller may see. Each slice reports the image's growth and the check's added time.

### After the JIT and round L (items 3 to 7)

- **Waiting workers beside the copy:** a collection paused longer with workers waiting beside the
  copy threads. On the administrator's Linux machine, 127 − k waiting workers beside k copy threads
  paused 11 to 46 % longer than none; on the administrator's Windows machine, 0 to 13 % at 63
  workers (ADR-032's notes of WS-P9.2). It is a reading: nothing is built for it, and nothing ships
  for Linux.
- **The tuning** reads once the collector and the JIT both exist (D82):
  - the idle costs (`--level0`'s +3.29 % in 0.4.0 against ADR-022 G.5's 2 %, no longer a condition
    of a release);
  - WS-P7.2's reverted fix;
  - D60's optimisations (the stack band left out);
  - LTO's rows (ADR-028 M rows 4b and 4c; 4a, fat LTO for Windows alone, closed by D187: the
    release profile takes thin LTO everywhere, fat LTO not);
  - the interpreter-scheduling transients (ADR-029 K row 11);
  - the method cache's key on x86-64, which costs up to about 4 % on loops of hits at
    `--gc-frozen-code off` (D159).
- **Level 0 inside transactions:** speculation inside transactions, with the finer recovery of
  closed children behind whole-outer-attempt retry. It adds a mode.
- **The Level 0 levers:** deferred references in heap slots, borrowed read-only storage, owned reads
  under validation, cluster-aware helpers and adaptive precision. They were studied and not built
  (D81), and are to be re-measured on a larger corpus, the study's calibration fixed first (D79).
- **M10 Extensions:**
  - replay (§32, including deterministic service completions in reference mode, ADR-011);
  - broader native integration;
  - public `become:`;
  - parcels loaded as transfer units (§4.17–4.20), with the compatibility parcel
    ([compatibility-plan.md](compatibility-plan.md));
  - persisted non-quiescent images;
  - a Linux VM;
  - Unicode text: character properties, case mapping and normalisation (D168);
  - debugger edit and restart.

  Its parcels supply the larger corpus the levers want.

**Settled or parked:**
- Zoning's stages I and T are not built, for now (D135).
- The count-up's choice on large heaps stays as it is; `--gc-threads` with the cores less one is
  the advice from about half a GiB live (D108, D109).
- The concurrent collector (ADR-030, ADR-030A) is parked, to be reopened if heaps grow well beyond
  the counted ones (D93).

### Smaller items

Each is recorded in the documents for the stream that next works there:
- **The young space's on form, what WS-Y7 left** (ADR-037 K.8; D197): an actor's turn still
  costs 7 % with the switch (the attach and detach of each quantum, and its domain living one turn,
  departure F3); the compiled instance-variable store reads 1.046, near D193 (5)'s 5 %; the off form
  under `--parallel --jit on` read 1.0094 of the build before the young space at five placements
  (P2 and P3 1.011), outside D196's rule; the suite's wall with the switch was not read again. Both
  of WS-Y7's holds ran under D150's form (the release machine in use, 8–10 %).
- **The young space's remaining parts** (ADR-037 H, J.6 and the notes of WS-Y3 and WS-Y4):
  Level 0 with the switch, refused today (M); the off form's paths that still test the switch
  (`new_object`, `new_array`, `copy_array`, `build_environment`, `copy_shared`); Float and
  LargeInteger boxes allocated global under the switch; the compaction's evacuation of space 3,
  serial on the leader; the decommit of a worker's local pages on Windows (N5).
- **The check's leg at `--heap-limit 48M`** (WS-LS1; ADR-032 E.11.6): the image suite under the
  parallel interpreter runs there so that a false low-space signal fails it. Its margin shrinks as
  the corpus, and with it the frozen region, grows; raise the limit before it is a cause of noise.
- **G.5's 10 µs bodies inside a transaction on x86-64** (WS-PF7, RV-PF7): the row's times fall in
  two modes, about 226 to 257 ms and 275 to 318 ms, in every build read, so a median of a few runs
  moves by 15 % by chance; no stop and no sleep is in the row. The cause is unknown; until then
  read the row's modes, not its median.
- **No reserved bit is left in the object header once the TESSERA branch merges** (ADR-006's note of
  slice WS-PF6): main took bit 7 (D205), that branch bit 6; a later barrier needs another place.
- **The size audit's slices** ([size-sensitivity-audit.md](size-sensitivity-audit.md), section
  9; the administrator, 2026-12-08: test runs are not to be trusted to find size edge cases, and
  applications will add many classes and methods), in D179's order after 0.8.1:
  - the selector index kept from the change notifications (F16's second half; M), so that no
    walk ends inexact after `walkAttempts`;
  - at the 0.9 boundary (D201): Symbol interning (F8) and the hashed method dictionaries (F20's
    rest and F6's scan) are done, WS-S1's and WS-M1's, and the method cache sized from the image
    (F6), WS-M2's;
  - selective invalidation of the method cache and the inline caches (D201 (4): only the entries a
    method change affects; 68 % of the suite's misses and nearly all of a load's follow the global
    epoch today): a record of its own, the installation of a selector no class implements without
    an epoch move first (ADR-039 C.4); bound to no release, no condition of 0.9.0;
  - F24, found by RV-K94 and not yet measured: a doit's boundary warnings walk every class and
    every method's pragmas (`doit_warnings_in_image`), O(C + M) for each `run --eval`, MCP
    evaluation and `Session::doit_warnings`; the audit proposes the table kept per
    code-modification epoch (section 9, item 13). F22 and F23 were WS-K94's (above).
- **The JIT's growing region, what remains** (WS-K80; D185; ADR-036's notes of the slice):
  - a grown region keeps its pages after a flush (resident on macOS, committed on Windows), and
    each worker's inline-cache array grows with the code, about 32 MiB at 1 GiB: giving the pages
    back is planned in the notes, not built;
  - a stale census (the dead code a collection has not yet freed) can let a region grow where a
    flush would have done, bounded by the limit;
- **`manytalk test --jobs N --parallel`** (WS-AVL): each session takes the default workers, 127 on
  a 128-thread machine, so 128 jobs run 16 256 workers; a default divided among the sessions.
- **The JIT's baseline templates for the bit operations** (D188; WS-PF5): `bitShift:`, `bitAnd:`,
  `bitOr:`, `bitXor:` (443 000 calls in the suite, through a primitive) and a `highBit` primitive,
  each within the baseline instruction set.
- **The executor's idle wait** (WS-AVL): about 6.5 M voluntary context switches a parallel run in
  every parking mode, the system time parking leaves; a lever of its own. Since WS-K89 the parallel
  executors' idle slice of 2 ms is an idle endpoint's main cost, about 39 s of processor time an
  hour at four workers.
- **The remaining pollers** (WS-K89): a browser tab's session (`hasInput:` every 20 ms),
  `McpHttpExchange >> await` (every 20 ms an exchange in flight), `ConnectionTask >>
  awaitRequestHead`, `McpEndpoint >> awaitClosing` (at a stop only), the host loop's 20 ms slices,
  the floor's look every 2 s while read-only and `SharedQueue`'s yielding `next` and `nextPut:`;
  each can wait on the event count.
- **The idle trigger's follow-ups** (WS-K92; ADR-032 E.10's notes): a timed reading on a quiet
  machine on mains, its pauses against the 100 ms bound (one untimed idle copy took 110 ms against
  84 predicted); a fixed part of a stop in the prediction; a margin where the machine is
  contended; the cheap decision each of the endpoint's 1 s wakes now costs.
- **A planner crash, once** (2026-12-15, a check's `build --project`): a segmentation fault in the
  compiler's binding analysis while it read a list whose memory was invalid, in one thread,
  before any heap existed; the path has no `unsafe`, and 144 reruns passed. If it recurs, a
  memory-safety fault on the planner's path or a miscompilation: its crash report is kept.
- **A compile error inside a closure inside an inlined loop** (WS-K90's review): a debug build's
  code generator underflows its loop depth on that error path (`1 to: 3 do: [ :i | 3 ifNotNil: [
  :v | v := 4. [ v ] ] ]`); a release build reports the error as it should.
- **Round PF's leftovers** (WS-K84, WS-K87): a class's save takes longer the more methods it has
  (about 50 ms with none to 430 ms at 260, at opt-level 1, in interpreted Smalltalk), worth a look
  at application size; the compaction's own `verify_marked` as a phase of its job (about 6 % of a
  verifying form) and verify_heap's first walk in parts (about 3 %); the run-chain tests excuse a
  slide whose threads did not run side by side and alike, so a defect that delays a helper only
  now and then passes them (stated in their comment, tallied in the check's log).
- **WS-K96's leftovers:** a one-way actor turn that fills the heap through its own frames reports
  its line, but its reporter gets no `ResourceExhausted` (the description cannot be built while the
  turn's frames root what it allocated; emptying them first, as `Process::empty` does, is untested);
  a transactional operation's member out of memory in a retried transaction is not forced by a
  test.
- **Tests under load:**
  `McpEndpointTest>>testTheSeamHasNoSecondPath` timed out once under a profiler (WS-K87), and
  `SharedCopyTest>>testDeepCopiesOfSharedCollectionsUnderCommitsKeepTheirInvariants` and
  `CorpusParseTest>>testParsesClassGroup15` reached their 10 s in the check's verifying forms at
  15 workers beside two other checks (WS-K91), each passing alone; a bounded look (D75) at each.
  Two more on main as on the young space's branch: a Level 0 debug assertion in the unwinding
  (`unwind.rs`) under heavy load, about once in 1 400 runs on either, and
  `McpEndpointTest>>testTheLoopHandsACancelWhenTheEvaluationsPidIsRecorded`, which timed out at
  10 s once in a check's verifying leg and not again in 5 900 runs beside six suites. On a second
  build machine under a load of 88 to 355 (2026-12-17, and at about 290 on 2026-12-22):
  `ConcurrencyFacilitiesTest>>testUnitsLeftSealedAndDiscardsRetireWithTheirOwners`
  timed out at 10 s in the JIT's parallel leg at 31 workers, the oracle passing it. Two of
  mt-heap's `shadow_tests` fail at times on a heavily loaded machine and pass alone:
  `a_near_whole_slide_runs_its_chain_within_n_over_t_and_the_cap_with_a_buffer_a_thread` and
  `copy_threads_raised_at_run_time_find_their_buffers` (WS-S3's look). And mt-heap's library tests
  built with `gc-census` and the verifiers together, no form of the check's, fail at times with an
  index out of bounds: that measuring build keeps its remembered sets per process, not per heap.
- **An interrupted release gate leaves its side-by-side parts running**: `scripts/release-gate.sh`
  ended on SIGINT, its stage gates and soaks went on until they were stopped by hand (seen in a
  rehearsal of 0.9.0's gate); `check.sh` stops its own.
- **Three tests pass with their first seed only**, under the parallel executor:
  `McpEndpointTest>>testAPrimitivesChangeIsAnInstalledEntry`, `testEveryChangeGoesThroughTheJournalsOneSeam`
  and `ToolSessionTest>>testListsTheStreamNewestFirstWithTheVersionsOfAChange` leave changes behind
  that their second seed meets. The checks and gates run them with one seed.
- **Two runs of the whole suite under `--level0` differ in a few tests' checkpoint counts** (found by
  RV-M2 and WS-M2, on the tree before 0.9.0 as well; every outcome the same): both runs that were
  followed part first in the turns `BehaviorSnapshotTest>>testMethodDictionarySnapshotsStayConsistentUnderInstallsAndRemovals`
  leaves over (269 to 290). What moves that count is not known; a bounded look (D75).
- **`do:` over a hashed collection with the JIT off** (WS-K100's walk; WS-M3's hold): 1.011 to 1.016
  of the slot order's time at 2¹⁴ and at 2²⁴ slots alike, so the walk's own code and not the memory;
  with the JIT on 1.002 to 1.009. An open look (D75).
- **The threads a collection plans on today's image** (WS-M3's hold; ADR-038's notes of the slice):
  min(knee, L ÷ V₀) with the symbol table's array counted in L, so that at a knee of 15 a collection
  plans 15 threads where it planned 12 before 0.9.0, and a pause's p99 is 0.85 ms for 0.68; at a
  knee of 8 it is 0.63 for 0.62. Slice WS-S3c took the array out of L, and WS-M3's last hold read
  it: the threads of before 0.9.0 at every knee and V₀ both trees met, and a pooled p99 1.060 of
  what it was then, for 1.273. The median pause stays 0.018 ms longer.
- **The settings a measurement drops are listed in several places** (`check.sh`, the gates,
  `baseline_check.py`, `level0_diff.py`; WS-M2 found three gates behind): one list in `tools/` that
  the scripts read.
- **A re-form's rebuild of the symbol table** (ADR-038's notes of slice WS-S3) is one thread's: 2.9 %
  of the re-form's stop in today's image, 13.6 % at 10 000 classes and 18.6 % at 30 000 (0.3, 4.5
  and 11.9 ms of 10, 32 and 65 ms, counted, for scale only). It places each Symbol by those before
  it, so it is another algorithm than the shared weak pass; only `RuntimeDiagnostics
  collectCodeGarbage` leads a re-form.
- **Level 0's tables at run time** (WS-K82): sized when the session opens, so an application
  loaded into the image later keeps the start-time sizes; growing them on evictions is the option
  left.
- **`ActorReclamationTest>>testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession` under load**
  (WS-K83's sweep): 50 to 90 ms on a quiet machine, 2 to 8 s beside other builds' tests, against
  its 10 s limit; it timed out at four salts in one loaded window and passed alone. A bounded look
  (D75) at what it waits for.
- **A global the runtime looks up by name** (found by WS-K76's review; 0.8.1's known limits):
  rebinding one, `Smalltalk at: #TransactionEffectError put: 3` say, stops the VM at its next use
  with a fatal error. The runtime's well-known classes want a binding of their own, or a refusal
  to rebind them.
- **A deep copy into a shared region** (WS-K75; 0.8.1's known limits): `aSharedRegion
  allocateDuring: [ anOwnedGraph deepCopy ]` raises `BoundaryViolation`, since the walk's map and
  the shallow copies would hold the caller's objects from the shared region.
- **The witness datum filter:** a candidate's witness log deduplicates its datums through a 64-way
  direct-mapped filter keyed on the object's address and the datum (`tm::WitnessEntry::way`), the
  pattern WS-K71 replaced in the read set. A candidate that re-scans more than 64 locations takes
  a new entry on most of its re-reads, fills `WITNESS_ENTRIES` (2^16) after about 65 000 reads
  and re-runs as the head at its turn: speculation lost, never a failure (ADR-020 F.6 and its
  amendment of WS-K71). The read set's exact index does not carry over directly — the filter keys
  on addresses, which a collection moves, and holds datums, not versions —, so an exact index of
  its own, keyed by identity hash, unit and datum, is the fix.
- **Level 0 and a child's fresh objects:** a structured child's new objects are never admissible
  operands of a speculative attempt (`mt-interp`'s `level0.rs`, the operand checks), though the
  child may write and copy them. Whether admitting them pays is for the Level 0 stream.
- **The Claude Code walkthrough:** parts 5.5 to 6 of the administrator's walkthrough await their
  next session, with WS-MC5's fixes in place (D160). They cover:
  - the take-over's notice to a session attached before the writer ends;
  - a third start and kill;
  - an approval left unanswered.
- **The reference executor with a Level 0 form:** every collection copies at one thread, a rule
  made for the old method cache's dependence on addresses. Whether a seed repeats at every
  copy-thread count with the identity-hash cache, so that the rule may go, is to be measured
  (ADR-026's notes of WS-SC1, finding 3).
- **macOS `calloc`:** it clears a freed block it reuses in full, so a heap made after another was
  dropped clears two of the allocator's zeroed blocks whole:
  - the class table's 40 MiB as it is made (a second default heap 42.7 MiB resident, made in
    1.7 ms);
  - where heaps compact, the side tables' about 46 MiB at its first compaction.

  Mappings for these tables would widen the gap (ADR-032's notes of WS-K30 and WS-K37).
- **The attempt gate's floor:** `scripts/check.sh` asks each JIT lane for at least one entry into
  compiled attempt code (WS-J3b3), which catches attempts run interpreted, not a loss of one kind
  of attempt (family members, `atomicNested:` layers) among tens of thousands of entries; a floor
  as a share of the entries, as the exit stress's ratio is, would (WS-J3b3's review, note 1).
- **`tag:`'s refusal:** `Exception >> tag:` refuses in a class whose `tag` is its own, found by
  `whichClassIncludesSelector: #tag`; an application subclass that overrides `tag`, even calling
  `super tag`, refuses `tag:` too (WS-L1a's review). A marker of its own would be exact.
- **The member test at scale 1:** `run_quanta` loads a process's bottom frame each quantum outside
  an attempt to find a family member (WS-J6b), with the JIT off too, where it changes nothing; a
  guard on the scale would make the JIT-off path exactly 0.8.0's code (WS-J6b's review).
- **WS-K67:** `ToolSessionTest>>testCountsTheWorkersOfAParallelCollect` fails under `--workers 2`
  on the administrator's Windows machine, on 0.8.0's tree too, with the JIT on and off: its branch
  for fewer than 4 workers assumes that no member runs while the test asks, which two workers do
  not keep. A fix of the test.
- **A class moved to another package over MCP** (found by TESSERA, 2026-12-15): `define_class` with
  another `#package` writes the new file and asks for the old one to be removed by hand, since the
  sources writer deletes no file; removing it makes the project diverge, and the next write waits
  for an `adopt_changes` that does not say what a removed file whose class now lives elsewhere
  does. The move should delete the old file itself, as the image knows the class moved, or
  `adopt_changes` should say that such a removal changes nothing.
- **An MCP reconnect:** after a client's reconnect, an old server's supervisor was seen alive for
  over a minute; WS-K63's bound starts at the end of its input, which the client may not have
  closed. To be told apart (the supervisor's standard input) when it is next seen.
- **The `Float` row:** a `Float`'s boxed result is completed as a value whose hash goes through
  big integers, half the `Float` row's time (WS-J0A). It is a fix of its own, outside the JIT.
- **A process-local store under restricted Level 0:** `processLocalSet` (and the other
  process-state rows) have no speculative form, and one store at a test's start moved Level 0's
  schedules from the reference executor's in seven family tests (0.8.1's release gate; the test
  default of `Random` is now made at its first use instead). Whether a process-local store can be
  admitted, or its guard kept from moving the seeded schedule, is ADR-022's to decide.
- **The other arrivals' wakes:** an invalidated member is now woken after its owner's
  `#childInvalidated` (0.8.1's gate, F-34.3-058); the establishments (`establish_exhaustion`, the
  turn's) still wake before `#childEstablished`. No test asserts that order today; the same
  order there would keep a checkpoint's pass ahead of the member's continuation.

## Open questions for the administrator

- **F-34.3-194:** its reference to "§3.1 item 3", which does not exist, waits for the
  administrator's next revision of the Foundation (D35, D36). The row is tested unconditionally.
- **The decision queue:** no question in it is open. Its thirteen items are decided
  ([decisions.md](decisions.md), "The decision queue").

## Done

Each row's detail is in its design records, its release's CHANGELOG entry (compressed as releases
age, in full in the release's tag) and `git show v0.4.0:docs/roadmap.md`.

| Milestone or round | Release | Done | Design records | What it brought |
|---|---|---|---|---|
| M0 Foundation | — | 2026-10-17 | ADR-001 to ADR-008 | the repository, the specification, the workspace, the conformance matrix and four spikes |
| M1 Executable reference core (stage 1) | — | 2026-10-17 | ADR-009, ADR-010 | the corpus compiled into an image, the interpreter, process-owned regions, the web tools |
| M2 Scheduler and independent concurrency (stage 2) | — | 2026-10-18 | ADR-011 to ADR-015 | the reference and parallel executors, futures, tasks, shared storage; immutable temporaries, `under:` plans, sealed class-side state |
| M3 Actors (stage 3) | — | 2026-10-18 | ADR-016, ADR-017 | actors, turns and mailboxes; the system services as actors |
| M4 Structured execution (stage 4) | — | 2026-10-19 | ADR-018 | grants, borrows, allocation leases, task scopes, parallel collections |
| M5 Transactions (stage 5) | — | 2026-10-21 | ADR-019 | `Transaction atomic:`, one transactional memory with strong isolation, failure export |
| M6 Closed parallel transactions (stage 6) | — | 2026-10-23 | ADR-020 | closed child transactions in families, the speculation window |
| M7 First outcome | 0.1.0 | 2026-10-28 | ADR-021 | the in-image compiler at the fixpoint, code modification, the editing browser, the release gate |
| M8 Restricted Level 0 (stage 7) | 0.2.0 | 2026-11-02 | ADR-022, ADR-023, ADR-024 | `--level0`, weak references, the Windows version |
| The platform study | — | 2026-11-04 | ADR-025 | one measurement set on three machines, and placement; measuring only |
| The platform levers | 0.2.1 | 2026-11-06 | ADR-026 | the release build in one codegen unit; Windows' timer thread |
| The levers' follow-ups | 0.2.2 | 2026-11-07 | ADR-027 | Windows' heap access path; `--zeroed-semispaces` |
| M9 Broader Level 0 (stage 8) | 0.3.0 | 2026-11-10 | ADR-028 | `--level0=broad` |
| The Level 0 levers | — | 2026-11-10 | ADR-029 | a study, closed and nothing built (D81) |
| The collector's evidence round and build (steps R0, R1P) | 0.4.0 | 2026-11-17 | ADR-030 and ADR-030A (both parked), ADR-031, ADR-032 | parallel copying alone (D93): the count-up, the heap rule and its ceiling |
| The checks side by side (WS-K22) | 0.5.0 | 2026-11-17 | ADR-021's WS-K22 amendment | `scripts/check.sh` in lanes, the release gate in phases, the same coverage; 1000 seeds kept (D112) |
| 0.4.0's leftovers in tests and comments (WS-K21) | 0.5.0 | 2026-11-17 | ADR-028's and ADR-032's WS-K21 notes | three mt-heap tests robust under `--release`; three Level 0 tests hardened; comments cite decisions by number |
| One attempt's large graph (WS-R1P.10) | 0.5.0 | 2026-11-17 | ADR-032 A.4's WS-R1P.10 amendment and notes | batch claims of a label's objects: inside its attempt the 128 MiB graph pauses 5.19 ms at 15 copy threads, where 0.4.0 paused 375 ms; on x86-64 4.6 ms at 63, where 0.4.0 paused 53 ms |
| Windows' processor groups (WS-N5) | 0.5.0 | 2026-11-20 | ADR-024's section "Windows' processor groups for the workers" (D123) | the default 63 workers and Windows' own placement at every count; the spread in the measuring build `worker-groups` alone |
| Sliding compaction (step RC) | 0.5.0 | 2026-11-21 | ADR-034 | a full collection compacts the heap in place where its copy would not fit under the ceiling, `--gc-compact auto` the default: a live set up to about 98 % of `--heap-limit`; on Windows the commit charge within the ceiling |
| Zoning's evidence round (step RZ) | — | 2026-11-22 | ADR-033 A to F, "Outcome", "Stage C, the frozen code region" | the store site a no-op (released in 0.5.0); stages I and T prototyped and read on a branch, not built (D135) |
| Shadow slides (WS-RC6) | 0.6.0 | 2026-11-21 | ADR-034 A.4's amendment (D132) | the slide's chains of waits bounded at 256 regions, 0.5.0's known limit |
| Stage C, the frozen code region (step RZB) | 0.6.0 | 2026-11-26 | ADR-033 "Stage C's build" (D135, D136) | the image's code in a region no collection copies or traces, on by default, `--gc-frozen-code off` its opt-out; the re-form `collectCodeGarbage`; the verifiers as gates; on macOS and Windows |
| The method cache of two ways (WS-SC1) | 0.7.0 | 2026-11-27 | ADR-026 B.5 as amended for 0.7.0 (D153, D159) | 1 024 sets × 2 ways by the selector's identity hash: hits no longer follow where selectors lie, the `Plain` loop's cost with the frozen code region gone (D152's known limit) |
| Claude Code with a running image (MCP's own release) | 0.7.0 | 2026-11-29 | ADR-035 (D119, D122, D140) | `manytalk mcp` and `serve --mcp`, the plugin `manytalk` and its guide, recovery and supervision, several writers on one image with notices, a gate and the user's approvals, files on disk taken in on the user's word, a read-only process taking writing over; on macOS and Windows |
| A cheaper interpreter step (T0) | unreleased | 2026-12-01 | ADR-036 question 7 (D164); ADR-005's amendment of WS-T0 | the frame's bytecodes located once per activation, the decode inlined: `Plain` at 0.70 of the step's time on the release machine, 0.83 on Windows; behaviour and layouts unchanged |
| The JIT's design round (step J0) | unreleased | 2026-12-02 | ADR-036 (D163, D164, D167) | where the interpreter's time goes (WS-J0A, the measuring build `interp-stats`), the design and its eight questions decided, a spike on arm64 read go (WS-J0C: `Plain` at 0.17 of T0's time), the administrator's go |
