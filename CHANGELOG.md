# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### Added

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
- Tests in the running image (ADR-035 E.3, E.4, E.6, J.9; slice WS-MC2): `ToolSession`'s
  `test.run` runs SUnit tests in a turn of the session's evaluator — cancelled as an evaluation
  is —, by default the application's packages' (a package, a class or a selector narrows it,
  `kernel` true adds the kernel's), each test isolated under a time limit (10 s by default) with
  `manytalk test`'s hygiene between tests (Level 0's predictor reset, a script the test installed
  uninstalled — known by identity —, the fault-injection scope cleared, the change journal's
  recorder put back, the `Transcript` drained), also when a run is cancelled; it answers the
  counts and each test's outcome, message, stack and time, at most a thousand listed. The MCP tool
  `run_tests` (toolset 1, now 28 tools) maps onto it, reports the tests done as progress, extends
  its deadline at each test's end up to a cap for the whole run, answers a run its cap or a cancel
  ends with its partial counts, and keeps its reply within Claude Code's 50 000 characters; every
  run passes the change journal's seam as a `#testRun` entry. It is the application's quick
  check: kernel tests need `manytalk test`'s fresh process, and their failures in a live image are
  expected. `TestRunner` gains the selection, the limit (a watchdog over the test task's
  cancellation capability), the hygiene and hooks before and after each test, and records an
  isolated test's failure as data without the report of an unhandled exception. In an image served
  by `serve` or `mcp`, `runSchedule:during:` skips: a schedule script would steer every process of
  the image. Two primitives: `scheduleInstalled` and `faultClear`.
- Streamable HTTP for the MCP endpoint, `manytalk serve --mcp` (ADR-035 C.5, D.3, D.5, E.4; the
  administrator's decisions D119 and D122; slice WS-MC3): `POST /mcp` beside the browser tools on
  the same image, so that Claude Code attaches to a running image a browser tab may share. Both
  eras are served — 2026-07-28 statelessly, its `MCP-Protocol-Version`, `Mcp-Method` and
  `Mcp-Name` checked against the body (`400` with `HeaderMismatch`), and the legacy revisions in a
  session named by `Mcp-Session-Id` (`DELETE` ends it) —; a request with a `progressToken` is
  answered as an event stream of its progress and then the response, and a modern client's closing
  of the stream cancels the request. The endpoint has **a token of its own**, the MCP token,
  presented only as `Authorization: Bearer` on `/mcp` and written alone to `--mcp-token-file` (by
  default `~/.manytalk/tokens/<port>.mcp.token`, mode 0600, removed at a clean stop); each token is
  refused on the other's routes (`401` with `WWW-Authenticate: Bearer` on `/mcp`, `403` on the page
  and `/ws`). `manytalk mcp header (--token-file <file> | --port <n>)` prints the header for
  Claude Code's `headersHelper`; `--mcp-tools read` serves the read-only profile, over HTTP a
  boundary, and `manytalk mcp --mcp-tools read` the same profile over stdio; `serve --token-file`
  writes the page's URL with its token to a private file. An evaluation's limit and a test run's
  cap are at most 240 s over HTTP. Both tokens are now made by the command, apart from the image's
  body, so that a supervisor can hold them (J.9).

### Changed

- **The `Host` and `Origin` rules** (ADR-035 D.3; slice WS-MC3): every request to `manytalk
  serve` — the page, the assets, `/ws` and `/mcp` — must name the server in its `Host` header,
  `127.0.0.1:<port>` or `localhost:<port>`, else `403`, and a `/ws` upgrade or a request to
  `/mcp` carrying another `Origin` than the server's is `403`, both before any token is read: a
  page that DNS rebinding points at the loopback fails first. Browsers on the printed URL send
  both as required; a script that sends `Host: 127.0.0.1` without the port is refused.

### Fixed

