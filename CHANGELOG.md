# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### Added

- **`THIRD-PARTY-NOTICES.txt` in the repository, beside `LICENSE`** (the administrator's decision
  D161; ADR-021 G.1 as amended; slice WS-K52): the third-party notice for both release targets,
  macOS arm64 and Windows x86_64, in one file — the texts the targets share once, each crate naming
  the targets that link it —, written by `tools/third_party_notices.py combined` and regenerated
  by its `refresh`; `scripts/check.sh` fails while the tracked file is not what the generator
  writes for the toolchain, the list and the records, and warns, naming the refresh, while the
  toolchain is not the list's (D154). The README's Documentation section names it. Each archive
  still carries its own target's notice beside its `LICENSE`, written at packaging.
- **The measuring build `interp-stats` and J0's first reading: where the interpreter's time
  goes** (the engine plan's step J0, the administrator's decision D163; slice WS-J0A). A Cargo
  feature, off in every shipped build, counts the interpreter's events — bytecodes by opcode,
  sends with the method cache's hits and misses and every send site's receiver classes, primitives
  by name, activations, returns, allocations, the store site's calls, polls and safepoints — and
  the barrier's checks, reported under `MANYTALK_INTERP_STATS`. With the release machine's
  samples it divides an average step's time among dispatch, sends, returns, barriers,
  primitives, allocation, polls and the method cache, and gives the headroom a compiler could
  take (`crates/mt-conformance/benches/RESULTS.md`, "Where the interpreter's time goes (J0;
  WS-J0A)"). The spike `spikes/jit-floors` measures the floors compiled code would pay.
