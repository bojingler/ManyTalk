# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### Added

- The store site (ADR-033 B; the administrator's decision D101; slice WS-Z0): every store of an oop
  slot passes one function, `SharedHeap::store_site`, called by `set_slot`, `set_slot_seqcst` and a
  `compare_exchange_slot` that takes — the contract a young zone or a concurrent marker would fill
  and the JIT takes —, shipped as a no-op, the shipped machine code unchanged; the census's store
  hook moved into it. The test build `barrier-verify` checks at every collection that no oop slot
  changed without passing the site (B.8), and `scripts/check.sh` runs the image suite under it
  with `MANYTALK_GC_STRESS=10000`, under the reference executor and at 15 workers.
- Sliding compaction behind `--gc-compact always` (ADR-034 A, B.1; the administrator's decisions
  D102 and D104; slice WS-RC1): every full and requested collection compacts the heap in place
  instead of copying it — a parallel mark into a bitmap of live words on the copy's job, new
  addresses from prefix sums over regions and blocks (side tables of 2.2 % of the carved words, no
  forwarding word), the regions slid in the order their waits allow, the roots visited twice and
  their records compared —, one layout at any thread count; `MANYTALK_GC_COMPACT` when the option is
  absent, for `run`, `test`, `serve` and `verify --fixpoint`. The shipped default stays `never`,
  today's copy, until `auto` comes (WS-RC2); an image's save still copies. The release gate's step
  1d and `scripts/check.sh` run its checks.
- `RuntimeDiagnostics collectGarbageCompacting` and `RuntimeDiagnostics compactions` (ADR-034 B.4;
  slice WS-RC2): a requested collection that compacts the heap in place and gives memory back — the
  idle semispace's pages, the active one's above the threshold and the side tables' — whatever
  `--gc-compact` says but `never`, where it copies, answering the collection count; and the
  compactions' record `{ compactions. lastMillis. maxMillis. lastLiveWords. lastMovedWords.
  densePrefixWords. lastThreads. setting. switches. sideTableWords }`. `collections` is unchanged.
  The measuring build `gc-log` records each collection's method and a compaction's words moved,
  dense prefix, longest chain of waits, threads and phases.
- The barrier spike's rows for zoning (ADR-033 D.3, slice WS-Z2; nothing of it ships): parts z and s
  of `spikes/gc-barrier` price ADR-033 B's store site on the release machine and on x86-64 — the
  generational filter in its states, a record through the thread-local, a hand-in, the card marks
  and the combined site, and k threads storing into neighbouring holders — and `zcosts.tsv` gives
  the costs ADR-033 D.1's break-evens read. On Windows the spike's loop-unrolling setting, until now
  replaced by the repository's Windows `rustflags`, applies too.
- [The command line](docs/cli.md), a page of its own (the administrator, 2026-11-19; slice WS-D2):
  every `manytalk` command, the runtime options with their values, defaults, environment variables
  and references, each command's own options, the variables the shipped binary and the measuring
  and test builds read, the measuring and test features, the exit statuses and the diagnostics
  that report the options in effect. `docs/development.md`'s command rows point to it, and
  `tools/cli_doc_check.py`, run by `scripts/check.sh`, fails when the page leaves out a command, an
  option, a variable or a feature the sources have, or keeps one they no longer have.
- The browser's pane menus (the administrator, 2026-11-19; slice WS-E10.1): every list has a menu,
  its ▾ button or its context menu, holding the tool bars' former buttons, an entry that does not
  apply shown disabled; Find class (a dialog: prefix, capitals as `OC`, substring;
  `code.findClass`), Class references (`code.references`), the classes' Flat/Hierarchy switch, and
  New and Remove protocol (an empty one kept in the tab; `code.removeProtocol`); checked by
  `tools/browser_check.py --menus`.
- The System reporter, a web tools view (the administrator, 2026-11-19; slice WS-E10.2): the options
  the session runs with, the heap now, the count-up's result and the counts (`diag.system`), the
  buttons **Collect garbage** and **Collect garbage, compacting** (`system.collectGarbage`), and
  the copy threads and `--gc-compact`'s setting changed while the session runs (`system.set`;
  `RuntimeDiagnostics heap`, `seed`, `copyThreads:` and `compactionSetting:`; ADR-032 B, D.4 and
  ADR-034 B.1 as amended).
- Application projects (ADR-035 B; the administrator's decision D119; slice WS-AP1): a directory
  with a `project.st` (`Project { #name : 'Shapes', #sources : 'src' }`) whose packages build over
  the kernel's corpus; `--project <dir>` and `--kernel <dir>` for `build`, `verify`, `run`, `test`,
  `serve` and `lint`, and `build`/`verify` over several roots, ordered together with the kernel's
  first; the image `build/<name>.mtimage`, written atomically (every build's, the kernel's
  included); the kernel booted alone (`Smalltalk bootstrapExcept:`) and the application's methods,
  facilities and class-side `initialize` loaded after it in ordinary processes, its class sides
  then sealed; an application's extension adding only selectors its kernel class does not
  understand, and none of its classes or `#globals` naming a kernel global; under `serve
  --project` the browser's write-back confined to the application's packages, every change of the
  kernel's code refused before effect (reason `kernel`); the example project `examples/shapes`.
- The MCP endpoint in the image (ADR-035 C, D.5, E, J.9; the administrator's decisions D119 and
  D122; slice WS-MC1a): the corpus package `Mcp-Server`, a JSON-RPC 2.0 handler over `Json` that
  no carrier runs yet (WS-MC1b gives it standard input and output, WS-MC3 HTTP). It serves both
  eras of MCP — 2026-07-28 statelessly with `server/discover`, 2025-11-25 and 2025-06-18 through
  `initialize` with a legacy session that scopes request ids —, toolset 1 (27 tools, each one
  `ToolSession` operation or a few, every annotation stated), the resources (`manytalk://image`,
  `manytalk://transcript`, a class's and a package's Tonel text), the instructions, progress,
  cancellation, the transcript's buffer and the read-only profile. Workspaces are durable tool
  sessions with the role `mcp` over in-image channels, opened and closed by handle, at most eight,
  closed after an hour idle, each a `session <n> mcp <name>` row in the Processes view; evaluate's
  limit (60 s by default) cancels a runaway evaluation; each reply to a call naming a workspace
  reports the changes made elsewhere, and the changes made by evaluation are listed as not
  written. `eval.evaluate` takes `arguments` (handles, the arguments of the block the source is)
  and `printLimit`. The change journal's one seam, `ChangeJournal record:` (a no-op until WS-RJ1):
  `PackageManager`'s turn records each change it applies under a sequence number of its own, the
  session the files written for it and every evaluation, the endpoint every change record the
  tools did not make and a gap entry for records its feed missed (`SystemChangeNotifier
  subscribeCountingGaps:`, never silent); `SystemChange` names the installed method, its workspace
  and whether a tool's request made it. A change an evaluation makes through a code-modification
  primitive is not itemized (the evaluation is).
- `manytalk mcp`, the stdio host of the MCP endpoint (ADR-035 C.3, J.9; the administrator's
  decisions D119, D122 and D127; slice WS-MC1b): Claude Code — or any MCP client — starts the
  command and talks to the image over standard input and output, one JSON-RPC message a line,
  standard output carrying nothing else; the build's messages, the Transcript and the command's
  notes go to standard error. With `--project <dir>` it takes the project's lock
  (`build/mcp.lock`: a second start refused naming the holder, a gone holder's lock taken over),
  removes the temporary files an interrupted write left in the sources root, builds the image
  afresh and grants the endpoint's code tools the sources root; without a `project.st` it serves
  the kernel image with no grant and no lock. The end of standard input, `SIGINT` and `SIGTERM`
  stop it cleanly — every workspace's evaluation cancelled and every workspace closed, the
  Transcript drained, the lock released, exit 0 — within Claude Code's window; the signals are
  caught with `signal` from the C library behind `mt-platform`'s `on_termination` (D127, ADR-007's
  note). `--list-tools` prints the tool table, one definition a line; `--web-port <n> --token-file
  <file>` shares the image with the browser tools, the URL with its token in the file alone (mode
  0600, removed at the stop), and a tab's **Cancel…** of a workspace's evaluation reaches the
  endpoint; `--trace-file <file>` copies every line in and out to a private file. The image
  reaches the channel through two host primitives, `stdioReadLine` and `stdioWriteLine`
  (`SystemStdio`), which only the process serving the endpoint may use; a line over 1 MiB is
  answered as a parse error, and standard error passes a bounded writer thread, so that a client
  that does not read it never holds the image up. The command keeps its image's body apart from
  the channel and reports its host loop's progress, so that WS-RJ2's supervisor can run it as a
  child.

### Changed

- The documents' history moved out of the way (the administrator, 2026-11-17): this file's entries
  before 0.4.0 are compressed, each release's tag holding its full entry; `docs/roadmap.md` now
  states where things stand and what comes next, the decision log D1 onward is `docs/decisions.md`,
  and the ManyTalk-native corpus table is in `corpus/README.md` (slice WS-K20).
- The checks run side by side, the same checks with the same flags (the administrator, 2026-11-17;
  slice WS-K22): `scripts/check.sh` runs its test binaries through `tools/test_binaries.py` within
  three quarters of the memory, beside its clippy runs, Python checks and reference legs, those that
  time themselves alone after them, `export.rs`'s `ToolSession` export in `--release`, every step
  timed and every test named; the release gate runs its short steps first, the three stage gates'
  runs (`--part runs`) and step 1d side by side, one cargo step at a time, then their judging
  (`--part judge`) in order.
- `--gc-compact auto` is the default (ADR-034 B, C; the administrator's decisions D104, D113 and
  D116; slices WS-RC2, WS-RC2b, WS-RC2d): a full collection compacts the heap in place where its
  copy would not fit under the ceiling in touched pages, and from the start the threshold may
  reach the ceiling less the compaction's side tables, about 0.98 of it, so that `--heap-limit`
  holds a live set up to about 0.98 of itself where the copy held half, and a heap whose live words
  lie between a quarter and half of the ceiling compacts at twice its live words where the copy
  collected more often as they grew. While the threshold stays within the copying bound, half the
  ceiling less a few MiB, the heap copies and keeps its pages as before — every counted sample at
  the default ceiling does —; past it the idle semispace's pages are given back and the side
  tables kept, and once the threshold falls back within it (the live words dropping) the pages
  above it are given back in that pause and in the one that returns, and the heap copies again,
  under any ceiling. A ceiling is
  refused only below the image and its side tables, about 1.02 times the image, where twice the
  image was needed; `--heap-fixed` copies under `auto`, and under `always` holds about 1.02 times
  its size instead of twice. `--gc-compact never` keeps the copy alone.
- Options that changed nothing are usage errors, exit status 2 (ADR-011 A's amendment; slice
  WS-K25): a runtime option before `build`, `inspect`, `convert` or `lint`, or given to `verify`
  without `--fixpoint`; `--seeds` or `--timeout` given to `run`, `serve` or `verify --fixpoint`;
  `test -o <file>` without `--coverage`. Each message names the option and where it applies.
- On Windows the sliding compaction's side tables are reservations of their own, committed ahead
  of a compaction's mark up to the share of the carved words and decommitted when the heap gives
  them back, where they were allocations over twice the carved words, freed and made again; and
  under `--gc-compact auto` with a ceiling (the default) a collection whose copy the system
  refuses to commit compacts instead of ending the process out of memory (ADR-034 A.9, B.2, C.4,
  C.5; slice WS-RC3). Under `--zeroed-semispaces` they are allocations committed whole.
- On Windows the parallel executor's workers stay where Windows places them at every count, and
  the default stays one processor group's processors less one (63 on two groups of 64): the
  administrator's decision D123, after the readings of ADR-024's section "Windows' processor groups
  for the workers" (ADR-028 M row 3b; slice WS-N5), in which Windows placed the default 63 over
  both groups itself and no spread was faster. The measuring build `worker-groups` gives each worker
  but the first its whole group by the rule `MANYTALK_WORKER_GROUPS` names, for later readings.

### Fixed

- `Level0Case>>assertResolvedIn:`, the check of `Level0OperandTest`'s and the barrier rows' order,
  looks for the resolution after the region's first issue: under `--level0=broad` an attempt a rewind
  abandoned still passes `#level0Resolving` until its shell is back (ADR-022 C.7, C.8), which
  failed `testAReturnIsResolvedFirst` one seed in 1000 in 0.4.0's Windows gate (2 in 20 000 under
  load; 3 at 0.3.0). The runtime is unchanged (slice WS-K19; the administrator's decision D111).
- Tests that could fail while the runtime is right, each made robust with its property unchanged
  (slice WS-K21). Under `--release` three of `mt-heap`'s unit tests failed on the release machine:
  `spaces_hand_out_chunks_below_the_limit`, whose refused reservation the optimiser removed unread
  (its answers now pass through `black_box`), and two of the count-up's, which beside the other
  tests met a legal end they refused — no break-even in the sweep — or a V₀ past the sweep's last
  size, as copied (ADR-032 D.4, D.6, E.9). The property suite's heaps reserve 128 MiB semispaces
  instead of the default's 2 GiB, which macOS made resident whenever a heap reused another's freed
  blocks: the suite peaked at 76.6 GB under cargo's 16 test threads, now 5.5 GB. Three Level 0
  tests read as WS-K19's: `seg14` and `Level0BarrierTest`'s row 10 under `--level0=broad` look for
  the resolution after the region's first issue (`Level0Case>>passesAfterTheIssueIn:`; ADR-022
  C.7, C.8), and `withoutLevelZeroDo:`'s test takes its window again, up to five times, until one
  counts no candidacy, since another process's candidacy counts in the session's record too.
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4
  as amended; slice WS-R1P.10). Every labelled object took its words by a compare-and-swap of its
  label's one shared chunk word, and at 15 threads the threads tried that word 9.3 times per
  object. With helpers the copy now claims a scan item's labelled objects in a batch and places
  them in blocks, one compare-and-swap for as many as fit. A label's chunks, ranges and tails are
  as before, `copy_bound` too, and one thread's layout is byte for byte 0.4.0's. On the release
  machine G.2's single-attempt graph of 128 MiB, inside its attempt, pauses 65.9 ms at one copy
  thread and 5.19 ms at 15, where 0.4.0 paused 64.7 and 375.0 ms; on the administrator's x86-64
  Windows machine 17 ms at 4 threads and 4.6 ms at 63, where 0.4.0 paused 113 and 53 ms.