- The MCP endpoint's `image_info` counts, in `changesLost`, a gap of the change records' feed that
  the same reply's `notWritten` reports — it built its information before the reply's settle and
  read 0 —, and a transcript text longer than the transcript tool's page of 10 000 characters is
  kept as several pieces, so that every page takes whole pieces and its tail, which the cursor
  passed unread, is read too (ADR-035 E.5, E.6; WS-MC1a's re-check; slice WS-MC1b).
- A settlement held at a scripted checkpoint resumes on the hold's release only (ADR-011 C.3's fix
  notes; slice WS-K28; 0.5.0's known limit). Any other wake could resume a publication held at
  `#escrowPublishBeforeAcceptance` or `#escrowPublished` before its release — under the parallel
  executor a wake left over for the producer's next park (under `--level0` the one a helper sends
  after its owner went on), under either executor a cancellation request —: from `#escrowPublished`
  the producer went on to settlement, and from `#escrowPublishBeforeAcceptance`, once the recipient
  had abandoned the endpoint, it completed without arriving at the hold again. The latter failed
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` about one seed
  in 30 000 to 90 000 at 63 workers under `--level0`, in 0.4.0 and 0.5.0 alike. A program
  without a `ScheduleScript` runs as before.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction — a full collection
compacts the heap in place where its copy would not fit under the ceiling, so that `--heap-limit`
holds a live set up to about 98 % of itself where 0.4 held half — beside 0.4's parallel copy, which
the heap keeps wherever the copy fits; on Windows the ceiling bounds the commit charge too; the
collector's settings changed at run time, the System reporter and the browser's pane menus, and
application projects; the language and Level 0's two forms as in 0.4. For macOS on Apple Silicon and
Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4. Built with
rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip`, which replace 0.4.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over 1000
seeds passed every step on the release machine, and on the administrator's Windows machine every
step but one seed of stage 7's soak (a scripted test's checkpoint passed by a leftover wake, below;
WS-K28, D128), once slice WS-K27 had fixed three stale checks of the tools and tests; ADR-034
accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104). A full collection
  may compact the heap in place instead of copying it: a parallel mark into a bitmap of live words
  on the copy's threads, new addresses from prefix sums over regions and blocks (side tables of
  2.2 % of the carved words, no forwarding word), and the regions slid in the order their waits
  allow, every reference rewritten in the same pass. It stops the world as the copy does, adds no
  barrier, and lays the heap out the same at any thread count, so that a seed's collections still
  repeat under the reference executor; an image's save still copies.
  `--gc-compact never|auto|always` (`MANYTALK_GC_COMPACT` when the option is absent) chooses for
  `run`, `test`, `serve` and `verify --fixpoint`: `auto`, the default (below), `never` the copy
  alone, as in 0.4, and `always` a compaction at every full and requested collection.