- **J0's spike read: a baseline JIT on arm64 against T0's interpreter** (ADR-036 E, the
  administrator's decisions D163 and D164; slice WS-J0C). The spike — arm64, the `Plain` mode, every
  method compiled at its first activation onto the interpreter's own frames, with every cost ADR-036
  E.3 names on the rows' paths — was built on a branch that never merges; what lands is its
  readings. Against main's release build (T0's interpreter), at both layouts, the JIT takes 0.17 of
  `Plain`'s time, 0.09 of `loop`'s, 0.07 of `send`'s and 0.45 of `block`'s, which exits to the
  interpreter every iteration; no row is slower; an exit and its re-entry cost 17 to 24 ns; the same
  binary with the JIT off reads 1.01 of main's. The image suite agrees with the reference executor
  under the exit stress; with the JIT on, one test differs, found order-dependent and not the
  spike's. By ADR-036 E.6's thresholds, fixed before any number, the spike reads go; the zero-floor
  bound of the reference suite's ten heaviest tests is 2.03×. The readings were taken under the
  release machine's light background load, in D150's form, and checked by an independent review;
  J0's go/no-go is the administrator's (`crates/mt-conformance/benches/RESULTS.md`, "J0C: the JIT's
  spike (WS-J0C)"; ADR-036's notes of the slice).
- **The JIT's first part, behind `--jit on` (off by default)** (ADR-036 F's J1a; the
  administrator's decisions D164 and D167; slice WS-J1a). `run`, `test`, `serve`, `mcp` and
  `verify --fixpoint` take `--jit on|off` (and `MANYTALK_JIT`); `on` needs the parallel executor —
  with the reference executor, the default, it is a usage error. A process outside transactions and
  Level 0 then runs each method and block, at its first activation, as arm64 code compiled from its
  bytecodes onto the interpreter's own frames: the straight-line stretches between sends compiled —
  temporaries, instance variables through ADR-002's check inline, literals and sealed globals, the
  special selectors' SmallInteger and identity cases, jumps with their polls, closures' creation —,
  every send and return an exit to the interpreter, which executes it, compiled code going on at the
  next instruction. A new crate, `mt-jit`, holds the encoder (its golden encodings checked against
  the system's assembler by `tools/a64_golden_check.py`), the templates and the entry; the code goes
  into one `MAP_JIT` region of `mt-platform`'s (`CodeRegion`), W^X per thread; elsewhere than macOS
  on arm64 the session runs interpreted with one notice. For every build, the JIT off included,
  the process's two stacks are `mt_core::Stack`s with `#[repr(C)]` headers and the frame record is
  `#[repr(C)]` with a code field (ADR-003's amendment); ADR-007 gains `mt-jit` as a fourth crate
  that may hold `unsafe`, `mt-core`'s stack type and `mt-platform`'s executable memory.
  `MANYTALK_JIT_STRESS=exit`, a test setting, exits at every entry point. The answers, exceptions
  and step counts are the interpreter's; compiled sends and returns follow in slice J1b. With the
  JIT off, its guard rows read 0.96 to 1.04 of main's at two layouts, no row above 1.03 at both
  (`Plain` 1.00 to 1.01); with it on, `loop` takes 0.09 of main's time, `Plain` 0.92, and the
  send-heavy programs 1.05 to 1.08, every send two exits until J1b (`RESULTS.md`, "J1a: the
  flag-off guard rows (WS-J1a)"). On the administrator's Windows machine (x86-64; slice WS-W4) the
  JIT stays off with its one notice, the image suite under `--jit on` agrees with the reference
  executor, and the guard rows read 0.97 to 1.04 of main's before J1a, none above 1.03 at both
  layouts (`RESULTS.md`, "J1a on the administrator's Windows machine (WS-W4)").
- **The JIT's second part: compiled sends and returns, behind `--jit on`** (ADR-036 F's J1b; the
  administrator's decisions D164 and D167; slice WS-J1b). A send in compiled code tries its
  worker's inline cache — the receiver's class index and the code-modification epoch it was filled
  under, held as data, never an oop — and pushes the callee's frame record and enters its code; on
  a miss it calls the interpreter's own send (its prelude, lookup, primitives, markers,
  `doesNotUnderstand:`), entering at once the code of a method or block the send activated, so
  that blocks run compiled as methods do. A return pops its frame and goes on in its caller's
  code, found in the worker's own table by the send site the caller's record names; a marker, a
  handler list or a caller without code leaves it to the interpreter. The outer temporaries' stores
  are compiled too. The code is shared by the workers: one code table per session, a method
  compiled once and published under the table's lock, an `isb` before a worker's first jump into
  newer code (ADR-015's new hand-over row H11), the table holding its methods weakly; when the code
  budget or the table is full, the region is flushed whole in a world stop
  (`MANYTALK_JIT_CODE_BUDGET`, 16K to 1G, `64M` by default). `MANYTALK_JIT_STATS` writes the JIT's
  counts, exits by cause among them, as a command returns. The answers, exceptions and step counts
  stay the interpreter's; `--jit off` is still the default. With the JIT off its guard rows read
  0.97 to 1.03 of main's at two layouts, no row above 1.03 at both; with it on, one worker, `send`
  takes 0.08 of main's time, `Plain` 0.29, json 0.41 and the compiler 0.52, where J1a read 0.77,
  0.92, 1.07 and 1.05 (`RESULTS.md`, "J1b: the guard rows and the JIT on (WS-J1b)"; readings under
  the night's light load).
- **The JIT's correctness runs as gates of `scripts/check.sh`** (ADR-036 F's J1c, B.8, B.11; slice
  WS-J1c). The reference executor's whole suite writes its results file, the oracle, and three
  lanes then run side by side with `--jit on`: the differential — the image suite and the stage-6
  soak's selection over 20 seeds under `--parallel --jit on`, the Level 0 workloads' digests over
  50 seeds, and ADR-036 E.5's rows answering their final state, `Plain`'s whole state (its Array,
  its maximum, its OrderedCollection) among them, which its timed doit never checked —; the exit
  stress with the flush under a 1M code budget and GC stress moving methods (the frozen code region
  off); and the verifying binary with the JIT on, so that the bypass test, the region's write guard,
  `--gc-compact always` and the heap verifier see compiled code. `tools/level0_diff.py` pairs each
  run with the oracle — every outcome and message equal, the whole suite run, each run's JIT having
  compiled and entered compiled code, the stress lane's budget and exit stress having moved their
  counts, no setting reported ignored — and gains `results --complete-pair`, `--selected-pair`,
  `--jit-stats` and `--jit-count`, `workloads --form jit` and `rows`. The step adds about 200 s; on
  macOS on arm64 it never skips, and elsewhere, where `--jit on` runs interpreted until slice J2, it
  prints the notice and skips. Two changes to the binary serve it, neither on the send or return
  path: a `MANYTALK_GC_STRESS` that is no whole number (`10k`, `1e4`) is reported on standard error
  and ignored, as the JIT's own settings are, where before it was dropped unseen; and
  `MANYTALK_JIT_STATS`' line ends with `gc_stress`, the collections GC stress forced, counted in the
  allocation's stress branch alone. Seeded for the slice and never committed, a wrong
  answer under the JIT, a store past the store site's recorder and a flush that kept the inline
  caches were each caught; a wrong `\\ 100` on large integers passed every suite and was caught by
  `Plain`'s final state alone. No compilation changed: the flag-off path is as J1b left it. Read
  with the JIT on beside the JIT off in one binary, at one worker and at 15 (one hold under load,
  `RESULTS.md`'s J1c section), J1b's gains held: `Plain` at 0.28 to 0.29 of its time, the
  compiler at 0.50, json at 0.40, and 15 workers within about 5 % of one. On the
  administrator's Windows machine (x86-64; slice WS-W5) J1b and J1c build and their tests pass, the
  image suite under `--jit on` agrees with the reference executor, the step's detection, run by
  hand, skips there with the notice, and with the JIT off the guard rows read 0.95 to 1.03 of
  J1a's, none above 1.03 at either layout (`RESULTS.md`, "J1b and J1c on the administrator's
  Windows machine (WS-W5)").
- **The JIT's x86-64 half, written on the release machine** (ADR-036 F's J2, its first part; slice
  WS-J2a). An x86-64 encoder (`crates/mt-jit/src/x64.rs`) and templates for everything J1a and J1b
  compile (`compile_x64.rs`), on Microsoft's x64 convention — compiled code reaches its helpers and
  other methods by jumps, so that every `call` is paired with its `ret` (CET's shadow stacks) —,
  B.6's synchronisation by `cpuid`; both architectures share one analysis of a method, so that they
  give it the same entry points and continuations, and the arm64 bytes are unchanged. Windows gets
  its code region: one section backed by the paging file, mapped writable for the compiler and
  executable for the workers, refused with C.1's notice when the process's Arbitrary Code Guard
  prohibits dynamic code; compiled code reaches the heap's reservation arm below its bump pointer
  (B.7). An x86-64 build compiles with the new templates, so `--jit on` runs compiled code on
  Windows on x86-64; Windows on arm64 keeps compiling and runs interpreted with the notice (B.9).
  Nothing x86-64 was executed: the golden encodings and a golden listing of every instruction the
  templates emit for a set of methods (`crates/mt-jit/golden/x64.lst`) are checked against the
  system's assembler by `tools/x64_golden_check.py` (`scripts/check.sh` lane P), and the tests
  that run compiled code, and `scripts/check.sh`'s JIT gates, now run on Windows on x86-64 too,
  at the first visit to the administrator's Windows machine (ADR-036's notes of the slice list
  its runs). The flag-off path is unchanged. `docs/cli.md` names where the JIT compiles; ADR-007
  and ADR-024 record the seven `kernel32` functions.
- **The JIT's x86-64 half run on the administrator's Windows machine, with unwind data** (ADR-036
  F's J2; slice WS-J2b, its first visit). J2a's visit list ran on Windows on x86-64 as written: the
  six crates' tests (every test that runs compiled code among them, none skipped), the eval with
  the release machine's counts, the image suite under `--jit on` at 63 workers, at one and with
  zeroed semispaces, the exit stress under a 1M budget with GC stress and the verifying binary —
  each outcome the reference executor's —, `scripts/check.sh` whole with the JIT's gates, and the
  ARM64 build; the process's Arbitrary Code Guard is read and the region mapped, and no run with
  the JIT on prints C.1's notice. After the independent review of J2a, the region registers its
  unwind data on Windows on x86-64 (`RtlAddFunctionTable`, removed by `RtlDeleteFunctionTable`),
  so that a stack walk from compiled code or a helper reaches the frames that entered it; the ACG
  test also meets the system's own refusal (error 1655); `scripts/check.sh` decides where the
  JIT's gates run by rustc's host triple. No code byte changed, the arm64 bytes are J2a's, and the
  flag-off path is unchanged; ADR-036's notes of the slice list both runs, ADR-007 and ADR-024
  the two functions.

- **The JIT on the administrator's Windows machine: the readings, and the review's two notes**
  (ADR-036 F's J2; slice WS-J2c, its readings visit). The compiled code's unwind range now begins
  at an `int3` the region writes just before its first byte, so that no method's first byte begins
  a function, which Windows' unwinder may take a jump back to for a tail call (the follow-up
  review's note 1; no trampoline or compiled byte changes). A new Windows test unwinds by
  `RtlVirtualUnwind` from every instruction of the trampolines and of two compiled methods — the
  entry's prologue, the exit's epilogue, the helper trampoline and its tail, every jump form
  compiled code uses — and finds each unwind reaching the frame that entered the region (note 3).
  On Windows on x86-64 the six crates' tests, the image suite under `--jit on` against the
  reference executor and the exit stress ran again on the slice's tip, every outcome the reference
  executor's (ADR-036's notes of the slice list them with their exit statuses).
  J2's readings visit read W5's rows on one worker, the JIT off against `--jit on` in one binary at
  two layouts, `Plain` and the two programs at 15 workers besides, in one hold under the machine's
  floor rule: no row flagged, the JIT on below the JIT off in every row — `loop` 0.048 of its time,
  `send` 0.067, `Plain` 0.30, json 0.40, the compiler 0.52, `Float` 0.86 —, every answer the
  reference executor's, and the JIT's counts those of arm64.
  `crates/mt-conformance/benches/RESULTS.md` gains the section "J2: the JIT on the administrator's
  Windows machine (WS-J2b, WS-J2c)", J2b's flag-off guard rows beside these readings. The arm64
  bytes and the flag-off path are unchanged.
- **Level 0 stays interpreted under the JIT, recorded with its tests** (ADR-036 D.4 (b), the
  administrator's decision D164 (3); slice WS-J4). `--level0` or `--level0=broad` beside `--jit on`
  runs with no compiled code and no notice of its own (where the system gives no code region, as on
  Linux, the notice that the JIT is off still appears): `run_for` gives every quantum of a Level 0
  session to Level 0's modes before it tests the JIT, and `run_jit` is the only way into compiled
  code — a block's activation, a primitive's sends, `perform:`, callbacks and the processes a
  program creates all go through that dispatch (ADR-036's notes of the slice list each). Two tests
  read the JIT's own counts at zero under both forms, in the interpreter and through the binary
  (`MANYTALK_JIT_STATS`' `compiled=0`), while the same doits compile under `--jit on` alone; a
  seeded change that tests the JIT first fails both. `docs/cli.md` says what the two flags do
  together; ADR-022 and ADR-028 record the decision. No code path changed.
- **The JIT compiles code inside a transaction's attempt, on arm64, behind `--jit on`** (ADR-036
  D.3 and F's J3, its second part; slice WS-J3b1). A method is compiled once per mode it runs in —
  `Plain` outside attempts, `InAttempt` inside —, each compilation a code-table entry of its own,
  and the mode is part of every stamp compiled code trusts: bit 31 of a frame's code field, which
  a flush count leaves free, marks `InAttempt` code, so that a turn looks up again a frame stamped
  in the other mode and a compiled return into a caller of the other mode exits (B.10 amended).
  `run_for` sends an attempt's quanta to `run_in_attempt`, which runs `run_jit::<InAttempt>` with
  the session's JIT on and outside Level 0 — on arm64, and on x86-64 since slice J3b2 (below) —,
  else the attempt's own
  interpreter; a quantum whose process enters or leaves an attempt without a mode switch ends and
  is dispatched again, and a worker without its JIT runs the mode's own interpreter, never
  `Plain`'s. `InAttempt` code compares the code epoch (ADR-019 B.10) with the attempt's inline —
  at an inline cache's hit, after a backward jump's poll, at a sealed binding's read —, a change
  going to the interpreter, which retries the attempt; its sends miss their caches into the
  interpreter's send in the attempt's mode (the effect gate on primitives, H.1). A store into an
  instance variable or an outer temporary is made inline when the attempt's innermost label
  allocated the object — a window, the label's range of its last hit, copied into the worker's
  context at the entry and after every call into the runtime — and otherwise through a helper that
  makes the interpreter's owned store, its undo entry included, leaving the frame as the
  interpreter would should the code be flushed meanwhile. An attempt's chunk ranges join where
  chunks lie back to back (ADR-019's C.2 amended), so that the window holds a label's adjoining
  chunks: of 3 000 stores into an attempt's own collection, 3 go through the helper (2 745 with a
  range per chunk). Debug builds assert at every entry into compiled code, and wherever a helper
  goes on in it, that the process is inside an attempt exactly when the code is `InAttempt` code.
  `MANYTALK_JIT_STATS` counts `attempt_compiled`, `attempt_entries` and `helper_stores`. Tests: the
  JIT's doits inside attempts (rollbacks, `atomicNested:` layers — discarded after stores into the
  enclosing label's objects, with and without a shared region's read first, which a window taken
  from the attempt's own ranges fails —, a non-local return out of one) answer, count their steps
  and survive collections as the interpreter; the reference executor and a worker without its JIT
  run attempts interpreted; `atomic:` sent from compiled code goes back to `run_for`; a code change
  retries an attempt running compiled code; a Level 0 session still runs no compiled code; the
  mode bit's unit tests and a seeded `Plain` entry inside an attempt, which the assertion stops;
  the window, the helper's refusal and a flush inside it, and each inline epoch compare, every one
  with a seeded failure it catches. With the JIT off, its guard rows (read under load:
  `tx_costs`' attempts' sections, the eight `interp` rows, `Plain` among them, and WS-J0A's two
  programs) read 0.98 to 1.05 of main's at two layouts, no row above 1.03 at both (RESULTS.md's
  "J3b1: the flag-off guard rows (WS-J3b1)").
- **The JIT compiles code inside a transaction's attempt on x86-64 too** (ADR-036 D.3 and F's J3,
  its third part; slice WS-J3b2). WS-J3b1's arm64 templates are carried over to Windows on x86-64:
  `InAttempt` code compares the attempt's code epoch at an inline cache's hit, after a backward
  jump's poll and at a sealed binding's read, and tests the object of an instance variable's or an
  outer temporary's store against the window, comparing `rax` with the context's words, a miss
  calling the store helper through the helper trampoline as the other helpers do — the trampolines
  and their unwind data are unchanged. `mt_jit::COMPILES_IN_ATTEMPT` goes away with x86-64's refusal
  of the mode: attempts run compiled wherever the JIT runs. arm64's code, both modes, and x86-64's
  `Plain` code are byte for byte what they were (45 000 generated methods hashed); with the JIT off
  only x86-64's dispatch of an attempt's quantum changed, which now tests the JIT's flag as arm64's
  has since J3b1. Tests: `mt-jit`'s attempt tests run on x86-64 (each failing under a seeded fault
  of the x86-64 templates: the window, the give-back, each epoch compare), the cross-architecture
  test compares both modes, the golden listing gains both golden methods in `InAttempt` (checked
  against the system's assembler), a listing test reads the new compares with the branch after
  each and counts the helper calls, and the synthetic unwind test walks them. On the administrator's Windows machine: those tests,
  `mt-interp --test jit` and `manytalk --test jit` (whose Level 0 test had asserted no `InAttempt`
  code off arm64, a reader of the gate by architecture, corrected), in debug and release; the image
  suite with `--jit on` paired with `--reference` by `tools/level0_diff.py`, every outcome the
  oracle's at 63 workers and at one, `InAttempt` code entered (62 483 and 49 959 entries); and the
  exit stress with GC stress, every outcome the oracle's (4 944 987 `InAttempt` entries, 45 172
  flushes). `scripts/check.sh` whole there passed, `InAttempt` code entered in each of its JIT
  lanes. With the JIT off, J3b1's guard rows read there (the reference executor's ten rows and
  `tx_costs`' attempts' sections, the slice against main at two layouts): no row above 1.03 at
  both, `Plain` 0.997 and 1.005 (RESULTS.md's "J3b2: the flag-off guard rows on the
  administrator's Windows machine (WS-J3b2)").
- **The JIT's gates ask for attempts run compiled, five rows run inside attempts, and the readings
  with the JIT on inside attempts** (ADR-036 D.3 and F's J3, its last part; slice WS-J3b3).
  `scripts/check.sh`'s JIT gates fail a suite run — the differential's image suite, the soak's
  selection, the exit stress's and the verifying binary's — whose attempts entered no compiled
  code (`MANYTALK_JIT_STATS`' `attempt_entries` at least 1 in each). `tools/level0_diff.py rows`
  gains `attempt-Plain`, `attempt-loop` and `attempt-SmallInteger` (the rows' loops inside one
  `Transaction atomic:`, their objects allocated inside), `attempt-older` (stores into objects and
  an outer temporary made before the attempt) and `attempt-abort` (the attempt aborted by an error
  caught outside it, the restored state answered), each against `--reference` under every JIT
  configuration (one worker and the default, the exit stress, a 16K code budget, GC stress), each
  run with the JIT on entering compiled attempt code. Shown failing with seeded builds, never
  committed: attempts kept interpreted pass every outcome of the image suite and fail the count;
  every owned store made inline without its undo entry fails `attempt-abort` under every
  configuration. The readings (RESULTS.md's "J3b: the JIT on inside attempts (WS-J3b3)", the
  release machine under D55's rule, one worker): with the JIT on, `Plain`'s loop inside one
  attempt runs in 0.312 of its time before J3b and the compiler in 0.529 — the JIT gaining 3.2×
  and 1.9× inside an attempt, against 3.5× and 2.0× outside —, the code outside attempts as
  before (1.000, 1.005), `tx_costs`' attempts of 1 000 operations in 0.32 to 0.67 of their time;
  two rows above the rule's 1.03, flagged: the empty transaction (1.073, an entry into compiled
  code and an exit an attempt) and `SharedStorage` write outside an attempt (1.062, the same work
  counted on both builds, read at one layout above the floor: read again at both layouts in J5's
  hold). No crate code changed.

### Changed

- **The Claude Code guide says that the plugin's server runs the reference executor, and how to
  have more workers** (the administrator's decision D170; slice WS-CC4). The plugin passes
  `manytalk mcp` no runtime option and has no option for one, so its image runs on one worker,
  every scheduling decision drawn from seed 1, where parallel work gains no speed and the JIT is
  not available; `image_info`'s `executor` and `workers` say so. The guide's new section 5.2 — and
  `docs/cli.md`'s `mcp` section, which points there — gives the change: an entry of one's own in
  the project's `.mcp.json` with `--workers N` or `--parallel` (and `--jit on` beside either), the
  plugin's server turned off in `/mcp`, the hooks copied, then a Reconnect or a new session; the
  user may ask Claude in the session to write the entry and the hooks, and then reconnects. It
  states what a run showed: a Reconnect takes a changed entry, and a server that outlives it
  leaves the new one read-only until it is ended. The workflow skill teaches Claude the same steps
  (its section 11, the entry and the hooks in a reference of its own), and the concurrency skill
  says which executor the live image runs. No manifest, option or behaviour changed.
- **`docs/web-tools.md` in two parts, with a screenshot of each tab** (the administrator's request
  of 2026-12-02; slice WS-K57). *Using the tools*, for the user of the page: starting and stopping
  the server, the URL and its token, the main menu as a table, and one section per tab — Browser,
  Changes, Approvals, Workspace and Transcript, Processes, Regions, Inspector, System — each
  opening with what the view is for, its screenshot (`docs/images/web-tools/`) and what one can do
  there. *Reference*, for developers: the protocol, the server, the process model, the MCP
  workspaces and endpoint, `--assets-dir`, `--sources-dir`, files changed on disk, adding a tool
  and verifying. A contents list leads; long paragraphs became short ones, lists and tables; the
  headings' ADR and slice citations moved into a line under them. The content is unchanged but for
  four stale counts (the menu's nine items, the inspector's four sections, the served scripts). The
  release archives carry the seven screenshots with `docs/` (about 6 MB).

- **`String >> at:` costs constant time a character in a loop over a String with characters beyond
  ASCII** (slice WS-K54; [ADR-021](docs/adr/ADR-021-m7-first-outcome.md)'s notes of the slice).
  Such a String, which never has the ASCII kind, was decoded from its first byte at every `at:`,
  so that a loop over its characters was quadratic in its length: 30 % of the time of the
  reference suite's ten heaviest tests went to the MCP endpoint's rendering of package comments
  holding a section sign or a dash, character by character. Each worker now keeps its last
  position in the last few such Strings it read and decodes from there, forward or backward,
  forgetting the positions at every collection; the answers are the same, an invalid UTF-8
  sequence still one U+FFFD, and a String of the ASCII kind is read as before. Debug builds now
  refuse a write into the bytes of any completed value, not only of one of the ASCII kind, and an
  `atomicNested:` layer's merge no longer keeps undo entries for the objects of the attempt or
  layer it merges into ([ADR-020](docs/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md)
  B.2's amendment): an attempt that completed such an object after the layer and then failed
  restored its bytes, which a debug build refused by aborting. Measured since (slice WS-K59, a
  first look without the measuring lock), `String >> at:` takes 0.6 % of those ten tests' time, and
  none of their calls takes the O(index) path still left for a String that is not a completed value
  (`crates/mt-conformance/benches/RESULTS.md`, "K59: `String >> at:`'s remaining slow path
  (WS-K59)").
- **A cheaper interpreter step: the bytecodes located once per activation, the decode inlined**
  (ADR-036 question 7 (b), the administrator's decision D164 (7); slice WS-T0). WS-J0A's division
  put a third to two fifths of `Plain`'s and the two programs' time into locating the frame's
  bytecodes object again at every step and decoding the instruction out of line. Each worker's
  interpreter now keeps the places of the bytecodes it ran last, stamped with the round of the
  handshake they were read in, and reads the bytes there while no round has opened since (objects
  move only in one); the decode is one match on the opcode byte, inlined into the step, falling back
  to the full decoder for the `ext` prefix and malformed code, and `Opcode::from_byte` reads a
  table. On the release machine `Plain`'s loop takes 0.70 of its time (a step 14.7 ns where it was
  21.0), the compiler 0.74, json 0.72, the reference suite's ten heaviest tests 0.73 and the
  tightest loops 0.58 to 0.63, at both layouts; on the administrator's Windows machine `Plain`, the
  compiler, json and the tightest loops 0.83, 0.83, 0.80 and 0.75 to 0.82; no row is slower. The
  release machine's readings were taken under its background load, in D150's form (the
  administrator's decision D164 (8)), the arms alternating within each hold. Behaviour, step counts,
  polls, safepoints, the bytecode, the image format and the frame record are unchanged; the readings
  are in `crates/mt-conformance/benches/RESULTS.md`, "T0: the interpreter's fetch and decode
  (WS-T0)" (ADR-005's amendment of slice WS-T0).
- **The ownership test inside an attempt made cheap** (ADR-036 D.3 and F's J3, its first part; slice
  WS-J3a; [ADR-019](docs/adr/ADR-019-m5-transactions-runtime-interfaces.md) B.8 and C.2 and
  [ADR-020](docs/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md) A.5 amended).
  `Attempt::owns`, asked at every write inside an attempt, took 19.7 of the 20.7 points of `Plain`'s
  attempt cost (WS-J0A): it scanned the attempt's chunk ranges one by one, and they were many,
  because the reference executor detaches an attempt at every quantum's end and the next attach
  opened a fresh chunk, so that nearly every allocation of a long attempt opened one and 97 % of the
  attempt's chunk words stayed unused. A worker now keeps the allocation frames of the four live
  labels it detached last — a label committed or discarded gives its frame up —, and a label
  attached again there before a collection continues in the chunk it left; and the test tries the
  range of its last hit before it halves the ranges, which the heap answers in address order. The
  answers are the same; on the release machine, in one hold under its background load (D150's form),
  `Plain` inside an attempt takes 0.70 of its time and the compiler inside one 0.74, an attempt's
  own cost over the same loop outside falling from 45 % to 1.6 % on `Plain` and from 37 % to 2.6 %
  on the compiler; `Plain` and the compiler outside an attempt read as before, and `tx_costs`' short
  attempts within 2 %. The JIT, `--jit` and `mt-jit` are unchanged; J3b compiles the attempt mode on
  this test (`crates/mt-conformance/benches/RESULTS.md`, "J3a: the ownership test (WS-J3a)").

### Fixed

- **On macOS, a read of a network connection shut in both directions answers the bytes still
  buffered**, then end of file, as on the other systems (slice WS-K55). macOS refuses a socket's
  receive timeout once the peer's end of file has arrived and this side has shut its own sending
  direction, as a client does that sends its request whole and then reads the answer; the pool's
  read failed there, and the bytes it had not yet answered were lost to the image. Such a read
  never blocks, so the pool now reads without the timeout. Connections opened and accepted alike.
- **`CapturePlanTest>>testIndependentOperationsTakeSnapshotEntriesOnly`, and eight tests like it
  in `ActorTest` and `ActorMailboxTest`, no longer depend on what earlier tests left running**
  (slice WS-K58). Each compared the admission ledger's live child count, which is session-wide
  (`RuntimeDiagnostics ledgerCounts`), before and after its body, and every accepted actor message
  holds a child record until it settles: after a test that installs and removes many methods, the
  announcements `SystemChangeNotifier` still had to deliver settled during the body, and the test
  failed on one worker ("Expected 8 but was 1") though it passed alone. Each now reads its
  baseline once the counts have held still across 1000 yields (`quiescentLedgerCounts`, about
  6 ms when nothing else runs); what it asserts is unchanged. A ledger that does not hold still
  within 200,000 yields fails the test with a message saying so (slice WS-K58b; the first cap,
  2,000,000, lay beyond the step budget, which would have stopped the test first).
- **`manytalk test` honours a test class's `isAbstract` and `testSelectors`, as the MCP tool
  `run_tests` does** (TESSERA's finding of 2026-12-04; slice WS-K64; ADR-035 E.3). The runner read
  the classes itself: every class below `TestCase` but `TestCase`, and its unary `test*` selectors
  and its superclasses', so a class that narrowed itself to its own tests ran its inherited ones
  too, and an abstract class's tests ran in it. It now selects as `TestRunner class >>
  testClassesIn:` and `casesOf:selector:` do for `run_tests`: a class whose class side overrides
  `isAbstract`, `testSelectors`, `selectors` or `withAllSuperclasses` is sent `isAbstract` and
  `testSelectors`, in a process of its own before the first test — only when a test of it could pass
  the project's filter and `--filter` —, and every other class's answers are the defaults', read
  from the class table as they compute them. Over the kernel the two selections are the same 2,139
  tests, so the kernel's tests, their names, their order, the seeds and the results file are
  unchanged; the selection itself takes milliseconds where it took seconds in a debug build. A class
  whose `isAbstract` or `testSelectors` fails, or answers what the selection cannot use, is one
  `error` entry named after that selector, which runs no seed and which the filters keep. A selector
  a class's `testSelectors` answers twice is one test under both runners (`casesOf:selector:` drops
  the repeat too). The extension category a project's run reads is now that of the method a test's
  selector finds from its class, not from the root.
- **On Windows, a release build no longer takes `afterCommit` for a primitive it lacks** (slice
  WS-K61). The primitive table told a placeholder row by its function's address: Microsoft's
  linker folds identical functions in a release build, and `afterCommit`'s function, which fails
  into its method body outside a transaction by design, shared the placeholder's address. Dispatch
  was right, but `manytalk inspect` listed `afterCommit` as not implemented, and the release
  statement test failed on Windows for it. A row now says that it is a placeholder, and nothing
  reads a row's implementation from an address any more
  ([ADR-021](docs/adr/ADR-021-m7-first-outcome.md)'s notes of the slice); a release build on the
  administrator's Windows machine confirmed it (slice WS-W6).
- **`manytalk mcp`'s `SIGHUP` test says why it cannot run where `SIGHUP` is ignored** (slice
  WS-K62). Under `nohup` the test process ignores `SIGHUP`, the `manytalk mcp` it starts inherits
  that and keeps it ignored (the administrator's decision D139), and the test waited out its limit
  without saying why. It now asks first, as the signal tests of `serve` and `mt-platform` do, and
  fails before it starts a server, naming the ignored `SIGHUP`
  ([ADR-035](docs/adr/ADR-035-claude-code-mcp.md)'s notes of the slice).
- **A `manytalk mcp` whose input ended no longer waits without end for an idle image that never
  stops** (slice WS-K63). After the end of standard input the supervisor waited for its image's stop
  as long as the image sent its health lines and had not begun the stop. An image left idle — every
  line answered, no host work or collection under way — that has not begun its stop 5 s later is now
  killed as a hung one — the supervisor's new limit `stop` (`MANYTALK_SUPERVISOR_LIMITS`), tripled
  in a debug build — and the command exits 1, its lock released. An image still answering the calls
  queued before the end (a piped script's), starting, or building and loading again is waited for as
  before, and one that has begun its stop keeps the stop's own 5 s from then. A signal after the end
  of the input, which the supervisor used to ignore, now bounds only the time without progress: the
  calls queued before the end finish as long as each answers within 5 s (the new limit `progress`,
  tripled in a debug build); a single call that runs longer without an answer — a long synchronous
  save or compile — is stopped, its write offered again at the next start. The supervisor reads
  every JSON number in a message, so a call with a fraction anywhere no longer goes untracked
  ([docs/cli.md](docs/cli.md#mcp), [ADR-035](docs/adr/ADR-035-claude-code-mcp.md)'s notes of the
  slice). Whether this was the server that outlived a `/mcp` Reconnect on 2026-12-04 is open: the
  notes say why it may not have been.

0.7.0's known limit "the MCP commands still have problems, to be fixed in the next release" (the
administrator's decision D160; their Claude Code walkthrough of 2026-11-29), by slice WS-MC5:

- **A method whose source begins with a comment is written to a Tonel file the next start reads**
  (since 0.1.0). The writer took the pattern as the source's first words, so the browser's save of
  a comment above `bid: aName` wrote `Farewell >> "Edited in [`, and the image's next start failed
  until the file was repaired by hand. The pattern is now split by the compiler's scanner: the
  definition line holds the pattern alone, and a comment before it or between its keyword parts
  heads the body. A save into a hand-written file with a comment on its definition line no longer
  adds the method twice, and the writer refuses to write a file whose new text would not read
  back, the image keeping the change. A start that meets an unreadable file still fails — it
  builds from every file or from none —, and its message now names the definition whose body did
  not end ([ADR-021](docs/adr/ADR-021-m7-first-outcome.md) D.6's amendment,
  [ADR-035](docs/adr/ADR-035-claude-code-mcp.md)'s notes of the slice).
- **The browser tab of the plugin's `browser` option outlives a rewind and a restart.** The image
  serves the page again on the same port under the same token, so the tab reconnects by itself;
  only when another program took the port meanwhile does the browser open on a new address, under
  a fresh token ([SECURITY.md](SECURITY.md) states the moment between).
- **A command-line plugin install**: the guide's section 3.5 names all four options
  (`claude plugin install … --config` sets only those it names, and an unset `manytalk` leaves
  the server without its command) and `claude plugin configure`.
- **`base` "absent"**: `save_method`, `define_class` and `define_package` say the string
  `"absent"` in quotes for a new target, and a write that leaves `base` out is told so.
- **A checkpoint's label**: a `checkpoint` with a label right after a turn's end, whose hook had
  already closed the unit, was spent with nothing to close and its label lost; it now closes a
  unit of its own under the label. `image_info`'s journal lists the last units closed, newest
  first, with their labels and times, and `/manytalk:rewind-image` takes a unit's label as well as
  its number.
- **An answer in the browser page reaches the model's repeated call.** A `save_method` repeated
  right after the user answered its approval in the page could be asked again (`approvalPending`):
  the endpoint took the call before the answer queued ahead of it. Found as two flaky tests.

0.7.0's known limit "A crash, `SIGKILL` and a console host that ends without its close event leave
`serve`'s token files", by slice WS-K53:

- **The token files of a killed or crashed server are removed at the next start**, rather than
  left holding a token no server accepts, which `manytalk mcp header --port` handed a client for
  whatever then listened on the port. Each token file — `serve`'s MCP token's and `--token-file`,
  `manytalk mcp --web-port`'s `--token-file` — has a holder record in `~/.manytalk/tokens/`, a file
  its server holds the operating system's lock on, which the system releases however the server
  ended; every `serve` start and every `manytalk mcp --web-port` start remove the files of servers
  that are gone and name them on standard error, `manytalk mcp header` removes them quietly —
  never a live server's, and never for a pid that another process has taken since —, and it
  refuses a dead server's token with a text that says so, exit 1. A file written by 0.7.0 or
  earlier, whose server cannot be told, is left and named
  ([docs/cli.md](docs/cli.md#token-files-a-kill-leaves),
  [SECURITY.md](SECURITY.md), [ADR-035](docs/adr/ADR-035-claude-code-mcp.md)'s notes of the slice).

### TESSERA (branch)

- TESSERA's changes — the extension's and those under ManyTalk's hood — are recorded by milestone in
  [tessera/CHANGELOG.md](tessera/CHANGELOG.md); at the merge with `main` the hood's entries come
  here.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and D148):
the MCP commands with which Claude Code — or any MCP client — develops an application in a live
image, a preview in 0.6, are released: `manytalk mcp` and `serve --mcp`, the Claude Code plugin
`manytalk` and its guide, recovery, supervision, and Claude Code beside the browser and other
writers on one image. New beside them: a second process takes writing over when the writer ends, a
package is edited in the browser and its `package.st` taken in from disk, and on Windows the change
journal is its user's alone wherever the project lies. The method cache chooses its sets by the
selector's identity hash, two ways a set (D153), which ends the `Plain` loop's cost with the frozen
code region, and both archives carry a third-party notice (D154). The language, Level 0's two forms
and the collector are 0.6's. For macOS on Apple Silicon and Windows 11 on x86_64, with image format
1, bytecode 2 and runtime layout 10 as in 0.6. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on
both platforms; the archives `manytalk-0.7.0-macos-arm64.tar.gz` and
`manytalk-0.7.0-windows-x86_64.zip`, which replace 0.6.0's as the supported series' (D45), hold
`manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`,
`THIRD-PARTY-NOTICES.txt` and the documents, each with its SHA-256 beside it.

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; the administrator's
  decision D140; 0.6.0's known limit). A second `manytalk mcp --project` or `serve --project`, which
  serves the project read-only while another process writes it, tries the project's lock every two
  seconds and, once the writer stopped, crashed or was killed, takes it: it opens the project's
  change journal, and only then writes. A write over a file the writer changed that this image never
  took in stays refused until the file is taken in — `adopt_changes` on the user's yes, Load from
  disk… — or the server restarts from the files. Claude Code hears of it once, in its next reply
  (`floor`), `image_info` names the writer before (`tookOverFrom`), and each browser tab's banner
  says so. Of two read-only processes one takes over and the other names it.
- **Edit package… in the browser** (ADR-035 K.3, K.4): the packages' menu edits the selected
  package's requirements and comment, saved against the record the pane read — another writer's
  change meanwhile opens the compare view, as a class's does —, the package manager's refusals in
  its own words, the tab the change's writer. Disabled for `(unpackaged)` and, under a project, for
  the kernel's packages.
- **A `package.st` changed on disk is taken in** (ADR-035 K.8; 0.6.0's known limit):
  `adopt_changes`, on the user's yes, and Load from disk… take its requirements and comment in as a
  redefinition of the package under the writer `disk`, through the package manager's checks, so that
  one naming a package the image does not hold or making a cycle is reported and left untaken, never
  half applied. A difference of formatting alone is no change.
- **The notices of files on disk say when a change went** (ADR-035 K.8): a file back at what the
  image last read or wrote there is announced `returned`, nothing to take in, and the browser's bar
  of changed files clears; a file that does not read as Tonel is announced `unread` and is offered
  neither to `adopt_changes` nor to Load from disk…. The Changes view shows both marks.
- **`manytalk mcp`'s supervisor withdraws a question nobody answered** (ADR-035 J.6): an approval
  the client neither answered nor withdrew within 660 s is withdrawn toward the client
  (`notifications/cancelled`) and said on standard error, the call held on it ends
  `approvalTimedOut`, nothing written, and the client's later answers to it reach no question.
- **A third-party notice in both release archives** (the administrator's decision D154; ADR-021 G.1
  as amended): `THIRD-PARTY-NOTICES.txt` beside `LICENSE` gives the licences and copyright notices
  of what the executable contains besides ManyTalk — the Rust standard library and the crates built
  into it, `compiler_builtins` with LLVM's compiler-rt, core's Unicode data and, on Windows, a line
  on the statically linked C runtime. `scripts/package.sh` generates it from the toolchain's own
  records (`tools/third_party_notices.py`) and refuses a binary that links a crate, a version or a
  toolchain the notice does not cover; `scripts/check.sh` warns, and the release gate's step 0
  fails, on a toolchain the list is not for. ManyTalk links no crates.io crate; the archives of
  0.6.0 and earlier stay as published.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them ships):
  stage C at both settings on the release machine (WS-P12.1, read after 0.6.0's tag) and the method
  cache's prices on the release machine and the administrator's Windows machine (WS-SC1). The design
  records since 0.6.0: ADR-026 B.5 as amended for 0.7.0 (D153, D159), ADR-021's amendments of C.5
  and G.1, and ADR-035's notes of its slices.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2, as in 0.6.0), the plugin `manytalk` with its options
  `manytalk`, `watch`, `browser` and `writer`, recovery, supervision and the several writers are
  released as 0.6.0 brought them, with the additions above, and the guide [Developing applications
  with Claude Code](docs/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; the administrator's decisions D153 and D159). It was 1 024 entries
  direct-mapped by a hash of the receiver's class and the selector's address, so that which sends
  shared an entry followed where the collector and the frozen code region placed selectors. A send's
  set now comes from the class and the selector's identity hash, the same wherever the selector
  lies, and a fill takes the set's empty way, else its least recently used: 64 KiB of entries a
  worker, restricted Level 0's bytes 6 KiB beside them under the flag alone. On 0.6.0's image the
  reference suite's misses fall from 6.5 to 12.7 million, varying with the placement, to 1.90 to
  1.91 million at every placement counted. On the release machine the reference suite and the suite
  on 15 workers run at 0.979 to 0.988 of 0.6.0's time (three rounds) and the `Plain` loop at
  `--gc-frozen-code on`, the default, at 0.88 to 0.91; on the administrator's Windows machine
  (x86-64) the `Plain` loop at `on` runs at 0.86 to 0.89, `level0_costs`' idle rows at 0.86 to 0.90
  and the suites at 0.93 to 0.99 (at `off`, the known limits).
- A package's listing no longer grows slower with the retired versions a session left there (ADR-021
  C.5's amendment): `list_classes` and the browser's classes pane read the package manager's retired
  versions, kept apart by package, instead of walking every linked class of the image, which WS-SL1
  timed at 39 ms for Web-Tools and 120 ms with 32 retired versions linked; the answers are
  unchanged.
- The staged-conformance statement is ManyTalk 0.7's, its scope 0.6's: `StagedConformance current`
  answers the version `'0.7.0'`.

### Removed

- Support for 0.6.x: only the current series, 0.7.x, is supported (the administrator's decision
  D45).

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153):
  `OrderedCollection>>removeFirst` and the `isEmpty` it sends shared a slot of the direct-mapped
  cache at `--gc-frozen-code on` and evicted each other at every iteration, 2 000 046 misses against
  70 at `off`. In one set of two ways they no longer do: the loop misses 68 times at both settings
  and at every layout counted, and runs at `on` at 0.995 to 1.010 of its time at `off` on the
  release machine, where 0.6.0 read 1.12 to 1.14.
- **On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed** (ADR-035 K.8, J.7; 0.6.0's known limit): Windows gives a file's stamp its size and time
  alone and NTFS's clock ticks every few milliseconds, so such a rewrite kept the write's stamp and,
  once two seconds had passed without a poll or a compare, was missed for good. The poll and the
  change journal's compare now trust a stamp only when it was read two seconds or more after the
  file's last write — git's "racily clean" rule —, and read and hash a file read sooner at every
  look until one finds the same bytes late enough.
- A test or an evaluation can no longer add a package's name to the change notifier's registry with
  a forged record: a record of a package kind is taken only from the package manager's own turn, and
  refused with `InvalidArgument` from any other process. A forged name each seed had made a soak
  slower seed by seed; an extension category's package is now found by a lookup of its candidates,
  not by a walk of every name the registry knows.
- Tests: three of the Windows timer thread's tests no longer race the thread they test (ADR-026's
  notes of WS-N3.2), one of which failed once in a Windows release gate; the class-side override
  table's short check also checks the source written, the journal's record and a new version;
  Example 20's harness starts broader Level 0's predictor afresh instead of recompiling the
  example's two computations: the in-image compiler's own records, made under the flag, could fill
  `interestOn:`'s predictor set at some layouts of the image, so that it ran inline and the release
  gate's stage-8 step failed the example (slice WS-K50); `scripts/check.sh` runs the example under
  `--level0=broad`; the MCP endpoint's three cancel tests, a browser tab's among them, cancel an
  evaluation once it is held at its checkpoint, not as soon as its pid is recorded: a cancel in
  between ended it before the checkpoint, and the test's schedule was incomplete, once in a Windows
  release gate (slice WS-K51). The product is unchanged.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8;
  0.6.0's known limit). A project outside the user's profile, on a second drive for instance, gave
  `build/journal/` its drive's access, which on the administrator's Windows machine let every
  authenticated user modify the journal and every member of `Users` read it — the sources of
  evaluations and their print strings, secrets included. Every start of `manytalk mcp --project` and
  `serve --project --mcp` now checks and repairs it: the directory holds exactly three entries — the
  user, `SYSTEM` and the Administrators, full control each —, protected from its parent's, the user
  owns it and all it holds, and everything in it inherits those entries alone, what an earlier start
  or another account left there included; a link or junction there, or any step that fails, leaves
  the session without a journal, said on standard error. The guarantee is the journal's own, not the
  project folder's (known limits).

### Specification

- None consumed since 0.6.0; the specification and the matrix's 311 rows are 0.6.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **The MCP commands still have problems, to be fixed in the next release** (the administrator's
  decision D160; their Claude Code walkthrough of 2026-11-29, D155, stopped in its part 5):
  a method whose source begins with a comment before its pattern is written to a Tonel file the
  next start cannot read (since 0.1.0: the writer counts the pattern's words without skipping a
  comment), and the image's start then fails until the file is repaired by hand; after a
  rewind the browser tab of the plugin's `browser` option stops answering and no new one opens,
  while `/mcp` offers no **Reconnect** for a server that stays connected; a command-line
  `claude plugin install … --config` sets only the options it names, so the server's command
  `manytalk` must be given too; without the plugin's skills `save_method`'s description leaves
  `base` `"absent"` for a new method unclear; a checkpoint's label was not found in the
  journal. The follow-up slice WS-MC5 takes them up.
- **Which sends Level 0 tries follows the image's layout** (both forms; ADR-022 H.2, H.3; slice
  WS-K50): a method is tried only where its worker's predictor holds a record of it, in one of 512
  sets of two ways chosen by class index and selector, and a lesson lasts until its method changes,
  so a set holding two other methods' lessons leaves the method inline until one of them changes or
  `RuntimeDiagnostics resetLevelZeroPredictor` runs; the answers are unchanged, only the speed-up
  and the diagnostic counts differ.
- **On x86-64 at `--gc-frozen-code off` the method cache's key costs up to about 4 % on loops of
  hits** (ADR-026's notes of slice WS-SC1, part X; the administrator's decision D159): on the
  administrator's Windows machine three of ten cells of `level0_costs`' idle rows read 1.014 to
  1.040 of 0.6.0's time at `off`, just above the rows' spread, with the flag off as much as with it
  on, where 0.6.0 had no collision; the key's chain of dependent loads costs on every lookup. At
  `on`, the default, the same loops run at 0.86 to 0.90 of 0.6.0's. A cheaper path for the key, the
  selector's hash read without `locate`'s general checks, is the tuning round's, after the JIT.
- **What the method cache leaves open** (ADR-026's notes of WS-SC1): under the reference executor
  with a Level 0 form every collection still copies at one thread, a rule made for the old cache's
  dependence on addresses, which the new cache may make needless (not yet measured); the cache is
  still emptied at every collection, whether to spare the entries whose selector and method lie in
  the frozen code region being J0's to weigh (ADR-033 H.7); and on the release machine `--level0`'s
  idle cost on the `Plain` row reads 0.92 to 1.95 points above 0.6.0's, the rows' times within their
  spread.
- **Two rows the baseline moved and a bounded look kept** (RESULTS.md's "The moved rows, read
  against 0.6.0 interleaved"; D75): read interleaved with 0.6.0, the class side's dynamic binding
  read with its default costs about 25 to 30 ns more (1.197 and 1.228 of 0.6.0's at the two
  layouts), moved by the method cache's binary and not by a miss, not traced further; and
  `tx_costs`' class-variable rows inside a transaction read 8 to 9 % above 0.6.0's, from the code's
  placement, with no interpreter function changed. The baseline's other upward moves were the
  session's, not the release's.
- **The MCP commands' guards are a mistake guard, not a sandbox** (D143; `SECURITY.md`): the
  notices, the gate and the approvals protect against the model acting on stale knowledge or
  overwriting the user's work by mistake; an evaluation runs arbitrary code in the image, and the
  approval dialog holds only where no Claude Code `Elicitation` hook or SDK callback answers it —
  the browser page's approval, whose token the user's deny rules keep from the model, is the answer
  no hook can give (D142). What an evaluation keeps after WS-MV6 is stated (D149): a message of a
  service's own protocol sent past its class side carries whatever words its sender writes — a
  change record naming the tools, `mcp`, a recovery or no writer makes the image's own code
  replaceable without an approval —, an evaluation may add methods to the kernel classes trusted by
  their class, and a class-side `initialize` the package manager runs may still notify a forged
  package record. Under one writer name two sessions working at once replace each other's code
  unasked, by the user's choice of the setting (D146; the notices still tell each of the other's
  changes).
- **What the MCP commands leave to a restart or to the user**: `run_tests` is the application's
  quick check, following a test class's own `isAbstract` and `testSelectors`; kernel tests need
  `manytalk test`'s fresh process. A package added or removed on disk, and a change of a package's
  policies or `#globals`, are taken in by a restart from the files alone. A take-over sets the
  killed writer's unfinished session aside in `build/journal/previous/1` and recovers nothing of it:
  what that writer installed by evaluation and never wrote is not installed again, and its entries
  after its last unit are not offered. A crash, `SIGKILL` and a console host that ends without its
  close event leave `serve`'s token files.
- **On Windows, what the journal's access and the files' stamps leave** (ADR-035 J.8, K.8; WS-W2's
  notes): a process that opened `build/journal/` before a start's check keeps what it opened, and
  whoever may rename `build/` may put another directory in its place after the check: a project
  folder other accounts may write, its sources, its image and `build/` among it, stays theirs to
  change. On a file system without ACLs (FAT, exFAT) the journal stays every user's to read, said on
  standard error (untested: no such volume was at hand); the messages of the system's programs are
  decoded from code page 850, so under another console code page their accented letters come out
  wrong, what is decided reading SDDL and exit statuses alone. A file rewritten to the same size
  with its time set back on purpose, after a stamp read late enough, is not seen until its next
  change, and a clock set back, or a file system whose clock runs two seconds or more behind the
  process's (a network share), can make a stamp look settled too soon.
- **The frozen code region, as in 0.6** (ADR-033 H.5; D138): rung 10's churn may make one collection
  more with the region — at 15 workers at 512 MiB and 1 GiB live on the release machine, once or
  twice at 16 copy threads over 512 MiB on the administrator's Windows machine —, each pause shorter
  but its share of the time higher where the extra collection falls; on the administrator's Linux
  machine the same churn's longest pause passes 50 ms at `on` in runs whose count-up chose 8 copy
  threads (51.23 and 53.15 ms, `off` at 47.17 to 49.18), at 16 threads both below; on the Windows
  machine under the reference executor the churn commits 0.9 to 2.1 GiB more than at `off` that it
  never touches, within the ceiling (D124). New code is folded in only at a re-form —
  `collectCodeGarbage`, a ceiling's pressure, or the next build —, so a session that installs code
  and never meets one copies it at every collection (about 1.6 KiB a method), and a removed global's
  value or a class that only replaced region code named stays reached until then. On the release
  machine two single collections in the prototype's holds were slower within D92's numbers and the
  load is about 5 ms longer; on Windows under `--zeroed-semispaces` the region's words lie above the
  ceiling's commit, as the side tables do (D126). `--gc-frozen-code off` is the way back for such a
  workload.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences; as in
  0.6): at the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine and about 1.6 times at one thread, 1.0 to 3.0 times on
  the x86-64 machines; at the default ceiling no counted sample compacts, and below about twice the
  live words memory is paid with pause (D104). Since the shadow slides only a run of objects larger
  than two regions each still waits in one chain.
- **On Windows** (as in 0.6): the switch's decommit of 45 to 59 M words takes 16.5 to 30.6 ms of its
  pause on the administrator's Windows machine, and the commit cap's give-backs pay that rate inside
  their pauses; the commit charge may pass the ceiling inside a copy by at most the words it copies
  and a 16 MiB step, inside a compaction that `auto` chose without a switch by the side tables'
  share (about 2.2 % of the carved words) and inside a re-form's stop by the region's growth, the
  stop's end holding it within the ceiling again (ADR-034 C.6).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.6): each label open at a
  collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open attempts
  carve about 500 MiB for 28 MiB live and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not built, for
  now (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.6): from about half a
  GiB live give `--gc-threads` the cores less one (15 on the release machine, 63 on a 64-core
  Threadripper), an advice from three machines' readings; a start on a busy machine counts up short.
  Every start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for it on
  the release machine and 27 and 34 ms on the administrator's Windows and Linux machines;
  `--gc-threads` skips it. On the x86-64 machines a live set that grows after a requested collection
  pays its new pages' first touch in the next full pause, about 180 to 210 µs a MiB against the
  release machine's 50. Waiting workers beside the copy paused it 11 to 46 % longer on the
  administrator's Linux machine, 0 to 13 % on the Windows machine: a reading, nothing built.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program.
- **What 0.7 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.6, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.6: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); `--level0`'s idle cost on the `Plain` loop read +2.98 % on 0.5.0's release candidate
  against ADR-022 G.5's 2 %, which no longer binds a release (D82). The chain's bounds are
  constants: eight segments, 4 096 log entries, 65 536 owner steps with a buffered write.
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
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine; the administrator's 8× target is closed (D46).

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default, so that small
programs copy a fraction of what 0.5 copied at every collection — with its re-form, which reclaims
replaced code and folds new code in; and, as a preview, the MCP commands with which Claude Code
develops an application in a live image: `manytalk mcp` and `serve --mcp`, the Claude Code plugin
`manytalk` and its guide, recovery, supervision, and Claude Code beside the browser and other
writers on one image. The language and Level 0's two forms are 0.5's. For macOS on Apple Silicon
and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. Built
with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which replace 0.5.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/`, `claude-code/` and the documents, each with its SHA-256 beside it. The release
gate over 1000 seeds on the release candidate d3c22e8e passed every step on the release machine,
step 5 once slice WS-P12.1 had measured 0.6.0's §34.4 baseline under the machine's working load
(the administrator's decision D150); on the administrator's Windows machine the first candidate's
gate found five failures, each fixed and the fixes passed in a partial rerun, the stage soaks not
run again. Both archives are built from d3c22e8e, the tagged commit adding records only; accepted
by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136). At the load `run`, `test`, `serve`, `verify --fixpoint` and `mcp` lay the
  image's code — its methods and blocks, their literals, the Symbols and the completed values,
  2 038 557 words (15.55 MiB) for the kernel image, in a reservation of 64 MiB — out in a region of
  its own that no collection copies or traces; the region's slots that point out of it are listed
  at the load, so that a collection takes them as roots, and no store barrier is added. Its code is
  immutable by construction (G.4: the primitives that could write it refuse, WS-K33's and WS-K34's
  fixes under Security below). On the release
  machine small programs copy 5 to 22 % of the MiB they copy without it at every collection and
  the `serve` soak 5.7 %, no number of the administrator's 50 ms and 5 % failing where the copy
  alone passes (`RESULTS.md`, "Zoning: the frozen code region's timed readings").
  `--gc-frozen-code on|off` (`MANYTALK_GC_FROZEN_CODE` when the option is absent) chooses; `build`
  forms no region, and a heap with one does not save (G.5). On Windows the region is formed as on
  macOS, a reservation of its own on the semispaces' reservation arm, committed up to its words as
  the load and each re-form's fold fill it and given back above a re-form's new top; the heap's
  commit charge counts it once, so that `--heap-limit` holds the semispaces, the compaction's side
  tables and the region together (ADR-024 B.6; D124, D125). `RuntimeDiagnostics frozenCode`
  answers its record: the setting, its words, objects and outward slots, what forming it and the
  whole load took, and the re-forms' counts.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136). In one stop
  a full mark with the region traced, the methods replaced since the load or the last re-form and
  what only they reached reclaimed by a slide over the region, the code installed since folded in
  above it, then the collection's copy, which no longer copies what was folded: after
  `Kernel-Compiler` was saved again whole, a re-form left the region at its load's words and each
  later collection copied 106 568 words where it had copied 208 621. Under a ceiling and `auto` a
  collection whose copy would not fit re-forms first where the region's garbage covers the
  shortfall. The region's address space is reserved at four times its load's words, at least
  64 MiB, the room a re-form folds into.
- **The frozen code region's checks**, in `scripts/check.sh` and the release gate (ADR-033 G.8,
  D.4): the test build `frozen-verify` beside `barrier-verify` and `heap-verify`, its region
  verifier after every collection under GC stress with the region formed — the reference executor,
  15 workers, `--gc-compact always` — and its seeded defects of the region and the re-form; the
  release gate's step 1d runs every aligned comparison and determinism test, copying and
  compacting, with the region formed and again at `off`. The serial oracles, the copy's and the
  compaction's layout oracle, know the region.
- **The MCP commands, a preview** (ADR-035; the administrator's decisions D119, D122 and D136,
  question 4): Claude Code — or any MCP client — develops an application in a live image of it,
  browsing, evaluating, changing code through the code tools with every change written to the
  project's Tonel files, and running tests in the image. MCP's own release, 0.7.0, follows this
  one; until then the tools, their replies and the plugin's options may change.
  - **`manytalk mcp`** serves the image's MCP endpoint over standard input and output, one
    JSON-RPC message a line (ADR-035 C.3; D127): with `--project <dir>` it builds the project's
    image afresh and grants the code tools its sources root; `--list-tools` prints the tool table,
    `--web-port` shares the image with the browser tools, `--open` (or `--browser on`) opens the
    browser on them, `--trace-file` copies every line, `--writer` names the writer (below). The
    end of standard input, `SIGINT`, `SIGTERM` and `SIGHUP` stop it cleanly, and on Windows a
    console's Ctrl-C, Ctrl-Break and closed window (`SetConsoleCtrlHandler`, D139).
  - **`manytalk serve --mcp`** serves the same endpoint as Streamable HTTP on `POST /mcp` beside
    the browser tools (ADR-035 C.5, D.3), both eras of MCP, with a token of its own presented as
    `Authorization: Bearer` (`--mcp-token-file`; `manytalk mcp header` prints the header for
    Claude Code's `headersHelper`), so that Claude Code attaches to a running image a browser tab
    may share; `--mcp-tools read` serves the read-only profile.
  - **37 tools** (toolset 2): the image's information, workspaces, evaluation and inspection, the
    transcript, the class and package readers — a class read and changed without a message to it,
    whatever its class side overrides, and `class_references` listing the code still bound to a
    removed class —, the code tools, each write against the `base` its reader answered (`stale`
    otherwise), `define_package` redefining a package's comment and requirements, `run_tests`
    (the application's SUnit tests in a turn of the session, each under a time limit), the
    diagnostics, and the tools of recovery and of other writers below.
  - **The plugin `manytalk`** in `claude-code/`, a marketplace of one plugin, installed from the
    archive (ADR-035 H; [docs/claude-code.md](docs/claude-code.md)): its server `image` starts
    `manytalk mcp --project` for the session's project; its options `manytalk` (the binary),
    `watch`, `browser` and `writer`; six skills — the workflow, the language, concurrency, testing,
    diagnostics and converting classic Smalltalk —; hooks that close a unit of recovery at every
    stop and prompt; the command `/manytalk:rewind-image`. `tools/plugin_check.py` holds it to the
    release; its evals are the administrator's to run. The guide **Developing applications with
    Claude Code** gives the setup on macOS and Windows, attaching to a running image, the
    workflow, the tools, security and permissions, troubleshooting and recovery.
  - **Recovery** (ADR-035 J; D122): under a project `build/journal/` keeps every code change,
    evaluation and test run, one line each before its reply, and a snapshot of the sources at each
    unit's close (`checkpoint`). A start after a crash recovers the session — the image's writes
    taken back to the last unit, hand edits kept — and offers what followed to `replay_entry` and
    `replay_unit`; a file that no longer matches the image (Claude Code's rewind, a checkout, a
    hand edit) refuses the tools that would write over it, and `rewind_image` rebuilds the image
    from the unit the files match.
  - **Supervision** (ADR-035 J.6; D122): `manytalk mcp` runs its image in a child process and
    watches it, a health line five times a second and a deadline for every request; a child that
    crashes or hangs is killed and a new one started, which recovers from the journal, the calls
    in flight answered `restarted`; three restarts within ten minutes stop it. Under `serve
    --project --mcp` the parent holds the port and both tokens across a restart, and the tabs and
    Claude Code reconnect on the same URL.
  - **On Windows** (slice WS-MC4, on the administrator's Windows machine): the host, the
    supervisor's child and its forwarding, the console handler and the guide's setup in PowerShell
    walked through; a Tonel file saved with a byte-order mark is read as without it, and a file
    rewritten with the same size within moments of its last write is read again whatever its
    stamp.
  - **Several writers on one image** (ADR-035 K; the administrator's decisions D139, D140 and D142
    to D146). Every code change is numbered and named after its writer — a Claude Code session,
    the browser, the files on disk, the image's own code —, and a dependency registry in the
    classic form (`addDependent:`, `update:with:from:`) tells each reader of what changed. A
    workspace hears another writer's change to what it read or watches as a notice at the head of
    its next reply, and the gate refuses its writes, evaluations and test runs until it has been
    told (`dependenciesChanged`); `watch_changes` is an MCP task that completes on such a change.
    A write over another writer's version asks the user by MCP elicitation — replace, keep, or
    replace and don't ask again for this writer (D145) — or in the browser page
    (`--approve-in any|browser`, D142); the answer reaches the image, never the model. A question
    that ends unanswered — expired, answered in the page, its call or workspace ended — is withdrawn
    from the client (`notifications/cancelled`); question ids are unique per start of the image, so
    that a late answer to a crashed image's dialog is taken for no other question; a retry is
    recognised whatever the order of its arguments' keys; and the supervisor's hold for an open
    question is bounded. A writer replaces its own code unasked: by default every Claude Code
    session the plugin serves is the one writer `Claude Code ClaudeMCP` (the option `writer`,
    `manytalk mcp --writer`, `serve --mcp --writer`; D146), so that today's session replaces what
    yesterday's saved, and with the word `session` each session is a writer of its own across
    `claude --resume` and a restart (D144). Files changed on disk under a running image are
    noticed by a poll and never overwritten: `adopt_changes` takes them in on the user's approval.
    A second process on a project serves it read-only, naming the writer to attach to.
- **The browser follows the image's code as several writers change it** (ADR-035 K.3; D140; the
  browser check's legs `--edit` and `--disk`): its views update when anyone changes what they show,
  naming who and when; an editor whose method or class changed underneath, or a save refused
  `stale`, opens a compare view — base, theirs and yours side by side — with Keep mine, Take theirs
  and Merge, so that nothing is overwritten unseen, between browser tabs too (D147); the
  **Changes** view lists the image's changes by writer with their differences, **Follow** opens
  each method a Claude Code workspace saves, the lists mark what Claude's workspaces depend on, and the Processes view shows the sessions'
  activity. The **Approvals** view answers the approvals the MCP endpoint asks, and **Load from
  disk…** takes in files changed on disk. Class references lists the code still bound to a removed
  class, marked.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them
  ships): the frozen code region's prototype read in holds on the release machine beside zoning's
  stages I and T (ADR-033 D.4, D.5, "Outcome"), the re-form's and the budget look's holds (WS-FC3,
  WS-FC5), the slide's chains with shadow slides on the x86-64 machines (WS-RC6), and stage C on
  both x86-64 machines at both settings (WS-P12.2: the counted samples under the reference
  executor and at the machine's workers, the re-form's rows, rung 10 at equal copy threads, the
  Windows commit charge with the region, the guard rows and the `serve` soak). The measuring
  builds `frozen-knobs`, `frozen-verify` and `frozen-census` never ship.
- The design records since 0.5.0: ADR-033's amendments "Stage C, the frozen code region" and
  "Stage C's build" (D133, D135, D136), with zoning's outcome (stages I and T not built, for now);
  ADR-035's sections J, recovery, and K, Claude Code beside the browser and other writers, with
  their amendments by their slices; ADR-034's shadow slides (D132).

### Changed

- **The frozen code region is on by default** (the administrator's decision D136; ADR-033 H.3,
  H.4): `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) opts out, the way back for a
  workload of rung 10's shape at many workers (known limits). What a program may observe is
  unchanged but the collector's work and `RuntimeDiagnostics frozenCode`.
- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; the
  administrator's decision D132): a region whose chain of waits would pass 256 regions slides into
  a buffer of its own and is copied back once its waits are done, so that a heap that slides nearly
  whole no longer slides near one thread's rate — 0.5.0's known limit; on the administrator's
  Linux machine the `switch` row's longest slides took 0.06 to 0.19 of 0.5's. The layout is
  unchanged at any thread count; the buffers, one of 32 KiB per copy thread, are counted with the
  side tables in C′.
- **A method is installed only in the class it was compiled for or a subclass of it** (the
  administrator's decision D141; §28.3): `addSelector:withMethod:` — and the browser,
  `PackageManager` and the build, which compile for the class they install in — refuse any other
  with `InvalidArgument`, before any effect. Before, a method of another hierarchy could be
  installed, and its stores to the receiver's variables wrote whatever slot their index named.
- **`manytalk serve`** checks `Host` and `Origin` on every request before a token is read (a page
  that DNS rebinding points at the loopback fails first), refuses a request body on every route but
  `/mcp` before reading it, and removes the token files it wrote on `SIGINT`, `SIGTERM` and `SIGHUP`
  — on Windows on a console's Ctrl-C, Ctrl-Break and closed window — before it ends as the signal
  would (the administrator's decisions D134 and D139); `nohup manytalk serve` keeps serving after
  its terminal closed.
- **A requested collection's touch-ahead expects no growth** (ADR-032 F item 3 as amended; D138):
  after `collectGarbage`, `collectCodeGarbage` or a save's collection the idle semispace is touched
  ahead up to the live words, no longer up to their growth since the last collection, which a
  request does not predict: rung 10 at 1 GiB under the reference executor peaks at 4 484 MiB with
  the region and 4 481 without it, where the copy alone peaked at 4 534.
- The staged-conformance statement is ManyTalk 0.6's, its scope 0.5's: `StagedConformance current`
  answers the version `'0.6.0'`.

### Removed

- Support for 0.5.x: only the current series, 0.6.x, is supported (the administrator's decision
  D45).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (ADR-011 C.3; slice
  WS-K28; 0.5.0's known limit, D128): a wake left over from an earlier park could resume it, and
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` failed about one
  seed in 30 000 to 90 000 at 63 workers under `--level0`. A process cancelled while it holds at a
  checkpoint, or waits in `Checkpoint await:`, no longer stays listed there (WS-K29). Programs
  without a `ScheduleScript` run as before.
- On macOS a heap made after another was dropped in the same process no longer makes its
  semispaces resident whole (the administrator's decision D130): the semispaces are fresh mappings
  (`mmap`, `munmap`) backed as touched. A `run` that builds its image and then opens a session with
  1.5 to 2 GiB semispaces peaked at 4 235 MiB, now 150; the heap's unit tests at 44.7 GiB, now
  2.6.
- A class whose class side overrides a message of the reflective protocol — `name`, `package`,
  `superclass`, `isValueClass`, `methodDictionary`, `addSelector:withMethod:` and kin — is
  described, browsed, edited, saved, written to its file, removed, given a new version and
  recovered like any other (slices WS-K43 and WS-K44; ADR-021 C.4 to C.6): the tools, the
  classifier, the in-image compiler, the files and the boot read and change a class through
  `Behavior`'s class-side readers and writers (`Behavior nameOf:`, `superclassOf:`,
  `in:addSelector:withMethod:` and kin), which send it nothing, and compare classes by identity;
  defining or saving such an override warns that only the application's own code sees it.
- The release gate's quickstart allows each `manytalk test` line 300 s, where 60 s were too few on
  Windows for the image's suite, and the README says the suite takes about two minutes, not
  seconds (slice WS-K44b). The suite itself is shorter again: the override tests of WS-K44 work
  in scratch packages — six rows through a class's whole life, each in a package of its own, and
  the rest through a short check, the rows of one test sharing its package —, so that the suite
  runs in about 105 s on the release machine where it took about 175 s. The gate's summary names
  no longer fail under a locale whose decimal separator is a comma (`LC_ALL=C` for the step's
  `printf`).
- A Tonel file saved with a UTF-8 byte-order mark, as editors on Windows may save one, is read as
  without it, where the build refused it (slice WS-MC4).
- With the frozen code region formed, a `--heap-fixed` or `--heap-limit` the loaded image does not
  fit names what the image needs with the region counted once (slice WS-FC2b, found by the release
  gate): it named the semispace's words alone, "the fixed heap of 16777216 bytes is below what the
  image needs: 1048576 bytes" for the 17 MiB kernel image, where it now reads 17686520 bytes, as
  `--gc-frozen-code off`'s 17463416. Which sizes are refused is unchanged.
- A `MessageNotUnderstood` reconstructed beyond a boundary answers its `messageText`, where it
  signalled a new `MessageNotUnderstood` (slice WS-K39); the refusal of an owner-bound capability
  across a boundary names every owner-bound class.
- `manytalk lint --project` no longer cites `CONTRIBUTING.md`, which an application project does
  not have; and documents that the release no longer bore out are corrected (getting started's
  sections 4 and 8, example 8, the glossary, the command line).

### Security

- **An evaluation can no longer reach the web server's sockets or forge the change notifier's
  records** (ADR-035 K; slice WS-MV3b). Socket handles were small numbers any process could use;
  the host now binds every handle to the process that opened or accepted it and refuses every other
  process's use before effect. `SystemChangeNotifier notify:` copies a record into a `SystemChange`
  of plain data, read without a message to it, so that no evaluation's code runs in a browser tab's
  process or answers the user's approval there.
- **Plain data at the privileged processes' boundaries** (ADR-035 K; slice WS-MV6; the
  administrator's decision D149 for what stays): an actor's turn asks its behaviour whether it
  takes the selector (`acceptsActorMessage:`), and the services a program can reach — the change
  notifier, the package manager, the Transcript, the change journal's recorder, the listener, the
  sources writer — take their own protocol alone, each argument told by its class without a
  message to it, so that an object of a program's own class no longer runs its methods in a
  service's turn; what crosses back — a result's print string, an exception's text, the
  Transcript's — is a String; and an evaluation no longer gets the image's code counted as its own
  by a change record it notifies or by naming kernel packages the application's.
- **Connections that send nothing no longer take a server's descriptors or its accept** (slice
  WS-RJ3): a local process without a token that opened connections to `serve`'s port and kept them
  silent starved its accept, and took every descriptor of `serve --project --mcp`'s supervisor
  within seconds. A served port now answers a connection only once it has sent its request's head,
  or a line presenting a token; the others wait outside the image, a bounded number for ten
  seconds each, the oldest closed first. Under a flood of 200 silent connections a second, a
  genuine request is answered within 0.4 s.
- **The image's own code is another writer's to an evaluation** (the administrator's decision
  D143): what the build loaded and nobody changed since counts as the writer `image`, so an MCP
  workspace's evaluation is refused replacing it and the code tools ask the user. `SECURITY.md`,
  the guide and the workflow skill state what the notices, the gate and the approvals guard
  against: the model acting on stale knowledge or overwriting the user's work by mistake — a
  mistake guard, not a sandbox against a model that sets out to circumvent them, where Claude
  Code's permissions and the user's settings are the limit.
- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40, found by the frozen code region's store
  audit): a class forged by `basicNew`, a forged `RegionControl`, `CompiledMethod`, `BlockClosure`,
  `Context` or capability handle could have a primitive write a method's literal, seal, bind or
  rebind what its slots named, or run unverified bytecodes; and a closure's copy given another
  context wrote that context. A behavior is now taken only when the class table records it,
  compiled code and every runtime capability only when runtime-protected, and nothing stores into a
  `BlockClosure` on a program's behalf. Each path has a test that failed before the fix. In every
  release since 0.1.0.
- **A request body or a WebSocket payload is read in time proportional to its length** (slice
  WS-MC3b): a body cost the square of its length — 1 MiB about 12 minutes of its connection's task,
  on any route and without any token, since a body was read before the route answered; now 1 MiB
  in about 0.55 s on the release machine. In every release since 0.1.0.

### Specification

- None consumed since 0.5.0; the specification and the matrix's 311 rows are 0.5.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **Rung 10's churn at 15 workers may make one collection more with the region** (ADR-033 H.5; the
  administrator's decision D138 (1); slice WS-FC5): at 512 MiB and 1 GiB live the region's cheaper
  copy keeps the heap rule's budget at its floor, and the loop may collect once more than at `off`
  — about 0.5 or 1 GiB more copied, 19 to 50 ms more in pauses —, each pause shorter but, at equal
  copy threads, its share of the time higher where the extra collection falls (3.10 to 3.13 %
  against 1.94 to 1.96 % at 1 GiB and 8 threads, 2.32 to 2.44 % against 2.15 % at 512 MiB and 15).
  `--gc-frozen-code off` is the way back for such a workload.
- **The region on the x86-64 machines** (slice WS-P12.2; ADR-033's notes): on the administrator's
  Linux machine (127 workers) and Windows machine (63), as on the release machine, every program
  of rung 11 copies about 5 to 19 % of the MiB it copies at `off` and spends a smaller share of its
  time in pauses; a re-form takes about as long as a requested compaction of the whole heap. Three
  effects there:
  - D138's extra collection at x86-64's thread counts: on the Windows machine rung 10's churn over
    512 MiB at 16 copy threads collects once or twice more in its loop at `on` (about 1 GiB more
    copied, each pause shorter, its share 1.57 % against 1.19).
  - On the Linux machine the same churn's longest pause passes 50 ms at `on` where `off` stays
    below, in runs whose count-up chose 8 copy threads: 51.23 against 49.18 ms under the
    reference executor, both at 8 threads, and 53.15 against 47.17 at 127 workers, `off` at 16 and
    32 threads; at 16 threads both stay below, `on` lower (39.61 against 47.67 ms).
  - On the Windows machine under the reference executor at `on` the churn over 512 MiB and 1 GiB
    commits 0.9 to 2.1 GiB more than at `off` that it never touches, the working set unchanged;
    the charge stays within the ceiling (D124).
- **What the region keeps or leaves to a re-form** (ADR-033 G.6, H.5; D138 (2)): new code is
  folded in only at a re-form — `collectCodeGarbage`, a ceiling's pressure, or the next build —, so
  a session that installs code and never meets one copies that code at every collection, as
  without the region (about 1.6 KiB a method); and a removed global's value or a class that only
  replaced region code named stays reached until a re-form or the next load. No trigger by the
  volume of new code is built.
- **Other effects of the region read on the release machine** (ADR-033 H.5): two single
  collections slower within D92's numbers in the prototype's holds (rung 10 at 128 MiB at 15
  workers one of 31 at 37.32 ms against 9.34; T4 under the reference executor one of nine at
  10.07 ms against 1.45); the load about 5 ms longer (`run --eval nil` 34.0 against 28.9 ms), the
  rule's walk; the method cache's lookups, indexed by the selector's address, at 0.33 to 0.93 of
  0.5's on seven programs and 1.06 on one. On Windows under `--zeroed-semispaces` the region's
  words, about 16 MiB, lie above the ceiling's commit, as the side tables do (D126).
- **The `Plain` loop runs about 14 % longer with the region on the release machine** (found after
  the release by slice WS-P12.1's readings, ADR-033's notes; the administrator's decision D152): of
  ADR-032 G.3's 61 guard rows read at `on` against `off` on one 0.6.0 binary, five lie above
  1 + σ, all the `Plain` loop of `tx_costs`, at 1.136 to 1.141 times `off`'s time under the
  reference executor and on one worker, at both code layouts (3 261 to 3 265 against 2 867 to
  2 875 ms); every other row lies within 1 + σ. Against 0.5.0 the same loop reads 1.12 to 1.14 in
  the §34.4 baseline's C.1 row and 1.158 to 1.208 in its interpreter rows. The prototype's
  readings and the Linux machine's showed no such cost. The cause (slice WS-PL1) is a collision in
  the method cache, 1 024 slots direct-mapped by a hash of the class and the selector's address:
  the region moves every Symbol, and with this image `OrderedCollection>>removeFirst` and the
  `isEmpty` it sends share a slot and evict each other once an iteration (2 000 046 misses at `on`
  against 70 at `off`, about 200 ns a miss); with the hash salted so that its slots fall
  otherwise, the loop runs at 1.009 of `off`'s time. A layout accident of this image, which any
  change to the kernel's code may move;
  `--gc-frozen-code off` is the way back for a workload it matters to.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences; as in
  0.5): at the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine and about 1.6 times at one thread, 1.0 to 3.0 times on
  the x86-64 machines; at the default ceiling no counted sample compacts, and below about twice the
  live words, where 0.4 could not run, memory is paid with pause (D104). Since the shadow slides
  only a run of objects larger than two regions each still waits in one chain, each step one
  object's move.
- **Windows gives pages back slowly** (as in 0.5): the switch's decommit of 45 to 59 M words takes
  16.5 to 30.6 ms of its pause on the administrator's Windows machine, and the commit cap's
  give-backs pay that rate inside their pauses.
- **On Windows the commit charge may still pass the ceiling** (ADR-034 C.6): inside a copy by at
  most the words it copies and a 16 MiB step, inside a compaction that `auto` chose without a
  switch by the side tables' share, about 2.2 % of the carved words (as in 0.5); and inside a
  re-form's stop by the region's growth, the words its fold commits after the copy's commit ahead
  was capped, the rule step at the stop's end holding it within the ceiling again (ADR-033's notes
  of slice WS-FC2).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.5): each label open at a
  collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open attempts
  carve about 500 MiB for 28 MiB live and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at
  the cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not
  built, for now (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.5): from about half
  a GiB live give `--gc-threads` the cores less one (15 on the release machine, 63 on a 64-core
  Threadripper), an advice from three machines' readings; a start on a busy machine counts up
  short. Every start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for
  it on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines;
  `--gc-threads` skips it. On the x86-64 machines a live set that grows after a requested
  collection pays its new pages' first touch in the next full pause, about 180 to 210 µs a MiB
  against the release machine's 50 (ADR-032 F item 3; slice WS-K41). Waiting workers beside the
  copy paused it 11 to 46 % longer on the administrator's Linux machine, 0 to 13 % on the Windows
  machine: a reading, nothing built.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program.
- **The MCP commands are a preview.** Their tools, replies, options and the plugin may change in
  0.7.0. The notices, the gate and the approvals are a mistake guard, not a sandbox (D143): an
  evaluation runs arbitrary code in the image, and the approval dialog holds only where no Claude
  Code `Elicitation` hook or SDK callback answers it — the browser page's approval, whose token the
  user's deny rules keep from the model, is the answer no hook can give (D142; `SECURITY.md`).
  `run_tests` is the application's quick check: kernel tests need `manytalk test`'s fresh process.
  Under one writer name two sessions working at once replace each other's code unasked, by the
  user's choice of the setting (D146; the notices still tell each of the other's changes). What an
  evaluation keeps after WS-MV6 is stated (D149): a message of a service's own protocol sent past
  its class side carries whatever words its sender writes — a change record naming the tools,
  `mcp`, a recovery or no writer makes the image's own code replaceable without an approval —, and
  an evaluation may add methods to the kernel classes trusted by their class. A read-only second
  process does not take writing over when the writer ends (the next start does), and a package's
  record is not taken in from disk. `run_tests` follows a test class's own `isAbstract` and
  `testSelectors`. On Windows a same-size rewrite within one NTFS tick of the image's own write
  can be missed for good when no poll or compare runs within the next two seconds, and the change
  journal's access outside the user's profile is not yet verified. A crash, `SIGKILL` and a
  console host that ends without its close event leave `serve`'s token files.
- **What 0.6 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.5, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.5: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); `--level0`'s idle cost on the `Plain` loop read +2.98 % on 0.5.0's release candidate
  against ADR-022 G.5's 2 %, which no longer binds a release (D82). The chain's bounds are
  constants: eight segments, 4 096 log entries, 65 536 owner steps with a buffered write.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s;
  the x86_64 archive under ARM64 Windows' emulation is not supported. The tag budget: about 1.3
  hours of allocating parallel callbacks on 15 workers without a full collection exhausts it.
  Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` or `--project` writes
  them back; a new version of a class with subclasses is refused (D37, question 12); an actor an
  earlier evaluation spawned is listed but closed only by that evaluation or by itself (D50).
- The archives are unsigned, the macOS one not notarised (D37, question 15) and the Windows one
  subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token — or, for `/mcp`, the MCP token —
  controls the image; an authenticated user can spawn tasks and actors until the ledger and the
  actor table are full; an actor something still reaches, a busy actor and two actors in a request
  cycle stay; any code of the image may change the collector's settings at run time (D120); no
  TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine; the administrator's 8× target is closed (D46).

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
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.5.0's entry.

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
  The limits that still hold are in 0.5.0's entry.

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
  tick (resolved in 0.2.1). The limits that still hold are in 0.5.0's entry.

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
  that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