- A request that fitted after the collection its worker led could be out of memory —
  `ResourceExhausted` under a lease, the fatal error in plain code — under several workers near a
  bound, the released workers' TLAB refills taking the room before the request was carved: the
  request is now carved inside the round it led, before the workers are released (ADR-032 E.8 as
  amended; slice WS-RC2, found by the review of ADR-034's build). At one worker nothing changes.
- A compaction after the compaction's side tables were given back — the one after
  `RuntimeDiagnostics collectGarbageCompacting`, after `--gc-compact auto`'s return to the copy, or
  after a compaction that left the heap at the copying bound — no longer pays a pass over the
  tables' share of the whole reservation: the give-back freed the tables, and macOS's allocator
  zero-filled their region whole when the next compaction made them again, about 0.7 GiB at the
  default ceiling. On macOS and Linux the tables are now kept and their pages given back and taken
  back, so that the next compaction touches only its own share (ADR-034 C.5, B.4; slice WS-RC2c,
  WS-P10.1's finding); elsewhere they are freed, as before. On the release machine that compaction
  takes 1.5 to 2.5 ms instead of 31 to 44, and the process's footprint stays at 45 MiB instead of
  763 MiB; the image suite under `--gc-compact always` peaks at 81 to 85 MiB instead of 811 to 818.
- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5,
  C.3, J.2): the ledger made its position ready at its predecessor's establishment before the
  acceptor moved the family's frontier, and a driver that claimed it in between started it as a
  candidate, which read past its predecessor's write and was re-executed (E.1). The commit was
  right, but `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` counted five
  `#leaseGranted` where it expects four, about one seed in 5 000 to 10 000 under the parallel
  executor at 15 workers, with Level 0 off or on, since 0.1.0. Under a window of 0 — every
  operation a sequential lending chains — a starting member is now the head. The test is
  unchanged. On main 15 of 25 chunks of 20 000 seeds failed (the flag off 5 of 5, `--level0` 8 of
  10, `--level0=broad` and `--level0` at 4 workers 1 of 5 each); after the fix the same chunks
  passed, and 400 000 more seeds with the flag off and under `--level0=broad` (slice WS-K23).
- The release gate's aligned comparison of the image suite against the oracle (step 1d's
  `gc-aligned-suite` and `gc-aligned-suite-compact`) passes again: it leaves out
  `InspectorPrimitivesTest>>testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange`, whose
  allocation depends on the run's own settings. The test sets the copy threads and the compaction,
  and requests a collection after each, only where the run copies with threads and does not start
  under `never`: in every count's run, never in the oracle's. Since WS-E10.2 merged every count
  parted from the oracle at that test's first collection, in both forms and at every count, while
  the oracle repeated itself; with the test left out every count gives the oracle's collections.
  The collector and the test's assertions are unchanged (slice WS-K26).