- `RuntimeDiagnostics collectGarbageCompacting`, a requested collection that compacts and gives
  memory back — for an application about to go idle — whatever `--gc-compact` says but `never`,
  where it copies (the administrator's decision D117 keeps the name); and
  `RuntimeDiagnostics compactions`, the compactions' record: their count, the last and the longest
  pause, the words live and moved, the dense prefix, the threads, the setting, the switches and the
  side tables' words (ADR-034 B.4).
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; the
  administrator's decision D120): `RuntimeDiagnostics copyThreads:` sets the copy threads, at most
  the processors the process may use less one, and `compactionSetting:` the compaction's setting,
  `never` only where the heap holds what `never` from the start would; `RuntimeDiagnostics heap` and
  `seed` read the heap and the session's seed. Any code of the image may call them, as VisualWorks'
  `ObjectMemory` settings are open; `SECURITY.md` says what that allows.
- **The System reporter**, a view of the web tools (slice WS-E10.2): the options the session runs
  with, the heap now, the count-up's result and the counts (`diag.system`), the buttons **Collect
  garbage** and **Collect garbage, compacting**, and the copy threads and the compaction's setting
  changed while the session runs (`system.set`).
- **The browser's pane menus** (slice WS-E10.1): every list has a menu, its ▾ button or its context
  menu, holding the tool bars' former buttons, an entry that does not apply shown disabled; Find
  class (a prefix, capitals as `OC`, or a substring), Class references, the classes' Flat/Hierarchy
  switch, and New and Remove protocol, an empty protocol kept in the tab.
- **Application projects** (ADR-035 B; the administrator's decisions D119 and D121): a directory
  with a `project.st` (`Project { #name : 'Shapes', #sources : 'src' }`) whose packages build over
  the kernel's corpus; `--project <dir>` and `--kernel <dir>` for `build`, `verify`, `run`, `test`,
  `serve` and `lint`, and `build` and `verify` over several roots; the image `build/<name>.mtimage`,
  every build's image written atomically; the kernel booted alone and the application's methods,
  facilities and class-side `initialize` loaded after it in ordinary processes. An application's
  extension of a kernel class adds only selectors the class does not understand (D121), and under
  `serve --project` the browser writes back the application's packages alone, every change of the
  kernel's code refused before effect. The example project is `examples/shapes`.
- **[The command line](docs/cli.md)**, a page of its own (the administrator, 2026-11-19): every
  `manytalk` command, the runtime options with their values, defaults, environment variables and
  references, each command's own options, the variables the shipped binary and the measuring and
  test builds read, the features, the exit statuses and the diagnostics that report the options in
  effect; `tools/cli_doc_check.py`, run by `scripts/check.sh`, fails when the page and the sources
  part.
- **The MCP endpoint, in the image and not yet reachable** (ADR-035 C, D.5, E, J.9; the
  administrator's decisions D119 and D122): the corpus package `Mcp-Server`, a JSON-RPC 2.0 handler
  over `Json` for both eras of MCP, with 27 tools over `ToolSession`, the resources, the
  instructions, workspaces as durable tool sessions, and the change journal's seam,
  `ChangeJournal record:`, a no-op for now. No carrier runs it in this release: standard input and
  output (`manytalk mcp`) and HTTP come with the MCP release, which follows this one (D119).
- **The store site** (ADR-033 B; the administrator's decision D101; slice WS-Z0): every store of an
  oop slot passes one function, `SharedHeap::store_site`, the contract a young zone or a concurrent
  marker would fill and the JIT takes, shipped as a no-op, the shipped machine code unchanged. The
  test build `barrier-verify` checks at every collection that no store bypassed it, and
  `scripts/check.sh` runs the image suite under it.
- **The sliding compaction's checks**, in the release gate's step 1d and in `scripts/check.sh`
  (ADR-034 E.4): with every collection compacting (`--gc-compact always`), GC stress under both
  executors, the comparison of every collection over the suite and the fixpoint with the
  never-shipped oracle's, and C.3's determinism test under the heap rule and a fixed heap, under
  both Level 0 forms; in the test builds the heap verifier after every compaction and a serial slide
  of its own as the layout's oracle.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (ADR-034 E, ADR-033 D;
  nothing of them ships): the compaction against the copy on the release machine and on the
  administrator's x86-64 Windows and Linux machines — per counted sample and setting, under the
  default ceiling and under ceilings of 1.25 to 3 times a sample's peak live words, the pause per
  live MiB from 10 MiB to 1 GiB at 1 to 127 threads, the switch and the return, Windows' arm; and
  for zoning what young and old zones would copy and record and the store barrier's costs on arm64
  and x86-64 (`spikes/gc-barrier`). The measuring builds `gc-log` (each collection's method, a
  compaction's phases, its chains and its words moved), `compact-regions` and `worker-groups`
  (below) never ship.
- The §34.4 baseline of 0.5.0 (slice WS-P11), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.5: the §34.4 baseline (release
  candidate d8f129a0)", the one `tools/baseline_check.py` reads: every category with the flag off on
  the release candidate over two code layouts, written L0 (L1), the criteria binding L0, 0.4.0's
  numbers beside them. The release gate's three checks cold at L0: 9.90× for 10 µs bodies on 15
  workers, 8.87× for 100 µs bodies inside one transaction and 6.12× for 10 µs bodies inside one
  transaction, against 8×, 7× and 5× (10.09×, 8.92× and 6.01× at L1, reported and not checked;
  11.05×, 9.17× and 6.15× warm).
- The design records since 0.4.0: ADR-035, Claude Code sessions with a running image, Proposed, its
  questions decided (D119, D122); ADR-033's and ADR-034's amendments by their slices.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; the administrator's decisions D104, D113 and
  D116): a full collection compacts where its copy would not fit under the ceiling, and the heap
  rule's threshold may reach the ceiling less the side tables, about 0.98 of it. So `--heap-limit`
  holds a live set up to about 98 % of itself where the copy held half, and a heap whose live words
  lie between a quarter and half of the ceiling compacts at twice its live words where the copy
  collected ever more often. While the threshold stays within half the ceiling less a few MiB the
  heap copies and keeps its pages as in 0.4 — every counted sample at the default ceiling does —;
  past it the idle semispace's pages are given back, and once the live words fall back the heap
  copies again. A ceiling is refused only below the image and its side tables, about 1.02 times the
  image, where 0.4 needed twice the image; `--heap-fixed` copies under `auto`, and under `always`
  holds about 1.02 times its size instead of twice.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; the
  administrator's decisions D124 and D125). Windows charges every page the heap commits, touched or
  not: under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. A pause whose charge would pass the ceiling
  gives back the excess alone, the pages never touched first, and a pause within it gives nothing
  back; a copy commits its to-space ahead only within the room the ceiling leaves and past it on
  demand, so that it passes the ceiling by at most the words it copies and a 16 MiB step, a refusal
  there ending the process inside the copy. The side tables are reservations of their own, committed
  ahead of a compaction's mark and decommitted when the heap gives them back, and under `auto` with
  a ceiling a copy the system refuses to commit compacts instead of ending the process (ADR-034 A.9,
  C.4). Nothing changes on macOS and Linux, nor under `--heap-fixed`.
- **`--zeroed-semispaces` holds half the ceiling a semispace** (the administrator's decisions D125
  and D126): its commit is the ceiling's, 2 GiB at most, where it was 4.3 GiB, with the side tables'
  1.1 % of the ceiling above it once the heap has compacted; the live set it holds stays below half
  the ceiling, and a ceiling below twice the image is refused.
- **Windows' workers** (the administrator's decision D123; ADR-024's section "Windows' processor
  groups for the workers", slice WS-N5): the parallel executor's default stays one processor group's
  processors less one, 63 on two groups of 64, and Windows places the workers at every count,
  `--workers` 65 and more included. In WS-N5's readings Windows spread the default over both groups
  itself and no spread by rule was faster; the measuring build `worker-groups` keeps one for later
  readings.
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25): a runtime option before `build`, `inspect`, `convert` or `lint`, or given to `verify`
  without `--fixpoint`; `--seeds` or `--timeout` given to `run`, `serve` or `verify --fixpoint`;
  `test -o <file>` without `--coverage`. Each message names the option and where it applies.
- The staged-conformance statement is ManyTalk 0.5's, its scope 0.4's: `StagedConformance current`
  answers the version `'0.5.0'`.
- `scripts/check.sh` and the release gate run their checks side by side, the same checks with the
  same flags (slice WS-K22): `check.sh`'s test binaries within three quarters of the memory beside
  its clippy runs and Python checks; the gate's short steps first, the three stage gates' runs and
  step 1d side by side, then their judging in order. The stage soaks keep 1000 seeds (the
  administrator's decision D112).
- The documents' history moved out of the way (the administrator, 2026-11-17): the entries of this
  file before 0.4.0 are compressed, each release's tag holding its full entry; `docs/roadmap.md`
  states where things stand and what comes next, and the decision log is `docs/decisions.md` (slice
  WS-K20).

### Removed

- Support for 0.4.x: only the current series, 0.5.x, is supported (the administrator's decision
  D45).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5, C.3,
  J.2; slice WS-K23). A driver could claim a member between its predecessor's establishment and the
  move of the family's frontier, and start it as a candidate that read past its predecessor's write
  and was re-executed. The commit was right, but
  `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` counted one grant too many
  about one seed in 5 000 to 10 000 under the parallel executor at 15 workers, since 0.1.0.
- A request that fitted after the collection its worker led could be out of memory —
  `ResourceExhausted` under a lease, the fatal error in plain code — under several workers near a
  bound, the released workers' TLAB refills taking the room first: the request is now carved inside
  the round it led (ADR-032 E.8 as amended; slice WS-RC2).
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4 as
  amended; slice WS-R1P.10; 0.4.0's known limit): with helpers the copy claims a scan item's
  labelled objects in a batch, one compare-and-swap for as many as fit, where every object took one
  on its label's one chunk word. Inside its attempt G.2's graph of 128 MiB pauses 5.19 ms at 15 copy
  threads on the release machine, where 0.4.0 paused 375 ms, and 4.6 ms at 63 on the administrator's
  x86-64 Windows machine, where 0.4.0 paused 53 ms; one thread's layout is 0.4.0's byte for byte.
- `Level0Case>>assertResolvedIn:`, the order check of `Level0OperandTest` and the barrier rows, and
  under `--level0=broad` `seg14` and `Level0BarrierTest`'s row 10 look for the resolution after the
  region's first issue: an attempt a rewind abandoned still passes `#level0Resolving` until its
  shell is back (ADR-022 C.7, C.8; slices WS-K19 and WS-K21), which failed
  `testAReturnIsResolvedFirst` one seed in 1000 in 0.4.0's Windows gate (its known limit). The
  runtime is unchanged.
- Tests that could fail while the runtime is right, each made robust with its property unchanged
  (slice WS-K21): three of `mt-heap`'s unit tests under `--release`, the property suite's heaps
  (128 MiB semispaces, so that it peaks at 5.5 GB instead of 76.6 GB under cargo's 16 test threads),
  and `withoutLevelZeroDo:`'s test, which takes its window again until one counts no candidacy.

### Specification

- None consumed since 0.4.0; the specification and the matrix's 311 rows are 0.4.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences;
  `RESULTS.md`, "Sliding compaction: the release machine's readings" and "Sliding compaction on
  x86-64"). At the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine (the 1 GiB churn 125 ms against 63 on 15 workers) and
  about 1.6 times at one thread; on the administrator's Linux machine 1.3 to 1.6 times at 15 threads
  and 1.0 to 1.35 from 63, and on the administrator's Windows machine, whose copy runs about twice
  the Linux machine's rate, 1.6 to 3.0 times from 32 threads. Rung 11's small heaps compact in 5 to
  7 ms. At the default ceiling no counted sample compacts. Under a ceiling that holds a large heap
  between a quarter and half of it the heap pays one longer pause rather than more collections (the
  1 GiB churn under three times its peak live words: 193 ms, where 0.4's copy paused 55; D116), and
  below about twice the live words, where 0.4 could not run, memory is paid with pause: reported,
  not counted against the administrator's 50 ms and 5 % (ADR-034 question 6; D104).
- **A heap that slides nearly whole waits in one long chain** (ADR-034 A.4; WS-P10.2's finding, not
  looked into, D75): where nearly every word of a large live set moves — the `switch` row's
  compactions of 42 to 73 M words on the x86-64 machines — the regions wait on each other in chains
  of up to 35 402 regions, and the slide runs near one thread's rate, up to 159 to 282 ms on 8 to 16
  threads (0.33 to 0.56 ms per live MiB, where the `compact` row's shorter chains slide at 0.05 to
  0.09).
- **Windows gives pages back slowly** (WS-P10.2's finding): on the administrator's Windows machine
  the switch's decommit of the idle semispace, 45 to 59 M words, takes 16.5 to 30.6 ms of its 21 to
  42 ms pause, and the give-back after the live words drop 26 to 35 ms — about 1.5 times the Linux
  machine's time a word and several times the release machine's (1.5 to 2.9 ms for 50 to
  67 M words). The commit cap's give-backs pay that rate inside their pauses.
- **A copy chunk for every open attempt's label** (ADR-032 A.4; WS-RC4's finding): each label open
  at a collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open
  attempts carve about 500 MiB for 28 MiB live. That carve is the copy's worst case, which makes
  `auto` compact where the copy would fit (at 256M seven collections of seven, at 1G three of seven;
  D118), and on Windows it is what the commit cap gives back. A smaller first chunk for a label
  would shrink all three; not built.
- **On Windows the commit charge may still pass the ceiling** (ADR-034 C.6): inside a copy by at
  most the words it copies and a 16 MiB step, within it again by that pause's end; inside a
  compaction that `auto` chose without a switch by the side tables' share, up to about 2.2 % of the
  carved words, beside the idle semispace's commit; and through side tables held across a capped
  copy. Under `--zeroed-semispaces` the side tables lie above the ceiling's commit once the heap has
  compacted, about 1.1 % of it (D126).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read, a compaction longer (above). Zoning by age
  and by provenance (ADR-033) is designed, its prototypes — an image zone, then tenuring — built and
  read on a branch that never merges, and not built: the administrator decides its build on those
  readings (D114). The concurrent collector stays parked (D93).
- **The count-up's choice on large heaps** (D108, D109). Its knee, read on a copy of some tens of
  MiB, stops mostly at 8 threads on the release machine, at 8 or 16 on the administrator's Windows
  machine and at 8, 16 or 32 on the administrator's Linux machine, where a heap of a GiB copies
  faster with more: rung 10's churn over 1 GiB live failed the 50 ms pause at the default in 0.4.0's
  readings (74.52, 96.43 and 84.29 ms) and passed at the cores less one (44.31, 18.83 and 26.85 ms
  under the reference executor). From about half a GiB live give `--gc-threads` the cores less one
  (15 on the release machine, 63 on a 64-core Threadripper; `MANYTALK_GC_THREADS` alike): an advice
  from three machines' readings, not a default. A start on a busy machine counts up short and keeps
  that count for the session: give `--gc-threads` there too (D107). The probe of more threads on a
  session's own collections is not shipped (D109).
- **The count-up's cost**: every start of `run`, `test`, `serve` and `verify --fixpoint` pays about
  11 ms on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines,
  and holds 3.5, 50 and 57 MiB more before the image loads; `--gc-threads` skips it.
- **Waiting workers beside the copy.** On the administrator's Linux machine a collection with 127 −
  k stopped workers waiting beside k copy threads paused 11 to 46 % longer than with none, on the
  administrator's Windows machine 0 to 13 % at 63 workers: a reading, nothing built for it, and
  nothing ships for Linux.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor, the default of `run`
  and `test`, sizes its heap for one thread's pause (κ, ADR-032 E.7), so it holds more than the
  parallel executor for the same program: with 512 MiB live its collection threshold read 3 766 MiB
  on the release machine, against 1 149 to 1 378 MiB on 15 workers (0.4.0's readings).
- **What 0.5 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.4, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`.
- **An application project overrides nothing of the kernel** (D119, question 4; D121): an extension
  adds only selectors its kernel class does not understand, and a project's class or global named
  like a kernel global is refused, until parcels give overrides a home.
- **What broader Level 0 does not gain**, as in 0.4: loops and collections, since a block the
  compilers do not inline ends the chain where it is created and a speculative result lives only on
  the stack of the method that sent it; work inside a transaction, where nothing speculates; a send
  whose method reads storage the continuation may write, or borrowed storage (ADR-028 G.4). The
  levers that would open them were studied and not built (D81). Its gain is on several independent
  pure sends separated by stores inside one method, 3.05× for four and 4.84× for eight of 100 µs on
  15 workers, as measured for 0.3; Level 0 needs workers, and under the reference executor it gains
  nothing.
- **What Level 0 costs with nothing to speculate.** `--level0`'s idle cost on the dispatch-bound
  `Plain` loop reads +2.98 % on the release candidate, the median of five placements (+2.46 to
  +4.29 %; 0.4.0 +3.29 %), against ADR-022 G.5's limit of 2 %, which no longer binds a release
  (D82), and `--level0=broad`'s `idle-broad` row on the `Plain` loop reads −0.61 to +0.28 % of
  `restricted`'s over three sizes and two layouts (0.4.0 −4.00 to +0.13 %); read again in the
  tuning after the collector and the JIT (D82).
- **The flag-off rows against 0.4.0's.** Of the baseline's 537 values beside 0.4.0's, 184 lie
  beyond 0.4.0's range, 61 of them by 3 % or more (38 up and 23 down), against 94 and 14 that
  0.4.0's own two runs on the same binaries put beyond each other's; each is named in
  `crates/mt-conformance/benches/RESULTS.md`, among them the collector's root-set pauses at the
  base, 8 to 14 % longer, named beside the image's 8 % growth, and the members inside a
  transaction, faster.
- The chain's bounds: at most eight segments, 4 096 entries of its logs and 65 536 of its owner's
  steps while it holds a buffered write. No workload measured reached the entries; the bounds are
  constants of the runtime, not options.
- **A scripted checkpoint can be passed by a leftover wake-up** (D128; slice WS-K28's finding):
  under `--parallel --level0`, a process that a test's `ScheduleScript` holds at a checkpoint can be
  resumed by a wake left over from its earlier park and run past the hold. The conformance test
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` then fails with
  "Assertion failed", about once in 30 000 to 90 000 seeds at 63 workers and more often with fewer;
  it failed seed 701 of the Windows gate's stage-7 soak. Only tests that install a `ScheduleScript`
  can see it, programs never; 0.4.0 has it too. The fix follows 0.5.0.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s,
  not at a close; the x86_64 archive under ARM64 Windows' emulation is not supported.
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
  still reaches, a busy actor and two actors in a request cycle stay; any code of the image may
  change the collector's settings at run time (D120); no TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine, 6.12× cold on the release candidate (6.01× at L1); the administrator's 8× target is
  closed (D46).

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
