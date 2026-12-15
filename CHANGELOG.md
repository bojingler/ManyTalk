# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### Added

- **The idle trigger: one collection when an image has been quiet** (slice WS-K92, round GC0's
  M1, the administrator's decision D189; ADR-032 E.10; `docs/cli.md`, "The idle trigger"). Once no
  worker has stepped a process, no process is runnable and no request is in progress for 0.5 s,
  and no actor's turn is pending, the idle worker that claims the quiet gap collects the heap if
  the words allocated since the last collection reach half the heap rule's budget, or a tenth of
  the live words where the predicted pause is 10 ms or more (the administrator's ruling), and the
  predicted pause (the live words times the idle collections' pause per word, or the fastest
  recent collection's where that is less) is within 100 ms: once a gap, an ordinary stop, a
  requested collection to the rule. After 180 s of the same gap a requested compaction gives an
  idle semispace of 64 MiB or more back. `--gc-idle`, or `MANYTALK_GC_IDLE`, sets it —
  `off`, `on` (`500:half+grown10@10:100:180`) or
  `<T ms>:<quarter|half|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>]` —; it is on under
  `serve` and `mcp` and off under `run`, `test` and `verify --fixpoint`. `manytalk mcp`'s and
  `serve --project --mcp`'s supervisor tells its child how many of the client's requests it owes
  an answer (`{"requests": n}`), the trigger's "request in progress". An image that polls is
  never quiet for 0.5 s, so the trigger has its effect with the endpoint that waits without
  polling (WS-K89). Nothing is added to the allocation path; `RuntimeDiagnostics idleTrigger`
  answers its counts, and `gc-log` records its collections under the cause `idle`.

- **`manytalk test --jobs N`: the tests in N sessions side by side** (slice WS-K86; the
  profiling round's item B1, D187; `docs/cli.md`, "Sessions side by side"). The process started
  selects the tests as before and runs those whose method declares `<runsAlone>` — the three tests
  that time themselves by the wall clock — first, alone in its session; then N processes of the
  same binary, each a fresh session from the same image with the same options, run the other
  tests' shares, planned longest first by test class (a class above the fair share split into its
  tests) from an earlier results file's `duration_ms` (`--timings FILE`, else the file `-o`
  names), else dealt out in name order. The lines, transcript, summary, reports, results file
  (in name order) and exit status have a run of one job's form; a session that ends before it
  reported its share is named with the tests it did not report and its status ends the run, with
  no results file. At most twice the machine's hardware threads run side by side (each session
  holds two file descriptors), and a session checks that its image holds the classes the run
  selected. On the release machine the suite takes 16.5 s at four and 9.4 s at eight
  against 56.1 s, under `--parallel` 10.7 s and 5.9 s against 37.5 s. One job stays the default,
  and the checks and gates run so. Every class alone and every test alone in a session of its own
  gave the whole run's outcomes: no test depends on running after another.
- **The suite under varied salts** (WS-K83; the size audit's slice 10,
  `docs/size-sensitivity-audit.md` section 7): the whole suite under the reference executor and
  `--workers 4` with the JIT off, under 128 salts, and with the JIT on under 64, found one test
  that passed by a lucky hash order (below) and no runtime defect. `tools/size_sweep.py` takes
  salt ranges (`--salts default,1..32`), runs each test whose outcome moved again alone under its
  salt and under its baseline's (`rerun`, `run --rerun`: *load*, else exit 1), fails on a leg that
  fails as a run or a point without legs, and continues an interrupted run (`--resume`); the
  audit gives the command a release gate runs.

### Changed

- **Identity is the VM's** (slice WS-K93; the administrator's decision D190; ADR-004's amendment,
  ADR-036's notes, ADR-023's amendment). The runtime answers `==` and `~~` before any lookup, for
  every receiver: the special selector, a send of either, every `perform:` form and the JIT's
  helper alike. A class whose lookup is its own, or that understands neither selector, answers
  identity too. No class but `Object` may define either. Both compilers refuse such a method,
  `Object class` included, as the policy error `#identityDefinition`
  (`PolicyRule::IdentityDefinition`), and `addSelector:withMethod:` refuses to install one with
  `ProtectedSemanticsError`. That covers the build, the live compiler, the browser, MCP and a load
  from disk; `IdentityOverrideFixture` is gone.

  The `== nil` fast path returns in the interpreter and in both JIT templates (arm64, x86-64):
  nil against any other immediate or reference answers false without a send. An identity fast path
  asks `identityEqual` for two different references, neither of them nil.

  nil, true and false are the one instance of their class each. `basicNew` and `basicNew:` refuse
  `UndefinedObject`, `True` and `False` with the Error an abstract class's `basicNew` signals
  ("cannot instantiate True"). `fromFields:` refuses them with `ValueConstructionError`. Every copy
  answers the receiver, and the image loader refuses an image that carries a second instance.

  The three classes take no subclass, with a refusal that says why: the Tonel reader, the boot
  planner, `ClassDefinitionReader` and `classDefine` (`primDefine:`, `PackageManager`, MCP's
  `define_class`, a new version re-parented there). `Boolean` stays open. Nor do they take a new
  version: `classDefine` refuses the three names. No warning was added for
  defining the `ifNil:` family.

  Untimed on the release machine (ADR-004's amendment), per iteration:

  - `ifNotNil` row: 0.96 of main's time interpreted, 0.80 compiled;
  - an `== nil` test of a heap object or a SmallInteger: about 0.81 interpreted, 0.23 compiled;
  - `~~ nil`: 0.43 interpreted, 0.10 compiled;
  - rows without an identity test, one-argument sends among them: unchanged within about 2 %, run
    to run.

- **The compiler inlines `ifNil:`, `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:`** (slice
  WS-K90; the administrator's decision D189, round GC0's measure; ADR-004's amendment). With
  literal blocks and a receiver other than `super`, the form is an identity test with nil — `dup
  pushNil sendSpecial ==` and a jump, no new bytecode —, the not-nil arm's parameter a binding of
  the enclosing scope, as in Pharo and VisualWorks; `Kernel-Compiler` mirrors it and the
  whole-corpus fixpoint holds. What a program sees change: an override of these selectors is
  reached only by a send with a block held in a variable or by `perform:`, and `UndefinedObject
  basicNew` (construction storage) is no longer taken for nil by them. Each such site made a
  closure and materialised a context before: the suite allocates 32 % fewer words under the
  reference executor (297 M to 202 M, 109 to 72 threshold collections) and 28 % fewer under the
  parallel executor, an MCP edit session 40 % fewer, an idle MCP endpoint's polling about 64 %
  fewer (126 to 42 collections an hour); timed, the suite's wall falls 1.2 to 1.7 % under both
  executors and an `ifNotNil:` loop over objects takes 0.60 of its time, the other `interp` rows
  unchanged (`RESULTS.md`, "WS-K90"). The test of a non-nil receiver is a send of `==`; since
  slice WS-K93 (above) no class overrides `==` and the nil test is a fast path in both executors.
  Code browsing
  names the four as inlined selectors (`ToolSession class >> inlinedSelectors`, now checked against
  `CodeGenerator class >> inlinedSelectors`). `platform_costs`' `interp` gained the row `ifNotNil`,
  and `tools/level0_diff.py rows` the same loop.
- **A safe callable over immutable bindings shares one environment** (slice WS-K91; round GC0's
  measures, D189; ADR-011 D.1's amendment). An invocation built one synthetic `Context` per
  captured scope level every time — three quarters of the scaling rows' allocation. A callable
  whose template holds immutable bindings only (no snapshotted cell) now gets one read-only
  environment, built with its template, which every invocation runs in, from any process or
  worker: `asSafeCallable`'s and a parallel collection's or reduction's common callable. Callables
  with a snapshotted cell, and one-shot ones, build a private environment per invocation as before
  (§6.9.4). G.5's operation carves 8.2 words a body inside `Transaction atomic:` instead of 40.2,
  6.6 outside instead of 20.4, and no longer collects once a run inside; its 10 µs bodies inside
  a transaction on 15 workers take 12 % less (D38's check 2.89× → 3.28×), and no scaling row is
  slower. `SafeCallable` gains a sixth slot, `ENVIRONMENT`, without a runtime-layout change: an
  earlier image's five-slot callables read as having none (ADR-005's amendment).
- **The MCP endpoint and its workspaces wait without polling** (slice WS-K89; the administrator's
  decision D189, round GC0's M0; ADR-035's notes of the slice, ADR-011's amendment, ADR-019's
  note). `McpEndpoint >> serveFrom:`, `McpHttp >> serveRound` and an MCP workspace's durable
  session slept 20 ms whenever a round found nothing to do; each now reads its process's event
  count, looks at its inputs and waits for an event or its next deadline, parked in the runtime.
  Every input signals the waiter: a watched queue's or cell's publication (`SharedReference >>
  watchAt:`, `SharedQueue >> watchPuts`, `watchTakes`), a watched settlement (`Future >>
  watchSettlement`), `manytalk mcp`'s line channel; the wait is `Processor
  awaitEventAfter:forMillis:` with `eventCount`. Six new rows, each forbidden in a transaction:
  `sharedWatchCell`, `sharedUnwatchCell`, `processUnwatchAll`, `processEventCount`,
  `processAwaitEvent`, `futureWatch`. Every store of a shared cell's value goes through one
  store function and is announced after its release (`mt_authority::shared::store_value`,
  `watch::published`); a store into a storage nobody watches costs one load of its `STATE` word,
  whose new `WATCHED` bit marks a watched storage. A one-second backstop looks
  at every input without allocating and counts work no signal announced (`missedWakes`, named on
  the Transcript). `serveTasks` scans nothing without a task or an approval, and the approvals only
  once the earliest of their deadlines passed. A quiet image with a workspace open wakes about
  twice a second (37 and 90 times before) and allocates nothing (240 and 306 million words an hour
  before); the replays' median latency falls by 47 to 80 % (TESSERA's sequence 40.0 → 18.3 ms);
  the timed holds find the hot paths' cost within noise.
- **`scripts/check.sh` runs its tail side by side** (slice WS-K85; the profiling round's A1 and
  A3, the administrator's decision D187: no coverage trade). Every test, form, seed, stress
  interval, verify form, limit and lane runs as before, with the same assertions; what changed is
  how they run. After the five lanes the tail runs the test binaries that time themselves alone,
  then the reference executor's suite alone, then everything else side by side: the parallel
  executor's suite and legs, the verifying binary's four runs, and the JIT's gates, the exit
  stress in two shards. A new lane F builds (under `nice`, as lanes L and I do) and runs the
  measuring and test builds' tests in `target/check-features` beside the other lanes, so nothing
  relinks `target/debug/manytalk`, and the step that rebuilt the default binary at the end is gone.
  SIGINT or SIGTERM to the check now stops every process it started, and only those, before it
  ends by that signal: the runs side by side ignore SIGINT, as a script's background commands do.
  The tools' tests run module by module, eight at once (`tools/tool_tests.py`);
  `tools/level0_diff.py workloads` and `rows` take `--jobs N` (the check runs eight), and
  `results` takes `--jit-sum`, a count summed over a suite's shards. `tools/suite_shards.py` plans
  the shards by class from the reference run, and refuses fewer classes than shards. The
  executor's six collector-stress tests, which time nothing, run beside the other binaries
  (`tools/test_binaries.py`'s `SHARED_TESTS`); the rest of that binary still runs alone. The
  default build's test binaries copy the check's one image (`MT_TEST_KERNEL_IMAGE`) where each
  test built its own (WS-PF1 counted about 140 builds of the same bytes per check); the check
  fails if any step changed that image. On the release machine, quiet and warm, with WS-K84's
  profiles (opt-level 1), two checks took 280 and 277 s, where 5011ac04's took 31 min; the tail's
  longest runs are now the verifying binary's collector-stress forms, about two minutes each.

- **The verifying builds' heap and region verifiers cost a fraction of their time, the same
  checks after the same collections** (slice WS-K87; round PF's item D1, D187 (4); ADR-033 G.8 and
  ADR-034 E.4 as amended; test builds only, nothing shipped changes). WS-PF3 found them at 28 to
  29 % of the verifying forms' processor time, serially inside the stop, while the stopped workers
  yielded beside them. The region verifier keeps its bitmaps with its snapshot — built again after
  a re-take (the load, each re-form) or when the outward list or the list of first words is no
  longer the one they were built from — and compares the region with the snapshot 64 words at a
  time; every word is still compared at every check, so that a header changed after the bitmaps
  were built is caught at its own word. The heap verifier walks the objects twice instead of
  keeping a list of every shape. Both verifiers' scans run in parts over the collection's threads
  through the heap's job slot (the stopped workers, the woken copy threads), the fault reported the
  first a scan in order finds. Building the bitmaps from a corrupted list is a fault where WS-FC4's
  bitmaps panicked on an index, passed by their slack to the next 64 words, or let an outward
  entry that is no oop slot (a header, a length word) leave its word unchecked: earlier than and
  at least as strict as the old fault; a region object past the region's top is one of the heap
  verifier. Five seeded defects (`MANYTALK_FROZEN_DEFECT` `cached-word`, `cached-header`,
  `cached-outward`, `cached-two-parts`, `cached-header-outward`) corrupt the region after the
  bitmaps were kept, each caught at the next collection, the lower of two faults in two parts
  named under the parallel executor (`tests/frozen.rs`). Timed at L0, release verifying binaries,
  the base against the slice (`crates/mt-conformance/benches/RESULTS.md`, "WS-K87"): ver-ref
  84.9 s against 66.7 s, ver-15 93.0 s against 72.2 s (system time 360 s against 78 s),
  compact-region 96.2 s against 75.8 s, compact-noregion 107.7 s against 101.4 s, jit-verify
  72.2 s against 51.4 s, every run passing; untimed, the test build's step at opt-level 1 47.9 s
  against 32.8 s.

- **The JIT's code region grows on its misses up to `--jit-code-limit`, flushes dead code at
  once, and otherwise waits for its code to pay for itself** (slice WS-K80; the size audit's F9;
  the administrator's decision D185; ADR-036 A.4 as amended). A working set whose compiled code
  exceeded the 64 MiB budget, called in a cycle, was compiled again at every pass, each full region
  flushed whole: the audit's round robin over 300 000 methods compiled 900 164 times in three
  passes, the JIT slower than the interpreter. The region now reserves its limit's address space —
  `--jit-code-limit <size>` or `MANYTALK_JIT_CODE_LIMIT`, 1 GiB by default, from 16K to 1024G (on
  Windows 4095M, the unwind table's 32-bit offsets) — and starts with 64 MiB usable. A full region
  compiles nothing more — its code runs on, and what it does not hold runs interpreted — and
  decides in a world stop with the census of its code: at least half of it dead (methods the
  collector let go, doits run once), it is flushed at once; otherwise, below its limit, once the
  further activations of methods it refused and the recompilations of methods a payback flush
  took reach an eighth of its compilations since its last flush (one hot refused method activated
  that often is enough), it doubles, nothing moving; otherwise it waits until the steps the
  workers have run since its last flush reach sixteen for each byte of its code, deciding again
  after a step a byte, and is flushed whole. The suite no longer flushes (grown once to 128 MiB,
  19 480 compilations against 22 612); the round robin grows to 256 MiB without a flush (261 770
  compilations against 900 164); 150 000 doits flush 5 times at 64 MiB (87 390 compilations
  against 150 296). Under `MANYTALK_JIT_STRESS=exit` a full region is flushed at once, as before,
  and `MANYTALK_JIT_CODE_BUDGET` stays a test knob of a fixed size: neither grows. Memory: on
  Windows the section is reserved and committed as the region grows, so that its commit charge is
  the region's size (64 MiB at first, at most the limit and 4 KiB) instead of the whole budget
  when made; a grown region keeps its pages after a flush, resident on macOS and committed on
  Windows (returning them is a follow-up); each worker's inline-cache array grows with the code
  compiled, about 32 bytes a kilobyte at the suite's density — 2 MiB at 64 MiB, 32 MiB at 1 GiB,
  for each worker. The Windows half ran on the administrator's Windows machine (WS-K80W): the unit
  tests and the suite with the JIT on pass there — grown twice, to 256 MiB, x86-64's code being
  larger —, at the default, at 16K and at the 4095M ceiling; a page committed through one view is
  committed in the other, and a growth is charged to the system's commit charge by its size, not
  to the process's private bytes (the reservation adds its page tables, about a 256th of it).
  `MANYTALK_JIT_STATS`' line gains the steps counted (`steps`), the lookups and compilations a
  full region deferred (`deferred`), one worker's largest inline-cache array in bytes
  (`ic_bytes`), the region's size (`budget`) and its growths (`grows`); `MANYTALK_JIT_CENSUS`
  (measuring) writes the live and dead code at each decision and flush.

- **Loading classes at run time stays linear at size, and the live compiler looks a global up by
  name** (slice WS-K81; the size audit's F20, for the classes, and F21; ADR-021's notes of the
  slice, ADR-005's note).
  - *A class's subclasses.* Its `SUBCLASSES` Array holds the direct subclasses in link order, then
    nil spare room: a class's publication stores it at the count under the world stop, or moves the
    entries into an Array of twice the count when it is full. Before, each publication copied its
    superclass's whole Array one entry longer. `subclasses`, `allSubclasses` and the class walks
    answer what they did, a saved image holds exact Arrays, and the image format is unchanged.
    Nothing unlinks, as before: a removal and a new version leave the old class linked.
  - *The globals table's insertion* is one search and one shift under the stop. It has no bulk form,
    since each class is bound and announced on its own (ADR-021 C.3).
  - *The live compiler.* `ImageView::global_binding` is a binary search, and compilations, doits,
    their warnings and a class definition's generated method ask the globals table for each name
    they meet (`mt_boot::ImageGlobals`). Before, each copied every global's name.
  - Loading 10 000 classes under `IdentityObject` took 23 s against 62 s in today's image and 62 s
    against 256 s in the application-size one (30 000 classes), with no growth from the first
    thousand to the last. Those are untimed runs on a busy machine; Symbol interning (F8) is now
    three quarters of what remains at that size. A method naming a global compiles in 1.3 ms
    against 3.1 ms there.

- **Level 0's predictor tables follow the image's size** (slice WS-K82; the size audit's F3 to F5;
  ADR-029's notes of the slice, ADR-022 H.2, ADR-028 J.4 and R.1). Each worker kept 1 024 method
  records and 1 024 site records in two-way sets, and the workers shared 4 096 direct-mapped words,
  whatever the image: of 1 000 live candidate methods 42 % kept their lessons on a worker, of 4 000
  under 1 %, and the shared table kept 78 % of 1 000 keys, 9 % of 10 000. The interpreter now counts
  the image's methods when the session opens and gives each worker a record and a site record per
  four methods, and the shared table a word per method, each rounded up to a power of two, at least
  the old sizes and at most 2^18 records and 2^20 words. The sizes are fixed when the session opens:
  an application loaded into the image at run time keeps them, and only a session opened on an image
  that holds it counts its methods. The shared table's sets are two-way: a third key takes the way
  of the lesson worth least, a countdown before a lasting suppression (it always gets in, so a set
  of two lasting lessons gives one up). Today's image (9 884 methods) gets 4 096 records and 16 384
  words, a 300 000-method application 131 072 and 524 288. Measured with the tables' own set
  functions, at 1 000, 4 000 and 10 000 live keys the records keep 91, 43 and 5 % on today's image
  and 100, 99.9 and 98.9 % at application size, the shared words 99.4, 92 and 64 % and 100 % at
  application size. A worker's tables take 96 KiB of records today (24 KiB before), and 80 KiB of
  site records once a site has a lesson; 3 MiB and 2.5 MiB at application size, filled at the
  worker's first use. The shared table is allocated and zero-filled at the first lesson (4 MiB at
  application size, about 0.4 ms untimed, other workers' first lessons waiting on it), so a session
  without the flag has none; each later read or publication passes the allocation's check and reads
  the generation once more, so that a worker 2^14 resets behind neither reads nor publishes a word
  whose stamp a later generation shares. The reset before each test's seed costs the same at every
  size: records carry their predictor's stamp, and shared words 15 bits of the generation (8
  before), so a reset moves a stamp and empties only the method cache's 2 048 summary bytes, and the
  shared words once in 2^14 resets. The method cache names a record by a `u32` (a `u16` before). The
  same image gives the same sizes, so a seed's trace does not move from one run to the next. Over
  today's whole suite the predictor's evictions fall from about 5 800 to 324 under either form, with
  every outcome as before. Level 0 stays advice: a lost lesson costs an attempt, never an answer.

- **The build profiles: the development build optimised at level 1, the release build with thin
  LTO** (slice WS-K84; the administrator's decision D187, round PF). `[profile.dev] opt-level = 1`,
  with debug assertions and overflow checks kept and written out, in place of D64's unoptimised
  debug build: every test binary runs in about 105 s where it took 585, `scripts/check.sh` in
  about 17 minutes where it took 31 (slice WS-PF1), for a clean debug build of 16 s instead of 8
  and an incremental one after an interpreter edit of 4.3 s instead of 1.4. `[profile.release]
  lto = "thin"` on every platform, in place of ADR-027's `lto = false`: measured again at both
  code layouts on the release machine, the administrator's Windows machine and the Linux machine
  (slices WS-PF4 and WS-PF4L), the interpreter runs at 0.95 to 0.97 of the time and the image
  suite at 0.93 to 0.98, no row slower, the clean build 0.97 to 1.01 times as long; fat LTO is not
  used (a transaction row 4 to 9 % slower on two machines, the build 1.5 to 1.6 times), and
  November's Windows reading of fat LTO, 0.76, did not recur (0.95). The release gate's step 5
  holds with it (10.06×, 8.48× and 2.91× against 8×, 7× and 2.5×). `profiling` and `bench`
  inherit thin LTO; `optimised` keeps `lto = false`, written out (`crates/mt-conformance/benches/
  RESULTS.md`, "Thin and fat LTO measured again"; ADR-027's amendment; `docs/development.md`, "The
  build profiles").
- **`docs/architecture.md` is an index of ten parts** (slice WS-D3; the administrator, 2026-12-15),
  one file each in `docs/architecture/`, named by subject: the layers, the object header,
  ownership and authority, processes and the scheduler, **the heap and the collector** (part 5,
  new), transactions, syntax, sources and the image, Level 0, the bootstrap and the corpus, and
  the web tools and MCP. The heap part gathers the shared heap with its collector, the weak
  references and the heap on Windows, which were spread over the processes' part and the platform
  layer, and opens with an overview of the heap's spaces, the one collector and the designs
  parked or Proposed. The paragraphs moved unchanged but for their links and the pointers left
  where they were; the index gives each part's sections and what it holds.

### Fixed

- **A panic of a world stop's leader ends the process at once** (slice WS-K88; found on the
  administrator's Linux machine). A panic between a round's open and its close — a verifier's
  fault after a collection, a quiescence round's work — unwound the leader while the other
  workers waited for a release it would never give, and the session's drop then joined them for
  ever: every seeded defect of the region verifier at 4, 15 and 127 workers was named and the
  process hung. Where the JIT compiles (macOS on arm64, Windows on x86-64) the same panic aborted
  only because the doit's collection ran through a JIT helper's send, an `extern "C"` function
  that cannot unwind; with `--jit off` the Mac hung as Linux did. Now, with another worker
  stopped, the leader's panic ends the process in every build, its message printed first and one
  line naming the stop and the workers it held (`mt-heap: worker 0 panicked inside a
  collection's round, 3 other workers stopped: …`); a `Heap::stop_world` unwound by a panic
  likewise. A leader alone (the reference executor) unwinds as before. The heap's unit test aborts
  three stops in child processes; the region's two-faults test runs under the JIT and without it,
  each run held to a minute.
- **`scripts/check.sh` on Windows and under a signal to a lane** (slice WS-K88). Lane P's tool
  tests named their temporary directory relative to the checkout, which no relative path reaches
  on another drive (the administrator's machine keeps its temporary files there): it is named by
  its absolute path. The stage gates' step-runner harness started `python3`, an app execution
  alias there that failed to start now and then under lane P's load (bash's exit 126): it starts
  this interpreter, as a gate's Windows branch does. The interrupt's trap read the check's
  processes with `ps -A -o`, which Git Bash's `ps` lacks, and its view holds few of them (6 of 68):
  on Windows it now stops the Windows process tree below the check's shell and its runs' shells
  (`tools/proctree.py --stop-below`, each process id held to the creation times that tie it to its
  holder, since Windows reuses ids, a run's from its own start to its own end, recorded as it starts
  and as it exits). On POSIX each
  run side by side starts in a process group of
  its own, and the trap — on SIGINT, SIGTERM and now SIGHUP, a terminal's hangup, alike —
  takes every member of those groups with the shell's descendants, so a lane subshell ended at once
  by a TERM no longer leaves its cargo, test binary and manytalk running; its SIGKILL follows its
  SIGTERM within 2 s by the shell's clock, well before the release gate's limiter's SIGKILL to the
  check's group at 5 s.
- **Three tests that failed on the x86-64 machines without a defect** (slice WS-K88).
  `run.rs`'s count-up test ends its 32 MiB ceiling's run at `#memory` whatever two threads did
  against one: V₀ fixed by a test knob, `MANYTALK_COUNT_UP_BREAK_EVEN`, so no sweep runs (at
  `opt-level` 1 beside the binary's other tests the sweep found no break-even on the Windows
  machine, 1 run in 3, and `#noBreakEven` came first, as D.4's order has it). The run-chain tests
  fail an overloaded machine as overloaded, with the tally and each slide's count, and name a seat
  never side by side a missing helper only where the other seats were side by side together in at
  least half the slides (beside 128 busy processes on the Linux machine, "the seats [3] were never
  side by side" 5 times in 5). And the stage gates' step-runner test (above).

- **Two tests whose bounds assumed an unoptimised debug build** (slice WS-K84, for D187's level
  1). The supervisor's `a_signal_after_the_end_of_the_input_lets_a_working_child_finish` queued
  sixty saves to outlast the signal's six seconds; at level 1 they were all answered first. It now
  times sixteen saves one at a time (thirty-two where their times differ by half or more) and
  queues twice what the signal's wait and the progress limit need at the fastest save's time,
  at least sixty, so that a load that falls after the probes leaves the queue long enough, and at
  most half the test's patience at the slowest; when a load falls all the same between the
  probes and the queue, the attempt whose queue was short is not judged and a second, sized from
  the rate the first ran at, is; twenty a class at most over the example's four
  classes and as many more as it defines: a save's time grows with its class's methods (about
  50 ms at none to 430 ms at 260 in one class at level 1), and over four classes a quiet run's 804
  saves had kept the child 112 s past its signal, against a patience of 180. And the sliding
  compaction's shadow tests held a slide's run chain to n ÷ T + k + 64 for T copy threads, which
  presumes all T run side by side: on a busy machine at level 1 a stopped thread misses the
  shorter slide (the run 770 against 597 under 45 % load, up to 3 842 under 97 %). The test builds
  now read each thread's stalls and its time a region at the slide. A slide whose T threads were
  side by side, none stalled past k ÷ 2 regions, and slid alike (the fastest's share at their
  rates at most n ÷ T + k ÷ 2) is held to n ÷ T + k + 64 as before; a test slides again for up to
  10 s for one and until every thread was side by side once, and fails unless some slide in that
  time ran within the bound. Slides excused as stalls are not held — a defect that shows only
  there passes —, and each test prints a tally of its slides, those held and those excused past
  the bound. With two of the
  release machine's 16 processors kept busy, a slide at 15 threads had all 15 side by side at
  under 1 % of slides, and ran within the bound at all but one of 1 308. A new test seeds the
  review's defect M1, one buffer for four threads and for fifteen, and shows every slide past the
  bound (2 119 regions or more in 861 readings, quiet and loaded). The three run one at a time,
  and the release gate runs them alone, after its lanes.
- **A test that passed by a lucky hash order** (WS-K83).
  `McpEndpointTest>>testARetryWhoseArgumentsComeInAnotherOrderIsTheSameCall`'s precondition, that
  its two argument orders render as two texts, held only where two String keys collide in a
  `Dictionary`'s table, under 7 of 64 salts. The retry's order is now chosen from the hashes the
  test meets — the swap, else every member reversed, which renders otherwise wherever two collide
  —, with the class comment a sixth member.

- **Two tests that failed now and then, found by 0.8.1's release gate.** `browser_check.py --attempts`'
  stubbed renderings of the processes view wait for its last refresh: a refresh the view started
  meanwhile (an activity event's, or its timer's) superseded the script's own, and the script read
  a table that was not there (2 of 5 runs; the leg waived for 0.8.1 alone, D183). And
  `ActorTest>>testTurnParkedOnARequestKeepsExclusion` waits for busy's init turn to end before it
  compares the wait chain's target turn with busy's active turn: a message's turn has its pid from
  its acceptance on, so asker's turn could park while busy's init turn still ran (1 of 8 soaks of
  `ActorTest` under `--parallel --level0=broad`).
- **`manytalk test` takes a failure beside a turn a passing test left queued for a knock-on**
  (slice WS-K79; the size audit's F19). The runner recorded only each actor's active turn. A
  passing test that ended while its actor's init turn still ran left the turn of the message it
  sent queued behind it, unrecorded. When that turn then held a later test to its limit, the
  failure counted as the later test's own: `what_a_test_leaves_never_reaches_the_next` under load,
  in 0.8.1's first check after its release. A turn an actor accepted after the test began, active
  or queued, is now a leftover turn, counted one by one in `leftover turns: …` and
  `leftover_turns`. An actor's turns are named as one entry however many messages wait (`an active
  turn and 3 queued turns of 'A' (processes 42 to 47)`), and they stay a knock-on suspect until the
  last of them has run (ADR-022's amendment of the slice). A new probe test forces the state under
  every executor, with a thousand queued messages and a passing test between. Twelve copies
  of the test side by side failed 38 of 222 runs before and none of 163 after. The test also
  accepts its knock-on's first run ending at the step budget's cap of every step, which a spinning
  turn can reach before the time limit under load.
- **The region retirement's count no longer overflows beside a forced batch** (slice WS-K79). A
  batch due at a worker's scheduling decision while a forced batch ran alone computed its count's
  `n + 1` before it was refused, on `usize::MAX`: a panic in a debug build, a value wrapped and
  thrown away in a release build, so 0.8.1 is unaffected (since 49d9a9a6; seen in a review under
  4 workers). The count is now raised only when the batch may run, and a unit test runs a batch
  beside an exclusive one. The same eager form in the collector's phase words cannot overflow: a
  phase counts at most 4 096 busy threads in its low 16 bits, so the word is never all ones.

## [0.8.1] - 2026-12-09

ManyTalk 0.8.1, a patch release of the 0.8 series (the administrator's decision D181): main since
0.8.0, below. Under the parallel executor the JIT's quantum is about as long in time as the
interpreter's (slices WS-J6 and WS-J6b), and the JIT-on arm meets the three §34.4 checks, which
still bind with the JIT off (D172): G.5 9.15× against 8×, Q.2 8.60× against 7× and D38's row 3.43×
against 2.5× in WS-P15's column on main. Round L's first library slices (D174 to D176) bring the
library audit's L1a and L1c protocol — objects, reflection, exceptions, numbers, collections,
strings and streams —, `ScaledDecimal` and its literal (`1.50s2`; the specification's §1.8.4
revised), `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`. `copy` and `deepCopy` read a
shared object's state in one moment, and `deepCopy` copies what the caller may read into the
region its result goes to (D178, D180). The size audit's fixes (WS-K70's findings; slices WS-K69,
WS-K71, WS-K74 and WS-K76 to WS-K78; D179) keep Level 0's predictor, a transaction's read set and
undo log, the globals' lookups and walks, the test runner and the Tonel reader correct and linear
at application size (30 000 classes). The JIT, Level 0's two forms and the collector are 0.8.0's.
For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime
layout 10 as in 0.8.0. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the
archives `manytalk-0.8.1-macos-arm64.tar.gz` and `manytalk-0.8.1-windows-x86_64.zip`, which
replace 0.8.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Added

- **The everyday object, reflection, exception and number protocol of the library audit's L1a
  table** (slice WS-L1a; D174). `Object`: `assert:`, `assert:description:` (signalling the new
  `AssertionFailure`, an `Error`), `deepCopy`, `instVarNamed:`, `instVarNamed:put:`, `isFloat`,
  `isDictionary`, `isEmptyOrNil`, `ifNotNil:ifNil:`, `displayNl`, `printStringLimitedTo:`.
  `Behavior`: `allSuperclasses`, `instVarNames`, `allInstVarNames`, `instSize`, `allSelectors`,
  `whichClassIncludesSelector:`, `sourceCodeAt:`, `classVarNames`, `theNonMetaClass` (class
  metadata, §28.4). `BlockClosure >> argumentCount` and `assert`, `Character >> isAlphaNumeric`.
  `Exception`: `tag`, `tag:`, `isNested`, `resignalAs:`. `Number`: `asFloatD`, `asFloatE`,
  `asFloatQ`, `asFraction` (exact for a `Float`), `raisedToInteger:`, `reciprocal`, `roundTo:`,
  `truncateTo:`, `**`, `log`, `log:`, `floorLog:` (exact), `printShowingDecimalPlaces:`,
  `degreesToRadians`, `radiansToDegrees`, `readFrom:` (a numeric literal from a string or a read
  stream). `Integer`: `numerator`, `denominator`, `allMask:`, `anyMask:`, `noMask:`, `bitAt:put:`,
  `highBit`, `isPrime`, `atRandom`, `<<`, `>>`, `printStringRadix:` (`'16rFF'`, D174 (2)),
  `printOn:base:showRadix:`, `printPaddedWith:to:`, `printStringHex`. `Float`: `tan`, `arcSin`,
  `arcCos`, `log`, and on the class side binary64's characterization (`radix`, `precision`,
  `emax`, `emin`, `denormalized`, `epsilon`, `fmax`, `fmin`, `fminNormalized`,
  `fminDenormalized`). `deepCopy` (D174 (3), as D180 amends it: slice WS-K75, in "Changed")
  copies the receiver and each object of a region it reaches, once each, keeping sharing and
  cycles, and answers values, read-only objects, classes and the protocol objects as themselves;
  it asks the new primitive `objectIsInRegion`, and `isNested` the new primitive
  `exceptionEnclosingSelectors` (both transactional). The hashed collections, `WeakIdentitySet`
  and `WeakIdentityKeyDictionary` among them, deep-copy by adding the copies of their members
  afresh, so that a lookup finds a copied key, whose hash is its own. `resignalAs:` unwinds to
  the signal environment, running the `ensure:` blocks between, and signals the replacement
  there, where the handler that was active is armed again (the new primitive
  `exceptionResumeEvaluating`). `tag:` is undone by an abort and refused (`InvalidArgument`) by
  `TransactionFailure`, `IndependentFailure` and `CodeChangeRefused`, which answer a tag of
  their own. `Exception >> signalerText` answers the text the signaller gave, or nil: the
  package manager's refusals and the tool session's failure texts read it, so that their texts
  stay as they were when `description` changed (`CompileError` and `VerifyError` answer nil).
- **`Random`** (`Kernel-Numbers`; D174 (4)): xoshiro128** with fmix32 seeding, every step in
  SmallInteger arithmetic, so that `Random seed: 42` draws the same on every platform and under
  both executors (a golden test holds its first values); `next`, `nextInt:`, `next:`, `seed:`.
  A generator is an owned object whose draws an aborted attempt rolls back; `Random new` seeds
  from the operating system's entropy through the `entropyBytes` primitive, which `Random`
  binds itself (`Random class >> entropyBytes:`, a row of `corpus/PRIMITIVES.md`), and is
  refused inside a transaction.
  `SequenceableCollection` and `ValueSequence` `atRandom` and `shuffled`, and `Integer >>
  atRandom`, draw from the process's default generator, made at its first use: from the run's
  seed in the process that runs a test (a `runCase` on its stack), from entropy otherwise. A
  process the test forks seeds its own
  default from entropy at its first use, so that its first `atRandom` inside a transaction is
  refused: seed it first (`Random seedDefault:`).
- **`Point`** (`Kernel-Values`; D174 (7)): a value class made by `Number >> @` (`3@4`), equal and
  hashed by its coordinates, with `+ - * /`, `dist:` and the printString `3@4`.
- **`ScaledDecimal` and its literal** (`Kernel-Numbers`; slice WS-L1a2; the administrator's
  decisions D175 and D176): ANSI's `<scaledDecimal>`, an exact rational in lowest terms with a
  scale, the number of fraction digits it prints, and a fourth representation of the baseline
  numeric domain (§1.8.4): equal, hashed and ordered by its exact value whatever its scale, so `0s2
  = 0`, `1.5s1 = (3/2)`, `1.5s1 = 1.5` and `1.5s1 = 1.50s2` with equal hashes, a `Set` given `0`,
  `0s2` and `0.0` holds one member, and `1.5s1 < 2`; `1.5s1 == (3/2)` is false and `1.5s1
  printString` is `'1.5s1'`. The literals `1.50s2`, `1s2`, `-3.25s2`, `3s` and `1.25s` compile on
  both compilers and read with `Number readFrom:`; a literal's scale is the greater of the written
  one and its fraction digits, ManyTalk's choice (D176) so that every literal's printString reads
  back (`1.5s0` has the scale 1, `3.14159s2` the scale 5). A scale is at most 1000 (the
  specification asks for a bound of at least 1000): a literal written with a radix or with a greater
  scale is refused, and so are a constructor's and `asScaledDecimal:`'s; a completed one a crafted
  image holds is no number and prints its fields. No literal has both a scale and an exponent:
  `1.5e2s2` is the Float `1.5e2` sent the unary message `s2`, as in ANSI's grammar and Pharo. The
  value is the exact fraction and the scale governs printing only (D176): arithmetic is exact and
  keeps the larger scale; an `Integer` or a `Fraction` takes the scale of the `ScaledDecimal`, a
  `Float` makes the result a `Float`; `Number >> asScaledDecimal:` keeps the exact value; printing
  rounds a half away from zero to the scale, in base 10 only. So `(1/3 asScaledDecimal: 2) = 0.33s2`
  and `(0.1 asScaledDecimal: 2) = 0.10s2` are false though each pair prints the same, a hashed
  collection can hold keys that print alike, the printString of a value finer than its scale does
  not read back equal, and `roundTo:` gives the value exact at the scale. A `ScaledDecimal` is a
  `#scalar` in escape schemas and export projections. The disassemblers print a literal with the
  fewest fraction digits that hold it (`1.5s2`). No runtime layout changed: a loaded image finds the
  class by class, the one besides the other numeric ones whose descriptor declares `#numeric`,
  whatever global names it, and refuses an image with two; `mt-values` reads it as
  `Number::ScaledDecimal`.
- **`Bag`, `SortedCollection` and `Stack`** (`Kernel-Collections`; slice WS-L1c, D168, compatibility
  row 19): owned identity collections, whose updates an aborted attempt rolls back. `Bag` is ANSI's
  `<Bag>` and its factory, counting occurrences by `=` and `hash`, equal elements as occurrences
  of the first added (`add:withOccurrences:`, `occurrencesOf:`, one occurrence removed at a
  time, `collect:` a `Bag`). `SortedCollection` is
  ANSI's, a subclass of `OrderedCollection` kept in its sort block's order (`<=` by default): `add:`
  inserts by a binary search after the elements the block lets precede it, so equal elements keep
  their adding order; `sortBlock:` re-sorts; `at:put:`, `addFirst:`, `addLast:` and every
  positional add are refused; `select:`, `copyFrom:to:`, `,` and the `copyReplace…` refinements
  answer a `SortedCollection` with the same block, `collect:` and `reverse` an
  `OrderedCollection`. `Stack` is Pharo's: `push:`, `pop`, `top`, `do:` from the top down.
- **The everyday collection, string and stream protocol of the library audit's L1c table** (slice
  WS-L1c; D174). `Collection`, and `ValueSequence` for the values: `ifEmpty:`, `ifNotEmpty:`,
  `ifEmpty:ifNotEmpty:`, `isNotEmpty`, `includesAll:`, `includesAny:`, `detect:ifFound:(ifNone:)`,
  `collect:thenSelect:`, `select:thenCollect:`, `flatCollect:`, `flattened`, `groupedBy:`, `fold:`,
  `reduce:`, `sum`, `sum:`, `detectSum:`, `max`, `min`, `detectMax:`, `detectMin:`, `average`,
  `difference:`, `intersection:`, `union:`, `asBag`, `asByteArray`, `asSortedCollection(:)`,
  `asDictionary`, `rehash`, `with:with:with:with:`; on the values also `occurrencesOf:`,
  `anyOne`, `sorted`, `sorted:` (a sequence of the species: `'hello' sorted` is `'ehllo'`).
  `SequenceableCollection` and `ValueSequence`: ANSI's `at:ifAbsent:`, `after:`, `before:`,
  `findFirst:`, `findLast:`, `from:to:do:`, `from:to:keysAndValuesDo:`, `indexOf:ifAbsent:`,
  `indexOfSubCollection:startingAt:(ifAbsent:)`, `copyReplaceAll:with:`,
  `copyReplaceFrom:to:with:`, `copyReplaceFrom:to:withObject:`, `copyReplacing:withObject:`,
  `copyWithout:`, `reverse`, `with:do:`, and Pharo's `withIndexDo:`, `withIndexCollect:`,
  `collectWithIndex:`, `pairsDo:`, `first:`, `last:`, `allButFirst:`, `allButLast:`, `copyUpTo:`,
  `copyAfter:`, `copyUpToLast:`, `copyAfterLast:`, `copyReplacing:with:`; on `Array` and
  `OrderedCollection` `atAll:put:`, `atAllPut:`, `replaceFrom:to:with:`,
  `replaceFrom:to:withObject:`. `OrderedCollection`: `add:after:`, `add:afterIndex:`,
  `add:before:`, `addAll:after:`, `addAll:afterIndex:`, `addAll:before:`, `addAll:beforeIndex:`,
  `addAllFirst:`, `addAllLast:` (each insertion moves the elements after it once),
  `removeAtIndex:`, `removeFirst:`, `removeLast:`. `Dictionary`: `keyAtValue:`, `removeAllKeys:`,
  `removeAllKeys:ifAbsent:`, `at:ifPresent:ifAbsent:`, `keysSortedSafely`, `keysAndValuesRemove:`,
  `newFrom:`; a dictionary's `flatCollect:`, `groupedBy:` and `union:` work on its values and
  answer Arrays, while `intersection:` and `difference:` filter its entries by their values and
  answer dictionaries, as `select:` and `reject:` do (`WeakIdentityKeyDictionary`'s too).
  `String`: `between:and:`, `max:`, `min:`, `subStrings:`, `subStrings`, `lines`,
  `tokensBasedOn:`, `trimBoth`, `trimSeparators`, `includesSubstring:caseSensitive:`,
  `startsWith:`, `format:` (`{1}`, `{name}`), `join:`, `capitalized`, `match:` (`*` and `#`,
  ignoring case), `padLeftTo:`, `writeStream`; `String class >> lf`, `crlf`, `with:with:` to
  `with:with:with:with:`, `new:withAll:` (also `Array`'s), `streamContents:`; `ByteArray class >>
  with:` to `with:with:with:with:`. Streams: `Stream >> nextLine`, `nextMatchFor:`, `skipTo:`,
  `upToAll:`; `PositionableStream >> close`; `WriteStream >> flush`, `lf`, `space:`, `tab:` (and
  `StringBuilder`'s); `WriteStream class >> with:` and `ReadWriteStream class >> with:` (writing
  after the sequence's elements); `TranscriptStream >> endEntry`. ASCII case and separators until
  M10 (D168).
- **Text write streams over strings answer a `StringBuilder`** (D174 (6); slice WS-L1c):
  `WriteStream on: String new`, `WriteStream with: 'abc'` (seeded), `String new writeStream` and
  `String class >> streamContents:` give a builder, whose `contents` is the finished `String`;
  `WriteStream on:` a builder answers it emptied. `ReadWriteStream on:` and `with:` a `String`
  answer a `TextReadWriteStream`, an owned stream over the characters that reads back as Pharo's
  does (the seed kept, `reset` reading from the start, `contents`, `upTo:` and `upToEnd` Strings),
  and refuse a `StringBuilder`, which does not read back, with `InvalidArgument`.
- Compatibility rows 42 to 49 (the audit's P3 to P10); rows 10 and 12 now `kernel`.
- `docs/library-audit.md`, round L's audit (slice WS-L0; D168): the corpus against the public ANSI
  draft's protocols, selector by selector — 522 entries of 93 protocols, 291 present, 20 different
  and 211 missing —, and against 245 everyday selectors of Pharo 12 and VisualWorks 7.x — 97
  present, 5 different, 143 missing —; the defects met on the way (among them a non-resumable
  `ZeroDivide`, `//` and `rem:` by a float zero raising a plain `Error`, and
  `WriteStream on: StringBuilder new` failing); the exact scope of slices L1 (in two parts, L1a
  then L1c), L1b, L3, L4, L5 and L6; eight decisions for the administrator before L1, each with a
  recommendation; ten proposed compatibility rows.
- `docs/size-sensitivity-audit.md`, the size-sensitivity audit (slice WS-K70), after WS-K69's
  failure at exactly 654 classes: every hashed table, hard limit, size-driven threshold, order and
  seed read for how the corpus's size and layout change what runs. Twenty-one findings, among them
  the read set's dedup filter that exhausts a family member re-reading two colliding locations
  (F1, the subject of slice WS-K71), the test runner's leftovers failing later tests (F19),
  today's suite already overflowing the JIT's 64 MiB code budget once, quadratic global walks,
  Symbol interning and run-time class loading, and the Tonel parser quadratic in a class file's
  size. Also the headroom of every limit and table at Pharo size (10 000 classes, 150 000
  methods) and at application size (30 000 classes, 300 000 methods); the forcing tests and runs
  (`manytalk build --salt 348` brings WS-K69's deadlock back before its fix); proposed fix
  slices. `tools/size_sweep.py` builds and runs the sweep's images.
- **The JIT column on main** (slice WS-P15; D164 (8), D171, D172), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "The JIT column on main (`3c1bf8b0`)": main's
  JIT-on arm, the binary's default, at both code layouts over every command 0.8.0's baseline read
  in two arms, beside 0.8.0's JIT off and JIT on, per iteration where the bench sizes its bodies.
  Not a baseline. The three checks on the JIT-on arm: G.5 9.15× against 8× (0.8.0's JIT on 7.20×),
  Q.2 8.60× against 7×, D38's row 3.43× against 2.5×; 32 of 720 times and rates above 1.05 at both
  layouts, among them J3b3's two inside-attempt rows, WS-K71's exact index. The rows read once in
  0.8.0 that a change since could move were read again. Measured on the night of 2026-12-08 under
  D55's quiet rule.

### Changed

- **The specification admits scaled decimals to the baseline numeric domain** (§1.8.4, a compatible
  revision under §1.8.3, made on 2026-12-08; D175): integers, fractions and floating-point values
  keep their equality, hashes and order, and a scaled decimal compares with each of them by its
  exact value, its scale, from 0 to an implementation-defined bound of at least 1000 (ManyTalk's is
  1000), belonging to the representation, so that a number has one scaled-decimal representation for
  each scale. Three conformance rows, F-34.3-231 to F-34.3-233: equality whatever the scale, equal
  numbers of all four kinds hashing alike, and the total order across kinds.
- **The parallel executor's quantum is longer in steps under the JIT, and about the same in time for
  code the JIT speeds up** (ADR-036 B.3 as amended, ADR-018 G.4, ADR-011 A.2, ADR-020 E.3; slices
  WS-J6 and WS-J6b). While a session's JIT is on, the quantum is 8 times the scheduler's 1 024
  steps. Inside a transaction's attempt it runs as 8 parts of 1 024 steps (slice WS-J6b), so that a
  transaction's members still check for a doomed transaction, and for their turn, every 1 024 steps,
  while they pass through the scheduler only every 8 192 (WS-J6 had kept 1 024 there); a member
  waiting outside its attempt, which may begin a new one, runs those parts too. The reference
  executor, `--jit off` and Level 0 keep 1 024. The number of steps a process runs on its worker
  before it returns to the scheduler's loop (timers, a host's deadline) is unchanged. Compiled code
  counts the interpreter's steps but runs about ten times as many a µs (about 18 on x86-64), so a
  quantum of 1 024 steps lasted a tenth of an interpreted one. A `parallelCollect:` invocation of
  10 µs then passed through the scheduler 13 times with the JIT against once without, on shared
  queues and locks whose cost grows with the workers. That was 0.8.0's known limit: G.5's 10 µs
  bodies read 7.20× with the JIT against 10.19× without. Now such an invocation passes through the
  scheduler as often in both arms. The same time holds only for code the JIT speeds up about 8 times
  or more: under `--jit on`, code that runs interpreted (a method not yet compiled, or refused), is
  bound by calls into the runtime, or runs compiled inside an attempt (2 to 3 times faster there)
  gets a quantum up to 8 times longer in time: at worst about 58–75 µs against 7.3 µs for
  interpreted code outside an attempt, and longer for interpreted code inside one, whose steps cost
  more. Other processes are still served (§27.2 promises eventual service only), and the time until
  a collection or a cancellation reaches a running process is unchanged. The steps a process counts,
  its answers and every step budget below the quantum are unchanged. Measured: G.5's 10 µs bodies at
  15 workers with the JIT on read 10.06× and 9.92× on the release machine (two layouts; 0.8.0's code
  7.39× and 7.14×) and 10.56× on the administrator's Windows machine (6.10×); with the JIT off
  nothing moved. With WS-J6b, G.5's operation inside a transaction (window 16) ran in 0.69 to 0.92
  of WS-J6's time per iteration at 1 and 8 workers, every other row with the JIT on within 1.05
  (RESULTS.md). The fixed cost of an entry into compiled code and of a call back into the runtime
  (about 0.1 µs a callback) is unchanged; ADR-036's notes of the slice name its three remaining
  levers.

- **`ZeroDivide` is resumable** (slice WS-L1a), as ANSI's `<ZeroDivide>` and Pharo's: a handler
  may `resume:` the division with a value. Level 0 is unchanged: a signal ends a speculative
  attempt whatever `isResumable` answers (§25.4), and the handler runs outside it.
- **`Exception >> description` answers the signaller's text** (slice WS-L1a), read from the
  field, else the class's name; `ZeroDivide`, `KeyNotFound`, `SubscriptOutOfBounds` and
  `MessageNotUnderstood` answer their own text only when the signaller gave none. An HTTP
  500's body stays the error's class name, never its text, which may tell internal detail.
- **`RuntimeDiagnostics seed` answers a LargeInteger for a `--seed` of 2^62 or more** (slice
  WS-L1a; `schedulerSeed`), where it failed, and with it the seeding of every test.

- **`Dictionary >> collect:` answers a dictionary with the same keys** (D174 (5); slice WS-L1c), as
  ANSI's and Pharo's; it answered an `OrderedCollection` of the results, which `values collect:`
  answers now.
- **`String >> ,` costs a constant number of steps, `ByteArray >> ,` 16 a byte** (slice WS-K68 in
  WS-L1c). Two strings join through the builder's primitives: 64 interpreter steps for 100 000
  and 3 characters, where `ValueSequence >> ,` took 10 540 147 (105.4 a character, through an
  `OrderedCollection` and a second builder). Two byte arrays join through a `ByteBuffer` of the
  joint size: 1 600 144 steps for 100 003 bytes (16.0 a byte), where they took 11 840 192
  (118.4); a constant cost waits for TESSERA's ByteBuffer copy primitives. An empty side answers
  the other (a `String` for a `Symbol`). Step counts of the interpreter's statistics build, not
  timed.
- **`SharedDictionary >> collect:` answers an owned dictionary with the same keys** (slice WS-L1c),
  as `Dictionary >> collect:` does; it answered an `OrderedCollection` of the results.
- **A project's extension of a kernel collection named like one of L1c's selectors is now an
  override** (slice WS-L1c): `sum`, `max`, `detectMax:`, `ifEmpty:`, `ifNotEmpty:`,
  `copyReplaceAll:with:`, `join:`, `format:`, `lines` and the rest of the audit's L1c table are
  the kernel's, so `save_method` refuses an extension of that name, which the converting skill
  once suggested writing, as it refuses every override of a kernel method: delete it and use the
  kernel's.
- `docs/compatibility-plan.md`: row 19 names `SortedCollection`, `asSortedCollection` and
  `asSortedCollection:` the kernel's since slice WS-L1c (D168), in-place `sort:` staying the
  parcel's; rows 1 and 14 follow slice WS-L1c; the plan links the library audit.
- `copy`, `shallowCopy` and `deepCopy` state when a copy is consistent (the administrator,
  2026-12-08): the caller's own objects cannot change while they are copied, but a region-0 or
  shared region's object is read slot by slot, so outside a transaction `shallowCopy` alone may mix
  two states (a collection's count from one, its elements from another), and inside `Transaction
  atomic:` it is one consistent view — where `copy` and `deepCopy` make such an object's copy since
  slice WS-K72 (the next entry). Since slice WS-K75 (D180) `deepCopy` copies every object of a
  region it reaches, the whole graph read in one moment, and the comments of `deepCopy` and `copy`
  state that rule.
- **`copy` and `deepCopy` of a shared object are consistent** (slice WS-K72; the administrator's
  decision D178). A region-0 or shared region's object, which another execution may write, is copied
  inside `Transaction atomic:` (`IdentityObject >> atomicCopy`): its slots and the array its
  `postCopy` copies are one state, a commit between two of the reads runs the copy again, and inside
  the caller's transaction the copy is part of it. Before, a copy made outside a transaction could
  take a collection's count or indices from one commit and its array from another. The test is the
  new primitive `objectIsShared` (`Object >> basicIsShared`, a basic method not to be overridden;
  transactional), a header load and the shared tags' filter: the caller's own and the read-only
  objects keep the path without a transaction, one primitive send more per `copy`, and the
  collections' `postCopy` copies their array with `shallowCopy`, an `Array`'s copy, one send instead
  of three. A copy of an owned `OrderedCollection` of 3 or `Set` of 10 takes 13 interpreter steps
  where it took 16, `#(1 2 3) copy` 10 where it took 7 (step counts, not timed). The slice made a
  shared receiver's `deepCopy` from that snapshot, only the receiver read in the transaction; slice
  WS-K75 (D180, the next entry) replaced that with one transaction for the whole graph and removed
  the snapshot path (`SnapshotCopies`, `deepCopyOfSnapshot`). Only the protocol objects and the
  `Kernel-Shared` facilities opt out, each defining `deepCopiesBySnapshot` to answer false. The deep
  copy used to keep the original's array, so a later commit to the original showed through it. For a
  shared receiver a copy now behaves as a transaction does: a copy of a collection that others keep
  committing to may retry without bound (no serial mode), an exception `shallowCopy` or `postCopy`
  lets escape arrives reconstructed and not resumable (or as a `TransactionFailure` when its class
  declares no escape schema), a `Notification` or `Warning` stays inside the copy's transaction, a
  `postCopy` may run more than once and must change only the copy (an effect there fails with
  `TransactionEffectError`), and in a runtime without the transaction hooks a region-0 object's copy
  fails. The `Kernel-Shared` facilities copy as their class comments say: `SharedDictionary copy`
  answers a `Dictionary` snapshot of its entries, where it answered a second facade over the same
  storage; `SharedQueue`, `AtomicSharedQueue`, `SharedCache`, `WriteOnce`, `SharedReference`,
  `SharedStorage`, `SharedStorageControl` and `SharedRegion` refuse `copy` (`shouldNotImplement`;
  compatibility row 51); `deepCopy` answers each as itself.
- **`deepCopy` copies what it may read, into the caller's region, in one moment** (slice WS-K75;
  the administrator's decision D180, which amends D174 (3)). Reading suffices: every object of a
  region the walk reaches is copied once, keeping sharing and cycles — the caller's own, what a
  read-only lease lends it, region 0's and the shared regions' objects, which it answered as
  themselves — into the caller's allocation domain, `allocateDuring:` included. Answered as
  themselves, never read: values, read-only objects, runtime-protected storage (classes, methods,
  contexts, processes, futures, task scopes), the protocol objects and the `Kernel-Shared`
  facilities, and now the system's facilities `Smalltalk`, `Transcript` and `Processor` and the
  variables whose identity is their meaning, `DynamicBinding` and `ProcessLocal` (the cell of every
  class-side `local` variable: `Exception`'s tags, `Random`'s default), whose classes opt out as
  the others do (`deepCopiesBySnapshot`). An object the caller may not read fails the copy as its
  read fails: `OwnershipError` (an object a lease covers only in part, a returned lease),
  `AccessSuspended` for an owner whose object is lent; until now the copy answered such an object
  as itself. The copy is one moment's state: the walk (the new `DeepCopies`, an
  `IdentityDictionary`) runs outside any transaction while it reads only what no other execution
  writes, and when it is about to read an object another execution may write it starts again from
  the receiver inside one `Transaction atomic:`; inside the caller's transaction, and while
  `allocateDuring:` selects a shared region, it runs in one from the start. So a deep copy of an
  owned `Array` holding two shared collections sees an invariant between them kept, where it
  shared them. Such a deep copy behaves as a transaction does: it retries without bound, an
  exception escaping it arrives reconstructed and not resumable (as a `TransactionFailure` when its
  class declares no escape schema, so an application's `Error` caught around the deep copy of an
  owned graph changes class once the graph reaches a shared object), a `Notification` or `Warning`
  stays inside, and a class's own `deepCopyInto:` runs inside the transaction, where I/O, actor
  requests and futures are refused (`TransactionEffectError`). A limit:
  `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]` raises `BoundaryViolation`, the walk's
  map and a shallow copy in the shared region holding the caller's objects. `deepCopy` runs no
  `postCopy` (it never did for an owned object); the snapshot path of slice WS-K72 is gone, and
  the primitive `objectIsOwned` (`Object >> isOwnedByCaller`, slices WS-L1a and WS-K73, never
  released) is replaced in its row by `objectIsInRegion` (`Object >> basicIsInRegion`), a header
  read: whether the object's tag names a region's subdivision. `OwnedByCallerTest` became
  `DeepCopyContextTest`. For a class extension of the walk (`walk:`, `afterWalk`,
  `defersCopyOf:`), every slot, member and dictionary entry a copy holds is asked of the map — the
  hashed collections, the weak ones and `Bag` included —, so a deferred referent keeps its place,
  recorded as `{ copy. role. referent. extra }`; `DeepCopyDeferringFixture` tests the hook. A
  rebuilt collection's subclass now has its own named slots deep-copied, which a `Set` or
  `Dictionary` subclass's deep copy left aliased to the original's objects, and `Bag` has a
  `deepCopyInto:` of its own that rebuilds it from its elements' copies and counts, in a
  dictionary of its counts' class.
- `docs/architecture.md` is restructured for reading (slice WS-DOCA): each part opens with what it
  covers and its design records, and long paragraphs became subsections, tables and lists (187
  headings instead of 11, none over 120 words). Measured readings, superseded states and design
  history moved out, pointing to `RESULTS.md` and the ADRs. Three statements were corrected
  against the code: no `TxPolicy` trait exists (only `Quiescer` and `Roots`), the 0.8 baseline is
  the current one, and class-level changes are checked (ADR-035).
- **Global lookups, the tools' walks of the globals and the class list stay linear at size**
  (slice WS-K76; the size audit's F7 and F17, and F16's walk; ADR-021's notes of the slice).
  - *The globals table.* Its keys have always been sorted by name. The interpreter's lookups are
    now binary searches where they scanned the table: `Smalltalk at:`, `includesKey:`,
    `bindingAt:`, `classNamed:` and `Interpreter::global`. `at:ifAbsent:` makes one search where
    it made two. The live compiler's lookups still scan (the audit's new F21). Each key is the
    interned Symbol of its name. `Smalltalk at:put:` binds a completed Symbol made by
    `Symbol basicNew:` as the interned Symbol it is `==` to, and refuses an uncompleted, mutable
    one with `Error`, before any effect. 0.8.0 bound either as a key of its own, which a lookup
    by the interned Symbol did not find. A lookup by such a completed copy now finds the global
    of its spelling.
  - *The bound classes.* `Smalltalk boundClasses` (the primitive `globalBoundClasses`) answers
    the classes bound to their own names in one pass. The package manager's selector index,
    `classesInPackage:`, the package census and the browser's Find class read it. They walked
    `Smalltalk keys` with a lookup per key, which was quadratic in the globals.
  - *The class list.* `Smalltalk allClasses` answers the runtime's list of the linked classes
    sorted by name (`linkedClassesByName`), kept per code-modification epoch, where it sorted
    every class at each call. `classNamed:` of a name no global binds searches that list
    (`linkedClassNamed:`, also behind the tool session's class lookups) where it walked every
    class.
  - *Answers.* They are unchanged; `SystemDictionaryTest` holds them to the walks they replace,
    inside a transaction too and after each kind of code change.
  - *Measured.* The sweep's probes, untimed, release builds, while other slices were building;
    `docs/size-sensitivity-audit.md` section 7 has them at three sizes. At application size
    (`c30000m10`), before → after: `allClasses` 2.4 s → 1 ms; `classNamed:` of an absent name
    149 → 0 ms; 1 000 absent globals 111 → 0 ms; the walk of `Smalltalk keys` 3.4 s → 25 ms;
    `sendersOf:` 37 → 2.9 s; `implementorsOf:`'s first query, the index's build, 8.4 → 5.9 s,
    now linear in the methods.
  - *Left for the next release.* The selector index kept from the change notifications, so that
    a walk that meets an edit no longer ends inexact (F16's second half).

### Fixed

- **What the release gate found on the candidate** (0.8.1's gate, 2026-12-09):
  - an invalid family member re-executes only after its owner has passed `#childInvalidated`: woken
    before it, the member could run ahead on another worker of the parallel executor
    (F-34.3-058's witness failed in 1 of 15 soaks over seeds 1..1000 on 0.8.0's tree, in 14 of 20
    on the candidate's, where the new library code had widened the window; 0 of 20 now);
  - a test's default `Random` is made at the test's first use of it, from the run's seed, rather
    than stored before every test: that store moved restricted Level 0's schedules from the
    reference executor's (seven family tests' traces in the stage-7 differential check);
  - the release gate's fixed-heap determinism legs size the heap in KiB, the image and 3 MiB (at
    22M, the image rounded up to a MiB, no collection fell), and its aligned comparison of the
    suite leaves out `RandomTest`'s entropy test, whose allocation differs from run to run;
  - `docs/architecture.md` names `RESULTS.md` as a path, since the archive ships no `crates/`;
  - on the fixed candidate, two tests: `TransactionTest`'s code-change tests wait for the change
    notifier's turns of their installs (one left running ended inside a later traced test, where
    restricted Level 0 and the reference executor timed it differently), and `manytalk test`'s
    probe of a turn's Task also ends once the turn has ended (under load the Task could end
    before the probe looked, and the probe waited to its time limit).
- **`manytalk test` keeps what one test leaves running from the next, and sizes its limits to the
  image** (slice WS-K77; the size-sensitivity audit's F19 and F10). After every seed the runner
  cancels the test's process, if it did not settle, and every live child the test began and every
  child those began, however many of the creators in between settled (each child record now carries
  an origin, the process whose work it is part of, copied from its creator, or from its operation
  for a parallel collection's invocation: 8 bytes), now also those of a test that settled — never
  an actor's turn nor what a turn began (D40); what still lives after the grace — a process that
  ignores its cancellation, or a failing test's active actor turn (at application size a timed-out
  `sendersOf:` left `PackageManager`'s walk running, which failed 11 later tests) — ends with the
  session: the next tests run in a session opened afresh from the image, which a normal run never
  needs. The test's message, its results entry (`leftovers`) and the summary (`fresh sessions: …`)
  name what lived. A later test that ends at its time limit, a deadlock or the step budget's cap of
  every step while a passing test's active turn lives (reported, never cancelled: D40), or whose
  failure names such a process, is a knock-on, run once more in a fresh session, both runs reported
  (`knock-ons: …`, `knock_on_of`); an assertion's failure, or an error naming none, counts as it is.
  The step budget counts the test's own processes and those begun after it, never an earlier one's
  (`MANYTALK_TEST_STEP_BUDGET` sets a smaller one, a test knob). The step budget, the parallel
  executor's 10 s and the grace grow in proportion to the image (its methods over 12 000 or classes
  over 1 000, at least 1; not an explicit `--timeout`): today's image keeps its limits, and a scaled
  run states its scale and lists the tests that passed only within it (`slow at size: …`,
  `slow_at_size`). At application size (`c30000m10`, the limits ×30.7) the suite ends with 1 error
  with the JIT off and 1 with it on, where main's runner on the same image ends with 74 (the audit's
  run: 80 and 61), and no failure names another test's process (28 there): of the 47 tests that
  failed alone one still fails, `McpEndpointTest>>testTheSeamHasNoSecondPath`, whose nine
  `sendersOf:` walks outlast even the scaled 307 s; 37 and 44 tests are listed slow at size, the
  slowest at 174 s. The run takes longer, as the tests it ended at 10 s now complete (1 807 s
  against 1 109 s, JIT off).
- `Float >> integerPart` answers a `Float` (`-2.5 integerPart` is `-2.0`), as ANSI, Pharo and
  VisualWorks; it answered an `Integer` (slice WS-L1a).
- `//`, `\\`, `quo:` and `rem:` signal `ZeroDivide` for a float zero divisor, as for an integer
  zero; they raised a plain `Error` (`cannot truncate Infinity`) (slice WS-L1a).
- `Dictionary >> addAll:` and `Dictionary class >> withAll:` take a dictionary, storing its keys
  and values (ANSI); they failed, adding the values as Associations (slice WS-L1c).
- `String >> asNumber` reads every numeric literal through `Number class >> readFrom:`
  (`'3.14' asNumber` is `3.14`, `'16rFF' asNumber` 255); it read an Integer's digits only and
  answered 3 (slice WS-L1c); `'1.50s2' asNumber` is the `ScaledDecimal` `1.50s2`.
- `WriteStream on: StringBuilder new`, `WriteStream on: String new` and
  `ReadWriteStream on: String new` failed once written to; the first two answer a builder now
  (D174 (6)), the third a `TextReadWriteStream` (slice WS-L1c).
- **Level 0's predictor places every candidate method** (slice WS-K69; ADR-022 H.2, ADR-028
  J.4, ADR-029 K row 6's replacement rule). A method record's two-way set is chosen by a hash of
  the class index and the selector, and a method whose set held two other methods' lessons got no
  record and was never a candidate on that worker. Candidacy therefore depended on the size of
  the class table, a metaclass's index being the class count plus its class's. With 654 classes
  `Level0Fixture class >> slowPure:` shared its set with two lessons the `Conformance-LevelZero`
  harness teaches, so its chain never opened. Seven scripted tests under `--level0=broad` (five
  under the parallel executor) then waited forever for `#level0Validated` or
  `#level0Published`. Such a wait is possible only in a schedule script. Programs ran the send
  inline and answered the same, but lost the speculation. A full set now gives a method that may
  be a candidate the way of a record no send has used since the set's last eviction, else of the
  record that keeps least that nothing else keeps: a lasting suppression first, then the shorter
  countdown, then the shorter zero-overlap run. The evicted record's lesson goes to the workers'
  shared table for its method's next placement, its zero-overlap run included, in three new bits
  of the table's word. So three methods whose sends meet in one set still reach their
  suppression, each after at most 44 zero-overlap attempts on a worker. A method that may never
  be a candidate, a method whose shared lesson lasts and a worker that only observes an outcome
  take a free way only. A countdown checks that its record is still its method's, and ends its
  entry's candidacy when the record lasts. A record gone since the classification is placed
  afresh at the candidacy, from the entry's byte rather than a second walk of the bytecodes. The
  measuring build `level0-stats` counts the evictions in a last column, `evictions`. The
  `level0-bound` census's case (a), a candidate method classified without a record, no longer
  occurs; it reports 0, and `tools/level0_bound.py` no longer counts case (b) as lost.
- **`deepCopy` copied a structured child's own objects** (slice WS-K73; D174 (3); replaced before
  release by slice WS-K75, D180, in "Changed"). A `TaskScope` fork, a parallel collection's
  callback and a member of a transaction's family allocate into their invoker's region (§4.3), so
  `deepCopy`'s test of the caller's ownership answered their own new objects, and what they
  borrowed exclusively, as themselves: `TestRunner isolated`, which runs each test as such a fork,
  failed 7 of `DeepCopyTest`'s 9 cases (as the MCP tool `run_tests` reported) while `manytalk
  test` passed them. The slice asked what the caller held as its own instead; slice WS-K75 copies
  what the caller may read, and `DeepCopyContextTest` checks each kind of execution and runs
  `DeepCopyTest` under the isolated runner.
- A transaction's read set holds each location once (slices WS-K71, WS-K74; WS-K70's finding F1;
  ADR-019 D.3, ADR-020 F.6). Its 64-way dedup filter alone let two locations of one way, re-read
  in turn, take an entry at every read — cells 1 and 65 of one `SharedStorage` always, two
  one-cell storages by hash luck —, so a parallel child inside `Transaction atomic:` that re-read
  them 2^20 times ended with `#applicationExhaustion` (`ResourceExhausted`), and an outer
  attempt's set, memory and validation grew by every read (a scan of 100 cells 1 000 times kept
  72 028 entries).
  The filter now fronts an exact index; the key mixes the unit in before the product, the orec
  stripes keep theirs. Up to 8 entries recorded into a way another entry holds are listed beside
  the filter (WS-K74; ADR-019's amendment), and the index is built only at the ninth, so a set
  whose locations collide in a way by chance — a third of 8-location sets — builds none: untimed,
  8 such locations read twice take 11 181 of the program's instructions in the read path, against
  11 075 before WS-K71 and 12 332 with its index at the first collision, 16 locations 22 272
  against 22 101 and 24 525; the filter's common paths make no call, a re-read it answers costs
  667 instructions (681 before WS-K71). Timed (`RESULTS.md`, WS-K71's hold): transactions whose
  locations keep to distinct filter ways, as neighbouring cells do, unchanged; an access over
  1 000 distinct locations about 6–8 ns more with WS-K71's index, whose first access WS-K74 probes
  once (untimed, 7 % fewer instructions than WS-K71's).
- **The Tonel reader counts a class file's method lines in one pass** (slice WS-K78; the size
  audit's finding F18). Each method's line was counted from the start of its file, so a class
  file of n methods took n passes, quadratic in the class's size: with one class of 20 000 methods
  added the corpus built in 9.52 s instead of 0.57 s, and a class of 100 000 did not build in
  minutes. `mt_syntax::LineCursor` carries the count from one offset to the next, and
  `parse_methods` keeps one per file; `Span::line_column` answers through it, its positions
  unchanged. `mt_syntax::line_columns` answers several offsets in one pass whatever their order:
  the boundary warnings of `build` and `lint` and of the `compilerWarnings` primitive take their
  positions through it, where each warning counted from its method's or doit's start. The
  in-image compiler mirrors it: `Scanner class >> linesAndColumnsOf:in:` counts the positions of
  `tokensOf:` (each token counted from the start before) and of `BoundaryWarning class >>
  textsOf:in:`, which `MethodCompiler class >> warningsFor:in:` (the browser's save) and the
  `Recompiler` use. Every corpus method's line and the positions of 4 744 errors planted near
  each file's end are as before (9 996 methods compared), and the images built before and after
  are byte for byte the same. With one class of 10 000 or 20 000 methods added the corpus builds
  in 0.4 to 0.6 s (3 s and 10 to 13 s before, side by side on a shared machine), with 200 000 in
  1.2 s. A forcing test bounds the line counting of a 2 000-method class's parse by one pass over
  its file; counted from the start for each method it scans the file 992 times.
- The undo log of a transaction's owned writes keeps each unit once per segment (slice WS-K71;
  WS-K70's finding F2; ADR-019 C.2): two units of one filter way, written in turn, logged an entry
  at every write, so the log and its rollback grew by every write. The same exact index backs its
  filter, behind the same spill of 8 entries (WS-K74): untimed, colliding writes cost fewer of the
  program's instructions than before WS-K71, neighbouring ones what they cost with it.

### Known limits

- **The §34.4 checks bind with the JIT off, D38's at 2.5× for the 0.8 series** (D172, still in
  force; D181): the JIT-on readings stand beside them as data; a later release is back at 5×
  unless decided again.
- **A parallel callback costs more with the JIT** (ADR-036 E.6; D172, still in force): about
  0.1 µs more an invocation, 1.2 to 1.3 times the JIT off's; the entry into compiled code and
  the exit, each invocation or element, are unchanged by WS-J6.
- **The JIT's longer quantum** (WS-J6): under `--jit on`, code that runs interpreted, is bound by
  calls into the runtime, or runs compiled inside an attempt gets a quantum up to 8 times longer
  in time (about 58–75 µs against 7.3 µs outside an attempt).
- **A deep copy into a shared region** (WS-K75): `aSharedRegion allocateDuring: [ anOwnedGraph
  deepCopy ]` raises `BoundaryViolation`, the walk's map and a shallow copy in the shared region
  holding the caller's objects.
- **A copy that reads a shared object behaves as a transaction** (WS-K72, WS-K75): it may retry
  without bound (no serial mode); an exception escaping it arrives reconstructed and not
  resumable (a `TransactionFailure` when its class declares no escape schema); a `Notification`
  or `Warning` stays inside; a `postCopy` may run more than once, and a `deepCopyInto:` runs where
  I/O, actor requests and futures are refused.
- **The selector index is not kept from change notifications** (WS-K76, deferred to the next
  release): a walk that meets an edit ends inexact (the size audit's F16, second half); the live
  compiler's global lookups still scan (F21).
- **The §34.4 baseline is 0.8.0's** (D182): `RESULTS.md`'s baseline was measured on 0.8.0's
  candidate; for 0.8.1 the release gate's step 5 reran the three checks — G.5, Q.2 and D38's row,
  with the JIT off (D172) — on 0.8.1's tree, the rest of the baseline (the cost categories) not
  measured again. The next release outside the 0.8 series measures the whole baseline again.
- **The size audit's other findings** (D179): after 0.8.1 the JIT's code budget (F9: today's
  suite overflows the 64 MiB region once), loading code at run time (F20) and Level 0's tables
  (F3 to F5); at the 0.9 boundary Symbol interning (F8) and the method cache with hashed method
  dictionaries (F6), both changing the image format.
- **Rebinding a global the runtime looks up by name stops the VM** (found by WS-K76's review, as
  in 0.8.0): `Smalltalk at: #TransactionEffectError put: 3`, or at another class the runtime
  raises or creates by its global name, ends the next use with a fatal error naming the class as
  missing.
- 0.8.0's limits that still hold, as they were: what the JIT leaves to the interpreter, the rows
  the JIT reads slower, what the JIT's gates leave, and the method cache. 0.8.0's limits on G.5's
  JIT-on reading (WS-J6) and on Level 0's predictor following the image's layout (WS-K69) are
  lifted.

## [0.8.0] - 2026-12-07

ManyTalk 0.8, the JIT's release (ADR-036; the administrator's decisions D163, D164 and D167): a
baseline JIT compiles each method and block, at its first activation, into arm64 code on macOS and
x86-64 code on Windows, onto the interpreter's own frames — its sends and returns through inline
caches, its blocks, and code inside a transaction's attempt —, the answers, exceptions and step
counts the interpreter's. **It is on by default under the parallel executor** (`--parallel`,
`--workers N`; D164 (2)), and `--jit off` is the opt-out. Every session command's default executor
is still the reference executor, which never compiles: a plain `manytalk run`, `test`, `serve` or
`mcp` stays interpreted, and so does the Claude Code plugin's server. The interpreter itself takes
about 0.70 of its time on `Plain`'s loop, and the problems 0.7.0's known limits named in the MCP
commands are fixed. The language, Level 0's two forms (which run interpreted) and the collector are
0.7's. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and
runtime layout 10 as in 0.7. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the
archives `manytalk-0.8.0-macos-arm64.tar.gz` and `manytalk-0.8.0-windows-x86_64.zip`, which replace
0.7.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Added

- **The JIT** (ADR-036; slices WS-J1a to WS-J3b3). `run`, `test`, `serve`, `mcp` and `verify
  --fixpoint` take `--jit on|off` (and `MANYTALK_JIT`). A session with the JIT runs each method and
  block, at its first activation, as machine code compiled from its bytecodes by templates on the
  interpreter's own frame records and value stack: temporaries and instance variables through
  ADR-002's check inline, literals and sealed globals, the special selectors' SmallInteger and
  identity cases, jumps with their polls, closures' creation and the outer temporaries' stores. A
  send tries its worker's inline cache and enters the callee's code, a miss going through the
  interpreter's own send; a return goes on in its caller's code. Inside a transaction's attempt a
  method runs code compiled for the attempt (D.3), which compares the code-modification epoch at its
  sends, backward jumps and sealed global reads and makes an owned store inline into an object the
  attempt allocated, through the interpreter's store with its undo entry otherwise. `thisContext`, a
  non-local return and the global stores stay the interpreter's, and every exit leaves an
  interpreter frame at its `pc`, the interpreter going on there. The code lives in one region per
  process shared by the workers, compiled once; a full region (`MANYTALK_JIT_CODE_BUDGET`, 64M by
  default) is flushed whole in a world stop. On macOS on arm64 the region is a `MAP_JIT` mapping,
  W^X per thread; on Windows on x86-64 one section mapped writable for the compiler and executable
  for the workers, with unwind data registered, refused with a notice under Arbitrary Code Guard.
  Elsewhere the session runs interpreted. With the JIT on, one worker, on the release machine
  `Plain`'s loop takes about 0.29 of its interpreted time, `send` 0.08, json 0.40 and the compiler
  0.50, and inside one attempt `Plain` 0.31 and the compiler 0.53; on the administrator's Windows
  machine, at its two layouts, `loop` 0.049 and 0.052, `send` 0.067 and 0.069, `Plain` 0.30, json
  0.40, the compiler 0.52 and `Float` 0.768 and 0.825 (the JIT-off build at the first layout reading
  slower, a layout's swing that row had shown before), and inside one attempt `Plain` 0.33 and 0.32
  and the compiler 0.54 and 0.55, `tx_costs`' attempts of 1 000 operations 0.31 to 0.71 (slice
  WS-W7; `crates/mt-conformance/benches/RESULTS.md`, the J sections).
  `MANYTALK_JIT_STATS` writes the JIT's counts as a command returns; `MANYTALK_JIT_STRESS=exit`, a
  test setting, exits at every entry point. A new crate, `mt-jit`, holds the arm64 and x86-64
  encoders and templates (ADR-007); the process's stacks and frame record are `#[repr(C)]` in every
  build (ADR-003's amendment), the runtime layout's number unchanged.
- **The JIT's correctness runs as gates of `scripts/check.sh`** (ADR-036 B.8, B.11; slices WS-J1c,
  WS-J3b3): the image suite, the stage-6 soak's selection, the Level 0 workloads and E.5's rows —
  five of them inside an attempt — under the JIT, paired outcome by outcome with the reference
  executor's by `tools/level0_diff.py`; the exit stress with the flush and moving collections; the
  verifying binary with the JIT on; each run having compiled and entered code, attempts' code
  among it. `MANYTALK_GC_STRESS` that is no whole number is now reported and ignored.
- **The release gate runs the release as it ships, the JIT on by default** (ADR-036 F; slice
  WS-J5a; `docs/conformance.md`, "The gate with the JIT on"): its parallel runs that state no
  `--jit` run compiled code, four runs keep the parallel interpreter beside them — the stage-6
  soak's selection and the fault-injection soak's, in the fault-injection build, over seeds 1 to
  min(N, 100), the fixpoint and the statement, each at `--jit off` —, and step 3's `jit-default`
  checks that the default compiled where the JIT compiles and that the reference executor and
  `--jit off` did not. The release gate and the stage-5 and stage-6 gates unset the JIT's settings
  at their start.
- **`THIRD-PARTY-NOTICES.txt` in the repository, beside `LICENSE`** (the administrator's decision
  D161; slice WS-K52): both release targets' notice in one file, which `scripts/check.sh` keeps
  equal to what `tools/third_party_notices.py` writes. Each archive still carries its own target's.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them ships):
  where the interpreter's time goes, with the measuring build `interp-stats` (WS-J0A, D163); J0's
  spike of a baseline JIT, which read go by ADR-036 E.6 (WS-J0C; D167); the JIT's guard rows with it
  off and its readings with it on, on both machines (J1a to J3b3, WS-W4 to WS-W6). The design
  records since 0.7.0: ADR-036, the JIT (Accepted, D167), its amendments of ADR-002, -003, -005,
  -007, -011, -015, -019, -020, -022, -024 and -028, and the slices' notes.

### Changed

- **The JIT is on by default under the parallel executor** (ADR-036 F, the administrator's decision
  D164 (2); slice WS-J5a). `--jit` defaults to `on` wherever `--parallel` or `--workers N` runs the
  parallel executor; `--jit off` or `MANYTALK_JIT=off` turns it off. Every session command's default
  executor is still the reference executor, which never compiles: a plain `manytalk run`, `test`,
  `serve` or `mcp` stays interpreted, without an error or a notice, and so does the Claude Code
  plugin's server, which passes no runtime option; `--jit on` beside the reference executor stays a
  usage error. The one notice that the JIT is off is given where the session asked for it (`--jit
  on`, `MANYTALK_JIT=on`) or where a system the JIT is built for refused it; where this build makes
  no JIT (Linux, Windows on arm64) the default runs interpreted without it. **Its memory:** each
  parallel session that does not opt out makes the JIT's code region before anything runs, 64 MiB
  of address space (`MANYTALK_JIT_CODE_BUDGET`) and 4 KiB of trampolines; on macOS the pages are
  committed as code is written, on Windows the region is one section backed by the paging file and
  mapped twice, charged to the commit limit whole when it is made — about 64 MiB of commit charge a
  parallel session beside the heap's. `--jit off` makes no region, nor does a session under either
  Level 0 form, which compiles nothing (`docs/cli.md`, "The JIT").
- **A cheaper interpreter step** (ADR-036 question 7 (b), the administrator's decision D164 (7);
  slice WS-T0): each worker keeps the places of the bytecodes it ran last while no collection has
  moved them, and the decode is inlined into the step. On the release machine `Plain`'s loop takes
  0.70 of its time, the compiler 0.74, json 0.72 and the reference suite's ten heaviest tests 0.73;
  on the administrator's Windows machine `Plain`, the compiler and json 0.83, 0.83 and 0.80; no row
  is slower. The bytecode, the image format and the frame record are unchanged.
- **The ownership test inside an attempt made cheap** (slice WS-J3a; ADR-019 B.8, C.2 and ADR-020
  A.5 amended): an attempt continues in the chunk it left when it is attached again, and the test
  tries the range of its last hit first, so that an attempt's own cost over the same loop outside
  falls from 45 % to 1.6 % on `Plain` and from 37 % to 2.6 % on the compiler.
- **`String >> at:` costs constant time a character in a loop over a String with characters beyond
  ASCII** (slice WS-K54): each worker remembers its last position in the last few such Strings it
  read, where every `at:` decoded from the first byte, a quadratic loop that took 30 % of the
  reference suite's ten heaviest tests.
- **The Claude Code guide says that the plugin's server runs the reference executor, and how to have
  more workers** (the administrator's decision D170; slice WS-CC4): `image_info`'s `executor` and
  `workers` say which runs; the guide's section 5.2 gives an entry of one's own with `--workers N`
  or `--parallel`, which bring the JIT, and the workflow skill teaches Claude the same steps. No
  manifest, option or behaviour of the plugin changed.
- **`docs/web-tools.md` in two parts, with a screenshot of each tab** (slice WS-K57): *Using the
  tools* for the page's user, one section per tab, and *Reference* for developers. The archives
  carry the seven screenshots with `docs/` (about 6 MB).
- **The §34.4 checks' bodies are sized by their duration** (the administrator's decision D171;
  slice WS-J5b; ADR-018 G.5, ADR-020 Q.2, ADR-021 D38). G.5's "1, 10 and 100 µs" bodies were fixed
  iteration counts, G.5's interpreted rate of M4: T0's interpreter ran a "10 µs" body in 5.19 µs
  and the JIT in 0.51 µs, so that the release gate's three checks read 2.55×, 2.00× and 0.34× with
  the JIT (8.80×, 7.28× and 3.55× without it) with nothing regressed. `family_costs` now chooses
  the iterations per body before its timed runs, in the same binary, JIT setting and worker count,
  so that each body takes its nominal duration within ±5 %, and prints L and the body's measured
  duration beside each speed-up; `tools/baseline_check.py` fails a check from 0.8 on whose recorded
  body lies outside its nominal ± 10 %. The ratified criteria stay 8× and 7×; D38's, 5× (D46) as
  D171 left it, is 2.5× for the 0.8 series by D172 (below).
- **The §34.4 checks bind with the JIT off** (the administrator's go/no-go of ADR-036 F, D172;
  slice WS-J5c). The JIT stays on by default. The release gate's three checks measure the runtime's
  parallel machinery and bind with `MANYTALK_JIT=off`, the JIT-on readings recorded beside them. On
  the candidate df19e2d0, 15 workers, the JIT off and on, the bench's `scaling` rows read G.5's
  10 µs bodies outside a transaction at 10.19× and 7.20× (at least 8×) and Q.2's 100 µs bodies
  inside one at 8.66× and 8.31× (at least 7×); D38's 10 µs bodies inside one read 3.02× and 3.27×
  in the cold doits, and 2.93× with the JIT off in the bench row that step 5 reruns. From 0.8 on
  `tools/baseline_check.py` reads each check's first number in the last checks table, the JIT-off
  arm's, the JIT-on arm's in parentheses beside it; its `--with-benches` reruns the bench with
  `MANYTALK_JIT=off` and without the caller's other `MANYTALK_JIT*`, `MANYTALK_GC_STRESS` or
  `MANYTALK_GC_FROZEN_CODE`, and fails on the release machine a bench whose header names another
  arm or none. D38's check is 2.5× for the 0.8 series (known limits below).
- **0.8.0's §34.4 baseline** (slice WS-P14; ADR-021 E; D164 (8)), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s sections "ManyTalk 0.8: the §34.4 baseline (release
  candidate df19e2d0)" and its idle rows': every category in two arms, the JIT on as it ships and
  `MANYTALK_JIT=off`, at both code layouts, beside 0.7.0's; the rows no JIT setting reaches (the
  in-process ones, the reference executor's, Level 0's idle rows) read once. Measured on the night
  of 2026-12-06 under D55's quiet rule, Level 0's idle rows in D150's form. Two bounded looks
  (D75) after its first hold: D38's lower ratio is the check's composition, not a regression, and
  G.5's with the JIT on is each element's entry into compiled code (known limits below).
  `tools/baseline_check.py` passes on it.
- The staged-conformance statement is ManyTalk 0.8's, its scope 0.7's: `StagedConformance current`
  answers the version `'0.8.0'`.
- **The plugin's workflow skill says what a made-up `client` does** (the administrator,
  2026-12-06): `open_workspace` drops an id that is not the session's without an error (`client`
  null, `clientRefused` false, kept as built by D166), so the workspace is a writer of its own and
  is never offered "don't ask again"; a missing grant is diagnosed from the answer's `client`.

### Removed

- Support for 0.7.x: only the current series, 0.8.x, is supported (the administrator's decision
  D45).

### Fixed

- **0.7.0's known limit, the MCP commands' problems** (the administrator's decision D160; slice
  WS-MC5): a method whose source begins with a comment is written to a Tonel file the next start
  reads (since 0.1.0: the writer took the pattern as the source's first words, and the next start
  failed until the file was repaired by hand), the writer refuses to write a file whose new text
  would not read back, and a start that meets an unreadable file names the definition; the browser
  tab of the plugin's `browser` option outlives a rewind and a restart, the image serving the page
  again on the same port under the same token; the guide names all four options for a command-line
  plugin install; `save_method`, `define_class` and `define_package` say `"absent"` in quotes for a
  new target's `base`; a checkpoint's label right after a turn's end closes a unit of its own, and
  `image_info`'s journal lists the last units with their labels; an answer in the browser page
  reaches the model's repeated call.
- **`manytalk test` honours a test class's `isAbstract` and `testSelectors`**, as the MCP tool
  `run_tests` does (slice WS-K64): a class that narrows itself to its own tests no longer runs its
  inherited ones, nor an abstract class's tests in it. The kernel's 2,139 tests are unchanged.
- **A `manytalk mcp` whose input ended no longer waits without end for an idle image that never
  stops** (slice WS-K63): such an image is killed 5 s later as a hung one (the supervisor's new
  limits `stop` and `progress`, `MANYTALK_SUPERVISOR_LIMITS`), the calls queued before the end still
  finishing while each answers within 5 s.
- **On macOS, a read of a network connection shut in both directions answers the bytes still
  buffered**, then end of file, as on Windows (slice WS-K55).
- **On Windows, a release build no longer takes `afterCommit` for a primitive it lacks** (slice
  WS-K61): the primitive table told a placeholder by its function's address, which the linker had
  folded with `afterCommit`'s; dispatch was right, `manytalk inspect` and the release statement test
  were not.
- Tests: nine tests of `CapturePlanTest`, `ActorTest` and `ActorMailboxTest` read their ledger
  baseline once the session-wide counts hold still, instead of depending on what earlier tests left
  running (slices WS-K58, WS-K58b); `manytalk mcp`'s `SIGHUP` test fails at once, saying so, where
  `SIGHUP` is ignored (slice WS-K62); `HttpServerTest`'s listener actor binds a port the system
  chooses, where a fixed 8799 met another run of the suite binding it at the same moment — the
  release gate's three reference runs, side by side in its phase B, reach the test within seconds
  of each other — or a throw-away server of the same range (slice WS-J5a); `manytalk mcp`'s test
  of a signal after the end of the input signals 2 s after closing the input (6 s in a debug build)
  and checks that the saves still queued then outlast the progress limit, so that a deadline the
  answers did not restart would fail it, where under load its signal could reach the parent before
  the parent's reader had read the end (slice WS-J5a). The product is unchanged: such a signal is
  still taken as one before the end (a known limit below).

### Security

- **The token files of a killed or crashed server are removed at the next start** (0.7.0's known
  limit; slice WS-K53), rather than left holding a token no server accepts, which `manytalk mcp
  header --port` handed a client for whatever then listened on the port. Each token file has a
  holder record in `~/.manytalk/tokens/` that its server holds the system's lock on; every `serve`
  and `manytalk mcp --web-port` start removes the files of servers that are gone and names them, and
  `manytalk mcp header` refuses a dead server's token, exit 1
  ([docs/cli.md](docs/cli.md#token-files-a-kill-leaves), [SECURITY.md](SECURITY.md)).

### Specification

- None consumed since 0.7.0; the specification and the matrix's 311 rows are 0.7.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **What the JIT leaves to the interpreter** (ADR-036): the reference executor, every session
  command's default, never compiles, nor does a Level 0 session, either form (D.4 (b));
  `thisContext`, non-local returns and the global stores run in the interpreter, compiled code
  exiting to it there. Only macOS on arm64 and Windows on x86-64 compile; a Linux, macOS x86-64 or
  Windows arm64 build runs interpreted. A workload whose code outgrows the region's budget flushes
  and compiles again and again, each flush a world stop.
- **Rows the JIT reads slower**: inside an attempt the empty transaction reads 1.073 of its time
  before J3b compiled attempts on arm64 (1.056 and 1.038 at the two layouts, read again on a quiet
  night for 0.8.0's §34.4 baseline) and 1.032 and 1.005 on x86-64 (slice WS-W7) — an entry into
  compiled code and an exit an attempt. `SharedStorage`'s write outside any attempt, 1.062 at one
  layout in J3b3's reading, reads 1.004 and 1.025 there: not reproduced. With the JIT on against
  off at both layouts the baseline also reads `(Task execute: [ i ]) value` 1.06 and 1.08 and the
  collector's burst inside one transaction 1.06 and 1.09, callbacks into blocks each entered anew;
  and 60 values with the JIT on, 50 with it off, lie beyond 0.7.0's range slower or in neither
  direction, named in the baseline's "Rows beyond 0.7.0's range": none of these traced (D75). Half
  of the `Float` row's time completes the boxed result as a value whose hash goes through big
  integers, a fix of its own outside the JIT.
- **What the JIT's gates leave**: `scripts/check.sh` asks each JIT lane for at least one entry into
  compiled attempt code, which catches attempts run interpreted, not the loss of one kind of attempt
  among tens of thousands of entries.
- **The §34.4 checks bind with the JIT off** (D172; above): they measure the runtime's parallel
  machinery — its forks, transactions and joins —, and the JIT-on readings stand beside them as
  data: a cost the JIT alone adds to a check's row shows there, not in the release gate's verdict.
- **G.5's 10 µs bodies outside a transaction read 7.20× with the JIT on**, under the 8× that binds
  the JIT off (10.19×; D172). Each `parallelCollect:` element starts interpreted, then pays six
  helper sends and three entries into compiled code, about 0.9 µs more an element on one worker;
  the JIT on against off reads 1.07 on 1 worker, 1.22 on 8, 1.34 on 12 and 1.35 on 15. It is not
  compilation (the warm operations read the same) nor the efficiency cores. The entry cost per
  element into compiled code is the next JIT slice.
- **A parallel callback costs more with the JIT** (ADR-036 E.6): about 0.1 µs more an invocation,
  1.2 to 1.3 times the JIT off's (`tx_costs g5`, the explicit scheduling overhead), above E.6's
  1.05 for any row — the entry into compiled code and the exit, each invocation (D172).
- **Which sends Level 0 tries follows the image's layout** (both forms; ADR-022 H.2, H.3), as in
  0.7: a method is tried only where its worker's predictor holds a record of it, in sets that two
  other methods' lessons can hold until one of them changes or `RuntimeDiagnostics
  resetLevelZeroPredictor` runs; the answers are unchanged.
- **The method cache**, as in 0.7 (ADR-026's notes of WS-SC1; D159): on x86-64 at
  `--gc-frozen-code off` its key costs up to about 4 % on loops of hits (at `on`, the default, those
  loops run faster than 0.6.0's); under the reference executor with a Level 0 form every collection
  still copies at one thread; the cache is emptied at every collection; `--level0`'s idle cost on
  the `Plain` row read 0.92 to 1.95 points above 0.6.0's.
- **The MCP commands' guards are a mistake guard, not a sandbox** (D143; `SECURITY.md`), as in 0.7:
  an evaluation runs arbitrary code in the image, and the approval dialog holds only where no Claude
  Code `Elicitation` hook or SDK callback answers it — the browser page's approval is the answer no
  hook can give (D142). What an evaluation keeps is stated (D149): a message of a service's own
  protocol sent past its class side carries whatever words its sender writes, an evaluation may add
  methods to the kernel classes trusted by their class, and a class-side `initialize` the package
  manager runs may still notify a forged package record. Under one writer name two sessions working
  at once replace each other's code unasked (D146).
- **What the MCP commands leave to a restart or to the user**: `run_tests` is the application's
  quick check; kernel tests need `manytalk test`'s fresh process. A package added or removed on
  disk, and a change of a package's policies or `#globals`, are taken in by a restart from the files
  alone. A take-over recovers nothing of the killed writer's unfinished session. A server that
  outlives a `/mcp` Reconnect leaves the new one read-only until it ends. A token file written by
  0.7.0 or earlier, whose server cannot be told, is left and named. A termination signal that
  reaches `manytalk mcp` before its reader of standard input has seen the input's end — the client
  closing the input and signalling at once, or a loaded machine delaying the reader — is taken as a
  signal before the end: the image is told to stop at once and given 350 ms (1000 ms in a debug
  build), and calls queued behind the one under way are not answered; MCP's shutdown, which waits
  between the close and the signal, finishes the queue (slice WS-J5a's rehearsal).
- **On Windows, what the journal's access and the files' stamps leave** (ADR-035 J.8, K.8), as in
  0.7: a process that opened `build/journal/` before a start's check keeps what it opened, and
  whoever may rename `build/` may replace it after the check: a project folder other accounts may
  write stays theirs to change. On FAT or exFAT the journal stays every user's to read, said on
  standard error; under a console code page other than 850 the system programs' accented letters
  come out wrong; a file rewritten to the same size with its time set back on purpose, or a clock
  that runs behind, can hide a change until the next.
- **The frozen code region, as in 0.6** (ADR-033 H.5; D138): rung 10's churn may make one collection
  more with the region; on the administrator's Linux machine its longest pause passes 50 ms at `on`
  in runs whose count-up chose 8 copy threads; on Windows under the reference executor the churn
  commits 0.9 to 2.1 GiB more than at `off`, within the ceiling (D124). New code is folded in only
  at a re-form, so a session that installs code and never meets one copies it at every collection.
  `--gc-frozen-code off` is the way back for such a workload.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034), as in 0.6: 2.0 to 2.9
  times the copy at the count-up's threads on the release machine, 1.0 to 3.0 times on the x86-64
  machines; at the default ceiling no counted sample compacts (D104). A run of objects larger than
  two regions each still waits in one chain.
- **On Windows** (as in 0.6): the switch's decommit of 45 to 59 M words takes 16.5 to 30.6 ms of its
  pause on the administrator's Windows machine, and the commit cap's give-backs pay that rate; the
  commit charge may pass the ceiling inside a copy, a compaction or a re-form's stop by bounded
  amounts, the stop's end holding it within the ceiling again (ADR-034 C.6).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.6): a thousand open attempts
  carve about 500 MiB at a 1 GiB ceiling and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not built
  (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.6): from about half a
  GiB live give `--gc-threads` the cores less one; a start on a busy machine counts up short. Every
  start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for it on the
  release machine and 27 and 34 ms on the administrator's Windows and Linux machines; `--gc-threads`
  skips it.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program; a parallel
  session's JIT adds its code region (above).
- **What 0.8 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.7, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.6: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); the chain's bounds are constants: eight segments, 4 096 log entries, 65 536 owner steps
  with a buffered write.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s;
  the x86_64 archive under ARM64 Windows' emulation is not supported. The tag budget: about 1.3
  hours of allocating parallel callbacks on 15 workers without a full collection exhausts it. Weak
  structures hold every entry strongly in class-side state and globals, shared regions, lent storage
  and inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` or `--project` writes
  them back; a new version of a class with subclasses is refused (D37, question 12); an actor an
  earlier evaluation spawned is listed but closed only by that evaluation or by itself (D50).
- The archives are unsigned, the macOS one not notarised (D37, question 15) and the Windows one
  subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token — or, for `/mcp`, the MCP token —
  controls the image; an authenticated user can spawn tasks and actors until the ledger and the
  actor table are full; an actor something still reaches, a busy actor and two actors in a request
  cycle stay; any code of the image may change the collector's settings at run time (D120); no TLS.
- **D38's check, 10 µs bodies inside one transaction, is 2.5× for the 0.8 series** on the release
  machine (D172 as amended, by D38's own rule: the bench row that step 5 reruns read 2.93× with the
  JIT off, its runs 2.85 to 3.08× — the cold doits 3.02× —; less D38's margin, about 0.83 (5× under
  6.04×), that is 2.43×, rounded to the half: 2.5×). From 0.9 on the check is 5× again unless a new
  decision says otherwise; 5× stays the target of the tuning round, and the administrator's 8× is
  closed (D46). Nothing regressed: T0 made an iteration outside a transaction 1.7 times cheaper,
  not its cost inside one, so a 10 µs body (D171) now takes about 100 iterations where 0.7.0's took
  50, and the operation inside the transaction follows L on both binaries; 0.7.0's own binary reads
  4.28× at 100 iterations, and read 5.92× at 50 only because its slower interpreter filled 10 µs
  with them.
- A test of `mt-heap`'s, `auto_tests`'
  `a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers`, hung once
  under the machine's load and passed on its rerun: a race of the test, it seems, not yet looked
  into.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and
D148): the MCP commands with which Claude Code — or any MCP client — develops an application in a
live image, a preview in 0.6, are released, and the method cache chooses its sets by the selector's
identity hash (D153); the language, Level 0's two forms and the collector as in 0.6. For macOS on
Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in
0.6. The archives `manytalk-0.7.0-macos-arm64.tar.gz` and `manytalk-0.7.0-windows-x86_64.zip`,
which add `THIRD-PARTY-NOTICES.txt` (D154), replaced 0.6.0's (D45).

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; D140; 0.6.0's
  known limit): a second `manytalk mcp --project` or `serve --project` takes the project's lock
  once the writer stopped, crashed or was killed, and opens the change journal before it writes;
  `image_info` names the writer before (`tookOverFrom`).
- **Packages edited in the browser and taken in from disk** (ADR-035 K.3, K.4, K.8): Edit package…
  edits a package's requirements and comment, and `adopt_changes`, on the user's yes, and Load from
  disk… take a `package.st` changed on disk in through the package manager's checks.
- **A third-party notice in both release archives** (D154; ADR-021 G.1 as amended):
  `THIRD-PARTY-NOTICES.txt` beside `LICENSE`, which `scripts/package.sh` generates from the
  toolchain's own records (`tools/third_party_notices.py`), refusing a binary that links a crate, a
  version or a toolchain the notice does not cover. ManyTalk links no crates.io crate.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2), the plugin `manytalk`, recovery, supervision and the
  several writers as 0.6.0 brought them, with the additions above; the guide [Developing
  applications with Claude Code](docs/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; D153, D159), where 1 024 entries were direct-mapped by a hash of the
  receiver's class and the selector's address: on 0.6.0's image the reference suite's misses fall
  from 6.5 to 12.7 million to 1.90 to 1.91 million, and on the release machine the suites run at
  0.979 to 0.988 of 0.6.0's time.

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153): the
  loop runs at `on` at 0.995 to 1.010 of its time at `off` on the release machine, where 0.6.0
  read 1.12 to 1.14.
- On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed (ADR-035 K.8, J.7; 0.6.0's known limit): a stamp is trusted only when read two seconds or
  more after the file's last write.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8):
  every start of `manytalk mcp --project` and `serve --project --mcp` checks and repairs its
  access; the guarantee is the journal's own, not the project folder's.

### Known limits

- The MCP commands' problems the administrator's walkthrough found (D155, D160) — among them a
  method whose source begins with a comment, written to a Tonel file the next start could not read
  (since 0.1.0) — and the token files a crash or `SIGKILL` left were fixed in 0.8.0 (WS-MC5,
  WS-K53). The limits that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.7.0:CHANGELOG.md`.

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default — with its
re-form; and, as a preview, the MCP commands with which Claude Code develops an application in a
live image. The language and Level 0's two forms as in 0.5; for macOS on Apple Silicon and Windows
11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. The archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which add
`claude-code/`, replaced 0.5.0's (D45); the release was accepted by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136): the image's code — its methods and blocks, their literals, the Symbols and
  the completed values, 15.55 MiB for the kernel image — is laid out at the load in a region no
  collection copies or traces, no store barrier added, its code immutable by construction (G.4); on
  the release machine small programs copy 5 to 22 % of the MiB they copy without it at every
  collection. `--gc-frozen-code on|off` chooses; `RuntimeDiagnostics frozenCode` answers its record.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136), reclaims the
  methods replaced since the load and what only they reached, and folds the code installed since in.
- **The MCP commands, a preview** (ADR-035; D119, D122 and D136, question 4), released in 0.7.0:
  `manytalk mcp` over standard input and output (D127), `serve --mcp` on `POST /mcp`, 37 tools, the
  Claude Code plugin `manytalk` in `claude-code/` with its guide [Developing applications with
  Claude Code](docs/claude-code.md), recovery from the change journal and supervision (J, J.6).
- **Several writers on one image** (ADR-035 K; D139, D140 and D142 to D146): every code change is
  named after its writer, a write over another writer's version asks the user (D145), and the
  browser's views follow the image's code, a conflict opening a compare view (K.3; D147).

### Changed

- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; D132), so that a
  heap that slides nearly whole no longer slides near one thread's rate (0.5.0's known limit).
- **A method is installed only in the class it was compiled for or a subclass of it** (D141;
  §28.3): `addSelector:withMethod:` refuses any other with `InvalidArgument`, before any effect.
- `manytalk serve` checks `Host` and `Origin` on every request before a token is read, and removes
  its token files on `SIGINT`, `SIGTERM` and `SIGHUP` (D134, D139).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (slice WS-K28;
  0.5.0's known limit, D128); on macOS a heap made after another was dropped in the same process
  no longer makes its semispaces resident whole (D130); a class whose class side overrides a
  message of the reflective protocol is browsed, edited and saved like any other (slices WS-K43,
  WS-K44; ADR-021 C.4 to C.6).

### Security

- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40), and a request body or a WebSocket payload is
  read in time proportional to its length (slice WS-MC3b), both in every release since 0.1.0;
  connections that send nothing no longer take a server's descriptors or its accept (WS-RJ3).

### Known limits

- The `Plain` loop ran about 14 % longer with the region on the release machine, a collision in
  the method cache (D152; slice WS-PL1), fixed in 0.7.0 (D153). The region's own limits (D138) and
  the others that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.6.0:CHANGELOG.md`.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction beside 0.4's parallel
copy, the commit charge bounded on Windows, the collector's settings changed at run time and
application projects, with the language and Level 0's two forms as in 0.4; for macOS on Apple
Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4.
The archives `manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip` replaced
0.4.0's (D45). ADR-034 was accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104): a full
  collection may compact the heap in place — a parallel mark into a bitmap of live words, new
  addresses from prefix sums over regions and blocks (side tables of 2.2 % of the carved words, no
  forwarding word), the regions slid in the order their waits allow —, stopping the world as the
  copy does, with no barrier and the same layout at any thread count. `--gc-compact` chooses
  `never`, `auto` (the default, below) or `always`; `RuntimeDiagnostics collectGarbageCompacting`
  (D117) is a requested collection that compacts and gives memory back.
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; D120):
  `RuntimeDiagnostics copyThreads:` and `compactionSetting:`, which any code of the image may call.
- **Application projects** (ADR-035 B; D119, D121): a directory with a `project.st` whose packages
  build over the kernel's corpus (`--project <dir>`, `--kernel <dir>`); an extension of a kernel
  class adds only selectors the class does not understand (D121). The example is `examples/shapes`.
- **The System reporter** (slice WS-E10.2), **the browser's pane menus** (slice WS-E10.1) and
  **[the command line](docs/cli.md)**, a page of its own that `tools/cli_doc_check.py` checks.
- **The store site** (ADR-033 B; D101; slice WS-Z0): every store of an oop slot passes
  `SharedHeap::store_site`, shipped as a no-op, which the test build `barrier-verify` checks.
- The §34.4 baseline of 0.5.0 (slice WS-P11), the release gate's three checks 9.90×, 8.87× and
  6.12× cold; ADR-035 Proposed (D119, D122), its MCP endpoint in the image, not yet reachable.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; D104, D113 and D116): a full collection
  compacts where its copy would not fit under the ceiling, so `--heap-limit` holds a live set up to
  about 98 % of itself where the copy held half; while the threshold stays within half the ceiling
  less a few MiB the heap copies as in 0.4. A ceiling is refused only below about 1.02 times the
  image, where 0.4 needed twice the image.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; D124, D125):
  under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. `--zeroed-semispaces` holds half the
  ceiling a semispace, its commit the ceiling's, 2 GiB at most, where it was 4.3 GiB (D126).
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25); on Windows the default workers stay one processor group's processors less one (D123).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5,
  C.3, J.2; slice WS-K23): a test counted one grant too many, the commit right, since 0.1.0.
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4
  as amended; slice WS-R1P.10; 0.4.0's known limit): G.2's graph of 128 MiB pauses 5.19 ms at 15
  copy threads on the release machine, where 0.4.0 paused 375 ms.

### Known limits

- Where the heap compacts, its pauses are longer than a copy's (ADR-034; D104). A heap that slid
  nearly whole waited in one long chain and a leftover wake-up could pass a scripted checkpoint
  (D128), both fixed in 0.6.0 (D132, WS-K28). The limits that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.5.0:CHANGELOG.md`.

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector, with the
language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on
x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. The archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip` replaced 0.3.0's (D45).
ADR-031 and ADR-032 were accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; D93, D94): every collection still stops the
  world, and its copy is made by the stopped workers and the heap's copy threads together, under
  either executor and on both platforms, the program paying no barrier. Against the administrator's
  50 ms and 5 % (D92) the default passed every counted sample but one on three machines; the churn
  over 512 MiB live paused 32.87 ms a collection on the release machine, where 0.3 paused 232.67 ms.
- **The count-up at every start** (ADR-032 D.3 to D.8; D94 to D98), choosing the copy threads per
  collection, about 11 ms of a start on the release machine; `--gc-threads` and `--gc-placement` its
  overrides, `RuntimeDiagnostics copyThreads` its record. **The heap rule** (E; D92, D94): pauses
  near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling
  and `--heap-fixed` the hold. `mt-platform`'s foreign functions on macOS and Linux (D.8).
- The collector's checks as the release gate's step 1d; the collector's evidence round in
  `RESULTS.md` (ADR-030, ADR-030A, ADR-031; D82 to D93), which parked the concurrent collector; the
  §34.4 baseline of 0.4.0 over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold (D110).
- The Level 0 levers' study, closed without building (ADR-029; D78 to D81); ADR-033 (zoning) and
  ADR-034 (sliding compaction) Proposed, and `docs/engine-plan.md`, the collector before the JIT
  (D82).

### Changed

- The reference executor copies with threads too, a collection falling at the same point of a run
  at any thread count, so a seed repeats (ADR-032 C); under either Level 0 form it copies at one
  thread. `RuntimeDiagnostics levelZero`'s record has 30 fields (ADR-029 K row 10).

### Removed

- The serial copy as a shipped path, kept for the tests and the oracle build (ADR-032 A.2); support
  for 0.3.x (D45).

### Fixed

- A frame's stack slots no longer kept its temporaries' old values alive once the frame was
  materialised into a `Context` (ADR-032 F item 1); four tests' assumptions (WS-K16, ADR-029 K row
  7, two of `Level0ProgressTest`'s), the runtime unchanged.

### Known limits

- One broad Level 0 test's ordering check failed one seed of 1000 in the Windows gate, the test's
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.4.0:CHANGELOG.md`.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9; ADR-028): the reference language and restricted Level 0 behind
`--level0` as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by
default (D74, D76); for macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10 as in 0.2. The archives `manytalk-0.3.0-macos-arm64.tar.gz` and
`manytalk-0.3.0-windows-x86_64.zip` replaced 0.2.2's (D45).

### Added

- **Broader Level 0**: while a method's pure sends run ahead on helper workers, the method runs on
  past its stores as a chain of at most eight segments, validated whole at an observation or a
  barrier, then released in issue order, or the first segment that can no longer be justified
  recovered and run again inline (§23.7, §24, §26); on 15 workers 3.05× for four and 4.84× for
  eight independent pure sends of 100 µs separated by stores. A predictor for segments learns by
  site (ADR-028 J.4).
- The stage-8 gate, `scripts/stage8-gate.sh`, the release gate's step 1c; the §34.4 baseline of
  0.3.0 over two code layouts, D39's checks 9.40×, 8.43× and 5.35× cold.

### Changed

- The interpreter's `step` has one outcome fewer in every mode's dispatch (D76): the `Plain` loop
  1.48 % faster with the flag off.

### Known limits

- `--level0`'s idle cost, about 3 % against ADR-022 G.5's 2 %, was accepted for 0.3.0 alone (D76,
  D77); 0.4.0 reads +3.29 %, to be read again in the tuning after the collector and the JIT (D82).
  The limits that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.3.0:CHANGELOG.md`.

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of 0.2 at the end of the round "the levers' follow-ups" (ADR-027;
D69): the language, the tools and the formats as in 0.2.1 (image format 1, bytecode 2, runtime
layout 10), for macOS on Apple Silicon and Windows 11 on x86_64. Thin and fat LTO were measured on
both machines and not kept. The archives `manytalk-0.2.2-macos-arm64.tar.gz` and
`manytalk-0.2.2-windows-x86_64.zip` replaced 0.2.1's.

### Added

- `--zeroed-semispaces`, a run-time option of the Windows build, off by default: both semispaces
  committed at once, about 4 GiB per process (D62, D69).
- The §34.4 baseline of 0.2.2 over two code layouts: D39's checks 10.02×, 8.75× and 5.51× cold.

### Changed

- On Windows alone the heap's access path: a semispace's reservation lends the words below its bump
  pointer, so that a word access no longer calls into the platform crate; on the administrator's
  Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at two code
  layouts, the reference suite at 0.794 and 0.793. The release machine's code is unchanged.

The release's full entry is in its tag: `git show v0.2.2:CHANGELOG.md`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of 0.2 at the end of the round "the platform levers" (ADR-026;
D62), after the platform study (ADR-025, measuring only): the language, the tools and the formats
as in 0.2.0 (image format 1, bytecode 2, runtime layout 10), for macOS on Apple Silicon and Windows
11 on x86_64. Two of the round's five levers are kept; the heap's access path (D65), the segment
heap and a larger method cache were measured and not kept. The archives
`manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip` replaced 0.2.0's.

### Added

- The platform study's kit, `tools/platform_study.py` and the bench `platform_costs`, and its
  readings on the release machine and the administrator's Windows and Linux machines, with the
  placement follow-up, in `crates/mt-conformance/benches/RESULTS.md` (data, not checks).
- The §34.4 baseline of 0.2.1, for the first time over two code layouts: D39's checks 9.76×, 8.72×
  and 5.52× cold.

### Changed

- The release build in one codegen unit (D64): the interpreter's loops at 0.956 and 0.927 of the
  round's base at the release machine's two code layouts, a clean build about 2.1 times as long;
  development's optimised commands build with `--profile optimised`.
- On Windows a timer thread ends the monotonic clock's sleeps (D62): `SystemClock sleepMillis: 1`
  lasts about 2 ms in place of the system's 15.6 ms tick.

The release's full entry is in its tag: `git show v0.2.1:CHANGELOG.md`.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8; ADR-022 to ADR-024): the reference language as in 0.1, and restricted
Level 0 (specification stage 7) behind `--level0`, off by default (D49); for macOS on Apple Silicon
and, new, Windows 11 on x86_64. Runtime layout version 10, so an image of 0.1 is rebuilt; image
format 1 and bytecode 2. The archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip`.

### Added

- **Restricted Level 0**: a send of a pure method may run ahead on another worker as a speculative
  attempt, its result waited for where it is first used; an attempt reads only immutable data and
  what it allocated, anything else dropping it before any effect and the send running again in its
  place (§21.4). The stage-7 gate, `scripts/stage7-gate.sh`, checks it against the reference
  executor; on 15 workers four and eight independent pure sends of 100 µs ran 3.1× and 5.1× faster.
- **Weak references** (ADR-023): `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` and
  `Ephemeron`; the symbol table drops the Symbols nothing uses, and an idle actor nothing reaches
  is reclaimed.
- **The Windows version** (ADR-024; D52): `manytalk.exe`, Windows' system calls behind safe
  wrappers in the crate `mt-platform`.
- Durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools
  0.1 left out; a literal `under:` plan built once; retired region tags issued again.

### Known limits

- Broader Level 0 was left out (in 0.3.0), and a short sleep on Windows lasted the system's 15.6 ms
  tick (resolved in 0.2.1). The limits that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.2.0:CHANGELOG.md`.

## [0.1.0] - 2026-10-28

ManyTalk 0.1 (milestones M0 to M7; ADR-001 to ADR-021), the first outcome of the mission
statement: a Smalltalk image corpus and a VM for macOS on Apple Silicon, the reference language of
the Foundation Specification, stages 1 to 6 under both executors, Level 0 disabled; bytecode 2 and
runtime layout 9. The archive: `manytalk-0.1.0-macos-arm64.tar.gz`.

### Added

- M0 to M6 (2026-10-17 to 2026-10-23), stages 1 to 6: the corpus compiled by the Rust compiler
  into an image, the interpreter and process-owned regions behind the access barrier (M1); the
  seeded reference executor and the parallel executor, futures, tasks and shared storage (M2);
  actors (M3); structured execution with grants, borrows and allocation leases (M4); transactions
  (M5); closed parallel transactions (M6).
- M7: the in-image compiler at the bootstrap fixpoint (`manytalk verify --fixpoint`), code
  modification through `PackageManager`, the editing browser, the staged-conformance statement and
  the release gate, `scripts/release-gate.sh`, its three checks at 10.26×, 8.81× and 5.72× on the
  release tree.

### Known limits

- Restricted Level 0 and the Windows version came in 0.2.0, broader Level 0 in 0.3.0; 0.2.0 also
  built the tools cut to 0.1.x, a literal plan built once, the region tags' reissue and a cheaper
  member of a large structured operation, and closed the administrator's 8× target (D46). The limits
  that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