- The MCP endpoint's `image_info` counts, in `changesLost`, a gap of the change records' feed that
  the same reply's `notWritten` reports — it built its information before the reply's settle and
  read 0 —, and a transcript text longer than the transcript tool's page of 10 000 characters is
  kept as several pieces, so that every page takes whole pieces and its tail, which the cursor
  passed unread, is read too (ADR-035 E.5, E.6; WS-MC1a's re-check; slice WS-MC1b).

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector — one
stop-the-world collector whose copy the stopped workers and the heap's copy threads make together,
a count-up at every start choosing its threads, a heap rule under a ceiling of a quarter of physical
memory — with the language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon
and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. Built
with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip`, which replace 0.3.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over 1000
seeds passed every step on the release machine, and on the administrator's Windows machine every
step but one seed of stage 8's broad soak (a test's assumption, below; WS-K19); ADR-031 and ADR-032
accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; the administrator's decisions D93 and D94).
  Every collection still stops the world; its copy is now made by the stopped workers and the heap's
  own copy threads together, the copy threads parked between collections, under either executor and
  on both platforms — on Windows through the reservation's views, one for each copying thread (F
  item 4). The one-thread setting is `--gc-threads 1`, and an image's save and its load copy at one
  thread. Allocation, stores and the safepoint poll are as they were: the program pays no barrier.
  Against the administrator's numbers for the counted samples — the longest pause at most 50 ms, the
  time in pauses at most 5 % of the run (D92) — the build's default passes every counted sample but
  one on the release machine and on the administrator's 64-core Windows and Linux machines (Linux
  read, not shipped): rung 11's eight programs, the image's suite, five of its test classes and the
  in-image compiler's fixpoint whole and of one package, pause at most 8.03 ms and spend at most
  1.00 % in pauses, and the churn over 512 MiB live pauses 32.87 ms a collection on the release
  machine, where 0.3's serial copy paused 232.67 ms; the churn over 1 GiB live is in the known
  limits below (`crates/mt-conformance/benches/RESULTS.md`, "The collector's build on the release
  machine", "… on the administrator's Windows machine" and "… on the administrator's Linux
  machine").
- **The count-up at every start** (ADR-032 D.3 to D.8; the administrator's decisions D94 to D98).
  Without `--gc-threads`, `run`, `test`, `serve` and `verify --fixpoint` copy a scratch heap of
  their own before the image loads: first at one and two threads to find the break-even volume V₀,
  the smallest copy two threads make faster than one, then a copy beyond the machine's largest cache
  at 2, 4, 8 threads and on to the cores less one, keeping the knee, the count past which a step
  gains less than 5 %. Each collection then copies with one thread while its last live words are
  below V₀, and above it with one thread for every V₀ of them, the knee's at most. The start waits
  for the count-up within a budget of 100 ms: about 11 ms and 3.5 MiB on the release machine, 27 and
  34 ms and 50 and 57 MiB on the administrator's Windows and Linux machines; nothing is kept between
  starts. `--gc-placement compact|spread|none` (or `MANYTALK_GC_PLACEMENT`) places the copy threads,
  never the workers: on Windows pinned by L3 slice over both processor groups around the processor
  of the thread that leads the count-up's copies, on macOS at the performance cores' QoS class.
  `RuntimeDiagnostics copyThreads` answers what the start chose and its steps, the threads the last
  collection copied with, and an observer's comparison of the full collections over 64 MiB live with
  the count-up, which only reports (D.5).
- **`--gc-threads N`** and `MANYTALK_GC_THREADS` (ADR-032 B, D.4, D.6): every collection copies with
  N threads, the leader included, and the start runs no count-up; the copy threads are then made
  after the first collection past 32 MiB live. The CLI help and `docs/getting-started.md`, section
  13, give it for two cases, each an advice from the readings, not a default: a start on a busy
  machine, which counts up as it finds the machine and keeps that count (D107), and live heaps from
  about half a GiB, where the cores less one passed the 1 GiB churn's 50 ms on the three machines
  read (D108, D109; the known limits).
- **The heap rule and its ceiling** (ADR-032 E; the administrator's decisions D92 and D94). Each
  collection places the next so that pauses take about 2.5 % of the time, a threshold of at least
  twice the live words, shrinking by at most half after four quiet intervals and giving pages back;
  a requested collection never grows it; under the reference executor it reads interpreter steps for
  time, so a seed's collections repeat. The ceiling, both semispaces' memory, is a quarter of
  physical memory by default: `--heap-limit SIZE` (`64M`, `2G`, below 4096G) sets it, and
  `--heap-fixed SIZE` holds the heap at SIZE instead, never both, for `run`, `test`, `serve` and
  `verify --fixpoint`. A size below what the image needs, or a ceiling the system refuses to
  reserve, is a usage error (a refused default is halved); what does not fit after a collection at
  the bound is heap exhaustion as before, `ResourceExhausted` under an allocation lease and the
  fatal error otherwise. Between collections one copy thread touches the idle semispace ahead of the
  next copy. Under Windows' `--zeroed-semispaces` the ceiling is at most 2 GiB.
- `mt-platform`'s foreign functions on macOS and Linux, beside Windows' (ADR-032 D.8, ADR-007 and
  ADR-024 amended; the administrator's decisions D94 and D98): the machine's memory, its cores and
  caches, the copy threads' placement and the pages a heap gives back, each behind a safe wrapper
  with a `std`-only fallback; on Windows `GetCurrentProcessorNumberEx` joins them.
- **The collector's checks in the release gate**, step 1d (ADR-032 G.4; slice WS-H6.2): at the
  machine's copy-thread counts — 1, 4, 8 and 15 on the release machine, 1, 4, 8, 63 and 127 on the
  administrator's Windows machine — the heap's tests, the image suite under both executors, GC
  stress, the comparison of every collection over the suite and the fixpoint with the serial copy as
  the oracle (a never-shipped build), C.3's determinism test under the heap rule and a fixed heap,
  and a soak with more copy threads than processors; a bounded model check of the copy's protocol
  (`copy_model`) runs with `cargo test`.
- The collector's evidence round and the build's readings, numbers only, in `RESULTS.md` (ADR-030,
  ADR-030A, ADR-031, ADR-032 G; the administrator's decisions D82 to D93 and D105 to D109): a ladder
  of samples from the administrator's buffer loop to real code and to churn over retained heaps of
  up to 1 GiB, the stores and loads a barrier would see, the barriers' cost in a spike
  (`spikes/gc-barrier`), 0.3's collector against the administrator's numbers and parallel copying on
  a branch; then the build on the three machines. Its outcome (D93): parallel copying alone, a
  shorter stop in place of no stop, the concurrent collector parked with its designs. The count-up's
  variants — salt in its scratch graph, its knee copy's length, references and `nil`, and a probe of
  more threads on a session's own collections — were read in the measuring build `count-up-knobs`
  and none is shipped (D105, D108, D109). The instruments are never-shipped builds: `gc-log`,
  `gc-census`, `copier-oracle` and `count-up-knobs`.
- The §34.4 baseline of 0.4.0 (slice WS-P9.3), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.4: the §34.4 baseline (release
  candidate 2db0c934)", the one `tools/baseline_check.py` reads: every category with the flag off on
  the release candidate over two code layouts, written L0 (L1), the criteria binding L0, 0.3.0's
  numbers beside them. The release gate's three checks cold at L0: 9.66× for 10 µs bodies on 15
  workers, 8.84× for 100 µs bodies inside one transaction and 5.27× for 10 µs bodies inside one
  transaction, against 8×, 7× and 5× (9.99×, 8.63× and 4.93× at L1, reported and not checked;
  10.95×, 9.09× and 6.01× warm). The baseline was measured twice on the same binaries, a test fix
  between the runs (D110); every reading of the third check, 4.96× to 5.62× at L0, is in that
  section.
- The Level 0 levers' study, closed without building (ADR-029; the administrator's decisions D78 to
  D81): a census over the never-shipped build `level0-bound` and an eager prototype on a branch read
  what deferred references in heap slots, borrowed read-only storage, owned reads under validation,
  cluster-aware helpers and adaptive precision could give the corpus's loops and collections. The
  prototype's calibration failed, so its numbers are information, not verdicts: no lever is built
  and nothing of it ships; the levers wait for a re-measurement on a larger corpus.
- The design records since 0.3.0: ADR-029, accepted with its study as "not built" (D81); ADR-030
  and ADR-030A, two designs of a concurrent collector, parked (D84, D93); ADR-031, their synthesis
  and shared evidence round (D85); ADR-032, the build (D93 to D109); ADR-033, zoning by age and by
  provenance with the store barrier's contract (D99 to D103), and ADR-034, sliding compaction (D102,
  D104), both Proposed, for after 0.4.0; and `docs/engine-plan.md`, the engine's next steps, the
  collector before the JIT (D82).

### Changed

- The reference executor copies with threads too, and a collection falls at the same point of a
  program's run at any thread count, by exact counts, so a seed repeats (ADR-032 C; D94); its
  collection points moved once, from 0.3's threshold rule to the heap rule's counts (E.7). Under
  either Level 0 form it copies at one thread whatever `--gc-threads` says: Level 0's decisions
  read the method cache, whose entries the heap's layout places.
- `RuntimeDiagnostics collections`' `lastLiveWords`, the collection threshold and the TLAB size read
  the words the copy copied, not the to-space's top with its chunk tails (C.3); the web tools'
  `diag.collections` alike.
- The semispaces lie 4 TiB apart (`SPACE_STRIDE` 2⁴², ADR-032 E.9), each reserving the session's
  ceiling; the image format and the runtime layout are unchanged.
- `RuntimeDiagnostics levelZero`'s record has 30 fields: `resolvedByStepBound` and
  `resolvedAtPickEnd` replace `resolvedByBound`, so a large reading tells a chain that reached its
  step bound from one whose owner gave its worker up (ADR-029 K row 10).
- The staged-conformance statement is ManyTalk 0.4's, its scope 0.3's: `StagedConformance current`
  answers the version `'0.4.0'`.
- The release gate builds the oracle in step 0, runs the collector's checks as step 1d and checks
  the version 0.4.0 in step 8; step 4's browser legs run on the candidate before the gates start
  (ADR-029 K row 8). `scripts/check.sh` runs the whole image suite under both executors, on the
  release binary (slice WS-K14).

### Removed

- The serial copy as a shipped path: `Copier`, 0.3's copy, is compiled for the tests and the
  never-shipped oracle build alone, where every collection is checked against it (ADR-032 A.2; D94).
- Support for 0.3.x: only the current series, 0.4.x, is supported (the administrator's decision
  D45).

### Fixed

- A frame's stack slots no longer keep its temporaries' old values alive once the frame is
  materialised into a `Context`, where a loop creating a block in a doit kept its first iteration's
  buffer through every collection (ADR-032 F item 1).
- `ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` failed about once in 3 000 runs under
  `--parallel`: it now waits for its message's turn, not the init turn's; the runtime and the tools
  were right (slice WS-K16).
- The tests of the committed conformance plans read a row's status from the matrix and accept
  `planned` or `passing`, where a pin of the status their own 1000-seed gate rewrites failed the
  gates of 0.2.0 and 0.3.0 (ADR-029 K row 7).
- `Level0ProgressTest`'s busy-writer test (ADR-028 J.4) no longer assumes that a site's lesson
  holds on every worker at once: its later sends run again, up to five runs, until a run opens no
  segment, each earlier segment released or recovered by interference (J.4 item 3's per-worker
  view, learnt at the worker's next classification or own lesson). It failed about 2 seeds in
  10 000 under load, in 0.3.0 too; the runtime is unchanged.
- `Level0ProgressTest`'s thrashing workload (ADR-022 H.2, H.3) now sends the guarded candidate it
  describes, `Level0Kernels sumTo:thenDatumOf:`: `Level0Fixture`'s is too cheap to be a candidate,
  so the test counted its inner send's attempts, held under its bound only by a run count kept per
  worker. It failed check.sh's debug build now and then (6 sessions in 100; 10 in 300 at 0.3.0),
  never a release build; the runtime is unchanged.
- Two documents linked into `spikes/`, which the archives do not ship; they now name those files
  as repository paths, and the package step's link check passes.

### Specification

- None consumed since 0.3.0; the specification and the matrix's 311 rows are 0.3.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **One broad Level 0 test's ordering check.** `Level0OperandTest>>testAReturnIsResolvedFirst`
  failed one seed of 1000 in the Windows gate's stage-8 soak: under `--level0=broad` an attempt a
  rewind abandoned still passes `#level0Resolving` until its shell is back (ADR-022 C.7, C.8), which
  the test's first-occurrence check does not allow. The runtime's order is correct and 0.3.0 shows
  the same (3 failures in 20 000 seeds under a second soak session; 0.4.0 2; none alone or under
  `--level0`); the test's fix follows the release (WS-K19; the administrator's decision D111).
- **What 0.4 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.3, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`.
- **The count-up's choice on large heaps.** Its knee is read on a copy of some tens of MiB and
  stopped mostly at 8 threads on the release machine, at 8 or 16 on the administrator's Windows
  machine and at 8, 16 or 32 on the administrator's Linux machine, where a heap of a GiB copies
  faster with more: rung 10's churn over 1 GiB live fails the 50 ms pause at the build's default
  (74.52, 96.43 and 84.29 ms) and passes at the cores less one (44.31, 18.83 and 26.85 ms under the
  reference executor). D94's check, the choice within 10 % of the grid's best, fails on rung 10's
  heaps on all three machines but for the Linux machine's 512 MiB under the default (1.05 times).
  From about half a GiB live give `--gc-threads` the cores less one (15 on the release machine, 63
  on a 64-core Threadripper; `MANYTALK_GC_THREADS` alike): an advice from three machines' readings,
  not a default (D108, D109). A start on a busy machine counts up short and keeps that count for the
  session: give `--gc-threads` there too (D107).
- **The probe of more threads is not shipped** (D109): trying the count-up's next step on a
  session's own full collections passed the 1 GiB churn in six of eight starts on the release
  machine, but its one-collection comparison was flattered by a heap's growth and deflated by a
  collection's place in a loop, and on the x86-64 machines its 1 GiB probe under the default went
  back in every start; it stays in the measuring build `count-up-knobs` (`MANYTALK_GC_PROBE=1`).
- **Every collection stops the world and copies the whole live heap**, so a pause grows with it:
  18 to 44 ms for 1 GiB at the cores less one on the machines read. Zoning by age and by provenance
  (ADR-033) and sliding compaction (ADR-034) are designed, Proposed, and not built; they come after
  0.4.0 and before the JIT's design round (D99, D102).
- **One attempt's large graph** collected while its attempt is open pauses longer the more threads
  copy it: on the release machine a graph of about 148 MiB live 65 ms at one copy thread, 153 ms at
  8 and 381 ms at 15, where the same graph committed takes 49 ms down to 5 ms; on the x86-64
  machines 1.5 to 2 times one thread's at 4 and 8 threads. The suspected cause is the threads'
  contention on the attempt's shared copy chunk (ADR-032 A.4); not fixed.
- **Waiting workers beside the copy.** On the administrator's Linux machine a collection with 127 −
  k stopped workers waiting beside k copy threads paused 11 to 46 % longer than with none (B.4's
  proxy, k workers and k copy threads), on the administrator's Windows machine 0 to 13 % at 63
  workers. A reading: nothing is built for it, and nothing ships for Linux.
- **The count-up's cost**: every start of `run`, `test`, `serve` and `verify --fixpoint` pays about
  11 ms on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines,
  and holds 3.5, 50 and 57 MiB more before the image loads; `--gc-threads` skips it.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor, the default of
  `run` and `test`, sizes its heap for one thread's pause (κ, 0.11 steps per copied word, E.7), so
  it holds more than the parallel executor for the same program: with 512 MiB live its collection
  threshold read 3 766 MiB on the release machine, against 1 149 to 1 378 MiB on 15 workers.
- **What broader Level 0 does not gain**, as in 0.3: loops and collections, since a block the
  compilers do not inline ends the chain where it is created and a speculative result lives only on
  the stack of the method that sent it; work inside a transaction, where nothing speculates; a send
  whose method reads storage the continuation may write, or borrowed storage (ADR-028 G.4). The
  levers that would open them were studied and not built (D81); they wait for a re-measurement on a
  larger corpus after the collector and the JIT (D82). Its gain is on several independent pure
  sends separated by stores inside one method, 3.05× for four and 4.84× for eight of 100 µs on 15
  workers; the corpus's own tests ran 8 to 9 % longer under the flag (7 to 9 % under `--level0`)
  and the soak's selection 44 % longer (32 %), as measured for 0.3 and not read again. Level 0
  needs workers: under the reference executor it gains nothing. Owned reads and borrowed storage
  under validation, speculation inside transactions, adaptive precision and finer recovery stay
  deferred (ADR-028 M rows 1a, 1c, 1d, 1h, 2).
- **What Level 0 costs with nothing to speculate.** `--level0`'s idle cost on the dispatch-bound
  `Plain` loop reads +3.29 % at L0 (+3.29 % at L1), the median of five placements (+3.14 to +3.80 %;
  0.3.0 +2.72 %, +2.57 to +3.67 %), on the release candidate against ADR-022 G.5's limit of 2 %,
  which no longer binds a release (D82; about 3 % accepted for 0.3.0, D76, and +3.65 % in the Level
  0 levers' bounded look, WS-P7.2), and `--level0=broad`'s `idle-broad` row on the `Plain` loop
  reads −4.00 to +0.13 % of `restricted`'s over three sizes and two layouts (0.3.0 −1.23 to +0.42
  %); `restricted`'s range meets 0.3.0's, and `broad`'s reaches lower. The idle costs are read again
  in the tuning after the collector and the JIT (D82).
- **The flag-off rows against 0.3.0's.** Of the baseline's 537 values beside 0.3.0's, 205 lie beyond
  0.3.0's range at both layouts, 90 of them by 3 % or more of its nearer end (11 up and 79 down,
  each by its value's own sign; 38 of the 90 the collector's `gc_costs` rows, all lower), each named
  in `crates/mt-conformance/benches/RESULTS.md`. The build's guard rows read beforehand the
  interpreter within about 2 % of its base, the reference executor's `loop` and `Plain` about 2 %
  and `send` at L1 3.4 % slower (ADR-032 G.3), accepted as read and not root-caused (the
  administrator's decision D106).
- The chain's bounds: at most eight segments, 4 096 entries of its logs and 65 536 of its owner's
  steps while it holds a buffered write. No workload measured reached the entries; the bounds are
  constants of the runtime, not options.
- On Windows the workers' spread over the processor groups and the default worker count from one
  group wait for a later Windows round (ADR-028 M row 3b; the copy threads are placed over both
  groups since 0.4); a write blocked on a peer that stopped reading ends at its send timeout, at
  most 30 s, not at a close; the x86_64 archive under ARM64 Windows' emulation is not supported.
- The tag budget: about 1.3 hours of allocating parallel callbacks on 15 workers without a full
  collection exhausts it, where such a workload collects about every half second.
- Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and while their owner is inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` writes them back; a new
  version of a class with subclasses is refused (D37, question 12); an actor an earlier evaluation
  of a browser session spawned is listed but can be closed only by that evaluation or by itself
  (ADR-017 E.2; D50).
- The archives are unsigned, the macOS one not notarised (Gatekeeper; D37, question 15) and the
  Windows one subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an authenticated
  user can spawn tasks and actors until the ledger and the actor table are full; an actor something
  still reaches, a busy actor and two actors in a request cycle stay; no TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine, 5.27× cold on the release candidate (4.93× at L1, and 4.96× to 5.62× over every reading
  at L0; D110); the administrator's 8× target is closed (D46).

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
  The limits that still hold are in 0.4.0's entry.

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
  tick (resolved in 0.2.1). The limits that still hold are in 0.4.0's entry.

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
  that still hold are in 0.4.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
