# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
once 0.1.0 is cut at milestone M7.

## [Unreleased]

### Added

- Slice WS-P1.3 (2026-10-28): **the §34.4 baseline ManyTalk 0.1 publishes**, every category of
  ADR-021 E.1 measured on the release candidate 554287f (ADR-021 E.3, E.6, J.1 step 5; D37 questions
  3 and 10; D38), in `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.1: the §34.4 baseline
  (release candidate 554287f)" — the section `tools/baseline_check.py` reads, its commit the
  candidate's —: `tx_costs`, `tm_costs`, `commit_clock`, `family_costs`, `sched_costs` and
  `gc_costs` rerun beside main 32e8193 (P1.2's tree) and compared with pass 1 through P1.2's tables
  of builds; the decisions of E.4 with their experiments and outcomes, A11.3's and A11.5's remedies
  measured again (an ASCII `at:` at 16 K the prefix check's −5.9 % of the loop, allocating callbacks
  at 95–99 % of compute-only callbacks' speed-up on 15 workers) and E.4 (a)'s counts on the
  candidate (collisions at most 0.000 70 % of the probes); the machine (the M4 Max, macOS 27.2,
  rustc 1.99.1, the release profile). **The release gate's three checks hold**: G.5's 10 µs bodies
  10.17× on 15 workers (at least 8×), 100 µs bodies inside one transaction 8.79× (at least 7×), and
  D38's check of the owner's target row, 10 µs bodies inside one transaction, 5.68× and 5.82× in two
  sessions (at least 5×). **The tag budget's horizon moved**: A11.5's batch made allocating
  callbacks faster, so they exhaust a lineage in 1.3 hours on 15 workers (1.9 in pass 1) and 13.1 on
  one, the stage-6 soak in 334 hours; the staged-conformance statement's known limits carry the
  sentence. The README and `docs/architecture.md` point at the section. Documents only: no code
  changed.
- Slice WS-A11.3 (2026-10-27): **the ASCII kind** — `String >> at:` and `size` in constant time on a
  String or Symbol whose characters are all ASCII (ADR-021 E.4 b, adopted by slice P1.2's rule;
  ADR-001's amendment, ADR-005's notes). Completion records that a byte value's bytes are all ASCII
  in the header's format kind (`variableByteAscii`, the sixth kind of FORMAT bits 8–13), once, never
  afterwards; every reader of the format sees `Bytes`, so the collector, the image, the barrier, the
  boundary, equality, hashing and `==` treat both kinds alike, and only `at:`, `size` and
  `StringBuilder >> nextPutAll:` read it. Measured (`sched_costs --only strings`): an ASCII `at:` at
  16 384 characters 237.5 → 177.4 ns, what one at 16 costs, so the prefix check's share of the ASCII
  loop at 16 K falls from 19.3 % to none (E.4 b asks at most 10 %); `size` at 16 K 259.4 → 160.2 ns;
  non-ASCII strings and every row of `tx_costs` and `family_costs` unchanged within the noise. The
  kind is 33 — the bytes kind with FORMAT bit 13 set — so that the runtime decodes a header's format
  from the kind's low five bits with the old code; a first build with kind 5 had made every slot
  access dearer (C.1's `Plain` loop 3.2 % slower). **Runtime layout version 9**: `manytalk version`
  prints `runtime layout 9`, `verify` refuses an image of layout 8 and `build` rebuilds it; the
  loader rejects the kind on bytes that are not all ASCII. `RuntimeDiagnostics isAscii:` (§31)
  observes the kind; the bootstrap fixpoint compares it between the two compilers' literals;
  `manytalk inspect` counts it; `sched_costs --only strings` takes `--build NAME=MANYTALK,IMAGE` to
  compare builds. Tests: `AsciiKindTest` (5) and Rust tests in `mt-core`, `mt-heap`, `mt-values`,
  `mt-interp` and `mt-boot`.
- Slice WS-P1.2 (2026-10-27): the §34.4 baseline's experiments decided by their rules, and the
  release profile written out (ADR-021 E.4 a, b, c, f, g and F.4; D34; D37 questions 3 and 5).
  Numbers in `crates/mt-conformance/benches/RESULTS.md`, "E.4's experiments and the release
  profile".
  - **`#[inline]` on the heap accessors** a shared read crosses crates for (`mt-heap`'s header and
    field reads and `Space::shape_at`, `mt-core`'s header helpers): it recovers 109 % of a
    thin-LTO build's gain on `tm_costs`' shared-read rows, so E.4 (c)'s rule adopts it and not thin
    LTO. A `var` binding's read takes 5.3 ns instead of 9.6, a stripe's 5.6 instead of 9.4; on main
    as it stands C.1's dispatch-bound `Plain` loop runs 14.2 % faster, the owned loops 8–12 %, an
    exported failure costs 2–8 µs less, and round 1's in-attempt access cost (ADR-020: an access
    inside an attempt 2–3 % slower since WS-A10.2) is gone — its cause the out-of-line calls into
    `mt-heap`, whose placement WS-A10.2's larger crates had moved.
  - **The release profile** written out in `Cargo.toml` — `opt-level = 3`, `lto = false`,
    `codegen-units = 16`, `debug = false` — and `[profile.profiling]` with line tables for sample
    profiles (`cargo build --profile profiling -p manytalk`).
  - **The `barrier-stats` measuring build** (`--features barrier-stats`, never shipped; its counts
    reported at exit under `MANYTALK_BARRIER_STATS`): over the suite, G.5's program, the stage-6
    soak's selection and a browser session the barrier's caches collide on at most 0.000 5 % of
    their probes, against E.4 (a)'s 0.5 %, so they stay direct-mapped by `tag & 15`.
    `scripts/check.sh` lints the feature.
  - **E.4's other rules**: the home-tag flag's prototype (side branches only), in its sound form,
    gains 0.9 % on `Plain` before main's last merge and 2.3 % after it, where it costs G.5's
    operation 2 % — never 2 % without a loss elsewhere —, and is dropped; the ASCII mark for long
    strings is adopted (the prefix check 18.3 % of the ASCII loop at 16 K, over 10 %) and the
    worker-local batch of subdivision records is needed (allocating callbacks at 69.5 % of
    compute-only callbacks' speed-up on 15 workers, under 90 %), both for slice A11.3 to build; no
    root that follows a peak reaches 5 % of a pause (the largest 0.04 %); shared-region class-side
    objects (F.4) gain no 2× over ADR-014's items 1–3 and are not adopted; `parks`' cost a member
    still grows with the family (81–96 µs a park at 10 000 members, 14.5–16 at 2 000), and a sample
    profile locates it — every access to the lent object walks all the family's grants, the
    admission validates them in pairs —, named for M8.
  - **Bench sections**: `sched_costs`' `strings`, `subdivisions` and `classSide`; `gc_costs`'
    `burst` and `soak`; `tx_costs`' `--build` (several builds, alternating) and `g5`;
    `family_costs`' `--parks-members`.
- Slice WS-P1.1 (2026-10-24 to 2026-10-27): the §34.4 baseline's first pass (ADR-021 E.1–E.5, E.4 h;
  D37 questions 3 and 10): every category of E.1 measured once on the M7.0 base (main 4ff745d), the
  rows reading WS-A11.1's counters after its merge; nothing decided (E.4's rules are P1.2's), no
  runtime code changed.
  - **Two benches** (`mt-conformance`, `harness = false`, compiled by `scripts/check.sh`, never run
    by it): `sched_costs` — ADR-011's futures demo, request, task, future and fork round trips,
    what the creator pays to establish a child's context (and the plans alone), a result's and a
    failure's publication, and the tags G.5's program, the futures demo and the stage-6 soak's
    selection issue (`--only horizon`) —; `gc_costs` — pauses over live heaps of 10 MB to 1 GB at
    1, 4 and 15 workers, the root set at a burst's peak and after its release, collections against
    the allocation rate, the pauses' share of G.5's run. Every bench now settles before its first
    section (`support::settle`). Numbers in `benches/RESULTS.md`, "The §34.4 baseline, pass 1".
  - **The reruns**: `tx_costs`, `tm_costs`, `commit_clock` and `family_costs` against their last
    records (78b3f1b, cf05b81), the rows that moved measured again over eight environment sizes:
    the `Plain` loop 9.4 % slower than e4b4bfb's — the image's growth, not the code: the same
    binary runs it 8.4 % faster over C8.0's corpus —; a transactional read 1.7–3.4 ns dearer since
    M6's view and witness tests; a `var` class variable's and a class-side slot's read inside an
    attempt 8–10 ns dearer and an exported failure 2–3 µs, not located (P1.2's). D.8's rule
    unchanged (the tick stays).
  - **The checks and the target** (E.3; D37, question 3): G.5's 10 µs bodies on 15 workers
    10.17× (at least 8×), 100 µs bodies inside one transaction 7.86× (at least 7×); the owner's
    target, 10 µs bodies inside one transaction at least 8×, stands at 1.79× on this pass's
    tree — the gap WS-A11.2 narrowed to 6.02× (under Changed; D38).
  - **New numbers**: a future's scheduling overhead 4.1 µs; `childCreate` 1.7 µs, while an
    `under:` plan costs 14 µs and 28 µs per further name to build in Smalltalk at every
    establishment and a read-only borrow's plan 37 µs; a collection's pause 0.35 ms per MB live,
    nearly flat in the workers; 10 000 live obligations 0.04–2.6 ms of pause; the roots that follow
    a peak at most 1.7 µs; G.5's run collects once, its pause 4.3 % of the operation on 15
    workers.
  - **The tag budget's horizon** (E.4 h; D37, question 10), from WS-A11.1's `RuntimeDiagnostics
    tagBudget`: a child spends a tag when it allocates and no tag is reissued before M8, so G.5's
    program with each callback allocating one small object exhausts a lineage in 1.9 hours on 15
    workers (15.6 on one); compute-only callbacks and futures spend none, the stage-6 soak 8 350 a
    seed (282 hours of soaking), a browser session about 130 a minute (63 years).
  - **Pass 2** (WS-A11.1 merged; macOS 27.2 after the owner's restart): the checks 10.52×, 7.93×
    and 1.95× with WS-A11.1, 10.34×, 7.69× and 1.82× with 4ff745d's binary on the same machine;
    the `Plain` loop 6.9 % faster over the larger corpus; `parks` with 10 000 members 80–101 µs a
    park, its cost growing with the family. WS-A11.2's notes carry the later numbers of the 10 µs
    bodies inside one transaction; P1.3 measures the release candidate.
- Slice WS-H1.2 (2026-10-27), the release documentation brought up to what is built (ADR-021 H,
  the plan of H1.1's notes; D37): the README points to the staged-conformance statement under its
  status table and, after the Quickstart block, describes `serve --open` and the browser's editing;
  `SECURITY.md` gains "Code modification through the tools", `server.cancelConnection`, the
  collection diagnostics and the leases' regions; `CONTRIBUTING.md` lists the gates as
  `scripts/check.sh` runs them and the release gate's flags; `docs/development.md` its repository
  map without "M7 adds", M7's parts of the crates, `serve --open` and the class-side forms among
  the conventions; `docs/architecture.md` reaches ADR-009's phase 3 "as a mechanism and a
  fixpoint" and gains a §9 on the web tools and the code-modification path;
  `docs/getting-started.md` describes 0.1 — the archive, the image lookup, the fixpoint, the
  class-side forms in standard Smalltalk first, the inspector, a section "Edit in the browser",
  what 0.1 leaves out —; `docs/glossary.md` gains M7's terms; `manytalk`'s crate documentation
  lists `verify --fixpoint`, `serve --open` and `--sources-dir`. `tools/docs_check.py` fails on a
  line outside a fenced code block that begins with `>>` (a selector split from its class, which
  renders as a block quote), with two tests; the nine such lines of `docs/web-tools.md` and the
  ADRs are rejoined, no word changed. The CHANGELOG's 0.1.0 section is drafted for round 3.
- Slice WS-E8.2 (2026-10-27), the browser's class and package editing — the editing half complete
  (ADR-021 D.1, D.2, D.6, D.9, C.3–C.7; spec §28.3, §28.6.1–28.6.6, §1.10): `ToolSession` answers
  `code.classify` (a header edit's dry run: no change, ordinary, descriptor-changing or refused, the
  deciding properties, whether a new version is possible, the subclasses that prevent one),
  `code.defineClass` (a class of any kind defined into a package with its methods, a header change
  of a bound class applied in place or refused with its classification, and with `newVersion` a new
  version of the class, the old one retired), `code.removeClass`, `code.definePackage` and
  `code.removePackage`, each one `PackageManager apply:`, every refusal before effect on D.1's tags;
  only `inspect.elements` (cut from 0.1) stays `unavailable`. `code.classes` marks retired classes
  with their version and answers an identity hash by which `code.class`, `code.protocols` and
  `code.source` reach them read-only; `code.packages` lists the run-time packages without a class;
  `code.source` answers whether a method is the generated `initializeDeclaredBindings`, which the
  session refuses to save or remove, and `code.save` answers the method's boundary-capture warnings.
  In `<mt-browser>` the class pane edits a class's header and comment, Save classifies first, an
  ordinary change applies in place, a descriptor-changing one offers Create new version or says why
  there is none (naming the subclasses); New class…, New package… and Remove… join the lists' tool
  bars; retired classes are listed with their version and shown read-only, the generated method
  derived, Ctrl/Cmd-I in the editor inspects; `code.classes` and `code.packages` walk the classes
  unsorted (61 → 13 ms and 87 → 33 ms). Under `manytalk serve --sources-dir` every class and
  package change rewrites its Tonel files (a removal warns, naming what to delete). The `--edit`
  browser leg is D.9's whole (`edit.complete` true), the release gate's step 4 with it;
  `ToolSessionTest` gains 12 tests, `serve.rs` one over real sockets with the written files built
  and verified, `test_browser_check.py` 16.

- Slice WS-C8.2 (2026-10-27), class definition, the classifier, new versions and removal in
  `PackageManager` (ADR-021 C.2–C.6, C.8, F.3, F.5, F.6; spec §28.3, §28.6.1–28.6.6, §1.10,
  §19.11.12): `PackageManager apply:` now applies `ClassSave`, `ClassUpdate` and `ClassRemoval`.
  A `ClassSave` defines a class of any kind — identity, value, abstract value, exception — into a
  package the registry holds (a boot or run-time package, never `Kernel-*`, `System` or `SUnit`):
  the Tonel header read by `ClassDefinitionReader`, every method compiled first against the
  definition (`ScopeAnalyser forDefinition:superclass:meta:`, the context of a class that does not
  exist yet; by one plain `parallelCollect:` from eight methods on) and any failure refusing the
  whole change before effect, every failure listed, then `Behavior primDefine:`, the methods, the
  class-side `initialize`, `privateSealDefined`, `primBind` and `#classDefined`; a class-side
  `initialize` that stores a fresh identity object is refused with ADR-011 E.3's violation and
  C.8's sentence. `PackageManager classify:against:` (a request, a dry run) compares a header with
  the class's reflective state row by row as C.4's table reads and answers a `Classification`
  (`#noChange`, `#ordinary`, `#descriptorChanging` or `#refused`, the properties that decide it,
  `newVersionPossible`, the subclasses that prevent a new version, a text); every corpus class's
  own header classifies as `#noChange`. A `ClassUpdate` applies an ordinary header change in place
  (`Class >> primUpdate:`, `#classChanged`), answers `#noChange` without a record, and refuses a
  descriptor-changing or refused one with its classification. A `ClassSave` with `newVersion`
  recompiles every method of the bound class from its source against the new definition (the
  generated `initializeDeclaredBindings` skipped), defines the new class under the name — a fresh
  descriptor and domain, a fresh schema — and rebinds it (`#classVersioned`): the old class is
  retired, unbound and still linked, with its descriptor, domain, schema, methods and instances, so
  old values keep their class and hash; a class with subclasses gets no new version (D37 question
  12), and an image without sources none either. A `ClassRemoval` refuses a kernel class and one
  with subclasses and otherwise unbinds the name through the new `Smalltalk removeKey:`, which
  announces `#classRemoved` (`#globalBound` for another global). `PackageManager versionOf:`
  and `classNamesInPackage:` are new requests, `isRetired:` C.5's rule (the class's name is not
  bound to it, as `ToolSession >> isRetiredClass:` reads it); `CodeChangeResult` carries a class
  change's `classKind`, `version` (D.1's `{ name, kind, version, epoch }`) and `package` (for
  WS-E8.4's sources writer), `CodeChangeRefusal` the refusing `Classification`. The classifier
  compares a header's `#type` with WS-E8.4's `Behavior >> instanceShape`. `manytalk lint` gains
  the checks `missing-class-comment`, `missing-package-comment` (F.6; `file:line`) and
  `code-modification-primitive` (C.2: a `<primitive:>` declaration of a code-modification
  primitive outside the class definitions of `Behavior`, `Class`, `ValueClass` and
  `SystemDictionary`), each with Rust unit tests; the corpus has none. `ClassDefinitionTest`'s
  corpus legs (31 tests, sixteen of them the corpus's own headers in groups that meet a
  collector-stress run's time limit) and `PackageManagerTest`'s class kinds (3 tests, replacing the
  `unavailable` test); WS-D7.2's two F-34.3-186 legs (`ConformanceSchemasTest`, a `#fields`
  change; `ValueEvolutionTest`, an `#equalityKey` change) pass over the manager, unchanged.

- Slice WS-D7.2 (2026-10-27), the release gate complete (ADR-021 J.1, G.5 as amended, E.1, E.3,
  E.6, I, A.2; D37 questions 3, 6 and 9): `scripts/release-gate.sh` runs all ten steps — step 2
  the whole-corpus fixpoint without its guard, step 4 the browser checks through the new
  `tools/browser_legs.py` (every leg of `tools/browser_check.py` but the cut `--cancel`, `--inspect`
  among them, each against a throw-away `manytalk serve --port 0` of its own — the release binary
  over the gate's fresh image —, the URL read from the `serving` line and never printed, every
  `token=…` redacted in the legs' output, the saved summaries, the servers' logs and every step's
  log, each leg's verdict read from its summary, a flag the check does not offer "not built yet"
  and failed),
  step 5 `tools/baseline_check.py` (new: the §34.4 baseline section of `RESULTS.md` under a contract
  — the last section naming the baseline, its commit an ancestor of `HEAD` with nothing measured
  changed since or "re-measure", every category of E.1 filled and fallback progress "not
  applicable", the two ratified numbers and the owner's target as checks —, `--with-benches`
  rerunning `family_costs --only scaling` on a quiet machine under the measuring lock), step 6
  `scripts/quickstart-check.sh` (new, with `tools/quickstart_check.py`: README.md's Quickstart
  block line by line in a fresh clone at `HEAD`, the developer's `CARGO_HOME` read-only and offline,
  a fresh `target/`, 600 s for the build and 60 s for every other line, the serve line's
  `code.source` and `eval.evaluate` round trips over a standard-library WebSocket client and its
  clean stop; `--warm` in the checkout itself, `--fresh-cargo-home` online) and step 9
  `scripts/package.sh --no-build` with its own smoke test. F-34.3-187's declaration route: an
  exception class declared at run time through `Behavior primDefine:` has its schema validated
  completely before the class exists, its declaration refused inside a transaction, its schema
  immutable afterwards (`ConformanceTransactionExportTest`). F-34.3-186's layout-change leg over
  `PackageManager`'s new-version workflow for a value class whose `#fields` or `#equalityKey` change
  (`ConformanceSchemasTest`, `ValueEvolutionTest`), skipping until WS-C8.2 applies class
  definitions. The stage-6 soak selects `SharedCacheTest`, `WriteOnceTest` and
  `PackageManagerTest`; the staged-conformance statement's native row states `fileWrite` under
  `--sources-dir` as a fact. 1539 SUnit tests (1493 passing, 46 skipped) under each executor —
  main's 1536 plus the three legs, the two F-34.3-186 legs skipping —, all but those two passing in
  the fault-injection build (ADR-021's "Implementation notes of slice D7.2").

- Slice WS-E8.4 (2026-10-27), the processes tool's last diagnostics, the server's cancel, the
  error-report viewer and `manytalk serve --sources-dir` (ADR-021 D.5–D.8; D37 questions 2, 6 and 9;
  §28.1, §28.2, §29.1, §30.1, §31): `diag.collections` answers `RuntimeDiagnostics collections`
  under its names, shown in the Processes view's new Collections section; `diag.grants`' lease
  records name `regionKind` and `regionId` (a domain kind and a diagnostic id, never an address),
  shown in the Regions view's Region column; `server.cancelConnection { pid }` has the listener
  actor cancel another tab's connection task through the cancellation capability its connection
  table holds — each task records its pid in its control cell; the asking tab's own task is refused
  `ownConnection` —, offered as **Cancel…** on the other connections' rows: that tab's evaluation
  ends with the cancellation and the tab reconnects, a control of the server that reads nothing of
  the cancelled process; `evaluationFailed` carries the failing evaluation's logical stack `[{
  className, selector, isBlock }]`, listed under the workspace's status line; under `manytalk serve`
  an unhandled error's report — a callback's, say — goes to the `Transcript` service between two
  executor slices instead of standard error (`run` and `test` keep standard error, and a report
  still queued at the stop goes there). `manytalk serve --sources-dir <dir>` grants the one
  directory the image may write: `mt-net`'s new `fileWrite` (`SystemFile write:contents:`; an
  external effect refused inside a transaction before effect; a temporary file renamed over the
  target) writes exactly `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and
  `<Package>/package.st` under the canonical directory (`mt_net::sources`: no `..`, no symbolic link
  out), and the `SourcesWriter` actor rewrites a class's Tonel files in place after every successful
  `code.save` and `code.removeMethod` — the changed method's chunk replaced, added or removed, every
  other byte kept —, for the packages `PackageManager` knows; the reply names the files written, and
  a failed write is a warning that never undoes the image's change; `manytalk build` and `manytalk
  verify` from the directory see the edits. The export's fix: `code.export` and the written files
  leave out a class's generated `initializeDeclaredBindings` (B7.1's boot refuses it in a source)
  and render `#type` from the new immutable-read primitive `behaviorInstanceShape` (`Behavior >>
  instanceShape`) and, under `--sources-dir`, the class file's `#variable` and `#exportDescriber`; a
  class with forms, a `#variable` type and an export describer reads back exactly through the Tonel
  reader. `Json renderString:on:` renders a String's UTF-8 bytes instead of walking it with `at:`,
  which is O(index) on non-ASCII text: a package's export went from beyond the 200 M-step budget to
  about 3 s. 1549 SUnit tests (1505 passing, 44 skipped) under each executor on the tree merged with
  main 2fbb428 (WS-E8.3) — main's 1536 plus `SourcesWriterTest` (6), six `ToolSessionTest` tests and
  one `HttpServerTest` test —, all 1549 passing in the fault-injection build; `mt-net`'s path rules
  and whole-file write, the host's report queue and file policies, and three real-socket tests in
  `crates/manytalk/tests/serve.rs` (the cancel and the reconnect, the report on the Transcript, the
  development loop on a scratch copy of `corpus/`); `cli.rs`'s `--sources-dir` parsing in a commit
  of its own for the integrator (ADR-021's "Implementation notes of slice E8.4", ADR-008's notes,
  `docs/web-tools.md`).

- Slice WS-E8.3 (2026-10-26), the object inspector of the web tools (ADR-021 D.3, D.4, D.9; §28.1,
  §28.2, §2.1, §2.5, §31): `eval.evaluate` answers, beside `printString` and `className`, `object` —
  the handle of a value with state (every value but a SmallInteger, a Character, `nil`, `true` and
  `false`) among the session's inspected objects, a table of at most 64 that keeps them alive, the
  least recently handed out released beyond it, handles counting up and never reused —; the
  operations `inspect.object` (class, print string, kind — identity, value, class or protocol
  object —, identity hash, hash, whether a value, whether its class is a retired version, and a
  value's descriptor), `inspect.fields` (the named instance variables, each field with state under a
  handle of its own), `inspect.id` (the numeric object ID, on request only; `refused` for a value),
  `inspect.release` and the diagnostic `diag.owner` (`RuntimeDiagnostics ownerOf:`'s domain, pid,
  actor and reference-free mark), every read under the connection's task's own authority — an
  object it may not read, another principal's or one a live grant suspends, answers `notReadable`
  (`OwnershipError`, `AccessSuspended`), never its contents, a stale handle `notFound`; the page's
  sixth menu item **Inspector** (`web/mt-inspector.js`: the object, its fields navigable with Back,
  Observe ID, Release, the owner under the badge *diagnostics*) and the workspace's **Inspect it**
  (a button and Ctrl/Cmd-I); `tools/browser_check.py --inspect` and its pure-part tests;
  `ToolSessionInspectFixture`; 12 `ToolSessionTest` tests, `StagedConformanceTest >>
  testToolsReachNoOtherProcessContext` asserting the `notReadable` answers (row `R-21.1-08`), one
  `inspect.object` round trip in `crates/manytalk/tests/serve.rs`. `inspect.elements` (paged indexed
  elements) stays `unavailable`: cut from 0.1 (D37, question 6), a known limit. The `--attempts`
  leg's family check no longer races: its doit forces ADR-020 K.2's order and the leg waits for the
  state it asserts, under a bound, with the reason in its summary (before: 4 of 12 runs passed;
  after: 18 of 18).

- Slice WS-B6.3 (2026-10-24), the bootstrap fixpoint over the whole corpus and the browser's save
  compiled in the image (ADR-021 B.1, B.4, B.5, F.1; D2): `Recompiler fixpointReport` recompiles
  every method of every class of the image in the image, package by package in load order, each
  package's methods as the callbacks of one plain `parallelCollect:` over `{ class. selector. source
  }` triples that answer values (a `MethodModel` with its boundary warnings' texts, or the compile
  error's text), compared serially in B.4's order; `manytalk verify <corpus> <image> --fixpoint
  [--parallel]` without `--package` runs it (the release gate's step 2). The whole corpus — 5906
  methods, 6569 blocks — reaches the fixpoint with 0 differences, in about 20 s under the parallel
  executor on 15 workers and 80 s under the reference executor (release). The class-side forms
  `local`, `dynamic` and `once` are desugared in the image as `mt-compiler` desugars them:
  `ScopeAnalyser` reads every class-side name's form from its class's declarations record through
  the new immutable-read primitive `classSideDeclarations` (`Class >> classSideDeclarations`, the
  metaclass's `{ name. form }` pairs), `CodeGenerator` emits the facilities' `value` and `value:`
  sends, refuses a store into a `dynamic` name with the Rust message, lets `value:during:` reach a
  `dynamic` facility and compiles the generated `initializeDeclaredBindings` plainly; the four F.1
  golden cases reproduce character for character (56 of `golden.rs`'s 57 cases) and
  `mt-compiler`'s `tests/forms.rs` is ported to `CodeGeneratorTest`. `ClassDefinitionReader` reads
  WS-B7.1's declaration grammar with `tonel.rs`'s refusals, messages and positions inside the
  entry, and validates `#exportDescriber` (kept as data, `ClassDefinition >> exportDescriber`).
  `ToolSession >> definitionOf:` renders each class-side declaration's form and rule and the class's
  own export projection, and the headers leg (`CorpusParseTest >> testEveryClassHeaderReadsBack`)
  compares every class's header read back with the class — names, forms, kind, fields, equality
  key, constraints, domain, escape schema, export projection, category. `Compiler
  compile:in:classified:` (the browser's save) runs on `MethodCompiler`; `Compiler
  primCompile:in:classified:` keeps the Rust primitive `compilerCompile` for the tests that compare
  the two; `evaluate:` and `warningsFor:` stay on the Rust path (D37 question 13). The browser page
  no longer loses the saved method's selection when its own `code.changed` event arrives right after
  the save's reply (`web/mt-browser.js`'s `#reloadProtocols`, a race the in-image save made certain;
  for WS-E8.2). 15 tests added
  to `Kernel-Compiler-Tests`; `crates/manytalk/tests/fixpoint.rs` gains the ignored whole-corpus
  test (`cargo test --release -p manytalk --test fixpoint -- --ignored`).
- Slice WS-C8.1 (2026-10-24): the one writer of compound code modification (ADR-021 C.1, C.2,
  C.6, C.7; ADR-014 §5; §28.3) — `PackageManager` (`System`), the third service actor, spawned in
  the boot phase and carried idle by the image (`manytalk inspect`: 4 actors), its turn ADR-011's
  structured-op lock: `PackageManager apply: aCodeChange` answers a `CodeChangeResult` (`kind`,
  `className`, `side`, `selector`, `category`, `epoch`, `warnings`) or signals `CodeChangeRefused`
  carrying a `CodeChangeRefusal` value (`compileFailed`, `stale`, `refused` with its `reason` and
  `properties`, `unavailable`, `notFound`), `apply:ifRefused:` handing the refusal to a block; the
  `CodeChange` values `MethodSave` (compile through `Compiler compile:in:classified:`, the
  staleness check against the method's last change — `SystemChangeNotifier
  lastChangeEpochOf:side:selector:`, a new request of the notifier, answered for every announced
  writer —, the protected selectors refused by the install primitive, `addSelector:withMethod:`
  and its change record), `MethodRemoval`, `PackageDefinition` and `PackageRemoval` (the registry
  of `Package` records, starting from `Smalltalk packages`; `#packageDefined`, `#packageRemoved`),
  and `ClassSave` (ADR-021 C.1's `ClassDefinition`, renamed: `Kernel-Compiler`
  has the header model of that name), `ClassUpdate`, `ClassRemoval` declared for WS-C8.2 and
  answered `unavailable`; a request inside a transaction refused before effect (ADR-019 H.4). The
  browser's `code.save` and `code.removeMethod` (WS-E8.1's seam in `ToolSession`) are switched to
  one `PackageManager apply:` each, their reply shapes unchanged and the session's own staleness
  records removed. D19's facilities in `Kernel-Shared` (ADR-021
  F.1, F.2; ADR-019 K): `WriteOnce` — `rule:`, `new`, `value`, `value:`, `isBound`, the private
  marker `WriteOnce unbound`; one cell, the rule in the reading process inside the attempt when
  there is one, one `Transaction atomic:` of read-check-store so the first store wins and a
  first store inside a transaction publishes with it, `ImmutableError` on a later store, `nil`
  bindable — and `SharedCache` with `SharedCacheEntry` — `new:`, `on:`, `at:ifAbsentPut:`,
  `at:ifAbsent:`, `at:put:`, `includesKey:`, `removeKey:`, `flush`, `readOnly`; one linearizable
  write per bucket, a lost fill allowed and recomputed, never an inconsistent bucket, the fill
  inside a transaction deferred to the commit through `afterCommit:` and dropped by a retry or an
  abort. `Object`'s class comment states §28.5's refusal of public `become:` (the method is
  WS-D7.1's). `PackageManagerTest` (12 tests, the one-writer interleaving scripted with
  `Checkpoint reach:`), `WriteOnceTest` (10) and `SharedCacheTest` (9) with the fixtures
  `PackageManagerFixture`, `PackageManagerValueFixture` and `WriteOnceFixture`, and one
  `SystemChangeNotifierTest` test for the notifier's record; `ClassSideStateTest`'s three `once`
  legs (WS-B7.1's skips) run over four `once` bindings of `ClassSideFormsFixture`; `cli.rs` expects
  the fourth idle actor.
- Slice WS-B6.2 (2026-10-24), the in-image compiler's back end and the per-package bootstrap
  fixpoint (ADR-021 B.1, B.2, B.4, K): `Kernel-Compiler`'s `ScopeAnalyser` (the class context of a
  class or metaclass as the boot's live lowering builds it — on a class side the sixteen runtime
  slots of a class object first —, and synthetic contexts for the Rust fixtures), `BindingRules`
  with `BindingReport` (ADR-012 §2 under `#immutable` and `#classic`), `CodeGenerator` with
  `CodeScope` and `ManifestBuilder` (bytecode version 2 and the capture manifests as `mt-compiler`
  emits them, ADR-004's policy at the generator's points), `BytecodeVerifier` with `VerifyError`
  (`mt-bytecode`'s verifier, its messages word for word), `BoundaryRules` with `BoundaryWarning`
  (slice A13's warnings), the façade `MethodCompiler` (`modelFor:in:policy:` without effect,
  `compile:in:classified:`, `warningsFor:in:`) and `Compiler class >> modelFor:in:`; the primitives
  `compiledMethodAssemble` (`MethodModel >> privateAssembleIn:source:category:`: the model
  re-verified by `mt_bytecode::verify_method`, the verifier of record, and lowered through
  `mt-boot`'s live lowering, installed nowhere, refused inside a transaction), the immutable reads
  `methodBytecodes`, `methodLiterals`, `methodHeader`, `methodTemps` and `methodDisassemble`
  (façades on `CompiledMethod` and `CompiledBlock`) and a new pure row, `primitiveEffect`;
  `Recompiler fixpointReportFor:` and `manytalk verify <corpus> <image> --fixpoint --package P`
  (each difference as `Class>>selector: <what>: image <x>, recompiled <y>` with both disassemblies,
  exit 1 on one), with `crates/manytalk/tests/fixpoint.rs` in `scripts/check.sh` (`Kernel-Objects`
  with the debug binary, about 12 s). `Kernel-Objects` (171 methods, 12 blocks),
  `Kernel-Collections` (290, 80) and `System` (181, 33) reach the fixpoint with 0 differences, in
  0.54 s, 1.46 s and 0.84 s in release; the temporaries policy is read from WS-B7.1's package
  records. 71 tests in `Kernel-Compiler-Tests` — 52 of `mt-compiler`'s 57 golden cases reproduced
  character for character (all but the one with scaled decimals and WS-B7.1's four class-side form
  shortcuts, whose desugaring is WS-B6.3's; regenerated by
  `crates/mt-compiler/tests/golden/to_smalltalk.py`, with a golden case without scaled decimals
  added to `golden.rs`), the Rust verifier's fixtures with the verifier of record's messages, the
  lint fixture's warnings at the same places — and the fixtures `CodeGeneratorFixture` and
  `CodeGeneratorFixtureBase`. `Compiler compile:in:classified:` stays on the Rust path until
  WS-B6.3.
- WS-B7, round 1 (WS-B7.1, 2026-10-24): the compiler side of the class-side forms of §4.9.1
  (ADR-021 F.1; D37 question 4), the boot planner's refusal of a third direct subclass of `Object`
  (F.7) and the package records (C.1). The Tonel reader accepts `[ form ] name [ := rule ]` in
  `#classVars`, `#classInstVars` and the classic definition string — `var`, `local`, `dynamic` or
  `once` before the name, the rule a block, a literal or a parenthesised expression (`'local Cache
  := [ Dictionary new ]'`, `'dynamic Current := nil'`, `'once Default := [ self new ]'`); a rule
  without a form, a rule on `var`, a block on `dynamic`, a `once` without a block, a bare variable
  as the rule and a form on an instance variable are refused with the reader's positions
  (`mt_syntax::ClassSideForm`, `DeclaredRule`; `#exportDescriber` is now a header key kept as
  data). The Rust compiler desugars a declared name to the facility's protocol — a read followed by
  `value`, a store compiled as `value:`, a store into a `dynamic` a compile error naming the form
  (`Current value: x during: [ ... ]` reaches the facility) — so the shortcut and the standard
  form compile to the same bytecode (`tests/forms.rs`, the golden cases); the boot planner
  generates the class-side `initializeDeclaredBindings` of every class with a facility to bind,
  with its source text (`Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable`, `Current
  := DynamicBinding default: nil`, `Default := WriteOnce rule: [ self new ] asSafeCallable`; the
  block rules safe callables because they run in the accessing process), compiled without the
  desugaring and run by `Smalltalk bootstrapClasses` before the class-side `initialize`; the
  metaclass's declarations record carries the real forms; `classVarNamed:` and
  `classVarNamed:put:` respect them; `manytalk inspect corpus` lists the declarations per form with
  their rules. The planner refuses a third direct subclass of `Object` with `BootErrorKind::Branch`
  ("`Foo` is a direct subclass of `Object`; §1 allows only `ValueObject` and `IdentityObject`"),
  so `build`, `lint` and the corpus test fail on it. The image carries `Smalltalk packages`: a
  read-only Array of `Package` values (`System`; name, requires, temporaries, classVariables,
  comment) lowered from the manifests in load order and sealed with `SystemDictionary`'s class
  side; `Compiler compile:in:classified:` compiles under the class's package's temporaries policy;
  `manytalk inspect <image>` prints `packages: N`. Tests: `ClassSideStateTest`'s forms legs over
  `ClassSideFormsFixture` and `ClassSideFormsFixtureChild` (the `once` legs skipping until
  WS-C8.1's `WriteOnce`), `PackageTest`, the planner's and reader's unit tests.
- Slice WS-A11.1 (2026-10-24), the runtime's primitives for class definition, the registration
  fix and the diagnostics (ADR-021 C.3, C.8, E.4 e, L.12, D.3, D.7, E.1, E.4 h; Foundation §28.3,
  §1.7.1, §1.8, §4.13.4, §2.5, §29.1, §31): `Behavior class >> primDefine:` (`classDefine`)
  defines a class of **any kind** — identity, value (a fresh `ValueDescriptor` and nominal domain
  through `define_value_class`'s validator and completer, now one `mt_boot::define_class`) or
  abstract value — from an Array of `key -> value` pairs with the Tonel header's keys, validated
  completely before effect (`Object` as the superclass refused, row `R-1-01`'s second leg, the row
  `passing`; a privileged-domain superclass; a name bound to anything but a class; shadowing or
  repeated names; the escape schema and the export projection under the boot's validators), the
  class and metaclass objects runtime-protected with fresh unsealed region-0 bindings, the class
  side given the generated `initializeDeclaredBindings` **the boot would generate from the same
  header, character for character** (slice WS-B7.1's `declared_bindings_source`; a subclass's for
  its inherited class-side slots with forms too) and the `ProcessLocal`, `DynamicBinding` and
  `WriteOnce` facilities that method would bind built **into region 0 by the declaration path**
  from the rules' source text — a literal, or a block as the safe callable `asSafeCallable` makes
  with the class as `self`, a `WriteOnce`'s cell a one-cell `SharedStorage` holding its unbound
  marker as WS-C8.1's `WriteOnce rule:` builds it; an expression rule refused — so the method
  never runs at run time (C.8, alternative a′, D37 question 16; `mt_boot::declared`), the class
  answered unbound and unsealed; `Class >> privateSealDefined`
  (`classSeal`), `primBind` (`classBind`: the subclasses links and the sealed name in one
  publication under the world stop, a new version rebinding the name and retiring the old class,
  §28.6.6), `primUpdate:` (`classUpdate`: the comment, the category, the package and added class
  variables in place, an added `local`, `dynamic` or `once` one with the generated method
  regenerated),
  `classVariableBindingAt:` and `SystemDictionary >> bindingAt:` (`globalBinding`),
  `primRemoveKey:` (`globalRemove`: the entry goes, the binding keeps its value
  for compiled code); M4's **quadratic footprint registration fixed as a defect** — a sorted index
  of each region's valid ranges in `AuthorityTables`, §4.13.4's disjointness test over the two
  neighbours in O(log n), `basicResize:`'s invalidation through it; 10 000 registrations of one
  object take 1.7 ms at the tables (`range_index_tests`, release) and 81–82 ms through the
  primitive on the reference executor (8.1 µs per registration, flat from 2 000 to 10 000;
  `BorrowTest` bounds the loop), where main took 4.0 s for 2 000 and 101.6 s for 10 000, and
  `family_costs`' `parks` section runs 10 000 members again —;
  `Behavior >> methodDictionary` and `subclasses` read **one published version** (L.12: the method
  dictionary copied pairwise before the first send, the continuation reading the copy), proved by
  `BehaviorSnapshotTest`'s writer-against-readers races under both executors; `IdentityObject >>
  objectId` (ADR-001's lazy ID, observed on request, stable across collections and across a save
  and restore of the image, a value refused), `RuntimeDiagnostics ownerOf:` (`{ domain. pid. actor.
  referenceFree }`, never a tag, an address or a worker), `collections` (`{ count. totalMillis.
  maxMillis. lastLiveWords. lastRootsVisited }` from counters `Heap::collect` keeps always) and
  `tagBudget` (`{ issued. retired. credits. remaining }`, counting only); the records of
  `RuntimeDiagnostics leases` name their region's kind and diagnostic id (D.7). Tests:
  `ClassDefinitionTest` (17), `BehaviorSnapshotTest` (2), `InspectorPrimitivesTest` (4), two in
  `BorrowTest`, `ObjectBranchesTest`'s second leg completed, `crates/manytalk/tests/object_id.rs`,
  the range index's five unit tests, `mt_boot::declared`'s two; the ten `PRIMITIVES.md` rows
  completed from their placeholders. 1524 SUnit tests (1480 passing, 44 skipped) under each
  executor — main 133e599's 1499 plus the 25 new tests and the one skip turned passing —; the
  fault-injection build passes all 1524 under each executor; the whole-corpus fixpoint finds 0
  differences.
- Slice WS-E8.1 (2026-10-24), the browser's method editing (ADR-021 D.1, D.4, D.6, D.9): the
  `code.*` operations `code.save`, `code.removeMethod`, `code.export`, `code.subscribe` and
  `code.unsubscribe` with the `code.changed` event, built on M7.0's `compilerCompile` and the §28.3
  path (`Behavior >> addSelector:withMethod:` / `removeSelector:`) — a compile saved and installed,
  the staleness check by the code-modification epoch, the protected selectors of a value class and
  the inside-a-transaction refusal before effect, the Tonel export of a class or a package read back
  by the Rust Tonel reader, and the change events of `SystemChangeNotifier` pushed to every
  subscribed tab; `<mt-browser>`'s editing UI (a `<textarea>` editor with Save, Revert, a Protocol
  field, the compile error marked at its line, warnings, New method…, Remove method… and Export as
  Tonel, the lists refreshing on `code.changed`); `manytalk serve --open` (launches the default
  browser on the printed URL through `/usr/bin/open`, off by default); the `--edit` browser-check
  leg's method half and its pure-part tests; `ToolSessionEditFixture`, `ToolSessionValueFixture`,
  `crates/manytalk/tests/export.rs`, and 8 `ToolSessionTest` and 1 `JsonTest` tests. The class and
  package editing, the inspector and `--sources-dir` are round 2's (E8.2–E8.4). The slice met a
  pre-existing defect of the frame decoder (a 127-byte client message ended its connection; fixed
  at the merge, under Fixed) and first took it for a runtime defect; the real-socket round trip in
  `crates/manytalk/tests/serve.rs` runs.
- Slice WS-B6.1 (2026-10-24), the in-image compiler's front end (ADR-021 B.1, B.6, K): the package
  `Kernel-Compiler`, mirroring `mt-syntax`, `mt-compiler`'s policy and `mt-bytecode`'s model class
  by class — `Scanner` (the lexer's token classes over the UTF-8 bytes of the source, `NumberParts`
  converting a decimal literal to the binary64 the Rust parser gives it, `Token`), `Parser` (the
  permissive grammar of ADR-004 into the `ProgramNode` tree: `MethodNode`, `DoItNode`,
  `SequenceNode`, `ReturnNode`, `AssignmentNode`, `SendNode`, `CascadeNode`, `BlockNode`,
  `LiteralNode`, `LiteralArrayNode`, `BraceArrayNode`, `VariableNode`, `TemporaryNode` with its
  ADR-012 form, `PragmaNode`; identity objects with Rust-style byte spans, built once and only
  read), `PolicyRules` with `CompileError`, `ParseError` and `PolicyError` (the seven rules of
  ADR-004 the parser does not enforce, each with `mt-compiler`'s message, rule and span), the
  models of the back end's interface as values (`MethodModel`, `BlockModel`, `ManifestModel`,
  `TempDecl`, `PragmaModel`, `PrimitiveModel`, `BindingReference`, naming classes and bindings;
  the model's own printer in the Rust disassembler's format over the opcode table `Bytecodes`) and
  `ClassDefinitionReader` (a Tonel class header — never a file, B.6 — into a `ClassDefinition`
  value with `VariableDeclaration`, `EscapeSchemaDefinition`, `ExportProjectionDefinition`, the
  unknown keys kept as data; the form markers `local`, `dynamic` and `once` of F.1 read ahead of
  WS-B7.1); the back end's classes (`ScopeAnalyser`, `BindingRules`, `ManifestBuilder`,
  `BoundaryRules`, `CodeGenerator`, `BytecodeVerifier`, `MethodCompiler`, `Recompiler`) as
  commented skeletons for B6.2 and B6.3. `Kernel-Compiler-Tests` mirrors the Rust tests
  (`ScannerTest`, `ParserTest`, `PolicyRulesTest`, `MethodModelTest`, `ClassDefinitionReaderTest`)
  and adds `CorpusParseTest`: every method of every class in the image parses and passes the policy
  (in sixteen class groups) and every header `ToolSession definitionOf:` renders reads back into a
  matching `ClassDefinition`. `ToolSession >> definitionOf:` no longer renders `#instVars` for a
  value class (whose header declares `#fields`; the Rust reader refuses both).

- Slice WS-H1.1 (2026-10-24), the release's first leg (ADR-021 G.1, G.5, H, J.1 step 9):
  `scripts/package.sh [--out DIR] [--no-build]` builds the release binary, reads the version from
  `manytalk --version`, builds a fresh image with sources and packs
  `manytalk-0.1.0-macos-arm64.tar.gz` — `manytalk`, `kernel.mtimage`, `corpus/`, `README.md`,
  `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/` under one directory, the checkout's tracked
  files and nothing else, without macOS metadata or the packer's ownership, its SHA-256 beside
  it — and smoke-tests it in a scratch directory (unpack, `./manytalk --version`, `./manytalk run
  --eval '3 + 4'` with the image found next to the executable, `./manytalk verify corpus
  kernel.mtimage`), with `tools/tests/test_package.py` over a stub repository; the image lookup
  order of G.1 in `manytalk run`, `test` and `serve`: `--image`, then **`$MANYTALK_IMAGE`** (new; a
  value naming no file is an error), then `build/kernel.mtimage` in the working directory, then
  **`kernel.mtimage` next to the executable** (new; the archive's layout), the default image built
  from `corpus/` in the working directory or next to the executable when none exists
  (`crates/manytalk/tests/lookup.rs`); the README's `## Quickstart` as one `sh` block the
  quickstart check of G.5 extracts and runs line by line, with each line's expected effect beside
  it, and a section for the archive's user with the Gatekeeper note (D37, question 15);
  `CONTRIBUTING.md`'s release process (the gate, the documents, `package.sh`, the tag);
  `SECURITY.md`'s "Supported versions: 0.1.x on `main`" and the trust statement of the lookup
  order; `docs/development.md`'s `package.sh` row, lookup order, M7 stream ownership and
  repository-map entries; the plan of every release document for H1.2 in ADR-021's
  "Implementation notes of slice H1.1".
- WS-D7, round 1 (WS-D7.1, 2026-10-23): the staged-conformance statement of ManyTalk 0.1 (ADR-021
  A.2) made real — the section "The staged-conformance statement of ManyTalk 0.1" in
  `docs/conformance.md` (the table of what 0.1 leaves out with each rejection before effect and its
  test, the three things it also says, the 11 rows of stages 7 to 9 and the 10 withdrawn rows by
  identifier), the image's own copy `StagedConformance current` (`System`, a value built at boot: `{
  version. stages. levelZero. replay. become. nativeIntegration. describers. persistedImages.
  parcels. debugger. platforms }`), and the package `Conformance-Statement` whose
  `StagedConformanceTest` proves each refusal under both executors (ten tests) with the cargo tests
  of `crates/manytalk/tests/statement.rs` for the command line (no `--level0`, `--replay` or
  `--record`; the record against `manytalk --version`; every primitive the image uses implemented);
  `Object >> become:` refusing with `shouldNotImplement` (§28.5, in WS-C8.1's form); the matrix's
  hand-selected stage-1 rows `R-21.1-01` to `R-21.1-08` (all `passing`, beside WS-C8.0's `R-1-01`)
  seeded by `tools/spec_matrix.py`, whose `--check` now compares the statement's two lists with the
  matrix (the rows of stage 7 or higher exactly and none `passing`, the withdrawn rows exactly, the
  statement's rows present); `tools/docs_check.py` (every relative link in `*.md` resolves, with the
  allow-list `tools/docs_check_allow.txt` for the owner's `docs/history.md` link, D37 question 11)
  and `web/embed.py --check` in `scripts/check.sh` (J.2); and `scripts/release-gate.sh`, the release
  gate's frame of ADR-021 J.1 — `[--seeds N] [--out DIR] [--dry-run] [--no-build] [--no-browser]
  [--with-benches]`, ten steps each in its own process group under a wall-clock limit with its log,
  wall time and peak resident size, exit 1 when any failed — with steps 0 (the binaries and a fresh
  image), 1 (the stage-6 gate), 2 (the fixpoint, "not built yet" until WS-B6.3), 3 (the statement
  under both executors and `spec_matrix.py --check`), 7 (`scripts/check.sh`), 8 (the version line
  and the CHANGELOG's `## [0.1.0]` heading) and 9 (`scripts/package.sh` and the archive's smoke
  test, "not built yet" until WS-H1.1), and steps 4 to 6 as stubs that fail with "not built yet"
  until slice D7.2; `tools/tests/test_release_gate.py`, `test_docs_check.py` and
  `test_spec_matrix.py`.
- Slice M7.0 (2026-10-23), M7's vocabulary (ADR-021 K "Slice M7.0"), with nothing that behaves
  differently: the workspace version `0.1.0`, `manytalk version` and `--version` printing
  `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 8)` (G.2); runtime layout version 8
  — the metaclass's declarations record as `{ name. form }` pairs, every entry `{ name. #var }`
  (F.1; images rebuild) —; the primitive `compilerCompile` behind `Compiler compile: aString in:
  aBehavior classified: aSymbol`, the method twin of `evaluate:`, which compiles a method in a
  class's scope through the boot's own lowering and installs nothing, equal slot by slot to what
  `build` installed (B.1; the browser's save compiles through it from WS-E8.1); the sixteen
  always-failing placeholders of B.2, C.3, D.3, E.1 and E.4 (h) with their `PRIMITIVES.md` rows
  (`compiledMethodAssemble`, `methodBytecodes`, `methodLiterals`, `methodHeader`, `methodTemps`,
  `methodDisassemble`, `globalBinding`, `globalRemove`, `classDefine`, `classSeal`, `classBind`,
  `classUpdate`, `objectId`, `ownerOf`, `collectionStats`, `tagBudget`); `SystemChange`'s six new
  kinds (C.7), published by nothing yet; `ToolSession`'s eighteen new operation names answering
  `unavailable` until their slices (D.1, D.3, D.5, D.7; `diag.workers` and `lifecycle.actors`
  cut by D37); the amendments ADR-021 lists for ADR-001 to ADR-020; `CompilerTest` and one
  `ToolSessionTest` test.
- ADR-021, M7's design round (Proposed, 2026-10-23): what ManyTalk 0.1 for macOS contains and leaves
  out — the reference language (stages 1–6, Level 0 disabled) with a staged-conformance statement
  whose refusals are tested; the in-image compiler at the bootstrap fixpoint (`manytalk verify
  --fixpoint`), the Rust compiler staying the boot's phase 1; code modification with one writer
  (`PackageManager`), class definition at run time, the §28.6.1 classifier and the new-version
  workflow; the editing browser, an object inspector and the inspectors completed; the §34.4
  baseline with the decisions it makes by rule (ADR-002's cache placement, D18's string indexing,
  D34's inlining and the release profile, A9.6, D31's collection roots); the class-side forms
  `local`, `dynamic` and `once` with `SharedCache` (D19); packaging for macOS arm64, the
  clean-machine quickstart and `scripts/release-gate.sh` as M7's exit; the 42 direct subclasses of
  `Object` beside §1's two roots re-parented with their homes tabled and the rule enforced from then
  on; every hand-over to M7 settled (38 items, 6 deferred with their reason); slice M7.0 and the
  streams WS-B6, WS-B7, WS-A11, WS-C8, WS-E8, WS-P1, WS-D7 and WS-H1 in three rounds; sixteen
  questions for the owner, with defaults.
- **Milestone M6 complete (2026-10-23)**: spec stage 6 under both executors — `Transaction
  atomicNested:`; `parallelCollect:`, `parallelDo:` and the reductions inside a transaction as
  families of closed child transactions established in logical order, each member's witness holding
  the reads and authority verdicts its evaluation depends on; members run ahead of their turn as
  candidates within the speculation window and promoted or re-executed at their turn; derived
  sibling cancellation only after an established failure; whole-outer-attempt retry; failures across
  child boundaries; plans' grants and allocation leases inside transactions; families in the
  provisional-attempts view; the §33.6 examples 4, 15 and 24–26; the family protocol model-checked;
  M6's costs measured and the owner's scaling target met; every stage-1 to stage-6 conformance row
  passing in reference mode and over a 1000-seed parallel soak (ADR-020, "Verification at M6's
  close").
- M6's round 3 (2026-10-23): `tools/browser_check.py --attempts`' family leg follows the server's
  speculation window and checks a live candidate's marking — the held family's second member a
  complete candidate with a provisional success, the third a candidate awaiting its turn at a nested
  admission (ADR-020 N.2, J.2–J.3); under `--speculation-window 0` it keeps M6a's expectations.
  `tools/tests/test_browser_check.py` covers both. `FamilyDiagnosticsTest`'s snapshots wait, within
  a bound, for the rows they assert on: a member settling after its owner's last establishment wakes
  the held owner for a moment in which a snapshot does not list it, which failed the first 1000-seed
  run once.
- WS-D6, round 2 (WS-D6.2, 2026-10-23): every stage-6 row green and the stage-6 gate as one command
  (ADR-020 R.6, S; docs/conformance.md "The stage-6 gate").
  - **`scripts/stage6-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]`**, derived from
    the stage-5 gate: the release binaries and a fresh image, the reference runs, the Rust rows
    (F-34.3-059's companion beside stage 5's row), the parallel soaks over seeds 1..N — stage 5's
    selection with M6's runtime suites, the fault-injection build's with
    `TransactionalCollectionTest` —, the exit tests `tx_stress`, `shared_cells`, `tx_grants` and
    `tx_families` and the model check `family_model` at its full bound, the interleaving rows of
    stages 5 and 6 over reference seeds 1..300, the plans and the matrix, and last the stage-6
    ingestion after stage 5's count, which writes the matrix only when every step before it
    passed; `tools/tests/test_stage6_gate.py` fails when a row's test of stages 1 to 6, an R.4
    suite or a class with an injection test falls outside the selections, or a filter selects
    nothing the corpus defines.
  - **The gate over 100 seeds** passed every step and recorded the 44 stage-6 rows that were still
    `planned` as `passing`: all 277 rows of stages 1 to 6 pass under both executors, every test
    over 100 seeds (six minutes: the soak 878 tests in 137 s, the fault-injection soak 234 in 23
    s, the Rust rows' soak 77 s, the exit tests 24 s with a 64 GB peak, the model check at its
    full bound 18 s, the interleaving rows of stages 5 and 6 over reference seeds 1..300 46 s).
  - **`FamilyLitmusTest`** (`Kernel-Tests`), R.4's family opacity in the image, which S gave to
    WS-T4 and no slice had written: a head and a candidate that read `x` and are held while a commit
    moves the pair re-execute before they could see `x + y ≠ 0`, and families of four members check
    the sum against two writers, unscripted, for the soak.
  - **F-34.3-065's test asserts what its row claims under every window**: with members run ahead
    its C1 and C2 could complete before C0's failure was established, so the derived cancellation
    whose discard the order shows cancelled nothing; they now wait for it, and the handler notes
    that the aggregate retained it.
  - **Races in tests fixed**, found over 1000 parallel seeds (the runtime correct in each):
    R-20.11-01's contrasting order and F-34.3-139's second order held a later member at a
    checkpoint released by an establishment, which the derived decision could outrun — the member
    now works on until the cancellation reaches it —; E-33.6-25's second order releases record
    2's check only once a watcher sees record 4's held; `TransactionalCollectionTest`'s promotion
    legs yield after their hold, so that a candidate polls for its turn before it reads.
  - **The plan reviewed**: every `ambiguity` of `conformance/stage6-plan.toml` (43) begins
    "Settled" or "Open" — F-34.3-083's exemption of establishments beneath the transaction's own
    grant stays open (WS-A10.2's departure 7) —, says where a test asserts less than R.1 and why
    (F-34.3-078, R-20.11-01, F-34.3-083: an establishment's step wakes its waiters before its last
    effect), and no `blocked_by` names a slice; the M6 legs' four stage-5 entries and the stage-6
    packages' comments say the tests run.
  - Both executors run 1266 SUnit tests, 1222 passing and 44 skipped (1198 and 68 under
    `--speculation-window 0`), test by test alike; the fault-injection build passes all 1266.
    Under `MANYTALK_GC_STRESS=17` in debug builds the stage-6 tests and M6's runtime suites pass
    under both executors (153 tests; the 55 that inject in the fault-injection build).

- Slice WS-F4.3, part 2 (2026-10-22): M6's measurements (ADR-020 Q; §34.4, §29.1), for the
  owner, who sets M6's scaling target after them (D35, question 7). The owner set it on
  2026-10-23 ("Ratify, levers to M7"): G.5's 100 µs bodies inside one transaction at least 7× on
  15 workers under the default window (measured 7.95×), no target for finer bodies; Q.2's levers,
  the bottlenecks WS-F4.3 measured (ADR-020's notes) and M4's quadratic footprint registration go
  to M7's §34.4 baseline.
  - **The bench `family_costs`** (`mt-conformance`, `harness = false`): `atomicNested:` layers,
    a member's overhead, a member's read path, candidates parked at a preceding grant, a doom and
    G.5's program inside a transaction through `manytalk run`; re-executions, an establishment by
    contribution size, R_est's deduplication, the fold, a family extension, the witness, relabels,
    discards and a member's first chunk in-process. Numbers in `benches/RESULTS.md` ("ADR-020 Q")
    and ADR-020's Evidence.
  - **Q.2's report.** With the default window, G.5's bodies inside one transaction reach 0.58× the
    inline loop (1 µs bodies, 4 workers), 2.44× (10 µs, 4 workers) and 7.95× (100 µs, 15
    workers); window 0 never beats the loop; full conflict makes the window no faster than serial.
    The bound is the operation's owner, establishing in order: its rate falls past 4 workers
    because its establishments take the locks the members take too. A member costs 2.1 to 2.3 µs
    over the inline loop on one worker, 1.5 µs with an empty body against M4's 0.54.
  - **Q.1** in brief: a layer 0.9 µs over the bare block, a re-execution its wasted execution
    plus about 2 µs, a doom the work it discards, a member's base read 20 ns over an ordinary
    one, a verdict entry 16 ns, a relabel 30 to 45 ns whatever the parent's list holds, a
    member's first chunk 816 bytes unused until the next collection; the share of a member's
    checks on the barrier's slow path is not measured (no counter).

- Slice WS-F4.3, part 1 (2026-10-22): the relabel's cost (ADR-020 A.5, D.4; §34.4), an
  integrator-approved change to `mt-heap`.
  - **The relabel merges.** An establishment relabels the member's chunks into the parent's label
    (`Heap::commit_attempt`); the chunk table now merges the member's sorted list of chunk
    positions into the parent's (`space::merge_sorted_run`, from the back), so it costs the
    member's chunks and the parent's positions above the lowest of them, instead of appending and
    sorting the parent's whole list under the chunk table's mutex. Under the window a candidate's
    chunks land among its predecessors', so the sort ran in full at every establishment, and the
    parent's list grows with every establishment until the next collection. The lists stay sorted,
    so a label's ranges keep their address order; nothing else changes.
  - **Costs** (G.5's 10 µs bodies inside a transaction, K = 100 000, medians of 5, quiet machine):
    on one worker window 0 goes from 1 496 to 1 290 ms and window 16 from 2 649 to 1 254 ms; on
    15 workers window 0 from 2 180 to 1 950 ms and window 16 from 5 873 (2 928 to 7 481) to
    590 ms, 1.8× the inline loop. The default window is no longer slower than serial readiness.
  - Tests: every split of ten positions between a list and a run merges into their sorted union; a
    child's chunks below, between and above its parent's, a grandchild's carried along; a relabel
    on the heap whose chunks interleave with the parent's; a property test of random turns,
    relabels, commits, discards and collections over five labels, collector stress included.

- Slice WS-C7.2 (2026-10-22): the programming-model examples 24 and 25 (spec §33.6, §20.12; ADR-020
  R.1, S), M6b's examples. Corpus and documentation only.
  - `Example24FailureAwaitsPredecessor` (E-33.6-24): §20.12.2's long-running C0 and immediately
    failing C1, with C2 at work, in a `parallelCollect:` inside `Transaction atomic:`. C1's failure
    is detected at once — a watcher task outside the transaction reads it in `RuntimeDiagnostics
    attempts` as C1's `#complete` candidate outcome `#failed` while C0 is `#running` and the family
    has established nothing —, C0 is not cancelled, and the failure is established, C2 cancelled
    and the aggregate delivered only after C0's establishment: §20.12.1's three events in order. A
    second test runs the same invocations outside a transaction, where the failure cancels C0
    halfway at once. The class comment and the narrative state §20.12.3's latency consequence and
    the remedies `Collection`'s class comment names.
  - `Example25ScheduleDependentFailures` (E-33.6-25): a batch of four records, two invalid, under
    two schedules. In one, record 4's failure is detected first and both failures are reported, in
    position order; in the other, the response to record 2's failure cancels record 4's check
    before it reaches its failure, and one failure is reported, with the cancellation. The class
    comment and the narrative say why sorted aggregation is no deterministic set of failures
    (§20.12.4), and how to check every record: answer verdicts as data.
  - `ExampleCandidateCase`, the examples' common protocol: the window guard (the scripted tests skip
    under a `--speculation-window` below 2, naming it) and the trace.
  - Narratives `docs/programming-model/24-…` and `25-…`, with their README lines. E-33.6-24 and
    E-33.6-25 pass under both executors (ingested from the examples' runs), every stage-6 row now
    has its tests, and the stage-6 plan's two entries name their orders.
  - `Collection`'s and `Transaction`'s class comments and getting-started's transactions section
    point to the new examples.
- Slice WS-F4.2 (2026-10-22): the window, candidates and promotion (ADR-020 J.2–J.5, C.3, D.2,
  E.3, H.6, K; §16.7.5–16.7.9, §20.2, §20.5, §20.11, §27.4–27.5), M6b's interpreter half.
  - **The window.** Inside a transaction a family's position *q* is ready once *q* ≤ frontier +
    W and its operands are established results: W is `--speculation-window` (`run`, `test`,
    `serve`), now read, default 16, the drivers' claim chunk; 0 is M6a's serial readiness, and an
    operation a sequential lending chains keeps it. The ledger hands the ready positions to the
    drivers lowest first, and an establishment that brings positions into the window requests
    drivers for them.
  - **Candidates.** A member started while a predecessor is unestablished runs as a candidate,
    its mode decided under the family's slot lock: its reads skip the delta and record datums
    (WS-T4.2's view), its contribution is validated with the datum check at its establishment,
    and a contradicted one is discarded and re-executed as the head. Its failure cancels nothing
    before it is established, and a completed candidate keeps its own outcome under a later
    derived decision.
  - **Promotion.** When the frontier reaches a running candidate the owner sets its turn flag and
    wakes it; at its next quantum's poll it validates (`tm::validate_promotion`) and continues as
    the head (`#childPromoted`), re-executes as the head, or dooms the transaction. A candidate
    spinning on its predecessor's write is restarted at its turn.
  - **The turn waits.** A candidate's nested admission parks on `#turn` until its promotion. An
    access whose verdict a preceding position's grant decides parks before the verdict reaches
    the candidate: `AccessMode::awaits_turn` turns it into `AccessFault::Turn` (`Denied::Turn` to
    a bytecode, which parks under a `ReExecute { Turn }` frame; a primitive and the
    `SharedStorage` accesses park under their `Resend` frame), and the access runs again after the
    promotion under the authority then applicable. A candidate whose witness log passes its bound
    waits for its turn and re-executes as the head (`ChildPhase::Restart`).
  - **The doom poll.** Every member polls its transaction's doom, and a candidate its turn flag,
    once per quantum at the start of `Interpreter::run_for`, so heads and outer attempts pay
    nothing at their sends and backward jumps. A doomed member that accepts a cancellation — the
    owner's abandonment of the operation sets its word — abandons at that cancellation point
    instead of unwinding, so none of its cleanups runs.
  - `RuntimeDiagnostics speculationWindow` (primitive `speculationWindow`) answers the session's
    window.
  - Rows: the tests of F-34.3-003, 058, 064, 078, 138, 139 (2) and R-20.11-01 (2) run, each
    skipping under a window too small for its order (`skipUnlessAhead:`).
  - New tests: eleven in `TransactionalCollectionTest` (members ahead of their turn, every
    completion order of three members, a candidate waiting at a preceding position's grant — by a
    primitive's access and by an instance-variable bytecode, with the fixture
    `TransactionalBoxFixture` —, one whose witness log passes its bound restarting as the head,
    one whose denial by a later position's grant holds, a valid and an invalid promotion, a
    spinning candidate restarted, a candidate's doom found by the poll,
    candidates waiting for their turn holding no worker); unit tests of the ledger's window, the
    barrier's turn verdict, the family's turn flags and a doomed member's cancellation point.
    `tx_families`' executor leg runs under windows 0 and 16.
  - Costs (ADR-020's notes): the `Plain` loop, the in-attempt accesses, a head's loop and G.5
    outside a transaction unchanged; inside a transaction G.5's 10 µs bodies take as long under
    window 0 as on M6a and longer under window 16 (1.7× on one worker, 2.7× on 15), the owner's
    relabelling of each member's chunks under the chunk table's mutex the cause found, left to
    WS-F4.3. `tx_costs`' in-attempt `SharedStorage` read row depends on the process's environment
    size (`benches/RESULTS.md`, "Threats to validity").

- Slice WS-T4.2 (2026-10-22): the candidate's view and its witness at the TM level (ADR-020 C.3,
  D.2–D.3, J.3, F.6; §16.7.5–16.7.9), M6's second round-2 slice (M6b). Members still run one at a
  time until WS-F4.2 opens the window, so nothing behaves differently yet.
  - A candidate's reads skip the established members' delta and record the datum of every read
    its parent's frozen view, the parent's chain or the base answers, the slot's 64-bit word, in
    its witness log. `Tx::with_view` takes the member's witness log; a read its own redo answers
    records nothing, and a re-read takes no second entry.
  - `tm::witness_holds`, D.2's item 2: every datum agrees with the delta by the exact word, so an
    equal value held as another object is refused (§16.7.6's observational agreement).
    `tm::validate_contribution` checks it for a candidate's contribution between items 1 and 3,
    the order of WS-T4.0's model, and refuses a candidate's exhausted log; it takes the member's
    mode.
  - `tm::validate_promotion`, J.3's validation of a candidate whose turn has come: the family
    extension when its read version exceeds the family's, then its witness against the delta and
    its base reads. Valid, it continues as the head; invalid, it re-executes as the head. This is
    the entry point WS-F4.2 calls at a safepoint.
  - The witness bound (F.6): datums count against the 2^16 entries a member's log holds, and a
    candidate's read whose datum the log cannot take answers `Conflict::Exhausted`.
  - `tx_families.rs` drives candidates through the view, their datum validation and their
    promotion, with a plan lending two cells to two positions. With J.3's parking rule off, D.2's
    item 3 invalidates the candidates that ran on past a preceding position's grant. Every
    establishment is checked against the entry state's observations and verdicts, and two new
    negative controls (candidates validated by version alone, item 3 skipped) find violations.
    `family_model.rs` checks `tm::witness_holds` against the model's `witness_holds` on the
    model's reachable states.
- Slice WS-E7.1 (2026-10-22): families in the provisional-attempts view (ADR-020 N.1, N.2, I.8;
  §31, §4.16.7, §20.12.1), M6's first round-2 slice.
  - `RuntimeDiagnostics attempts` keeps its eight fields and appends nine: the transaction-local
    grants the process holds, its open `atomicNested:` layers, and for a closed-child family's
    member its parent's pid, position, mode, state, candidate outcome and re-executions. The
    record of a family's parent carries the family's entry: positions, frontier, the established
    successes, failures and cancellations, invalidations, re-executions, window, positions not
    started and the doom. Members are listed while they run, while they wait on `#turn` for
    their establishment, and while they re-execute or abandon. `TxFamily` counts its
    invalidations and each position's re-executions; the view reads the family under its slot
    lock.
  - `diag.attempts` answers the records as a tree under their parents' attempts, with depths,
    each family's listed members and the totals of families and members. `<mt-processes>` draws
    each family's row under its parent and the members indented below it. A member carries a
    badge for its mode, *head* or *candidate*, and a complete member's outcome carries the badge
    *provisional* until it is established. **Layers** and **Local grants** are new columns.
  - `ToolSession leaseFieldNames` names WS-A10.2's seventh lease field `transaction`, which the
    Regions view shows as a column.
  - `tools/browser_check.py --attempts` gains its family leg (`attempts.families`, a transaction
    held with a member waiting for its turn, listed from a second tab) and a synthetic family
    tree (`attempts.families_rendering`). A live candidate's marking waits for M6b (WS-F4.2) and
    round 3's checks. `web/embed.py` re-embeds the assets.
  - New tests: `FamilyDiagnosticsTest` (3), two `ToolSessionTest` tests, a `family.rs` unit test
    and `tools/tests/test_browser_check.py` (5).
- Slice WS-C7.1 (2026-10-22): the programming-model examples 4, 15 and 26 (spec §33.6; ADR-020
  R.1, R.2, S), the last slice of M6's round 1. Corpus and documentation only.
  - `Example04TransactionDiscardsInsertedNode` (E-33.6-04): example 3's insertion inside
    `Transaction atomic:` and a transaction-compatible `parallelCollect:` whose last callback fails
    after inserting its node. Unhandled, the transaction aborts and no node is left; handled in the
    parent transaction, the failed child's node is gone while its siblings' commit. The contrast
    with example 3's ordinary partial progress is stated.
  - `Example15TransactionalRollback` (E-33.6-15) fills slice M6.0's skeleton: `TreeBuilder`'s
    construction inside a transaction, a descendant's failure that no level handles. A failed
    child's allocations go with it, so do the successes merged into it, and the abort takes the
    rest: the region holds nothing new. A second test does the same into another region through
    explicit root and descendant leases.
  - `Example26TransactionOrderIsNotAuthority` (E-33.6-26), with its own fixture
    `ExampleTwoSlotStorage` (`storage`, `slotFootprints`, `disjointPlan`, `sequentialPlan`):
    §20.13.2's counterexample, `answers = #(#denied #updated)` and `(storage at: 2) = 99`, beside
    R-20.13.2-01's conformance test; §20.13.3's qualification, a returned grant no longer
    excluding; and the remedy, explicit sequential lending.
  - Narratives `docs/programming-model/04-…`, `15-…` and `26-…`. E-33.6-04, 15, 26 and
    R-4.22.11-02 pass under both executors (ingested from the examples' runs); R-4.22.11-02's
    row lists five tests and its note says how they meet "ordinary partial progress;
    transactional rollback".
  - Rewritten: `Transaction`'s class comment (flattened `atomic:`, `atomicNested:` as a closed
    child, the transaction-compatible collections and what stays refused) and getting-started's
    transactions section (closed children, `atomicNested:`, collections inside a transaction).
    `Collection`'s class comment gains the parallel protocol, its staging and §20.12.3's latency
    consequence. `Example29MinimalFailureUnderExhaustion`'s comment no longer calls a closed
    child's export under exhaustion stage 5's; `SharedRegion`'s no longer calls lending inside a
    transaction staged.
- Slice WS-A10.2 (2026-10-22): plans' grants inside transactions (ADR-020 H.2, H.3, H.5, H.7, I.5,
  I.6, I.8). A `parallelCollect:`, `parallelDo:` or reduction admitted inside a transaction may
  lend footprints and issue allocation leases to its invocations: they are transaction-local
  grants of the transaction, held by the invocations, excluding the transaction's other
  executions with `OwnershipError` and making an external access or establishment that only they
  refuse wait for their return. A member's default allocation lease excludes transaction-locally
  too. The owner returns a member's grants at its establishment — after the merge or the discard
  —, the operation's when it ends and an abandoned operation's once every member has stopped,
  each return passing `#leaseReturned`; a plan or a sequential regrant meeting a pending count
  waits for it or dooms its transaction in age order (I.5). Inside a transaction a member's
  explicit return of its own lease is deferred to its establishment, and temporary footprints may
  be made over a lease of the transaction, dying with the execution or layer that made them; both
  refuse an ordinary lease with `TransactionEffectError`. `RuntimeDiagnostics leases` answers
  `#transactionLocal` and the transaction for these grants. The stage-6 rows F-34.3-025, 080 to
  089, 091, 102, 105, 135, R-34.3-01 and R-20.13.2-01, F-34.3-090's grant leg and the member's
  exhaustion leg of F-34.3-184 and X-27.6.10-03 run under both executors, with
  `TransactionLocalGrantTest` (9 tests). F-34.3-084 and 105 assert the error their constructions
  meet, as the owner decided on 2026-10-22: "Please resume with F-34.3-084 and 105 unchanged, but
  conduct on the assertation that they must result in an error." The rows are unchanged; no
  construction the specification authorizes reaches them (ADR-020's owner decisions, R.2).
- Slice WS-X2.1 (2026-10-22): failure across child boundaries (ADR-020 F.2, F.5, F.6, G.4;
  §19.9). A closed child's failure now lands in the domain it belongs to after the child's abort:
  - an `atomicNested:` layer's reservation, description and reconstruction lie in the enclosing
    layer's chunks, so the enclosing transaction's abort refuses them as surviving references;
  - a family member encodes its failure for the invoker's domain under a report label of its own,
    which the failure's establishment relabels into the parent's label and an invalidation or
    abandonment discards;
  - the export's boundary verdicts join a member's witness log.

  The reserved `TransactionFailure` is armed only when it is delivered (`mt_interp::Arming`), so an
  export that retries leaves it unarmed, at the outer boundary as at a layer's; F.6's outer
  exhaustion delivers it as a `#ResourceExhausted` failure. `outer` and `pass` of an exception
  whose handler lies below a layer's boundary are refused inside the layer (ADR-019 L.1, D33). An
  export read past the read set's bound takes F.6's path (`Export::Exhausted`). F-34.3-103,
  C-6-006 and F-34.3-222's placement leg run, with the layer legs of F-34.3-181, F-34.3-184 and
  X-27.6.10-03; new `ChildFailureExportTest`, a `NestedTransactionTest` leg, and Rust tests of
  the chunk labels and of the arming.
- Slice WS-F4.1 (2026-10-22): `parallelCollect:`, `parallelDo:`, `parallelReduceFixed:initial:`
  and `parallelReduce:initial:` inside a transaction (ADR-020 B.3–B.5, C.6, D, E, F.1, F.3, H,
  K.3–K.5; M6a). Each invocation is a closed child transaction: a member of a family, with an
  attempt record of its own that reads through the family's view. The members run one at a time,
  and the owner's join establishes their outcomes in logical order:
  - a success is merged into the transaction;
  - a failure or a cancellation is discarded, its reads kept as its witness, and derives the
    operation's cancellation;
  - an invalid member re-executes with the same `Process`;
  - a stale retained read dooms the transaction: the owner abandons the operation allocation-free
    and retries the whole outer attempt.

  A nested operation hangs its family under its member. New checkpoints: `#childCompleted`,
  `#childEstablished`, `#childInvalidated` and `#familyDoomed`; `waitChains` gains the `#turn`
  edge. The stage-6 rows F-34.3-004, 043, 059 to 063, 065, 066, 168, 169, 194 and C-6-005 run,
  with `TransactionalCollectionTest` and an executor leg in `tx_families.rs`. F-34.3-102's test
  waits for WS-A10.2: its plan lends slots and an allocation lease inside the transaction.
- Slice WS-T3.1 (2026-10-22): `Transaction atomicNested:` inside a transaction (ADR-020 B.2, G):
  a layer merged on every valid exit and discarded, its failure reconstructed in the enclosing
  transaction; F-34.3-219 to 223 run, 222's placement leg waiting for WS-X2.1 (since run).
- Slice WS-A10.1 (2026-10-22): transaction-local grants that know their family (ADR-020 I.1, I.3,
  I.5, I.7, D.3) — a grant belongs to its transaction's age and a context to its transaction's
  family, so the holder and its delegates are admitted, a sibling meets `OwnershipError` and an
  external execution coordinates; every verdict answers its decider in D.3's order and a closed
  child's record records its verdicts in its witness (the barrier's slow path and the primitives'
  resolution through the attempt's mode, `SharedStorage` verdicts, the plan checks, a store's
  boundary check), the cache-hit path unchanged; a transaction-local exclusive grant over a storage
  leaves its orecs `Unlocked`, its holder writing through TL2; a pending count per footprint,
  registered with the waiter and in age order for doomed transactions, replaces WS-A9.3's fairness
  flags; and a grant over a shared region's footprint advances the shared epoch.
- Slice WS-T4.1, part 2 (2026-10-22): the family TM of ADR-020 C, D.1–D.4 and F.6 in
  `mt_authority::tm` — the parent's view frozen into its family with atomic oop words
  (`FrozenRedo`, `FrozenReads`), a member's reads through it (`Tx::with_view` over `FamilyTm`,
  which `TxFamily` implements) in C.3's order, with extensions that revalidate the family's retained
  reads (a stale one dooms the transaction, `Conflict::Doomed`) and a head that raises the family's
  `rv`, the acceptor's family extension and validation (`validate_contribution`; `verdicts_hold` for
  D.2's item 3), the establishment into the delta and the deduplicated retained reads
  (`Delta::establish`, `RetainedReads`), the fold, which writes D in place where the parent owns the
  object (`Tx::fold`), and F.6's bounds, every read set growing with `try_reserve`
  (`Conflict::Exhausted`); `mt-conformance/tests/tx_families.rs`, the family harness at the tm
  level, with R.4's exit tests `members_never_see_an_inconsistent_view` and
  `readers_never_see_a_family_in_part`.
- WS-D6, round 1 (2026-10-22): the stage-6 plan (`conformance/stage6-plan.toml`, 51 rows, J.5's
  nine flagged `m6b`) and a test for every stage-6 row and every M6 leg of a stage-5 row, written
  as the specification demands and skipping with `needs <slices> (ADR-020 S)` until those slices
  merge — 61 SUnit tests in the new `Conformance-ClosedChildren` and `Conformance-TransactionLocal`
  and in `Conformance-Allocation`, `-Transactions`, `-Schemas` and `-Exhaustion`, and F-34.3-059's
  Rust companion in `tx_rows.rs` —, with `docs/conformance.md`'s "Stage 6 plan".
- Slice WS-T4.1, part 1 (2026-10-22): the layered redo of ADR-020 B.2 in `mt_authority::tm` — an
  `atomicNested:` layer's shared write shadows the enclosing layers' entry for its location
  (`RedoBuffer::put_layered`, through `Tx::in_layer`), every read answers the newest entry, a
  discard drops the layer's entries without allocating (`truncate_to`) and a merge folds them into
  the enclosing layer (`fold_above`, which takes the enclosing layer's mark beside the layer's own),
  so the commit's lock and write-back order and the cost of a transaction without layers are
  unchanged; WS-T3.1 opens the first layer.
- Slice M6.0 (2026-10-22), M6's vocabulary (ADR-020 A, spec stage 6), with nothing that behaves
  differently: the attempt record's layers and member link, the family's types, the layers' and
  members' boundary frames and the turn wait (`#turn`), the layered redo's and the family view's
  signatures, every authority verdict answered with its decider, the witness log's datums and
  verdict entries, `#nestedEntry`, `--speculation-window`, `Transaction atomicNested:` (`atomic:`
  outside a transaction, still refused inside one) and the empty stage-6 plan; built in `mt-heap`:
  a chunk list per label, the relabel stamp, a 128-word first chunk for nested labels and a debug
  check that a label is open on one worker at a time.
- The model check of ADR-020's family protocol (slice WS-T4.0; an exit test of M6 that is not a
  row): `mt-conformance/tests/family_model.rs` checks closed children as recorded with `stateright`
  — (I), (O), (E), (S) and (V) in every reachable state, (L) under weak fairness — in 77 478
  states within `cargo test` and 16 354 478 at the full bound, finds each of 16 seeded defects, and
  found no defect in the record; three clarifications of ADR-020 followed from it (a promoted
  candidate's verdict entries checked at its establishment, D.2; the family extension's recheck
  named as D.2's item 1, C.5; a doom in (L) reaching the outer retry, C.8).
- ADR-020, M6's design round (Proposed, 2026-10-21): the runtime interfaces of closed child
  transactions (spec stage 6) — `Transaction atomicNested:` as a layer of the invoking attempt;
  transaction-compatible `parallelCollect:`, `parallelDo:` and reductions whose invocations are
  members of a family with one base view, the parent's frozen state and the established members'
  delta; ordered establishment in the owner with validation by version and by datum, re-execution of
  invalid members with the same `Process`, and whole-outer-attempt retry for established outcomes
  (ADR-006's open question 2); failure across child boundaries with a reservation per nested
  boundary, armed only at delivery; transaction-local grants that know their family; a `stateright`
  model check and the opacity of a family as exit tests; the 50 live stage-6 rows mapped to tests
  and streams (41 for M6a's serial members, 9 for M6b's members run ahead), the stage-6 gate and the
  streams of slice M6.0 and three rounds (ADR-006's "Closed children" completed, Proposed). Revised
  the same day after an independent review — rollback coverage inside layers, the family's writes to
  objects the parent owns, heap labels across workers, the slice plan, a cancellation delivered once
  —; its ten questions decided by the owner the same day (D35): questions 1–6, 8 and 9 as proposed,
  the scaling target left until WS-F4.3 has measured ("Measure first"), and the owner's own answer
  for authority, which a third revision builds in — a child's witness records each authority verdict
  its evaluation depends on, an establishment invalidates a child whose verdicts differ from those
  its actual entry state gives (a verdict of external authority holding as recorded, as the owner
  confirmed), and a candidate that meets a preceding position's grant waits for its turn.
- **Milestone M5 complete (2026-10-21)**: spec stage 5 under both executors — `Transaction
  atomic:` with its abort boundary, rollback of owner-only storage and of execution state, internal
  retry, `afterCommit:` and code changes dooming attempts; TL2 over every shared location inside
  transactions and out, with strong isolation (`SharedStorage` cells, `var` bindings under an
  inline orec, region-0 objects and class-side `var` slots under striped orecs); failure export
  across the boundary with typed reconstruction, `TransactionFailure` and a reserved failure under
  exhaustion, and §18.1's rule for warnings and notifications; the effect gate; `AccessSuspended`,
  `awaitAt:` and waits on transaction-local grants; shared regions of ordinary objects; the
  provisional-attempts view and shared regions in the web tools; the §33.6 examples 16–19; one
  ticking commit clock kept by measurement (D.8) and §34.4's transaction costs recorded (D.9);
  every stage-1 to stage-5 conformance row passing in reference mode and over a 1000-seed parallel
  soak (ADR-019, "Verification at M5's close").
- M5 slice WS-T2.3, the commit clock and the §34.4 measurements (2026-10-21; ADR-019 D.8, D.9;
  ADR-006 open question 4; §16.3, §34.4): a writing commit's clock is a type parameter of
  `tm::Tx::commit_with` — `tm::Tick`, D.8's default (`wv := GVC.fetch_add(1) + 1`), or `tm::NoTick`
  (no tick: the orecs released above the clock read after the write-back, as an ordinary write
  releases them) — and `Tx::commit` commits under `tm::DefaultClock`, `NoTick` with
  `mt-authority`'s feature `commit-no-tick`; `mt-conformance`'s benches `commit_clock`, `tm_costs`
  and `tx_costs` measure D.8's rule and D.9's costs (`crates/mt-conformance/benches/RESULTS.md`).
  By D.8's rule the tick stays: without it disjoint commits at 15 workers run 2.1 times as fast
  (13 against 27 M per second), but aborts plus read-version extensions per commit rise by half on
  the 1 024-location mix, where the rule allows a fifth.
- WS-D5 round 2, every stage-5 row green under both executors and the gate as one command
  (2026-10-21; ADR-019 Q.6, R; docs/conformance.md "The stage-5 gate"): `scripts/stage5-gate.sh
  [--seeds N] [--out DIR] [--dry-run] [--no-build]` runs Q.6 — the release binaries and a fresh
  image, the reference runs, the Rust rows, the soaks over seeds 1..N, the exit tests, the
  interleaving rows over reference seeds 1..300, the plans and the matrix, and last the stage-5
  ingestion after the stage-4 count, which writes the matrix only when every step before it
  passed — each step under a wall-clock limit that stops its whole process group, with its wall
  time and peak resident size; the soak selection adds `TransactionFailureTest`,
  `SharedDictionaryTest` and `SharedQueueTest`, the fault-injection soak every suite that injects,
  and `tools/tests/test_stage5_gate.py` keeps the selections covering every row's test.
  The plan's 25 ambiguities are reviewed against the slices' notes (20 settled, five open for M6
  or M7). Over 100 parallel seeds the gate passes with all 227 rows of stages 1 to 5 (188 at
  stage 4); the stage-5 tests and M5's runtime suites pass under `MANYTALK_GC_STRESS` 1 and 7 in
  debug builds of both executors and over 1000 parallel seeds, and the shared regions a 1000-seed
  soak accumulates (none retires in M5) cost it a few per cent, no batching.
- M5 slice WS-E6.2, shared regions in the region and lease inspector (2026-10-21; ADR-019 J.9, N;
  ADR-018 K; ADR-008; §4.14.5, §4.16.7): `lifecycle.regions` keeps a `SharedRegion` an evaluation
  answers beside the owned regions, every region with its `kind`, and describes it as the
  session's task sees it — as its manager, with its id, registrations and ordinary grants, or as
  any holder (`managed` false) —, `diag.grants` lists leases over shared regions among the rest,
  the Regions view groups owned and shared regions with sentences on who may allocate, read and
  write, and `tools/browser_check.py --regions` gains a shared-region leg (`regions.shared`).
- M5 slice WS-X1.2, projections and surviving references in the attempt's view (2026-10-21;
  ADR-019 L.3; ADR-016 §3; §19.2, §19.4–19.5): at a transaction's abort boundary and in a
  `FailureDescription of:` inside a transaction, the trusted encoder reads every shared location —
  the fields of a region-0 or shared-region exception or cause, every slot and byte a projection
  describes — in the attempt's view, its own tentative writes first and every other read joining
  its read set; a read that cannot be made consistent retries the transaction instead of exporting,
  and the next attempt delivers; a reference read out of shared storage is validated against the
  discarded attempt like any other, so a fresh one makes the delivery descriptive and one from
  before survives with its identity; outside transactions the export reads committed values.
- M5 slice WS-A9.4, shared regions of ordinary objects (2026-10-21; ADR-019 J; §4.5, §4.14.5,
  §4.9.2): `SharedRegion create` (outside transactions) makes an empty region its creator manages;
  any holder allocates into it under `allocateDuring:`; every execution reads and writes its
  objects through the barrier's third cache set and its mode — versioned outside transactions, TL2
  inside them, each store validated for repeated sharing —; the manager registers and lends through
  `control`, every registration and grant over the region installed inside one quiescence round
  that flushes every cache; `basicResize:` and `TransferUnit define:` refuse the region and its
  objects, and a save refuses while one is live; F-34.3-224 to F-34.3-228, R-3.4.1-01 and
  F-34.3-017's shared-region leg run, beside `SharedRegionTest` and the shared-region litmus legs.
- M5 slice WS-A9.3, waits on transaction-local grants and the bytecode park (2026-10-21; ADR-019
  F.3, A.5; §4.16.5–4.16.7): an access, primitive, borrow establishment, registration or
  unregistration that only another attempt's transaction-local grant excludes waits for the
  grant's return — a bytecode parked under a `ReExecute` frame (`Denied::Wait`), `at:` and
  `at:put:` in the storage's FIFO —, never `OwnershipError`, `AccessSuspended` or
  `BorrowConflict`, and executes again from its start; another attempt retries and waits at its
  retry point; the holding attempt's commit, retry, abort, cancellation and fatal end return its
  grants; `pending_external` stops a conflicting re-grant while an external waiter waits; such
  waits are `#access` edges to the granting attempt in the diagnostics. The grants come from the
  grant API (`Interpreter::establish_local_grant`) in the Rust harness until M6's closed children
  establish them.
- M5 slice WS-T2.2, region 0 under its orecs (2026-10-21; ADR-019 D.1, D.2, D.7; §3.3–3.4,
  §3.4.1, §4.9.1): `var` class variables (under their bindings' own orecs), class-side `var` slots
  and region-0 objects' slots and byte and word units (under the session's striped orecs) run the
  versioned protocol outside transactions and TL2 inside them — read-set entries, redo writes the
  commit publishes, a stripe that several locations share locked once —, so globals and class-side
  state are fully transactional and round 1's refusal of region-0 writes inside a transaction is
  gone; `tx_stress`, `shared_cells` and `TransactionLitmusTest` run their isolation, opacity, SB,
  MP and IRIW cases over bindings, stripes and their mixes with cells; F-34.3-017's region-0 leg
  runs.

- M5 slice WS-T1.4, the trusted-accessor audit (2026-10-21; ADR-019 C.11; §16.3, §16.7.2, §17.2,
  §17.4, §3.4): inside a transaction the runtime's trusted stores write only objects the attempt
  allocated or declared runtime bookkeeping (`rt_set_bookkeeping_slot`), the stores it makes on
  the program's behalf go through the attempt's undo log — an older exception keeps its signal
  context across an abort, an older string builder its contents —, and reads of shared locations
  (`Smalltalk at:` of a `var` binding, `instVarAt:`, `basicAt:`, the encoder's fields, argument
  Arrays) go through the mode in ordinary execution too; completing construction storage older
  than the attempt is refused inside it; debug builds panic on a trusted store into an object
  outside the attempt's chunks, silent over both suites.

- M5 slice WS-C6.1, the failure-export examples and the kernel's compound updates under
  `Transaction atomic:` (2026-10-21; ADR-019 H.3, Q.1; §16.1, §18–19, §33.6 items 16–19):
  `Example16DomainExceptionKeepsItsClass` to `Example19DescriptiveDomainTag` with their narratives;
  every `SharedDictionary` update is a transaction (any number of writers, the count exact, the
  enumerations one snapshot); `SharedQueue new:producers:consumers:` answers an
  `AtomicSharedQueue` for many producers or consumers, one producer and one consumer keeping the
  plain path; getting-started's transactions section; E-33.6-16 to -19 run.

- M5 slice WS-E6.1, provisional attempts and access edges in the web tools (2026-10-21; ADR-019 N,
  I.4; ADR-008; §31, §4.16.7): `diag.attempts` answers `RuntimeDiagnostics attempts`, bounded and
  read generically, and the Processes view shows it as *Provisional attempts* under *diagnostics*,
  marks a process inside a transaction and words a waiting shared-storage access and a cycle
  through it in the wait chains, while `lifecycle.*` shows no attempt; `tools/browser_check.py
  --attempts`.

- M5 slice WS-T1.3, the effect gate, the boundary's rule for exceptions, `afterCommit:` and code
  changes dooming attempts (2026-10-20; ADR-019 H, L.1, B.10, N; §16.6, §18.1 as revised,
  §28.3, §30.3, §31): inside a transaction every primitive without a transactional variant is
  refused before effect with `TransactionEffectError` whatever its state, the parallel
  collections naming their staging, another process's name, priority and termination too; a
  `Warning` or `Notification` no handler inside accepts stays inside, a forwarded one and every
  other exception crosses (`#atomicAbortIntercepted`), `outer` and `pass` from below the boundary
  are refused; `Transaction afterCommit:` and `isActive`, the `Transcript` writing at the commit;
  a code change retries every open attempt at its next send, backward jump, read of a sealed
  binding or class-side slot, commit or export; `RuntimeDiagnostics attempts` and the processes'
  transaction mark; F-34.3-111, -154, -187, -229 and -230 run.

- M5 slice WS-A9.2b, the waiting forms inside an attempt (2026-10-20; ADR-019 I.3, I.4; §4.14.2,
  §16.5–16.6, §31): inside `Transaction atomic:` `awaitAt:` and `awaitAt:put:` are performed in the
  attempt when no borrow suspends them, signal `AccessSuspended` at once under the at-once rule,
  and otherwise roll the attempt back to wait at its retry point — registered beside the storage's
  FIFO under the tables' lock, woken by the borrow's return allocation-free, `#access` in the
  diagnostics — and re-execute it; `RetryWait::Grants` carries the access's operation.

- M5 slice WS-X1.1, failure export through the abort boundary (2026-10-20; ADR-019 L.3–L.7;
  §18.2–18.3, §19, §27.6.4): `Recipient::AbortBoundary`'s verdicts refuse every identity object
  the aborted attempt allocated, values it built are copied out and the export lives outside its
  chunks; typed reconstruction, or a `TransactionFailure` with its tag, reason and `origin` and a
  default action ending the process only for an `Error`; `TransactionBoundaryError` on resuming a
  boundary's reconstruction (`Exception >> resume:` asks the runtime first); the reserved
  `TransactionFailure` reused per receiving domain and delivered under exhaustion without
  allocating; F-34.3-055 to -057, -156, -180, -181, -184, -196 and X-27.6.10-03 run.

- M5 slice WS-T1.2, TL2 inside attempts and the internal retry (2026-10-20; ADR-019 B.6, B.9,
  D.3–D.5, C.10; §16.3, §16.5, §17.1–17.3): inside `Transaction atomic:` a `SharedStorage` cell is
  read in the attempt's view and written for its commit through WS-T2.1's TL2 (`sharedAt` and
  `sharedAtPut` instantiated per mode), a holder's `Granted` cell in place under the undo log; a
  failed commit or a read that cannot be made consistent retries the attempt internally — its
  frames dropped without their cleanups, rolled back, `#atomicRetrying` a cancellation point, a
  backoff of min(2ᵏ, 64) yields, the next attempt under a fresh id with the same age — and the
  barrier hands a conflict to the retry (`AccessFault::Conflict`); F-34.3-009, -014, -090, -124,
  -155, -195, -198, R-17.2-01's retry leg and R-3.4.1-01's cell legs run, with
  `TransactionLitmusTest` (isolation, `testZombieNeverRuns`, SB, MP, IRIW) and the executor-level
  legs of `tx_stress` and `shared_cells`.

- M5 slice WS-A9.2, the waiting forms (2026-10-20; ADR-019 I.2, I.4; §4.14.2, §31):
  `SharedReference >> awaitAt:` and `awaitAt:put:` wait while a borrow suspends them, queued in
  the order they began waiting, woken at the borrow's return to revalidate and perform or wait
  again, the turn passing on at every exit, `AccessSuspended` at once when the waiter or a
  structured ancestor holds the grant; `RuntimeDiagnostics processes` reports `#access` and
  `waitChains` follows the wait to the borrower (F-34.3-216 to F-34.3-218); inside a transaction
  they signal `TransactionEffectError` until I.3.

- M5 slice WS-A9.1, `AccessSuspended` (2026-10-20; ADR-019 I.1, Q.3; §4.11.4, §4.15.6, D23): an
  access whose authority a live ordinary grant suspends signals `AccessSuspended`, the
  `OwnershipError` refinement every `OwnershipError` handler receives, while missing authority
  stays `OwnershipError`; the stage-4 comparisons that observe a suspended access (F-34.3-018 to
  F-34.3-020, -098, -104, -136, -165, -170, -204) and their plan assertions name it.

- M5 slice WS-T1.1, attempts over owner-only state (2026-10-20; ADR-019 B, C, R): `Transaction
  atomic:` — entry and flattened nesting, `exec::step`, `send` and the native frames' steps generic
  over the access mode (`Plain`, `InAttempt`), the undo log of owned slots, units, older contexts
  and reflective stores with its 64-entry filter, the attempt's own allocations told by its
  chunks' ranges, the entry checkpoint, the commit of a normal return and of every valid transfer
  out, the abort of an `Error` and of a cancellation, a fatal end rolled back by its settlement,
  an allocation-free rollback with quota credits, the chunks attached per quantum and runtime
  metadata allocated outside the attempt — with `mt-tx`'s interim export hooks, region-0 and
  `SharedStorage`-cell writes refused inside attempts until WS-T2.2 and WS-T1.2, `TransactionTest`
  and `HandOverTest`'s attempt case.

- WS-D5 round 1, the stage-5 plan and every row's test (2026-10-20; ADR-019 Q, R;
  docs/conformance.md "Stage 5 plan"): `conformance/stage5-plan.toml` plans the 39 stage-5 rows (26
  `sunit`, 10 `interleaving`, 2 `fault-injection`, 1 `rust-harness`); the new packages
  `Conformance-Transactions` and `Conformance-SharedAccess`, additions to `Conformance-Schemas`,
  `-Exhaustion`, `-SafeCallables`, `-ValueEvolution` and F-34.3-017's shared-region and region-0
  legs in `Conformance-Transfer` hold 51 tests, and `mt-conformance/tests/tx_rows.rs` the Rust row
  R-3.4.1-01 over `ConformanceInstrumentationProbe`; each skips with `needs <slices> (ADR-019 R)`
  until its slices merge, and the 35 linked rows are `planned` (the four examples are WS-C6's). The
  suite is 966 tests, 885 passing and 81 skipped, under each executor.

- M5 slice WS-T2.1, TL2 over `SharedStorage` cells (2026-10-20; ADR-019 D.2–D.6, B.9, A.1):
  `mt_authority::tm::Tx` reads a cell in an attempt's view — its own redo first, the lazy clock,
  D.3's sample-first extension —, buffers writes keyed by `(identity hash, unit)` and commits with
  older wins, releasing at `max(wv, v + 1)`, a read-only attempt without lock or tick; a commit's
  hold is waited for like an ordinary writer's (debug builds assert that a single worker never
  meets one), and an exclusive grant returns its cells above the clock, `max(GVC, saved) + 1`
  (amending ADR-018 B.5); `mt-conformance` gains `tx_stress` (isolation with its negative control,
  opacity, D.3's exclusive-borrow case, each from threads and as seeded step-interleaved runs) and
  `shared_cells` SB, MP and IRIW with a transactional writer. No attempt calls the TM yet (WS-T1.2);
  the suite's counts are unchanged.

- M5 slice M5.0, the vocabulary of transactions (2026-10-20; ADR-019 A, R; "Implementation notes
  (M5.0)"; amendments in ADR-001, -002, -003, -005, -006, -008, -011, -014, -015, -016, -017 and
  -018): runtime layout version 7 — every global binding gains its inline `OREC` (`Unlocked(0)`),
  the `transaction_failure` and `shared_region` layouts, the well-known classes 73–75 — with the
  attempt ids, `AccessWaitIdx` and three fault operations; `AllocRequest::outside_attempt`; the
  access modes (`mt_authority::mode`, `Plain`) with the barrier and `sharedAt`/`sharedAtPut`
  routed through them, the `tm` types, the striped orec table sized by `--orec-stripes` (run, test,
  serve; default 2¹⁸), `AccessFault::Suspended`, `Resolution::Shared`, `cache_sh` and
  `Recipient::AbortBoundary`; the attempt record, `Process.attempt` and `reserved_failure`, the
  `AtomicBoundary` and `AccessWait` frames and `WaitReason::Access`; `Step::ModeSwitch`; every
  primitive's transaction class (ADR-019 H.2) and an empty `fun_in_attempt` slot; `TxHooks`, the
  `transactions` stubs, `retry_attempt`, `mt-tx`'s registration table and `install`; the
  `Kernel-Transactions` package, `AccessSuspended`, `SharedRegion` and `SharedReference >>
  awaitAt:`/`awaitAt:put:` as skeletons whose eight primitives fail into their bodies;
  `STAGES[5]` with an empty `conformance/stage5-plan.toml`. No transaction runs yet; the suite's
  counts are unchanged (915 tests, 885 passing, 30 skipped under each executor).

- The stripe measurement WS-T2.0 (2026-10-20; ADR-019 D.1, `spikes/versioned-cell/RESULTS.md`
  section (6)) measured a striped orec table outside the heap against D.1's rule. An L1-resident
  read costs 1.24–1.26 ns (budget 1 ns) and 2.4–2.7 ns per thread with 16 readers (budget 2 ns); a
  memory-resident read costs 4.1–5.7× the relaxed load (budget 3×); false aborts over 1 M locations
  are 0.07–0.08 % (budget 1 %). No table size passes, so `var` bindings take the inline orec
  `global_binding { KEY, VALUE, OREC }` at runtime layout version 7, and every other shared location
  but a `SharedStorage` cell keeps 2¹⁸ stripes. Writes show false sharing on a shared line; nothing
  is padded, since no kernel class declares `var` class-side state. The spike's `par` now measures
  the workers' span (M0's clock started after the main thread's barrier wait), and ADR-019's commit
  protocol costs 1.7–2.0× M0's single-threaded.

- M5 design round (2026-10-20): ADR-019 (Proposed, revised the same day after an independent review;
  the owner decided all nine of its questions the same day, roadmap D32 and D33) proposes the
  runtime interfaces of transactions — `Transaction atomic:` with flattened nesting, the attempt
  record and its abort boundary (commit on every valid exit, internal retry without `ensure:`
  blocks, final abort through tentative in-scope unwinding, every exception unhandled inside
  crossing but a `Warning` or `Notification`, which stays inside unless a handler there forwards
  it), mode-specialised dispatch switched at an attempt's entry and end, with an undo log for
  owner-only storage and TL2 for shared storage (a lazy clock sampled before each revalidation,
  older-wins commits, grant returns above the clock, a striped orec table that makes region 0 fully
  transactional, subject to a measurement), one TM in both executors, per-attempt chunks that follow
  the process, one effect gate with `afterCommit:` as the only deferred effect, a trusted-accessor
  audit, failure export through the abort boundary with `TransactionFailure`,
  `TransactionBoundaryError` and a reserved failure per boundary, D23's `AccessSuspended` and
  `awaitAt:` with a FIFO that passes the turn on every exit, D25's shared regions of ordinary
  objects, D19's transactional rules for `once` bindings and `SharedCache`, the stage-5 gate and the
  streams of M5.

- **Default-bounded mailboxes, slice A14 (2026-10-19; ADR-017 amendment "default-bounded
  mailboxes", accepted as built; roadmap D30)**: the published default mailbox capacity
  (`Capacities::mailbox_default`, 1024, VM flag `--mailbox-capacity N`), read in the image as
  `Actor defaultMailboxCapacity` (primitive `actorDefaultMailboxCapacity`); `capacity:
  #unbounded` and `ActorSpecBuilder >> unbounded` declare a mailbox bounded by the admission
  ledger alone. Conformance rows C-6-017 to C-6-019 and X-27.6.10-08 (stage 3): the default bound
  reached is `MailboxFull`, an admission failure at a send is `ResourceExhausted` and never a wait.

- **Boundary-capture warnings, slice A13 (2026-10-19; ADR-013 amendment "boundary-capture
  warnings", accepted as built; roadmap D27)**, after the owner's review of lexical `self` and
  futures (§6.8.4): the corpus declares its boundary operations with `<boundaryBlock: position
  kind: #independent | #structured>` (39 methods: `future`, `Task execute:`, `Generator on:`,
  `asSafeCallable`, `parallelSort:`, `fork:`, `forkAll:` and the parallel collection and
  reduction operations, with their `under:` forms), and the compiler warns — never rejects —
  about a block literal sent to one that captures a `var` cell no literal plan snapshots or
  `self` of an identity class (written, or through an instance variable or `super`; for a
  structured operation only without an `under:` plan). `manytalk build` prints the warnings,
  `manytalk run --eval` a doit's, `manytalk lint` reports them as `boundary-capture` and is now a
  gate of `scripts/check.sh`, `Compiler warningsFor:` / `warningsFor:for:` (primitive
  `compilerWarnings`) answers them, and the web workspace lists them beside the result
  (`eval.evaluate` replies carry `warnings`). A method that tests a rejection declares
  `<expectsBoundaryRejection>` (14 corpus methods). The corpus idiom `ExampleWorkOverAReceiver`
  with the fixture `ExampleSavings` and `docs/programming-model/work-over-a-receiver.md` show the
  forms to write instead of `[ self compute ] future`: bind the values first, make the receiver an
  actor and ask it (inside a turn, capture `Actor current`), lend it to structured work under a
  plan. An input-transfer facility for independent futures is deferred.

- Repository foundation (milestone M0): git repository, `.gitignore` excluding Claude Code
  artifacts, specification documents under `spec/`, documentation set (`README`, `LICENSE`
  placeholder, `CONTRIBUTING`, `SECURITY`, `docs/`), architecture decision records ADR-001 to
  ADR-008, Cargo workspace skeleton (17 crates, Rust 1.99, edition 2024), `manytalk` CLI
  skeleton, `tools/spec_matrix.py` generating `conformance/matrix.toml` and `docs/coverage.md`
  from the specification (249 requirements, each assigned to a spec stage), `scripts/check.sh`
  gates.
- `mt-syntax`: zero-copy lexer, recursive-descent parser and AST for Smalltalk-80 methods and
  doits with spans and positioned errors, plus a Squeak/Pharo chunk-format reader; parses all
  138,076 methods of the local Pharo 12 sources with zero false rejections in 0.28 s (M0 exit
  criterion).
- Pre-M1 spikes under `spikes/` (standalone Cargo workspaces, results in each `RESULTS.md`):
  `toy-heap` (hash/ID invariants across moving GC and image round-trip; lazy side-table IDs
  confirmed), `flat-loop` (native continuation frames; ≈ 235 M steps/s), `versioned-cell`
  (ordinary shared writes must not tick the global clock; strong isolation and SC litmus pass),
  `authority-barrier` (per-operation tag-set cache adopted; 2.2–2.4 % overhead in dispatch-bound
  code). Evidence recorded in ADR-001, ADR-002, ADR-003 and ADR-006.

- MIT license (`LICENSE`, `license = "MIT"` in the workspace manifests).
- Conformance tooling (work stream D, M1): `tools/matrixlib.py` shared row model and renderers;
  `tools/conformance_sync.py` links `<conforms: 'ID'>` pragmas in the corpus to matrix rows
  (`--sync`, `--check`, `--report`); `tools/conformance_results.py` ingests the results schema
  (version 1) written by `manytalk test --coverage` and gates a milestone with `--stage N`; 50
  tool tests run from `scripts/check.sh`. `mt-conformance` scaffold: `InjectionPoint` for the
  seven §27.6.10 rows, `Governor`/`CountingGovernor` fault injection, `Xorshift64Star`,
  `ScheduleScript` with cycle-rejecting validation (32 tests).
- Web tools (work stream E, M1): `mt-net` blocking-service pool with completion queue, loopback-only
  listening, clocks, entropy and the primitive table with §30.1 effect categories (20 tests);
  `corpus/Web-Server` (HTTP/1.1, RFC 6455 WebSockets, SHA-1, Base64, JSON, session token, all with
  RFC test vectors as SUnit tests), `corpus/Web-Tools` (`ToolSession` with `eval.evaluate`,
  `transcript.subscribe`, `session.ping`), `corpus/Web-Assets` generated by `web/embed.py` from the
  `<mt-transcript>` and `<mt-workspace>` custom elements in `web/`. Not yet executable: the VM
  arrives with M1c.
- Object memory (work stream A, M1a slice 1): `mt-core` tagged oops, header words, `ObjectId`,
  error categories and allocation classes; `mt-heap` semispace copying collector over virtual
  bases with a `Roots` trait, per-worker TLAB allocation with per-attempt chunks (begin, end,
  commit, discard), identity hashes at allocation, lazy 48-bit Feistel-scrambled object IDs in a
  double-buffered `IdTable`, class table, safepoint primitive, `.mtimage` save/restore with full
  validation, GC-stress and allocation-fault injection hooks; 39 tests including the ported
  fuzz suite and an image-corruption sweep.
- Kernel corpus (work stream C, M1d increment 1): 12 Tonel packages, 102 classes, 984 methods —
  Kernel-Objects, -Values, -Numbers, -Collections, -Text, -Processes, -Closures, -Exceptions,
  -Ownership, System, SUnit and the first conformance tests (`Conformance-Values`, rows
  F-34.3-047..054, linked in the matrix as planned); `corpus/PRIMITIVES.md` documents the 117
  primitives with effect categories; `crates/mt-syntax/tests/corpus_syntax.rs` parses every method
  of the corpus and cross-checks comments, categories and primitives.
- Compiler and bootstrap (work stream B, M1b slice 1): Tonel reader (`mt-syntax::tonel`) for
  package manifests, class headers with the ManyTalk keys, extensions and methods; `mt-bytecode`
  with the 33-opcode set (`BYTECODE_VERSION` 1), verifier (17 error kinds), disassembler and the
  compiled-code slot layout; `mt-compiler` with scope analysis, capture manifests, literal-block
  and binding-block inlining, the ManyTalk policy rules and a 35-method golden suite; `mt-boot`
  `BootPlan` (hierarchy, layouts, symbols, globals, SHA-256 corpus hash) behind an `ImageBuilder`
  boundary. The whole corpus compiles with 0 errors; 89 262 Pharo 12 methods compile with 0
  panics. 205 workspace tests pass.
- Corpus increment 2 (work stream C, M1d): `Conformance-Execution`, `Conformance-Ownership`,
  `Conformance-ValueEvolution` and `Conformance-SafeCallables` (27 tests covering 18 more
  stage-1 rows: F-34.3-001, 015, 016, 119–123, 125, 126, 144, 145, 148–153), binding blocks used
  in `Object >> printString`, `HashedCollection >> growTo:` and `TestCase class >> run`, new
  primitives `basicResize` and `regionRegisteredFootprints`, package comments on the web packages.
- Values (work stream A, M1a slice 2): `mt-values` — value descriptors as immutable heap objects,
  nominal and privileged equality domains, declaration validation, completion with acyclicity and
  constraint checks, protected semantic equality and hashing, the full numeric domain (big
  integers, exact rationals, IEEE floats with exact cross-representation equality, shortest
  round-trip printing), allocation helpers; 30 tests. Tag 1 now means "immutable contents" for
  completed values and read-only identity objects alike (ADR-001, ADR-002).
- Image lowering and CLI (work stream B, M1b slice 2): `HeapImageBuilder` lowers a `BootPlan` into
  an `mt-heap` image following `mt-core::layout` (class and metaclass objects, method
  dictionaries, compiled code, manifests, globals, symbol table, special objects); `manytalk
  build`, `inspect` and `verify`; deterministic builds; the whole corpus becomes a 1.08 MB image in
  3 ms; 32 tests. `mt-values` is wired in as the real value completer: all 20 corpus value classes
  declare, every image value is completed by `mt-values`, the value-domain state is persisted as
  root 0 and restored by `mt_boot::open_image`; literal arrays and capture manifests carry tag 1.
- Interpreter core (work stream A, M1c slice 1): `mt-authority` region tables, `AuthorityContext`
  with per-operation tag-set caches and the total access barrier (refill-then-retry slow path,
  trusted primitive accessors); `mt-process` frames with markers and native continuation kinds,
  lazy context materialisation, cancellation state; `mt-interp` flat interpreter over the ADR-005
  bytecode (sends, super, special selectors, DNU, blocks and non-local return, `on:do:`/`ensure:`
  machinery per the corpus primitive contract, `thisContext`, regions and allocation domains),
  method cache with code epoch, 130 primitive entries of which 105 are implemented, `primitive_table()`
  export; 42 tests, every scenario under GC stress. `mt-core::layout` gains the exception,
  message, primitive-declaration, pragma, region and association object layouts.
- **First light** (work stream B, 2026-10-17): `manytalk run --eval '3 + 4'` prints `7` against
  the kernel image. `mt-boot::live` lowers compiled doits into a loaded heap through the same
  `CodeLowerer` the boot uses; `manytalk` gains the `Host` (transcript to stdout, `Compiler
  evaluate:`, network through `mt-net`), the `mt-values` adapters for the interpreter, `manytalk run
  [--eval EXPR] [--image PATH]` (builds the image from `corpus/` when missing) and primitive
  reporting in `inspect`; 8 end-to-end evaluation tests. The web primitives are renamed to plain
  identifiers (`netAccept`, `netRead`, …) so the corpus, `mt-net` and the interpreter table agree;
  all 130 primitives the image uses are now implemented or forwarded.
- Interpreter slice 2 (work stream A): floats, string builder, byte buffer, region registration
  and footprints (§4.13) with `basicResize:`, safe-callable construction and capture names (§6.9),
  `valueFromFields`, `valueClassDeclare` through `Host::define_value_class`, `processPriority`,
  `new_shared_process`/`start_send`/`continue_with`; 127 of 130 primitives implemented; the
  corpus ownership (6/6) and safe-callable (9/9) conformance suites pass from the kernel image.
  `mt-core::layout` gains the footprint-descriptor, string-builder, capture-manifest and
  manifest-entry layouts and the hidden slots of region controls and safe callables.
- Corpus: exact mixed Integer/Fraction arithmetic and comparison (`adaptToInteger:andSend:`,
  `performWithInteger:with:`) replacing a coercion that looped because a denominator-1 Fraction
  normalises back to the Integer; `(ValueEqualityTest selector: #testNumericRepresentationsAgree)
  runCase` now completes.

- ADR-009: the bootstrap gets three phases (Rust lowering, in-image boot through `Smalltalk
  bootstrap` in the privileged shared-region process, self-hosting boot) and the corpus gets the
  principles and per-milestone table of a ManyTalk-native kernel; `SystemDictionary >> bootstrap`
  with `bootstrapGlobals`, `bootstrapClasses`, `bootstrapCheck` added to the corpus. Decision 3 adds
  Level 0-friendly code, reconsidered class concepts under familiar names, modernisations and the
  deferred compatibility parcel; `docs/compatibility-plan.md` is the running list of bridges.
- Boot phase, run-time value classes and the test runner (work stream B, M1b slice 3): `manytalk
  build` is lower → boot → save; it runs `Smalltalk bootstrap` in a shared-region process on the
  lowered heap and marks the image `BOOTED` (flag bit 17; `--no-boot` writes a pre-boot image,
  which `run` and `test` warn about), so `Transcript show:` works everywhere. `Session`
  (`crates/manytalk/src/session.rs`) is the heap-plus-interpreter shared by `build`, `run` and
  `test`; results are printed inside the process that owns them. `Host::define_value_class` over
  `mt_boot::define_value_class` makes `ValueClass named:fields:equalityKey:constraints:` work at
  run time; `#escapeSchema` headers are lowered into `ExceptionEscapeSchema` instances in the
  class object's `DESCRIPTOR` slot (ADR-005). `manytalk test [--image] [--filter] [--coverage -o]`
  runs every SUnit test of the image in its own process and writes the version-1 results
  schema; `inspect` reports the boot state and the descriptors. 130 of 130 primitives
  implemented.
- Stage-1 conformance gate green (work streams C and D): `corpus/Examples-ProgrammingModel` with
  the §33.6 examples 7 (`Example07ValueVersions`, the value-version workflow of §28.6) and 10
  (`Example10InvocationPrivateCells`, invocation-private cells from one safe-callable template,
  §6.9) as documented executable tests, their fixtures `ExampleMoney` and `ExampleAccount`, and
  the narratives plus the index of all 29 examples in `docs/programming-model/`;
  `ValueEvolutionTest` compares `equalityKeyNames` (a descriptor's `equalityKey` answers 0-based
  field indices). `manytalk test --coverage` over the whole image (113 tests, all passing) and
  `conformance_results.py --stage 1` flip all 28 stage-1 rows to passing.
- ADR-009 accepted by the owner (2026-10-17); `docs/architecture.md` section 8 describes the
  bootstrap phases and the corpus principles. The repository is published as a private GitHub
  repository; the security contact is deferred until it becomes public; the MIT LICENSE is
  confirmed.
- `manytalk serve [--image] [--port] [--assets-dir]` (work stream E2): starts the in-image web
  server on 127.0.0.1 and prints `serving http://127.0.0.1:<port>/?token=…` once; the browser
  transcript and workspace work (first light of the tools, 2026-10-17, verified in headless Chrome
  by the new `tools/browser_check.py`). One cooperative server process with a connection table
  (interim recorded in ADR-008), token-gated page (`403` without `?token=`), public `/web/*`,
  `204` for `/favicon.ico`, `fileRead` primitive (131 primitives) with reads limited to
  `--assets-dir`, `HostSettings`, `Session::run_unbounded`; `docs/web-tools.md`; `SECURITY.md`
  describes the served protocol; Rust integration test `crates/manytalk/tests/serve.rs` (HTTP,
  RFC 6455 handshake, `eval.evaluate`, two tabs) and 12 `HttpServerTest`s. Fixed in the page: the
  transcript component shadowed the DOM's `append`, so it never attached its output element;
  the token form stayed visible while connected (`[hidden]` lost to `display: flex`).
- **Milestone M1 complete (2026-10-17)**: `manytalk run --eval`, booted deterministic images,
  `verify`, all 28 stage-1 conformance rows passing, browser transcript first light,
  getting-started and web-tools guides, every kernel class commented.
- View-only system browser (work stream E3, 2026-10-17): `<mt-browser>` behind a new main menu
  (Browser first, Workspace, Transcript; selection kept per tab; keyboard tablist) over the
  read-only `code.packages`, `code.classes`, `code.class`, `code.protocols` and `code.source`
  operations of `ToolSession` (logical reflection §28.1, no editing; the editing half stays in
  M7). Packages, classes with kind, protocols with an instance/class switch, selectors, and a
  source pane with the class definition and comment or the method source. Verified in headless
  Chrome (`tools/browser_check.py` now browses down to a method) and in a real Chrome session.
- Bytecode version 2 (ADR-005): compiled methods carry their protocol in a `CATEGORY` slot
  (blocks a matching reserved slot so both literal frames start at 11); primitives
  `behaviorPackage`, `methodCategory`, `methodSource`, `methodPrimitiveName` (123 kernel
  primitives); `escapeSchemaFor` implemented; pragma argument arrays lowered read-only. Corpus
  reflection: `CompiledMethod >> category`/`sourceCode`, `ClassDescription >> package`,
  `Behavior >> protocols`/`selectorsInProtocol:`/`protocolOf:`/`withAllSubclasses`,
  `Smalltalk allClasses`/`allClassesDo:`, `Collection >> sorted:`/`sorted` (stable merge sort
  answering a new Array; `SortedCollection` and in-place sorting deferred, compatibility row 19).

- ADR-010 (accepted 2026-10-17): the Iterable contract of collections and streams with two
  roots (`Iterable` in the identity branch over `Collection` and a new abstract `Stream`;
  `ValueSequence` in the value branch), repeatability by tier, lazy stream transformations,
  a shared contract test; the corpus change follows.
- `Iterable` implemented in the corpus (ADR-010, work stream C3): `Collection` and the new
  abstract `Stream` descend from it; the derived enumeration protocol (`do:separatedBy:`,
  `detect:`, `detect:ifNone:`, `inject:into:`, `anySatisfy:`, `allSatisfy:`, `noneSatisfy:`,
  `count:`, `includes:`) is written once over `do:`, `ValueSequence` repeats it method by
  method; `Stream >> do:` consumes, so `detect:`/`includes:` on a stream read from the
  position; `collect:`/`select:`/`reject:` on a stream answer the lazy `CollectStream`/
  `SelectStream`; the read protocol (`upToEnd`, `upTo:`, `next:`, `skip:`, `peekFor:`,
  `skipSeparators`, `contents`) lives on `Stream`; `WriteStream` is not iterable (it refuses
  `do:`, `next`, `collect:`, `select:`), `ReadWriteStream` is; `Object >> isIterable`/
  `isStream`. New package `Kernel-Tests` with `IterableContractTest` (12 fixtures from both
  roots) and `StreamTest`: 201 tests, the corpus suite is 328; compatibility rows 20–23.

- Stage-2 conformance plan (work stream D, M2 round 0): `docs/conformance.md` "Stage 2 plan"
  assigns the 59 stage-2 rows a facility, a test form (42 SUnit, 11 scripted interleavings, 3
  Rust-harness, 3 fault-injection), a package and a blocker, designs the scripted-interleaving
  harness (`ScheduleScript` in Smalltalk, `Checkpoint reach:` as a managed wait, seeds, replay,
  deadlock detection) and the results-schema additions for seeds and orders, and lists the 11 rows
  that are ambiguous or only partly testable as written; `conformance/stage2-plan.toml` is the
  machine-readable form, `tools/stage2_plan.py --check` keeps it consistent with the matrix (gate).
- M2 slice 0 (integrator, ADR-011 I): the shared vocabulary that makes the M2 streams independent.
  `mt-core` gains the ids `Pid`, `ChildIdx`/`EndpointIdx` (slot and generation packed into one
  SmallInteger), `PoolId`, `CheckpointId`, `ServiceId` (plus the placeholders `ActorId`,
  `Deadline`), `InjectionPoint` (moved from `mt-conformance`) and the operation discriminator
  `FaultOperation`, and the runtime layouts of ADR-011 C.2 (`future_object`, `task_object`,
  `cancellation_capability`, `outcome_object`, `failure_description`, `cancellation_description`,
  `shared_storage_object` with its two-word cells, `shared_reference`, `shared_storage_control`,
  `transfer_unit`, `transfer_result`, `transfer_receiver`, `process_object::BAND`,
  `exception_object::CAUSE`); 18 well-known classes are appended (50 in all) and
  `RUNTIME_LAYOUT_VERSION` is 2 (`verify`/`inspect` report it; images are rebuilt). `mt-process`
  gains `WaitReason`, `Process::wait_edge`/`last_wait`/`take_last_wait` and re-exports
  `mt_ledger::WaitList` (push at park, allocation-free drain). `mt-ledger` carries the fault hook
  of ADR-011 G — `FaultGovernor`, `check(point, class, operation)`, `InjectedFailure`, and
  `set_governor` under the new cargo feature `fault-injection`. `mt-conformance` drops its
  duplicate `AllocationClass`, re-exports the `mt-core` vocabulary, makes `CountingGovernor` and
  `NeverFail` implement `FaultGovernor` with an operation filter (`Any` matches everything), and
  `ScheduleProgress` gains `arrive` (arrive-and-hold; undeclared names are unconstrained) beside
  `reach`. The corpus gains the skeleton packages `Kernel-Concurrency` (`Future`, `Task`,
  `CancellationCapability`, `Outcome`, `FailureDescription`, `CancellationDescription`,
  `IndependentFailure`), `Kernel-Shared` (`SharedStorage`, `SharedReference`,
  `SharedStorageControl`) and `Kernel-Transfer` (`TransferUnit`, `TransferResult`,
  `TransferReceiver`, `TransferAbandoned`), the exception classes `InvalidSchedule`,
  `InvalidPriority`, `InvalidArgument`, `Exception cause` (`cause`, `cause:`, `signal:cause:`)
  and `ExceptionEscapeSchema >> tagIdentity`; the image builder validates every `#escapeSchema`
  against the class's stored fields (§19.11.1; `BootErrorKind::Schema`), exempting the
  runtime-handled `signalContext` and `cause`. ADR-002, -003, -005, -006, -007, -008, -009 and
  -010 carry dated ADR-011 amendment notes; ADR-011 records the multi-worker spike's numbers in
  its Evidence section and the checkpoint and fault-hook rules the spike found. The whole suite
  stays at 328 tests; the stage-1 gate stays 28 of 28.
- M2 slice 1, work stream A (ADR-011 A, B, C.1–C.4, G): the reference executor — `mt-sched`'s
  seeded `Scheduler` (one worker, three bands with weights, a quantum drawn only while another
  process is runnable, `--seed`/`--seeds`/`--band-weights`), arrive-and-hold checkpoints with
  roles and context pins, schedule scripts (moved from `mt-conformance`, with roles), structural
  deadlock reports and a virtual clock; the wait protocol (`Step::Parked`, `PrimResult::Park`,
  the `Resend` frame, `run_for`) and `mt_interp::executor::Executor` stepping the interpreter
  for the scheduler; the admission ledger (slab records with generations, reservations,
  write-once outcome slots as atomics, `settle_child` over closures, allocation-free settlement
  proven by the debug global-allocator guard `mt_heap::guard` and `mt_core::no_alloc`, the fault
  hook with its attempt log); the `PrimitiveRegistry` (kernel table first; a later table may not
  redefine a name); `childCreate` with the admission steps of §27.6 (reserve, accept,
  materialise; fault points X-27.6.10-01/02), `futureState`/`futureValue` (parks on
  `WaitReason::Future`), `taskObservation`/`taskCancel` (cancellation delivered at a park),
  `checkpointReach`/`checkpointAwait`, `scheduleInstall`/`Uninstall`/`Status`,
  `processCheckCancellation`, `processesSnapshot`, `ledgerCounts`, `faultInject` (cargo feature
  `fault-injection`) — 14 primitives; service completions through the scheduler (`netAccept`,
  `netRead`, `netWrite`, `fileRead` submitted; `clockSleepMillis` as a virtual-clock sleep);
  `manytalk` `Session` over the executor for build, run, test and serve, deadlock reports on
  stderr, `--timeout` (opt-in in reference mode), the results schema with `run.mode/seed/seeds`
  and per-test `seed`/`seeds_run`/`failed_seeds`/`orders`/`checkpoints`,
  `tools/conformance_results.py --require-mode`. Corpus: `Checkpoint` (`reach:`, `await:`),
  `ScheduleScript`, `RuntimeFaultInjection`, `RuntimeDiagnostics processes/ledgerCounts/
  checkpointTrace`, `ProcessorScheduler >> checkCancellation`, `BlockClosure >> future`/
  `futureSnapshotting:`, the `Future` and `Task` protocol, `TestCase >> runSchedule:during:`,
  `SchedulerTest` (24 tests; `manytalk test --filter Scheduler --seed 7` replays one trace).
  `manytalk run --eval "([ 3 + 4 ] future) value"` answers 7.
- M2 slice 1, work stream F (ADR-011 B.3, D, E, F): `mt_authority::boundary` — `validate(heap,
  tables, kinds, root, recipient, mode)` as a bounded explicit-stack walk over value
  representations (§7, §7.5) with `Recipient {Child, Shared, Repeated, Transfer, Assessment}`
  and `Violation`; `mt_authority::shared` — `SharedStorage` slots as two-word versioned cells
  with the orec protocol of §4.5 (`GVC` never ticked by an ordinary write), `read_cell`/
  `write_cell`; region-0 stores (globals, class-side slots, `#globals` instances) boundary
  validated at the barrier (§4.9: a process-owned object, block or owner-bound capability stored
  into a global signals `BoundaryViolation`); `mt_interp::capture` — `resolve_plan`/
  `build_template`, the engine safe callables and child creation share (`safe_callable_create`
  is a thin call); the `mt-facilities` crate with its primitive table (`sharedStorageCreate`,
  `sharedAt`, `sharedAtPut`, `sharedReadOnly`, `sharedSize`, `sharedMode`,
  `sharedControlReference`, `transferUnitDefine`, `transferUnitUnseal`, `boundaryAssess`,
  `failureEncode`, `failureReconstruct`) and the trusted failure encoder (`failure.rs`: typed
  and descriptive delivery, declared omissions, truncation, causes, the minimal fallback,
  reconstruction into fresh non-resumable exceptions — `exceptionResume` on one signals
  `ProtectedSemanticsError`). Corpus: `Kernel-Shared` (`SharedStorage size:initial:`,
  `SharedReference at:/at:put:/readOnly/size/mode`, `SharedStorageControl`, `Object >>
  boundaryAssessmentFor:mode:` of Companion §5), `Kernel-Transfer` (`TransferUnit define:`,
  `unseal`), `FailureDescription` (`FailureDescription class >> of:`, accessors, `reconstruct`),
  `IndependentFailure on:`; new conformance packages `Conformance-Transfer`, `Conformance-Closures`,
  `Conformance-Schemas` (12 fixture classes); rows F-34.3-017, 018, 035–038, 147, 148, 157,
  173–180, 182–186 passing; compatibility rows 8a (globals holding owned objects) and 8b
  (`Transcript addListener:` with a block).
- M2 slice 1 integration (integrator, ADR-011 I): `manytalk::session::primitive_registry` is
  `PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])`
  (161 primitives used by the image, 159 implemented, the two marker primitives excepted);
  `childCreate` resolves its plan and builds its one-shot template through `mt_interp::capture`
  with `Recipient::Child` (a lexical `^` is admitted and meets `CannotReturn` in the child),
  allocating the `SafeCallable` through the shared `allocate_safe_callable`; the executor
  validates a child's result with `boundary::validate` and `Recipient::Repeated` before the
  allocation-free settlement; one `MinimalFailure`/`Reason` (the ledger's) serves settlement and
  the encoder's fallback; `Interpreter::mark_non_resumable`/`is_non_resumable` over the traced
  field. The suite is 379 tests, 375 passing; the four errors are forward-written rows waiting
  for `awaitOutcome` (F-34.3-038, 042, 157; WS-F2) and the child's reflection protocol
  (F-34.3-041; WS-C). Stage-1 gate 28 of 28 in reference mode; 44 matrix rows passing; stage-2
  plan and matrix consistent.
- M2 round 2, work stream F (ADR-011 C.3–C.4, F): failure publication through the trusted
  encoder at settlement — the outcome is assembled first (a `FailureDescription` for an unhandled
  exception, a synthesised `BoundaryViolation` for an inadmissible repeated result, a
  `CancellationDescription` for a cancelled child, minimal-record fallbacks materialised lazily),
  then settled allocation-free; observation delivers a typed reconstruction (fresh,
  non-resumable) or `IndependentFailure`, one description identity per outcome (F-34.3-110).
  `Future >> exception`/`awaitOutcome` with the read-only `Outcome`, `Task >> cancellation` and
  the bearer `CancellationCapability`, transfer-result endpoints (`TransferReceiver` new/state/
  claim/abandon, `TransferResult root:unit:`, `futureTransferTo:`, `Task execute:transferTo:`)
  with escrow publication, claim and managed discard in `AuthorityTables`, recipient-termination
  discard, resumable settlement at `#escrowPublishBeforeAcceptance`/`#escrowPublished`, the
  checkpoints `#sharedWriteBeforeAcceptance`, `#claimBeforeAcceptance`, `#claimAccepted`,
  `#abandonBeforeAcceptance`; `futureState`/`futureValue` moved to `mt-facilities` (25 facility
  primitives; 172 used by the image, 170 implemented); `ConcurrencyFacilitiesTest` (17) and
  `crates/mt-facilities/tests/facilities.rs` (5). The forward-written F-34.3-038, 042 and 157
  pass.
- M2 round 2, work stream C (ADR-011 H): `SharedQueue` (bounded single-producer/single-consumer
  over shared cells; waits poll with `Processor yield` until a shared-cell wait primitive exists)
  and `SharedDictionary` (single writer by convention, immutable `SharedDictionaryEntry` bucket
  chains so every lookup is one linearizable cell read) in `Kernel-Shared`; `Generator` over a
  producer `Task` and a `SharedQueue` (ADR-010's open question closed, H.7) with
  `GeneratorChannel`/`GeneratorYielder`; `Context >> tempNames` from the capture manifest (inside
  a child exactly the imported bindings; F-34.3-041 passes) and `CaptureManifest` name
  accessors; `TestRunner isolated` running each test in its own `Task` with outcomes recorded as
  data (`TestResult >> recordOutcome:for:`; the CLI driver keeps its per-process isolation);
  `TransferResult build:` (§33.5, R-33.5-01, `TransferResultBuildTest`); `AllocationDomain
  privateSelect:` derives `RegionSealed`; §33.6 examples 5, 9, 11, 21, 22 with narratives in
  `docs/programming-model/`; `Kernel-Tests` for the queue, the dictionary, the generator (an
  `IterableContractTest` fixture of kind `#generator`), reflection and the runner; compatibility
  rows 24–29. Merging the two streams: the typed delivery of a child's failure reaches
  `should:raise:` as the exception's own class (three tests adjusted), and the isolated runner's
  task answers `true` rather than the process-owned case (§9.4). Suite 449 tests, all passing;
  stage-1 gate 28 of 28; 54 matrix rows passing.
- M2 round 2, work stream D and the merge (ADR-011 I; `docs/conformance.md`): every stage-2 row
  has its test in the planned form — 42 SUnit rows in `Conformance-Concurrency` and
  `Conformance-Exhaustion` (new), `Conformance-Transfer` (19 endpoint tests),
  `Conformance-SafeCallables`, `Conformance-Schemas`, `Conformance-Closures`; the 11 interleaving
  rows through `runSchedule:during:` with one method per order and role-bound checkpoints; the 3
  Rust-harness rows (F-34.3-030, F-34.3-033, C-6-004) as `mt-conformance` tests reported through
  the `cargo test` adapter `mt_conformance::results::RowTest` (`MT_RESULTS=<file>` merges
  version-1 entries named `mt-conformance::<module>::<test>`, hand-linked in the matrix, kept by
  `conformance_sync.py --sync`, verified by `stage2_plan.py --check`); the 3 fault-injection rows
  asserted in the `--features fault-injection` build (`manytalk` gained the feature the docs
  named) and skipped without it — `TestCase >> skip:`/`TestSkipped` and the results status
  `skipped` (never passing; `conformance_results.py` keeps a row's status when its only tests
  were skipped); `conformance_results.py --require-soak N`. The merge aligned the tests written
  before round 2 with the landed semantics (typed delivery; `futureTransferTo:` answers the
  receiver, so a producer's outcome is observed through its `Task`; `Future >> cancel`
  refusing with `OwnershipError`) and added what they exposed: the `regionCreate` admission hook
  and `#regionCreateBeforeAcceptance` before any effect, `RegionDescriptor` as a read-only
  identity object (tag 1, passing every boundary per ADR-011 C.5), the application-class hook at
  `childCreate`'s handle allocation, a terminated `faultInject` block no longer blocking the next
  installation, `MT_RESULTS` resolved against the repository root. All 59 stage-2 rows pass in
  reference mode under seeds 1, 7 and 1..20; the stage-2 gate is
  `conformance_results.py build/results.json build/results-fi.json build/rust.json --stage 2
  --require-mode reference` (87 of 87 rows). Suite 497 tests, 490 passing, 7 skipped without the
  feature.
- Web tools (work stream E, M2, ADR-011 H.5; ADR-008 amended): one `Task` per connection —
  `HttpServer` is the acceptor and spawns a `ConnectionTask` over an `HttpRequestHandler` for
  every accepted connection (the task builds its socket, token and handler inside itself; only
  values, two shared references and a class cross), so an evaluation blocks its own tab only;
  `shutDown` cancels every task. Transcript fan-out through the new `transcriptTake` primitive
  (`Host::transcript_take`, a bounded take buffer in the CLI host; `TranscriptStream >>
  privateTake`) and per-connection `SharedQueue`s with a two-cell control storage (state,
  subscription): `transcript.output` events are back, after the evaluation's reply. The
  processes tool `<mt-processes>` as the fourth main-menu item over the new ops `diag.processes`
  (`RuntimeDiagnostics processes` and `ledgerCounts`, labelled diagnostics) and `lifecycle.self`
  (the connection's own name and priority, labelled lifecycle). `tools/browser_check.py
  --two-tabs` and a two-socket test in `crates/manytalk/tests/serve.rs` are the exit criterion:
  the second tab answered in 14 ms while the first evaluated for 3.3 s, and the processes view
  listed both connection tasks. Web tests 98; suite 505 tests (498 passing, 7 skipped without
  the fault-injection feature).
- ADR-012 (accepted 2026-10-17): temporaries are immutable bindings by default — `| x |` is an
  assign-once binding (one assignment, at the declaring level, before any use or capture),
  `| x := expr |` an initialised binding, `| var y |` the mutable lexical cell; all three
  desugar to ADR-004's binding block; the compiled code records them as `#binding` slots (no
  bytecode version change); classic packages load under `#temporaries : #classic` or are
  converted by `manytalk convert` (method-local, reversible); ADR-004's deferred `let`, `::=`
  and `<immutable:>` are not adopted. Measured motivation: 82 % of the corpus's temporaries and
  83 % of Pharo 12's are assigned exactly once, and nearly every capture-plan clause names one.
  Compatibility row 30. The compiler stream and the corpus migration follow.
- ADR-013 (accepted 2026-10-17; the keyword confirmed by the owner): one capture-and-authority
  plan per operation, passed with `under:` — every boundary-crossing operation has a plain form
  and one `under:` form (`futureUnder:`, `futureTransferTo:under:`, `Task execute:under:`,
  `asSafeCallableUnder:`, `Generator on:under:`; in M4 `fork:under:` and the parallel collection
  operations), whose argument is a `CapturePlan` value composed with `,` from snapshot names,
  `BorrowRequest`s and `AllocationRequest`s or built with a cascade (`CapturePlan build:`); a
  literal Symbol array is the snapshot shorthand resolved at compile time; the transfer receiver
  stays in the operation (§8.11.3); plans are inert, validated whole before acceptance, determine
  the ledger reservation, and are never ambient. The specification's keyword-per-facet selectors
  become compatibility-parcel aliases (row 31). Façade renames follow the ADR-012 corpus
  migration.
- ADR-014 (accepted 2026-10-17; `var` for mutable class variables confirmed by the owner):
  class-side state is sealed after its class's initialisation — the boot phase gains
  `bootstrapSeal`, after which class variables, class-side instance variables and the `#globals`
  bindings are read-only (`ImmutableError`, reflection included) unless declared `var`
  (`#classVars : [ 'var Armed' ]`); every rebinding is code modification (§28.3): class
  redefinition, re-initialisation after a change, and `Smalltalk at:put:` for the §28.6.2
  value-version workflow, advancing the code-modification epoch and refused inside transactions;
  no lazy initialisation of class-side state; system state with several writers lives behind
  services that are actors from M3 (`Transcript`, `SystemChangeNotifier`, later `PackageManager`),
  saved idle in the image; classic packages load under `#classVariables : #classic` or are
  converted. Compatibility row 32. Implementation follows the ADR-012 compiler stream.
- ADR-012 implemented (work stream B3): temporaries are assign-once bindings by default
  (`| x |`), `| x := expr |` initialised (the initialiser is a primary), `| var x |` mutable
  cells; six compile errors naming the fix (`ReassignedBinding`, `AssignmentInsideBlock`,
  `AssignmentInExpression`, `UseBeforeAssignment`, `CaptureBeforeAssignment`,
  `UnassignedBinding`); bindings are `#binding` slots written only by `popBindTemporary` and
  imported by copy without a plan, and a re-executed inlined block that declares a captured
  binding compiles as a real block (no bytecode or layout version change); `Context >>
  tempAt:put:` refuses binding slots; the package policy `#temporaries : #classic`; `manytalk
  convert` (idempotent, round-trips with `--to-classic`), `manytalk lint [--fix]`
  (`redundant-snapshot`) and `manytalk inspect <corpus-dir>` (policy per package). Corpus
  converted: 200 `var` markers, 67 redundant capture-plan entries removed, every method compiling
  to the bytecode of its classic form up to the reclassification. Pharo 12: all 89,255 compilable
  methods convert and compile under `#immutable` with identical bytecode; 18.5 % of plain
  temporaries gained `var`. Suite 507 tests, 500 passing, 7 skipped without the fault-injection
  feature.
- ADR-015 (accepted 2026-10-17, on the owner's observation that ownership can subsidise the
  memory model): owned and actor-owned storage, completed values and sealed bindings are accessed
  plainly — relaxed single-word atomics, no fence, no log — because another process is refused
  before it touches the contents (§4.2); only shared cells use sequentially consistent operations
  (§3.3–3.4); every movement of a process, authority, an actor turn or a published reference
  between workers passes one of eight listed synchronizing hand-overs; attempts (M5, Level 0)
  switch handlers instead of testing per access; forbidden patterns (reader-side writes, header
  changes outside handshakes, mutation of shared code, unsynchronised tool access, non-atomic Rust
  word access) and the verification plan (visibility tests per hand-over under the soak, model
  checks, litmus tests, the §34.4 ownership-check measurement) are recorded. Amendments to ADR-002,
  ADR-006 and ADR-011; roadmap D14; glossary.
- ADR-002 amendment (2026-10-17, confirmed by the owner): regions and transfer units are logical
  ownership domains, never root sets — membership is the subdivision tag each object carries from
  allocation, region state is one table entry, the authority tables hold no object references;
  liveness is ordinary reachability, so unreachable members of a region or a sealed unit are
  reclaimable at any time, before or after transfer (§4.12.1, §4.21, §29); §4.17.1 fixes what
  changes owner, not what survives; escrow validation is scoped to the root's graph so publication
  never depends on collection timing; registrations are the one explicit retention; regions offer
  no member enumeration (§28.4).
- ADR-013 implemented for M2 (work stream C4): one `under:` plan per operation — `futureUnder:`,
  `futureTransferTo:under:`, `Task execute:under:`, `execute:transferTo:under:`,
  `asSafeCallableUnder:`, `Generator on:under:` with `Generator >> capacity:` (before the first
  pull; `Error` afterwards); the keyword-per-facet selectors are gone and the spawn façade is
  `privateSpawnUnder:transferTo:on:controlled:`. `CapturePlan` gains `asCapturePlan` (an Array of
  Symbols is the snapshot shorthand, other objects signal `InvalidArgument`), `,`, `build:` with
  `CapturePlanBuilder`, value equality over the set of names (a derived `snapshotKey`), `printOn:`
  and `asIndependentPlan` (futures, tasks, generators and safe callables reject borrow and
  allocation requests with `InvalidCapture` before acceptance). `manytalk lint` gains
  `unknown-snapshot` and `plan-selector` — its `--fix` rewrites keyword-per-facet selectors,
  the bridge of compatibility row 31 — and treats an empty literal plan as redundant; 39 call
  sites migrated. Suite 516 tests, 509 passing, 7 skipped without the fault-injection feature.
- ADR-014 implemented (work stream B4): class-side state is sealed after the boot phase — `var`
  markers in `#classVars`/`#classInstVars` (`'var Armed'`) and the package policy
  `#classVariables : #immutable | #classic`; `Smalltalk bootstrapSeal` (privileged primitive
  `bindingsSeal`, boot process only) makes every class variable not declared `var` and every
  global binding read-only (`ImmutableError` for assignments and `classVarNamed:put:`) and seals
  class-side instance variables through the metaclass's declarations record (no layout, header or
  bytecode version change); run-time value classes are sealed by their definition; `Smalltalk
  at:put:` is code modification (`TransactionEffectError` inside a transaction, re-sealed binding,
  code-modification epoch advanced); `RuntimeDiagnostics codeModificationEpoch` and `isSealed:`;
  `manytalk convert` marks class-side variables assigned outside class-side `initialize`;
  `manytalk inspect` reports the sealing and the policy (234 of 234 class sides, 4 of 6 class
  variables, 237 of 237 globals sealed); corpus `'var Armed'`; `ClassSideStateTest` (10 tests).
  With ADR-012 and ADR-013 merged: suite 526 tests, 519 passing, 7 skipped without the
  fault-injection feature.
- The parallel executor (ADR-011 A.2, work stream A2): `manytalk run|test --parallel [--workers
  N]` (default cores − 1; `--reference` stays the default and its traces are unchanged) runs N
  workers over one shared heap — atomic-word semispaces, per-worker TLABs, hash streams and ID
  blocks — with a stop-the-world collector under the safepoint handshake, per-worker deques with
  stealing and helping, `park()` releasing the worker, the quiescence handshake and the
  code-modification world stop. ADR-015's hand-overs are implemented with their orderings
  (scheduler, collection rounds, transfer and claim, code modification, service completions);
  shared cells claim their orec by compare-exchange without ticking the clock. Tests:
  `HandOverTest`, `SharedCellLitmusTest` and the multi-thread shared-cell tests (orec round trip,
  version monotonicity, the x + y invariant, SB, MP, IRIW); `RuntimeDiagnostics
  collectGarbage`; `MANYTALK_GC_STRESS=N`. The stage-2 gate is one command over both executors
  with a 1000-seed soak (`--require-mode reference,parallel --require-soak 1000`, repeatable
  `--filter`, `MT_SOAK_SEEDS`): 87 of 87 rows. Futures demo (§34.4): 1 ms bodies scale 10.7× on
  15 workers and 100 µs bodies 7.2×; 10 µs bodies stop scaling beyond 4 workers. With the
  ADR-012 to ADR-014 work merged: suite 533 tests, 526 passing, 7 skipped without the
  fault-injection feature, under either executor.
- M2's exit (work stream A3; ADR-011, "Implementation notes (M2 exit)" and "M2 exit
  measurements").
  - *Short futures.* The parallel scheduler gains batch stealing (a thief takes the front half
    of a victim's deque in one steal), spawning straight into the deque of a polling idle
    worker (bulk spawn), per-pool injection queues taken in shares, and idle workers that poll
    briefly and then sleep on their own thread until a push claims one (one wake per push, none
    while a worker polls; lost-wake protocol through sequentially consistent announcements).
    The slot table is sharded, child ledger records live in 16 shards with atomic admission,
    unscripted checkpoint passes are logged per worker, and no shared lock remains on the
    allocation fast path. Chase–Lev is not adopted: after these changes the queue locks take
    about 1 % of the samples. Speed-ups on 15 workers: 1 ms bodies 12.0× (was 11.1×), 100 µs
    10.3× (5.9×), 10 µs 2.0× (0.26×), and 10 µs bodies created by 20 producers 6.1× (1.6×).
    The goal for short futures is not met: the slice-2 program's single producer creates,
    awaits and sums every future, about 5 µs of its own time each on 15 workers, and 1 µs
    bodies reach only 1.1× even when created in parallel, against about 3.9 µs of overhead per
    future; the measurements and reasons are recorded.
  - *`Task priority:`.* `Task >> priority` and `priority:` (primitives `taskPriority`,
    `taskSetPriority`): the base band within the handle's range (0–2), changed in the ledger
    record, the scheduler and the handle together, for a waiting, queued or running child
    (`Scheduler::set_band`); `InvalidPriority`, `OwnershipError`, `TransactionEffectError` before
    any effect; a terminal task keeps the band it ran with; children inherit their creator's
    band (§6.2), and `Process >> priority` answers the band the scheduler holds.
  - *Pools.* `Task execute:on:` and `execute:on:under:` with `#default` or `#secondary`;
    `--secondary-pool N` starts N workers of their own for the secondary pool (the reference
    executor's one worker serves both); a pool without workers is refused with
    `InvalidArgument` (§27.4); `RuntimeDiagnostics processes` reports each process's pool.
  - *Tests.* `TaskSchedulingTest` (9) and `RuntimeTablesTest` (3) join the soak selection; the
    reference executor's band order is shown in `mt-interp`'s executor tests; scheduler unit
    tests for band changes, batch steals, pools and the idle wake. `RuntimeDiagnostics
    classTableIncludes:` (diagnostic primitive). Suite 545 tests, 538 passing, 7 skipped under
    either executor; the stage-2 gate with the 1000-seed soak over both executors passes all
    87 rows.
- ADR-016 (accepted 2026-10-18, on the owner's proposal of an optional trusted serializer with a
  strictly declarative baseline): failure export stays declarative — the trusted encoder never
  runs application code (§19.3, §19.11.5) — and goes beyond the fixed vocabulary in three
  layers: reference-free completed values (no identity reference at any depth, marked at
  completion in FORMAT bit 14, the ADR-001 amendment) cross every boundary without the
  boundary engine's bounded walk; classes declare export projections (`#exportProjection`, the
  field kinds `#projection` and `#described`) that the encoder turns into bounded, explicitly
  marked `ProjectedDescription` values; application describers are an optional, off-by-default
  extension outside conformance, run contained in the failing execution before the encoder
  (read authority only, pure effects, budget, fallback). Implementation: §2–3 in a slice beside
  M3; describers not before M5a. Amendments to ADR-001, ADR-004, ADR-006 and ADR-011; roadmap
  D15; glossary.
- **ADR-016 §2–3 implemented (WS-V, 2026-10-18; runtime layout version 3).** Reference-free
  values: `Header0::REFERENCE_FREE` (H0 bit 14, `FORMAT_MASK` `0x3F`), written by
  `SharedHeap::complete_value` from the slots' marks in O(slots) for every completion path,
  copied by the collector, saved with the image and validated by its loader; the boundary engine
  admits a marked value before taking the authority tables' lock and never walks into one, so
  `MAX_DEPTH`/`MAX_NODES` bound only values with identity references; `#completedValue` export
  is O(1) for marked values; the §31 diagnostic `RuntimeDiagnostics isReferenceFree:`
  (`valueIsReferenceFree`). Completion costs nothing measurable; a 61-level value's shared-cell
  write went from 2.6 µs to 0.37 µs and a 1000-level value now crosses at all. Declarative
  export projections: the class-header key `#exportProjection` (`mt-syntax`
  `ExportProjectionDecl`), validated completely by the boot plan (`BootErrorKind::Projection`;
  escape-schema kinds are now validated too) or by the run-time façade `ValueClass
  named:fields:equalityKey:constraints:exportProjection:`, established as a read-only
  `ExportProjection` (well-known class 50, `corpus/Kernel-Exceptions`) in the new class-object
  slot `EXPORT_PROJECTION` (16 runtime slots; `ExportProjection for:`/`describing:`, primitive
  `exportProjectionFor`); built-in projections of `Array`, `OrderedCollection`, `Set`,
  `IdentitySet`, `Dictionary`, `IdentityDictionary`, `StringBuilder`, `ByteBuffer` and the three
  positionable streams; the field kinds `#projection` and `#described` encoded by the trusted
  encoder (`mt-facilities` projection module) into fresh `ProjectedDescription` values
  (well-known class 51, `corpus/Kernel-Concurrency`) with raw slot reads under the producer's
  read authority, explicit `#truncated` (`#depth`, `#nodes`, `#bytes`, `#sequenceLength`),
  `#cycle`, `#unreadable`, `#noProjection` and `#inherited` marks, the projection's limits capped
  by the export's (`Limits::projection_depth`, `projection_nodes`, `projection_bytes`), every
  allocation Reporting after the fault hook and exhaustion ending in the minimal failure. Tests:
  Rust in `mt-core`, `mt-heap`, `mt-authority`, `mt-syntax`, `mt-boot` and `mt-facilities`;
  `ReferenceFreeValueTest` and `ExportProjectionTest` in `Kernel-Tests` (both executors, the
  soak). The completion benchmark `completion_cost_benchmark` (`mt-values`, ignored by default).
- **Milestone M2 complete (2026-10-18)**: spec stage 2 under both executors — the seeded
  reference executor and the parallel executor over one shared heap, futures and tasks with
  cancellation, priority and pools, shared storage, transfer endpoints and failure publication;
  every stage-1 and stage-2 conformance row passing in reference mode and over a 1000-seed
  parallel soak. The owner accepted the futures criterion as met for bodies of 100 µs and more
  and for 10 µs bodies created in parallel; making a future cheaper moves to M4's parallel
  collections (ADR-011, "Owner decisions at M2's close").
- M3 design round (2026-10-18): ADR-017 (Proposed) fixes the actor runtime interfaces —
  the actor table and home regions in `Domain::Actor`, `ActorReference`, `ActorControl`, turn
  authority in the `AuthorityContext`, messages as child records whose turn processes start
  lazily (structural exclusion), acceptance per §15.2 with transfer envelopes, rejecting and
  waiting admission, requests answering a `Task`, the lifecycle of §15.7, wait-chain diagnostics
  (§31.1), idle actors in the image (layout version 3), the services as actors, the clean stop of
  the web server, the stage-3 gate and the work streams of M3.
- M3 WS-A4, the actor core (ADR-017 M), slice by slice:
  - *A4.0 vocabulary.* Runtime layout version 3: the well-known classes 52–59 and the actor
    layouts (`mt_core::layout::actor_reference` … `actor_table_entry`); the ledger's actor table
    (FIFO mailbox, one active turn, waiting senders with a FIFO hand-off, closing) with unit tests,
    `ChildRecord.actor`, `--ledger-actors`; turn authority (`AuthorityContext.actor`,
    `for_turn`, the slow path's actor arm, `Principal` for the structural checks) and
    `Recipient::Actor`; the `FaultOperation`s `actorSpawn`, `actorSend`, `actorTurn`; the corpus
    package `Kernel-Actors` and `RuntimeDiagnostics actors`/`waitChains`, with the eleven actor
    primitives registered and failing until their slices.
  - *A4.1 spawn, one-way sends and turns.* `Actor spawn:`/`spawn:with:` (home region, init turn
    creating the behaviour), `send:` and `request:` with their variants (arguments validated for
    the actor, accepted under the actor's lock, FIFO), a fresh turn process per message with turn
    authority over the actor's regions and the actor's name, exclusion that survives every wait,
    `Actor current`/`currentControl`, failure reports to the actor's reporter
    (`ActorFailureReport`), `Executor::send_to_actor`; `ActorTest` (11) and Rust tests for turn
    order, host-side sends and turn authority.
  - *A4.2 requests and cancellation.* A request's `Task` carries no scheduling permission;
    `Task >> cancel` and a `CancellationCapability` withdraw a request whose turn has not started
    (settled `Cancelled`, never started, its slot handed on) and cancel an active one
    cooperatively; `ActorTest` covers F-34.3-114 (no helping into a queued request, an A→B→A
    cycle broken by cancellation) and F-34.3-116 (captures refused in a turn, the independent
    coordinator of §15.9.3). Long runs of the actor tests pass `--ledger-actors` (records are
    never freed in M3).
  - *A4.3 mailboxes and lifecycle.* `ActorSpec capacity:`/`admission:` take effect: a full
    rejecting mailbox signals `MailboxFull` before acceptance, a full waiting mailbox parks the
    sender (no record, no reservation) until a slot is handed to it in FIFO order; a refused,
    cancelled or ending sender hands its slot on. `ActorControl >> close` (principal or the
    actor's own turn): pending senders learn `ActorUnavailable`, queued requests fail with
    `ActorTerminated`, queued one-way messages are reported `#discarded`, the active turn is
    cancelled and the actor terminates. `ActorTest` covers C-6-007 to C-6-009 without transfers
    (26 tests).
  - *A4.4 transfer envelopes and replies.* A `TransferResult` argument moves its sealed unit into
    the actor at acceptance, inside a world stop, all envelopes of a message or none; the
    sender's retained aliases fault afterwards. `request:withArguments:transferTo:` publishes
    the turn's `TransferResult` into escrow for the requester's receiver. `ActorTest` covers
    the transfer legs of C-6-007 to C-6-009 and F-34.3-116's retained alias (33 tests).
  - *A4.5 diagnostics.* `RuntimeDiagnostics actors` answers one read-only record per actor
    (counts, pids, the reference's identity hash) and `RuntimeDiagnostics waitChains` the wait
    chains of the parked processes — request edges `#active` or `#queued`, waiting senders
    `#pending`, unknown edges marked — with cycles identified (§31.1, F-34.3-117's first version);
    the deadlock report names actor cycles ("actor 'A' (turn 4) waits for #ask: to 'B' (active,
    turn 5); …"). 36 `ActorTest` tests.
  - *A4.6 persistence.* `manytalk build` runs the boot phase's remaining work to quiescence and
    saves idle actors in the image (the actor table as persisted root 1, the authority marks as
    root 2), refusing an actor that is not idle or holds a sealed or `OwnedRegion create` region;
    opening the image restores them with their region tags, retiring every other saved id and
    tag; `manytalk inspect` lists them. `Kernel-Tests` spawns one actor at boot, which every
    session finds idle with its behaviour (37 `ActorTest` tests). A restored actor has no
    spawner, so a saved `ActorControl` authorizes nothing.
  - *A4.7 parallel.* ADR-015's H5 hand-over (the actor's lock at enqueue, dequeue and turn end)
    is documented and tested: `HandOverTest >> testActorTurnsHandOverTheBehaviour` checks every
    word forty turns hand over. The actor tests ran under both executors, under
    `MANYTALK_GC_STRESS`, and with the stage-2 selection over 200 seeds of the parallel executor
    (247 tests; the stage-2 gate 87 of 87). The review's fixes are listed under Fixed.
- M3 WS-D3, the stage-3 conformance rows (ADR-017 L): `corpus/Conformance-Actors` proves each of
  the ten rows once, under both executors — `ActorExclusionTest` (F-34.3-007, F-34.3-113,
  F-34.3-114: a waiting turn held by a script at `#actorTurnEnded` or parked on a request whose
  turn is held at `#actorTurnStarted` keeps its actor's exclusion, as `RuntimeDiagnostics actors`
  shows; no helping or inlining into a queued message, the A→B→A cycle broken by cancellation),
  `ActorCompositionTest` (F-34.3-115 later-message continuations in fresh turns — another Process
  and pid, no handler, process-local value, binding or cancellation of the earlier turn;
  F-34.3-118 the §15.9.2 completion revalidating its identifier and the state an intervening turn
  changed, the completion held at `#actorSendBeforeAcceptance`), `ActorIsolationTest` (F-34.3-116
  captures refused in a turn, transferred storage moving authority out of and into actors, the
  §15.9.3 coordinator; F-34.3-146's actor-exclusive leg), `ActorDiagnosticsTest` (F-34.3-117
  cycles, chains leading into them, known and unknown edges) and `ActorMailboxTest` (C-6-007,
  C-6-008 in both orders at `#actorSendBeforeAcceptance` and `#actorAccepted`, C-6-009 at
  `#actorClosing`, all with transfer envelopes), with the harness `ConformanceActorCase` and the
  behaviours `ConformanceActorProbe`, `ConformanceCorrelatingActor`,
  `ConformanceCorrelationWorker`. Example 6 of §33.6 (E-33.6-06):
  `Example06ActorWaitCycle` (a warehouse/pricer wait cycle shown by `waitChains` and broken by
  cancellation, the correlation-identifier composition avoiding it with §15.9.5's three
  notifications, a stale quote after an intervening turn) and
  `docs/programming-model/06-actor-wait-cycle.md`. `conformance/stage3-plan.toml` and
  `tools/stage_plan.py --stage N` (the stage-2 tool generalised: per-stage vocabularies, runtime
  checkpoints for interleaving rows, one matrix test per order; `stage2_plan.py` delegates to it;
  10 tool tests). `docs/conformance.md` "Stage 3 plan": rows, ambiguities, the actor harness, the
  stage-3 gate with the extended soak selection (`--filter Conformance-Actors --filter
  ActorTest --ledger-actors 200000`). The `ActorTest` methods that were first versions of these
  rows carry no `<conforms:>` pragma and stay runtime tests.
- M3 WS-E4, system services and tools as actors (ADR-017 J; ADR-008, ADR-014 M3 notes):
  - *The `Transcript` service.* `TranscriptService` (`System`) owns the transcript — a bounded
    buffer of recent output (`Transcript contents`), subscribers that are actor references
    (`transcriptOutput:`) or `SharedQueue` references (`ServiceSubscribers`; a service never waits
    for a subscriber), and the host device. The boot phase spawns it (mailbox 1024, waiting
    admission) and seals its reference in `TranscriptStream`'s class variable `Service`; the
    image carries it idle. `Transcript subscribe:`/`unsubscribe:` (one-way) and `flush` (a
    request answered after everything written before). It is the default reporter of actor
    failures: `Actor spawn:` fills a spec without a reporter with `Actor defaultReporter`.
  - *`SystemChangeNotifier`* (`System`): the code-modification methods announce an immutable
    `SystemChange` (`kind`, `className`, `side`, `selector`, `epoch`) after their primitive
    succeeded — `Smalltalk at:put:` and System's extensions `addSelector:withMethod:`,
    `removeSelector:` and `ValueClass named:…` over the kernel's new primitive methods
    `primAddSelector:withMethod:`, `primRemoveSelector:`, `primNamed:…`, `primAt:put:`; actor
    subscribers receive `systemChanged:`.
  - *The web listener as an actor.* `HttpServer` is the behaviour of the listener actor `web
    server` (built from an `HttpListenerSpec` the binding process hands over): one serving slice
    per turn, ending with `serveNext` sent to itself. **Clean stop**: `manytalk serve` sends
    `#stop` on a line `stop` or the end of standard input when it is a terminal, a pipe or a
    socket (never `/dev/null` or a file), and the page's new `server.stop` operation (**Stop
    server…** in the processes tool) does the same; the server cancels its connections, closes
    the listener and exits 0 with `manytalk serve: stopped`. `Executor::run_all_until` lets the
    CLI drive the executor in slices.
  - *Actor inspector.* `diag.actors` and `diag.waitChains` (labelled diagnostics, bounded to
    `limit` records — 50 by default, the live actors and the cycles first — with the totals) and
    an Actors section in `<mt-processes>` with wait chains, cycles highlighted with the actors on
    them;
    `tools/browser_check.py` checks the section, and `--actor-cycle` creates a request cycle from
    the workspace and checks it highlighted.
  - *Tests:* `TranscriptServiceTest`, `SystemChangeNotifierTest` (17 tests), the listener actor in
    `HttpServerTest`, the subscription, the inspector and `server.stop` in `ToolSessionTest`;
    `serve.rs` stops the server three ways and checks `/dev/null` stops nothing; 665 corpus
    tests (656 passing, 9 skipped).
- **Milestone M3 complete (2026-10-18)**: spec stage 3 under both executors — actors with turn
  authority and non-reentrant exclusion, requests, bounded mailboxes with waiting admission,
  transfer envelopes, the §15.7 lifecycle, wait-chain diagnostics, idle actors in the image, the
  system services and the web listener as actors with a clean stop and an actor inspector; every
  stage-1 to stage-3 conformance row passing in reference mode and over a 1000-seed parallel
  soak (ADR-017, "Verification at M3's close"). `manytalk serve --help` describes the clean stop.
- M4 slice 0, freeing actor records (roadmap D17; ADR-017 amendment "M4 slice 0, D17"; ADR-002,
  ADR-003, ADR-005, ADR-008 and ADR-015 notes): a terminated actor's record is reclaimed once
  nothing in the runtime refers to it any more — every accepted message holds it until its record
  has settled and its turn's process is gone, an endpoint naming the actor holds it too — and the
  actor table reuses its slot for a later actor under the next generation. `mt_core::ActorId` is a
  slot and a generation, packed like a child index into the references and controls, and
  `Domain::Actor` and turn contexts carry it whole, so a stale id names nobody: the reference of a
  reclaimed actor keeps its identity and name, answers `#terminated` and refuses every send
  before acceptance, and the actor that reuses the slot gains nothing of the reclaimed actor's
  regions. A slot whose generations are spent is retired. `RuntimeDiagnostics actorCounts` (new
  primitive `actorCounts`) answers `{ existing. reclaimed. capacity }`; `RuntimeDiagnostics
  actors` lists the actors that exist, in spawn order. Images (runtime layout version 4) carry the
  idle accepting actors at their ids and the actor table's slot marks, so a saved reference to a
  terminated or reclaimed actor restores terminated (`ActorTestRecorder retired` in the kernel
  image). Tests: `mt-ledger`, `mt-authority`, `mt-core` and executor tests, and
  `Kernel-Tests` `ActorReclamationTest` (5).
- M4 design round (2026-10-18): ADR-018 (Proposed) fixes the runtime interfaces of structured
  execution — borrow and allocation requests as plan values, the grant table and lease records,
  compound acceptance and allocation-free return, fresh storage with bounded redelegation, quotas
  and temporary footprints, `TaskScope` with its scope boundary, parallel and transfer collections
  and reductions as compact operations with lazy invocations and scheduler drivers, one aggregate
  (K = 16) and arbitration, cheaper children, the `#actorClosed` checkpoint and occurrence-qualified
  roles, a region and lease inspector, the stage-4 gate and the work streams of M4. Revised the
  same day after an independent review: an owner that ends in a fatal error settles its structured
  children first, exhaustion under a lease is a catchable `ResourceExhausted`, primitive fills
  under a lease are validated, results are judged by lease ancestry, the regions of forgotten
  processes and reclaimed actors are retired without changing a verdict (WS-A5's finding), and
  slice M4.0 also lands the shared boundary signatures, the tables' map storage and 48-bit pids
  (runtime layout version 5). A second revision states the 32-bit tag space as the long-run limit
  of an image (exhaustion is `ResourceExhausted`; reissuing retired tags is an owner's question,
  by default in M7), moves the minimal failure record's origin out of its packed form so that
  48-bit pids fit, validates results written into fresh result collections for their
  destination, allocates a transfer collection's result in the invoker's home region, and frees a
  fatal owner's scope records.
- M4 slice M4.0, the vocabulary of structured execution (ADR-018 A, N; "Implementation notes
  (M4.0)"; amendments in ADR-001, -002, -003, -005, -006, -008, -010, -011, -013, -015 and
  -017): logical process ids are 48 bits (`mt_core::Pid(u64)`, never wrapping: a spent space is a
  resource failure at admission); `LeaseIdx` and `ScopeIdx`; runtime layout version 5 with the
  well-known classes 60–73, the layouts of task scopes, scoped results, child authorities, leases,
  requests and structured failures, an `ORIGIN` slot beside every outcome slot that can hold a
  packed minimal failure — whose packed form keeps category, reason and flags in 24 bits — and a
  footprint descriptor's `LEASE` slot; nine `FaultOperation`s of structured execution;
  `WaitReason::Scope`, `Process.invocation`, sticky cancellation words, the scope boundary marker
  and the structured native frames; the ledger's lease and scope records with the inline
  aggregate (types only), `--ledger-leases` (16384) and `--ledger-aggregates` (4096), and `Plan`
  widened to bulk counts; the authority tables hold regions, subdivisions and footprints by id
  in maps, with retired tags, one kind bit per retired tag, one validity bit per freed footprint
  and the tag budget's counters; `Recipient::Owner`, `validate_result` and `validate_structured`
  with interim verdicts; a fallible allocation path (`Interpreter::alloc_tag`) dispatching to a
  `home_tag` hook and a lease branch; `Interpreter::return_all`, which settlement calls, as a stub;
  the 19 primitive rows of ADR-018 J registered failing into their method bodies
  (`mt_facilities::structured`); `Kernel-Structured` (`TaskScope`, `ScopedResult`,
  `ChildAuthority`, `StructuredFailure` and its three subclasses, `NoResult`, `ScopeStateError`,
  the parallel operations of `Collection` and `ValueSequence`) and in `Kernel-Ownership`
  `BorrowRequest`, `AllocationRequest`, `BorrowLease`, `AllocationLease` and
  `AllocationDelegationDepthExceeded`, as skeletons; `tools/stage_plan.py` `STAGES[4]` with an
  empty `conformance/stage4-plan.toml`. No structured operation runs yet; the suite's counts are
  unchanged.
- M4 WS-A6 slice A6.1, the grant table (ADR-018 B.2–B.4, B.6; "Implementation notes (WS-A6)"):
  the ledger's lease slab, whose reservation pre-assigns the lease indices so that the authority
  tables install the grants under them before the records are filled, with each holder's chain
  (by pid) and the lease tree, a return that waits for sub-leases and frees the record without
  allocating, and a reusable sequential-lending record (`Ledger::accept_lease`,
  `begin_lease_return`, `finish_lease_return`, `regrant_lease`); the grant table in
  `mt_authority::grants` (`Coverage`, `Grant`, `GrantRequest`, `validate_grants`,
  `reserve_grants`, `install_grants`, `remove_grant`) and the barrier's slow path with grants
  (`AuthorityTables::verdict`): an owner suspended by an exclusive grant to another holder or, for
  writes, by any read-only grant, a holder admitted by a lease of its context unless a sub-lease
  it issued covers the storage, the shared domain as before; every write under a lease is
  validated against the target's domain and never cached, and primitives resolve whole objects
  with `resolve_object` (`Resolution::ValidateStores`); `AuthorityContext.leases`; whole-region
  footprints (`FootprintKind::WholeRegion`); `unregister:` of a lent registration is
  `BorrowConflict` and a region a grant names does not retire; the interpreter's acceptance and
  return API for WS-F3 (`validate_borrows`, `reserve_borrows`, `install_borrows`,
  `accept_borrows`, `establish` answering a `GrantSet`, `return_lease`) and the filled
  `Interpreter::return_all`, which settlement already calls. No corpus operation grants yet.
- M4 WS-A6 slice A6.2, ranges and structural refusals (ADR-018 B.4 steps 4–5, C.8): range
  grants indexed by their target's identity hash and confirmed by identity, which take their
  object's subdivision off the cached path; `AuthorityTables::verdict_at` decides such an
  access per object and slot (`SlotProbe`, `Verdict::RangeChecked`), so a bulk access is
  admitted only when its whole interval is; `resolve_object` resolves a primitive's bulk access
  for the whole object, and every primitive that resolved a tag before a bulk access now resolves
  the object (`shallowCopy`, `complete`, the `StringBuilder` primitives, host arguments, graph
  reads, the unhandled-error report, the signal of an exception, the failure encoder and the
  export projection); while a live grant covers some of an object's storage, `basicResize:`,
  `complete`, `registerRangeOf:from:length:`, `registerDisjointRanges:`,
  `registerSubregionContaining:`, `unregister:` and `TransferUnit define:` answer
  `BorrowConflict` before any effect (§4.13.4); `validate_result` admits storage the invoker's
  borrow leases cover and `validate_structured` storage in the plan's footprints;
  `Interpreter::footprint_coverage` resolves a footprint descriptor for a plan.
- M4 WS-A6 slice A6.3, shared-storage borrows (ADR-018 B.5): `SharedStorageControl >>
  footprint` (the manager's `#sharedStorage` descriptor, its target a read-only reference) and
  `RegionControl >> wholeRegionFootprint` (the owner's `#region` descriptor), with
  `FootprintDescriptor >> isWholeRegion` and `isSharedStorage`; a grant over shared storage is
  accepted inside a world stop, which marks the storage (`readonly_count`, or
  `EXCLUSIVE_ACTIVE` and `Granted` orecs), and its return restores the marks without a stop,
  every cell above every earlier version; `SharedReference >> at:` and `at:put:` signal
  `OwnershipError` while a grant suspends them — every write under a read-only grant, every
  access but its holder's under an exclusive one — and the holder writes in place;
  `Kernel-Tests` `BorrowTest`.
- M4 WS-A6 slice A6.4, plans with requests (ADR-018 B.1, B.6–B.8, J, K): plans resolved for
  their operation by B.7's table (`Interpreter::resolve_borrows`, `BorrowAssignment`,
  `BorrowPlan`, `BorrowRefusal`) and validated whole, so a disjoint plan's overlapping
  footprints are `InvalidFootprint` before any child; sequential lending through one reused
  record (`admit_sequential`, `grant_sequential`, `end_sequential`); `BorrowLease` handles
  (`new_borrow_lease`) with `return` — a masked wait while a lease lent on from it lives — and
  `isReturned`/`footprint`; `OwnedRegion >> grants`, `RuntimeDiagnostics leases` and five more
  `ledgerCounts` elements; `CapturePlan`'s `requestKey` (plans holding equal requests are
  equal), `BorrowRequest`'s derived `key`, `CapturePlanBuilder`'s borrow and allocation
  messages and `CapturePlan >> asStructuredPlanFor:`.
- M4 WS-A6 slice A6.5 (ADR-018 B.1, B.9; ADR-015 H3): an executor test of H3 under the
  parallel executor — eight subregions lent in one acceptance to eight holders in a pool of four
  workers, rewritten word by word and read back by the owner, also under collector stress; a
  borrowing entry naming a lexical cell is `InvalidCapture` (`asStructuredPlanFor:`,
  `BorrowRefusal::InvalidCapture`); `BorrowRequest >> asCapturePlan`; the implementation notes
  of ADR-002 and ADR-015 for grants and borrows; the diagnostics primitives take one lock at a
  time.
- M4 WS-A8 slice A8.1, allocation leases and fresh storage (ADR-018 C.1–C.3; "Implementation
  notes (WS-A8)"): an accepted allocation lease is a fresh subdivision of its destination region
  with a record and a grant in the authority tables (`mt_authority::fresh`:
  `AllocationGrantRequest`, `validate_allocations`, `reserve_allocations` with a tag credit per
  lease, `install_allocations`, allocation-free); the barrier's slow path admits the lease's holder
  alone to its fresh storage — the destination's owner, siblings and every other alias excluded —
  and validates its writes for the destination's domain; a returned lease consolidates by ending.
  The interpreter's plan acceptance (`install_plan`, borrows and leases all or none;
  `accept_allocations`; `allocation_lease_handle`) for WS-F3's round 2;
  `AllocationDomain select: aLease during:` (`allocationDomainSelect`) for the lease's holder.
  The objects the runtime creates for the execution — closures, runtime-raised exceptions and
  every exception created under a lease, `doesNotUnderstand:` messages, capture templates,
  regions' capability objects, registration results, transfer descriptors, values completed at
  once — are allocated in the home region under any selection (`Interpreter::runtime_tag`);
  primitives filling storage they allocate under a lease validate each stored reference
  (`shallowCopy`, array copies, `methodPragmas`), a refusal signalled as `BoundaryViolation`; a
  lease's holder completes a value it constructed in its fresh storage. `AllocationLeaseTest`.
- M4 WS-A8 slice A8.2, redelegation and consolidation (ADR-018 C.1, C.4–C.5, B.6): a
  `fromLease:` request is accepted from its source's holder only, at most at the source's depth
  less one (`AllocationDelegationDepthExceeded` before acceptance), its fresh subdivision under the
  source's and its record in the source's lease tree; a returned descendant's storage
  consolidates into its issuer's lease, the outermost lease's into the destination and its
  owner, and `validate_result` admits a descendant's nodes for the builder at any depth.
  `AllocationLease >> return` (the holder only; `BorrowConflict` while selected; waiting for the
  leases issued beneath it with cancellation masked until the return ends), `isReturned`,
  `destination` and `remainingRedelegationDepth` work.
- M4 WS-A8 slice A8.3, quotas and exhaustion as an exception (ADR-018 C.6): `withQuota:` bounds
  the words a whole lease tree allocates, one counter in the root lease that every descendant
  charges (`Ledger::charge_quota`, `Selection.quota`); an allocation under a lease that the quota
  cannot cover — charging nothing — or that the heap refuses (`AllocFault::HeapExhausted`)
  signals `ResourceExhausted` in the allocating process at the send, never a fatal error; a lease
  holder keeps one `ResourceExhausted` reserved in its home region (`Process.reserved_exhaustion`)
  for the heap's refusal, replenished after use. `Interpreter::resolve_allocation_request` reads a
  corpus `AllocationRequest` for WS-F3.6.
- M4 WS-A8 slice A8.4, temporary footprints (ADR-018 C.7; §4.23): `AllocationLease >>
  temporaryDisjointRangesOf:specifications:` and `temporarySlotsOf:indices:` (1-based named
  slots, `NAMED_SLOTS` in a range's slot numbers) establish temporary footprints over an object of
  the lease's current fresh storage, all or none, as read-only descriptors (`isTemporary`,
  `isSlot`) that the lease's holder lends through the ordinary borrow plans — the builder
  suspended on the lent slots through every alias —, that `release` invalidates while unused and
  that the lease's end invalidates and frees, never migrating to an ancestor; `ledgerCounts`
  counts them. Row 5's probe `(DuringNestedLeaseReturn, Admission, LeaseReturn)` at each step of
  a nested return, and its Rust companion `mt-conformance::lease_rows::
  nested_return_allocates_nothing`; `AllocationRequest >> asCapturePlan`; plans refuse duplicate
  lease names.
- Occurrence-qualified schedule-script bindings (WS-D4, M4; ADR-018 I, D17):
  `ScheduleScript >> checkpoint:for:occurrence:` binds the *n*-th arrival of a role at a
  checkpoint — of any process with a `nil` role — and lets the role's other arrivals pass
  unconstrained, so a script can hold the third turn of an actor (every turn runs under the
  actor's name) or the second callback of a collection without relabelling a process.
  `mt_sched::schedule` counts the arrivals per name (`Checkpoint::occurrence`,
  `ScheduleScript::checkpoint_for_occurrence`, `ScheduleProgress::count_arrival`), the scheduler
  constrains only the bound one and does not count a holder's re-arrival, and `scheduleInstall`
  reads an optional fourth element of each checkpoint entry; a non-positive occurrence is
  `InvalidArgument` at declaration. `Kernel-Tests` `SchedulerTest` gains four tests and
  `mt-sched` two.
- The runtime-internal checkpoint `#actorClosed` (WS-D4, M4; ADR-018 I, D17): `ActorControl >>
  close` arrives at it right after `Closing` is linearized, the queue drained and the waiting
  senders woken, before it answers, so a script orders a send after the transition by ordering it
  after `#actorClosed`. A hold there re-executes `close`, which finds the actor closing and
  answers the control; a closing turn's arrival is recorded even when its own cancellation is
  delivered at the hold. C-6-009's script (`ActorMailboxTest >>
  testClosingWhileSendersAwaitCapacity`) releases the woken sender there instead of at a
  checkpoint of its own; the stage-3 plan lists it and `tools/stage_plan.py` admits it for stage
  3. `Kernel-Tests` `ActorTest` gains two tests.
- The stage-4 conformance plan and the row skeletons (WS-D4, M4; ADR-018 M):
  `conformance/stage4-plan.toml` plans the 75 stage-4 rows — forms, packages, primary streams,
  scripted orders with their runtime checkpoints, injections, assertion sketches and the stance on
  each ambiguous row — and `tools/stage_plan.py --stage 4 --check` passes (a tool test pins ADR-018
  M.1's counts). The new packages `Conformance-Borrowing` (9 tests), `Conformance-Allocation` (38)
  and `Conformance-Structured` (23), with `Conformance-Exhaustion`'s
  `ConformanceStructuredExhaustionTest` (10) and two tests in `Conformance-Closures`, cover the 62
  rows of the conformance packages, one method per scripted order; each test is written as the
  specification demands and skips with `needs <slices> (ADR-018 N)` until the streams it names
  land. F-34.3-146 gains its borrowed leg and F-34.3-033 its in-image retained-alias leg (M.2),
  skipped likewise. `conformance_sync.py --sync` links them, so the 62 rows are `planned` and no
  row turns `passing`; the 13 example and pattern rows are planned for WS-C5.
  `docs/conformance.md` gains "Stage 4 plan" (the rows, the ambiguous ones, the structured harness,
  the gate). The suite grows to 767 tests, 674 passing and 93 skipped.
- M4 WS-A7 slice A7.1, cheaper children (ADR-018 G.2–G.3; "Implementation notes (WS-A7, slice
  A7.1)"): every `Process` object is runtime-protected; a child's region is created at its first
  allocation in its default domain (`Interpreter::home_tag`) from the tag credit its admission
  secured (`Process::tag_credit`, handed back in settlement by a child that never allocates), so
  children that only compute take no authority-tables write lock; `OwnedRegion create`, a subregion's
  registration, `childCreate`, `actorSpawn` (its home region's tag reserved with its record) and
  a host's process refuse a spent tag budget before any effect; the regions of forgotten processes
  and reclaimed actors retire in batches (`mt_interp::retirement`: the scheduler records the pids
  it forgets, the ledger counts reclaims, one pass over the live regions per batch), each tag
  keeping its kind bit and each freed footprint its validity, so no verdict or descriptor answer
  changes and a soak or a server keeps only its live regions; `unregister:` frees the
  registration's record. Tests in `mt-authority`, `mt-facilities` and
  `ConcurrencyFacilitiesTest` (3).
- M4 WS-A7 slice A7.2, drivers (ADR-018 G.1; "Implementation notes (WS-A7, slice A7.2)"): a
  collection's or reduction's invocations are started by drivers — scheduler entries of kind
  `SlotKind::Driver(scope)` without a process, with ids beyond the pid space, so no reflection
  lists them — as many as the pool has workers at admission and one more at a readiness when none
  is live (`Scheduler::request_drivers`, behind WS-F3's `Interpreter::materialise_ready`); a driver
  step (`Executor::run_driver`) claims up to 16 ready positions (one in reference mode, so a seed
  decides every interleaving), materialises them at once and requeues itself behind them, and
  retires when nothing is ready unless a position became ready meanwhile; an owner joining its
  operation helps one of its drivers (`helper_hint` for `WaitReason::Scope`). Tests in `mt-sched`
  (2) and `mt-facilities` (3).
- M4 WS-A7 slice A7.3, G.5's exit measurement and the per-invocation path (ADR-018 G.4–G.5;
  "Implementation notes (WS-A7, slice A7.3)", Evidence "G.5, the exit measurement"): 10 µs
  callbacks of `(1 to: 100000) parallelCollect:` reach 10.3× on 15 workers (2.9× before) and an
  invocation costs 0.54 µs on one parallel worker (1.96 µs before), so G.5's criterion is met.
  Each worker caches the operations it serves (`OperationView`, read once under the scope slab's
  lock; `mt_interp::invocations`), a collection's successful invocation settles without that lock
  (`MemberStates`, `Ledger::settle_succeeded`), an invocation spends its operation's tag credit
  only when it allocates, a settled invocation's native process is re-armed for the next one
  (`Process::rearm`), a driver runs the positions it claims on its own worker under the parallel
  executor (`Executor::run_claimed`, `Scheduler::install_running`; the rest of its claim is spawned
  on its worker the moment one waits), the admission enumerates an `Interval` of small integers
  itself instead of the method body's `asArray`, and the scheduler's per-invocation shared state is
  kept per worker (slot re-use, local spawns, a forgotten count published in steps, one retirement
  batch at a time, unscripted checkpoint passes without the process's name and frame, padded
  counters); a settling holder returns its leases by its own pid and the lease table answers a pid
  that holds none without its lock. Tests in `mt-ledger`, `mt-process`, `mt-sched`, `mt-interp`'s
  executor tests (3, parallel executor) and `ParallelCollectionTest` (+3).
- M4 WS-A7 slice A7.4, the regions a soak kept (ADR-018 G.3 as amended; "Implementation notes
  (WS-A7, slice A7.4)"): a forgotten process's or reclaimed actor's sealed regions — units it never
  dissolved or claimed and never unsealed, which only it could unseal — retire with its other
  regions, and every managed discard with any batch; a retired tag keeps its region's kind
  (process, actor or discard, `RetiredKind::Discarded`) and whether it was sealed, a retired region
  id whether it was sealed (`AuthorityTables::region_is_sealed`), so the boundary engine, the
  barrier, `isSealed` and every descriptor answer as before. A worker asking the forgotten count
  publishes its own pids first (`Scheduler::forgotten_count`), so a due batch no longer waits
  for A7.3's 32-pid steps. 300 rounds of 20 units left sealed, 20 discards and 20 units claimed
  and left sealed keep at most 429 live regions (453 on 15 workers) where they reached 19 774;
  the whole suite over 100 parallel seeds ends with 5 live regions instead of 8 010. Tests in
  `mt-authority`, `mt-facilities`, `mt-sched` and `ConcurrencyFacilitiesTest` (+1).
- M4 WS-F3.1–F3.2, task scopes (ADR-018 E, D.3, D.5–D.6, J; "Implementation notes (WS-F3)"):
  `TaskScope run:` admits a scope record with its inline aggregate (`--ledger-aggregates`), the
  owner's dynamic-binding snapshot and a preallocated minimal `ScopeFailure`, and runs its block
  above the scope's exit frame; `fork:` and `forkAll:` (all or none) admit structured children —
  the owner only, an open scope, the captures judged for the structured recipient, a child record,
  a tag credit and a `ScopedResult` each, `#scopeForkBeforeAcceptance` and `#scopeForkAccepted` —
  that poll the scope's sticky cancellation word, run in the owner's band and pool and start from
  the inheritable bindings of the snapshot; `join` closes the scope and waits masked in a
  `StructuredJoin` frame, accepting the owner's cancellation as C without abandoning the wait
  (`#scopeJoinParked`), then delivers the recorded outcome by §8.9 — the scope, a fresh
  `ScopeFailure` over the identical failures Array (K = 16 retained by position, the rest counted,
  operation-level failures apart, the incorporated cancellation), or outcome-mediated
  cancellation; repeated joins re-observe it. The exit protocol of §10.8: the unwinder stops at
  the scope's boundary, handler search for an `Error` does not cross it (the children are
  cancelled and settled and a `ScopeFailure` whose cause is the error is signalled from below the
  boundary, with only the child failures no join delivered), a caught join failure is not
  signalled again, a valid return completes after settlement. `ScopedResult >> value` and
  `outcome` (owner only; `ScopeStateError` before settlement, `NoResult` for a failed or cancelled
  fork); `TaskScope >> state`; `ChildAuthority` for a fork block that takes one (empty until
  WS-F3.6); `RuntimeDiagnostics scopes`. A child's failure or cancellation, the owner's accepted
  cancellation and a body failure cancel the unfinished children. Rows 1, 2 and 7 of §27.6.10
  (`ScopeRun`, `ScopeFork`, `AggregateBuild`). D.6: a process that ends in a fatal error cancels
  and settles the structured operations it owns before it settles, freeing their records.
  `childCreate` now starts an independent child from its creator's inheritable bindings (E.9) and
  secures a tag credit (D.2). The ledger's scope slab (`Ledger::accept_scope`, `accept_fork`,
  `settle_member`, `cancel_scope`, `claim_positions` over a `Topology` of operands and readiness)
  and `Scheduler::next_pids`. `TaskScopeTest` (28 tests, 3 of them under the fault-injection
  build).
- M4 WS-F3.3, parallel collections (ADR-018 F.1–F.4, F.3, G.1's interim): `parallelCollect:` and
  `parallelDo:` (and their `under:` forms with snapshot plans) over any collection — snapshot in
  its `do:` order into a runtime-protected input Array — admit every position at once
  (`FaultOperation::CollectionAdmit`, `#collectionBeforeAdmission`): the common capture template
  judged once with a private environment per callback, each input judged for its invocation, the
  binding snapshot, the result Array in the invoker's allocation domain, a pid block
  (`Scheduler::next_pids`) and the tag credits; each invocation is a compact position whose
  process materialises when it is claimed (`Ledger::claim_positions`,
  `Interpreter::materialise_invocation`, the interface of WS-A7's drivers; until they land, every
  ready position is materialised at admission) and enters at `SafeCallable >> privateCallback:`
  (`#callbackStarted`); a result is judged for the invoker and written into its slot at
  settlement. The join delivers the results in input order, the receiver, a `CollectionFailure`
  by input position (operation-level failures apart: an invocation that cannot start, row 2), or
  cancellation without a partial result; empty input answers after the operation's cancellation
  point. `ParallelCollectionTest` (18 tests, 2 of them under the fault-injection build).
- M4 WS-F3.4, reductions (ADR-018 F.6; §12): `parallelFold:initial:`, `parallelReduceFixed:initial:`
  and `parallelReduce:initial:` (the fixed tree in M4) admit their combining nodes like a
  collection — a fold's invocation i + 1 ready once i succeeded, a fixed tree's node once both
  operands are there (pairs left to right, an unpaired last element promoted, nodes in
  left-to-right postorder) —, materialise each node as it becomes ready on the worker whose
  settlement made it so, judge intermediates for the node that consumes them and the root for the
  invoker, make the dependents of a failed or cancelled node unrunnable with nothing substituted,
  and deliver the final accumulator or root, a `ReductionFailure` in fold position or postorder,
  or cancellation; empty input answers `initial`. `ReductionTest` (9 tests).
- M4 WS-F3.5, transfer collections (ADR-018 F.5; §11.9): `parallelCollectTransfer:` gives each
  position a private endpoint received by the invoking domain; each callback publishes its
  `TransferResult` into escrow at its settlement, and once every callback succeeded the join
  performs the handoff — the result collection allocated in the invoker's home region, then in one
  world stop every unit claimed into the invoking domain and every root installed in input order,
  all or none (`#collectionHandoffBeforeAcceptance`, `#collectionHandoffAccepted`). A failure, a
  cancellation or a handoff that cannot be prepared (row 4 of §27.6.10: the operation-level failure
  `#resultAssemblyExhaustion`) abandons every endpoint and discards every escrowed unit before the
  outcome is delivered; a fatal owner's transfer collection is disposed of the same way. Five
  more `ParallelCollectionTest` tests (one under the fault-injection build).
- M4 WS-F3, WS-D4's questions answered (ADR-018 "Implementation notes (WS-F3)"): a
  `StructuredFailure` names its retained failures by 1-based position (the n-th fork, input n,
  the fold step of input n, the n-th node in postorder), presents a minimal record — a child
  failure that could not be described, an operation-level failure — as a `#minimal`
  `FailureDescription` answering `reason` and `origin`, and row 7's preallocated stand-in carries
  an incorporated cancellation in `cancellation`. A scope's exit is a cancellation point, empty or
  not; a request held at a transfer collection's handoff is accepted by the join when released.
  25 of WS-D4's skeleton tests run (`Conformance-Structured`, `-Exhaustion`, `-Closures`), five
  of them with a change of the test: a skip before the scope opens, a start flag, one writer per
  log. The suite: 827 tests, 749 passing and 78 skipped.
- M4 WS-F3 after merging main's 12b2e57 (WS-A6, WS-A7; ADR-018 "Implementation notes
  (WS-F3)"): `RuntimeDiagnostics ledgerCounts`' `scopes` (element 13) counts the live task
  scopes, collections and reductions; an invocation's pid as a lease holder comes from its scope
  record (`Ledger::invocation_pid`); reductions and transfer collections start on WS-A7's
  drivers; C-6-013, C-6-014 and X-27.6.10-04 run in the fault-injection build. WS-F3 adopts
  WS-A6's proposal for the mandatory return's checkpoints — once per settling holder, under its
  name —, built with F3.6, when structured children first hold leases. The suite: 839 tests, 761
  passing and 78 skipped.
- M4 WS-E5, the region and lease inspector (ADR-018 K; ADR-008 notes "M4, the region and lease
  inspector"): two tool operations — `lifecycle.regions`, the ordinary authority state of the
  `OwnedRegion`s the session keeps (every region an `eval.evaluate` answers, at most 16): id,
  sealing, registrations with their bounds and validity, and the ordinary grants lent from them
  (`OwnedRegion >> grants`, §4.16.7's second treatment); and `diag.grants { limit }`, labelled
  diagnostics over `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts` — every live lease by
  kind, grant class, state, coverage and lease-tree depth with its holder's pid and process name,
  every live task scope, collection and reduction by kind and state with its owner and unsettled
  members, the lease, aggregate and temporary-footprint counts and capacities; counts and pids,
  never contents, bounded like `diag.actors`. Records are read generically: elements a later
  runtime appends arrive as `field<n>`, unknown values as their class name only. The page gains
  a fifth main-menu item, **Regions**, with `<mt-regions>` (`web/mt-regions.js`): the two parts
  under their badges, unknown fields as columns of their own, so WS-A8's allocation leases need no
  change of the page. `tools/browser_check.py --regions` checks the lifecycle part, the generic
  rendering (synthetic answers through the component's own refresh) and, from a second tab, a
  lease a scope's child holds and returns — reported unavailable (`regions.complete` false) until
  WS-F3.6 brings plans with borrow requests, a plain scope's child watched instead; every mode
  now waits for the tool elements to be defined after connecting. `ToolSessionTest` (5 tests),
  `HttpServerTest` (the ninth asset path) and `crates/manytalk/tests/serve.rs` (one test). The
  suite: 844 tests, 766 passing and 78 skipped under each executor.
- M4 WS-F3.6, plans of structured operations (ADR-018 B.3, B.5, B.7, C.1, D.4, E.1, F.4, F.5, H, J;
  "Implementation notes (WS-F3, round 2)"): `fork:under:`, `forkAll:under:` and the parallel
  collections and reductions accept borrow and allocation requests — resolved before any effect,
  installed with the children or the admission all or none (row 1), handed to each structured child
  as the `BorrowLease`s and named `AllocationLease`s of its `ChildAuthority`, returned at its
  settlement. `exclusiveEach:` lends footprint i to block or position i; a read-only footprint lent
  to a whole collection is one grant held by the operation's pid block, so a collection wider than
  the ledger's lease capacity borrows; `sequential:` grants each invocation in input order once its
  predecessor settled (`#leaseGranted`, the new `callbackLeaseGranted` primitive). A borrow of
  shared storage marks the storage, so every other writer is suspended; a sealed destination is
  `RegionSealed`. Under a selected allocation lease a collection's results are also judged for the
  lease's destination (F.4), and the requests and the operations' plans are made in the home region,
  so a builder redelegates while it allocates (§4.22.11). Turns run structured work (H). The
  mandatory return arrives at `#leaseReturnBeforeAcceptance` and passes `#leaseReturned`
  (`Scheduler::pass`, a checkpoint that never holds) before the holder's outcome is visible.
  `StructuredPlanTest` (9 tests, two of them row 2 for plans under the fault-injection build),
  `StructuredTurnTest` (5), unit tests of the pass, block grants, chained positions and a 64-wide
  collection under `--ledger-leases 8`; 55 of WS-D4's skeletons now run (one stays skipped for an
  owner decision), five with a test change. The suite: 866 tests, 838 passing and 28 skipped under
  each executor (865 and 1 in the fault-injection build).
- M4 WS-D4 round 2, the stage-4 rows green (ADR-018 N; "Implementation notes (WS-D4, round 2)"):
  WS-F3's five changes of the skeletons reviewed and kept; F-34.3-022's `cleanupFailsDuringReturn`
  order closed a race of its own (reference seed 265 cancelled the owner before it joined: the
  script now binds `#scopeJoinParked`); X-27.6.10-05's Rust companion
  `mt-conformance::lease_rows::nested_return_allocates_nothing` linked beside its corpus test —
  `tools/stage_plan.py` admits an `mt-conformance::` test on a row that is not `rust-harness` when
  its plan entry declares it in `companions` (tool tests), and the companion records `seeds_run`
  in a soak; the stage-4 soak selection adds `StructuredPlanTest`. Over 100 seeds the stage-4
  gate passes 159 of 173 rows — WS-C5's 13 examples and patterns and F-34.3-137 (A8.5) remain —
  and its soak gate passes; the results are ingested: 61 stage-4 rows `passing`.
- M4 WS-C5, the stage-4 examples, the kernel's use of structured execution and the plan lint
  (ADR-018 F.7, M.1, N; "Implementation notes (WS-C5)"): the §33.6 examples 1–3, 8, 12–14, 23 and
  27–29 and the corpus patterns R-4.22.12.5-01 (`TreeBuilder`, §4.22.11, §4.22.12.5) and
  R-4.23.9-01 (§4.23.9's partitioned initialization) as `Examples-ProgrammingModel` classes —
  a child-private node refused by a borrowed slot, graph growth under an allocation lease, a failed
  child keeping its insertion, a safe callable as a callback's data, recursive construction with
  bounded redelegation, depth exhaustion accepting nothing, partial progress of a failed builder,
  temporary footprints lent to callbacks with an out-of-range write refused, the known-depth and
  parallelism-budget policies, the local fallback with five observable differences, and the
  minimal failure delivered under quota and reporting exhaustion — with narratives in
  `docs/programming-model/`; `Array >> asReadOnlyCopy` (the primitive `arrayAsReadOnlyCopy`: a
  tag-1 copy that crosses boundaries with its elements validated); `SequenceableCollection >>
  parallelSort:` and `parallelSort` (read-only slices sorted in `parallelCollect:` callbacks under
  the sort block as a safe callable, a stable merge in the invoker); `SafeCallable >>
  asSafeCallable`; `BorrowRequest >> ,` and `AllocationRequest >> ,` (ADR-013 §2's plan as
  written); `manytalk lint`'s `plan-selector` for the specification's M4 forms
  (`fork:borrowing:`, `fork:snapshotting:borrowing:allocating:`,
  `parallelCollect:allocatingFrom:named:`, `parallelDo:snapshotting:borrowingDisjoint:` and their
  kin), rewritten by `--fix` into one `under:` plan (compatibility row 31);
  `docs/getting-started.md` "Structured concurrency". Tests: the 14 example tests, `ParallelSortTest`
  (6), `TestRunnerTest` (+2) with `TestRunnerScopeFixture`, `CapturePlanTest` (+1), the lint's unit
  and CLI tests, a boundary unit test. The suite: 892 tests, 864 passing and 28 skipped under each
  executor (example 29 the new skip without `--features fault-injection`), all 892 passing in the
  fault-injection build.
- **Milestone M4 complete (2026-10-19)**: spec stage 4 under both executors — grants and borrows
  with retained aliases suspended, allocation leases with bounded redelegation and temporary
  footprints, compound acceptance over the full admission ledger, task scopes, parallel
  collections, reductions and transfer collections under one `under:` plan, bounded aggregates and
  the fault-injection rows, structured work in actor turns, cheaper children (10 µs callbacks of
  one `parallelCollect:` 10.2× on 15 workers), the region and lease inspector, and the §33.6
  examples and corpus patterns of stage 4; every stage-1 to stage-4 conformance row passing in
  reference mode and over a 1000-seed parallel soak (ADR-018, "Verification at M4's close").
- Tests for the four rows of stages 1–4 that the specification's revision of 2026-10-19 added:
  `ValueEqualityTest >> testEqualValuesOfOtherClassesAreNotSubstitutable` (F-34.3-189) and
  `testNumericRepresentationsAgree`, which already asserted NaN reflexivity and equal hashes for
  0.0 and −0.0 (F-34.3-190); `ConformanceScopeTest >>
  testACancelledFutureAndAResultBeforeTheJoinAreObservedAsSuch` (F-34.3-193) and
  `testClosingAnActorSettlesItsBorrowersAndAbandonsItsPendingTransfer` (F-34.3-197) with the
  fixture `ConformanceStructuredActor`. Each passes 1000 seeds under both executors and under
  `MANYTALK_GC_STRESS` 3 and 7; the stage-4 plan has 77 rows. The stage-4 gate passes with all
  177 rows of stages 1 to 4. `ParallelCollectionTest`'s check that no endpoint record is left
  now names the live records' states: its first soak after the revision met one record left by an
  earlier test at some seed, which no rerun reproduced (docs/conformance.md).
- **Default allocation leases, M4's follow-up slice A9 (2026-10-19; ADR-018 amendment A9,
  accepted as built; the Foundation revision of 2026-10-19)**: a structured child — a fork, a
  `forkAll:` child, a collection or reduction callback — allocates without an allocation plan as
  fresh storage of the allocation domain its invoker had selected when the operation was accepted
  (§4.3): an explicit region, a delegable explicit lease (the default lease is then its descendant
  and charges its quota), the invoker's own default lease, or its home region. Only the child
  reaches that storage while it runs; at its settlement the storage consolidates into the
  invoker's domain, so results and installed nodes reach the invoker without a transfer. Built
  without a ledger record or a grant: `SubdivisionKind::Default(Pid)` with a
  `DefaultLeaseRecord` created lazily from the child's tag credit, an ownership verdict for its
  holder, counts on the destination region and on an explicit parent lease (whose return waits
  for them), escape marking in the boundary engine and retirement of default storage that never
  escaped. `AllocationRequest private` asks for private allocation, `AllocationRequest >>
  nondelegable` restricts a lease; `AllocationDomain defaultLease`, `AllocationLease >>
  isDefault` and `isDelegable`; the primitive `allocationDomainDefaultLease`. Execution objects
  (closures, exceptions, messages, descriptors) follow the default domain, and two checks at use
  guard them: activating another process's block whose environment names a mutable cell, and
  `Context >> tempAt:`/`tempAt:put:` on another process's context, signal `OwnershipError`.
  Tests: `ConformanceDefaultAllocationTest` (F-34.3-203, F-34.3-204, F-34.3-207), new tests in
  `ConformanceAllocationLeaseTest` (F-34.3-202, F-34.3-205) and `ConformanceRedelegationTest`
  (F-34.3-206, F-34.3-208, F-34.3-209), `Example30DefaultAllocationGrowth` (E-33.6-30) with
  `docs/programming-model/30-default-allocation-growth.md`, Example 12 rewritten as §4.22.11's
  builder without a plan (R-4.22.11-02 with `TreeBuilder class >> build:` and
  `build:allocating:`), five unit tests of default leases in `mt-authority`, one in `mt-ledger`
  and one in `mt-core`. The suite: 903 tests, 875 passing and 28 skipped under each executor, all
  903 passing in the fault-injection build; the stage-4 plan has 86 rows, and the stage-4 gate
  passes with all 179 rows of stages 1 to 4 over the 1000-seed soak. G.5 is unchanged for
  compute-only callbacks; callbacks that allocate contend for the authority tables' lock (100 000
  allocating 10 µs callbacks on 15 workers: 163 ms, against 146 ms with a region per callback before
  the revision), after the default lease's end moved under the read lock and instantiation stopped
  looking up whether a live lease's fresh storage is sealed (ADR-018 A9.6; the rest goes to M7).
- **Scoped results observed per fork, slice A10 (2026-10-19; ADR-018 E.7 as amended, accepted
  as built; the Foundation revision of 2026-10-19)**: `ScopedResult >> state` and `isSettled`
  (primitive `scopedResultState`) tell without waiting whether a fork has settled. Tests:
  `ConformanceScopeTest` (F-34.3-210 to F-34.3-212: a result read before the join while a sibling
  runs, with a further fork over it; a result request as a cancellation point; a later sibling
  failure after an early read), `TaskScopeTest >> testAResultIsObservedOnceItsForkHasSettled`.
  The suite: 906 tests, 878 passing and 28 skipped under each executor, all 906 passing in the
  fault-injection build; the stage-4 gate passes with all 182 rows of stages 1 to 4 over the
  1000-seed soak.
- **The cancelled-producer condition, slice A11 (2026-10-19; ADR-011 amendment "observing a
  cancelled producer", accepted as built; the Foundation revision of 2026-10-19)**:
  `ProducerCancelled` (`Kernel-Concurrency`), an ordinary non-resumable `Error` carrying the
  producer's `CancellationDescription`, with a typed escape schema. Tests:
  `ConformanceConcurrencyTest` (F-34.3-213: `value`, `join`, `result`, `Task >> join` and a claim
  signal the condition, which a handler handles and which otherwise fails the observer and is seen
  as a failure by the observer's observer; F-34.3-214: an observer's own pending cancellation
  still arrives as cancellation), `TestRunnerTest >> testResultRecordsACancelledOutcomeAsAnError`.
  The suite: 909 tests, 881 passing and 28 skipped under each executor, all 909 passing in the
  fault-injection build; the stage-4 gate passes with all 184 rows of stages 1 to 4 over the
  1000-seed soak.
- `MANYTALK_LEDGER_WATCH`: `manytalk test` names the test after whose seed an endpoint record
  stays live (docs/development.md), for hunting the rare leaked endpoint record of the soaks.

### Changed

- Slice WS-A11.5 (2026-10-27): fresh subdivisions without the authority tables' global write lock
  (ADR-021 E.4 f, kept by its rule; ADR-018 A9.6, D.2, G.3; ADR-002's amendment). A structured
  child's first allocation under its default allocation lease takes its fresh subdivision's record
  from its worker's batch of reserved subdivision records — 64 tags reserved at a time under one
  write lock, the batch held by the worker's thread — instead of creating it under the lock: the
  record answers every lookup by tag as one of the tables' map does, moves into the map before
  anything would change it, and ends and retires in its slot under the read lock. G.5's program with
  callbacks that each allocate one small object now reaches **100.0 %** of compute-only callbacks'
  speed-up on 15 workers (9.74× against 9.75×; 70.2 % before; the operation 109 ms, 150 ms before),
  98.7 % on 8; D38's row and the two ratified checks hold (5.61×, 9.66×, 8.45×), and no `tx_costs`
  or `family_costs` row is slower beyond what the same row shows over environment sizes or on code
  the slice leaves alone: `AuthorityTables::subdivision` stays a call (inlined, it slowed the
  barrier's scan of range grants, `family_costs`' `parks` rows 1.3–1.8 %; as a call they run 2.4–5 %
  faster than before). The tag budget stays exact: `issued`, `retired` and `credits` answer as
  before, and `remaining` is fewer by the batches' unused tags, at most the workers times 64; an
  image save gives the unused tail at the top back. New: the batch's unit tests and
  `InspectorPrimitivesTest >> testTagBudgetIssuesOneTagPerAllocatingCallback` (1606 SUnit tests with
  slice WS-A11.3's, 1562 passing and 44 skipped, under each executor); `sched_costs`' `subdivisions`
  takes `--build NAME=MANYTALK,IMAGE`, repeated, parsed by the helper it shares with `strings`.
- Slice WS-A11.4 (2026-10-27): D38's one more lever, built, measured and not kept (ADR-021 D38, E.4
  d, D37 question 3; ADR-020 D.1, D.4, K.4 as amended). The runs of establishments — a holder of a
  family's acceptor's role recording up to *b* successes with each shared lock taken once for the
  run, as D38 names them, and a variant that publishes each position first — move neither G.5's 10
  µs bodies inside one transaction on 15 workers (base 187 ms; the runs 176 to 206 ms at bounds 2 to
  8 and 230 ms at 16; the variant 180 to 189 ms), so the runtime stays main's and D38's number is
  **6.04×** the inline loop: 8× is not reached, so by D38 the measured value is 0.1's check for the
  row — `tools/baseline_check.py`, the release gate's step 5, checks it at at least 5×, the margin
  the ratified checks keep — and the remaining levers go to M8. The ratified checks hold (10.45× and
  8.97×); the default window stays 16 (5.89× against 4.80× under 32). The profile found the bound
  moved: the holder catches up with the frontier's running candidate at the end of nearly every
  tenure, and an operation keeps about 11 live drivers for 15 workers while about 8 ready positions
  wait some 15 µs for one. A11.2's slower rows re-measured over six environment sizes: noise, the
  failure publication faster since, but `family_costs`' `parks` row at window 16 on one worker, 1.0
  % slower. Documents only in the end: the suite counts are main's (1597 SUnit tests, 1553 passing
  and 44 skipped, under each executor).
- Slice WS-A11.2 (2026-10-27), closed children toward M4 parity (ADR-021 E.4 d and D37 question 3;
  ADR-020 D.1, C.2, J.3, K.4 and Q.2 as amended; spec §20.2, §16.7, §12.5): under the parallel
  executor with no script installed a family member's hand-in takes the family's **acceptor's role**
  and establishes its own contribution and the complete successes after it in logical order, leaving
  to the owner — woken only then — failures, invalidations, exhaustions, dooms and whatever would
  touch the parent's record or a grant; the reference executor and scripted schedules keep the owner
  as the one establisher, their traces unchanged. A member whose hand-in found the role taken waits
  up to 30 µs for its establishment before it parks — when a member may establish its contribution,
  its pool's workers fill half the window and its body was short —, and an establishment wakes only
  a member that parked; a transactional operation's driver claims one position at a time; a family's
  slots are striped over up to 32 leaf locks, a member's mode decided from the frontier; the scope
  slab's, the chunk table's, the open labels' and the slots' locks try a few times before they block
  (`mt_core::sync::lock`; macOS's mutex convoyed under fifteen workers). E.4 (d)'s three
  bottlenecks: no clock read at an unscripted pass unless a trace is recorded, the verdict filter's
  cheap mix in place of SipHash, a member's first chunk of 32 words. A latent lost wake of WS-F4.2's
  pass of an unstarted frontier is fixed. G.5's 10 µs bodies inside one transaction reach 6.02× the
  inline loop on 15 workers (1.90× on main 5f857e2; the owner's target of 8× not reached), the two
  ratified checks 10.39× outside a transaction and 8.91× for 100 µs bodies inside one (10.42× and
  7.84× on 5f857e2). `family_model` checks the acceptor's role and the owner's sleep (three new
  seeded defects, the scenario stale-success; 179 193 347 states at the full bound). ADR-021's
  "Implementation notes of slice A11.2" hold the tables.
- Slice WS-C8.0 (2026-10-23), the two roots of `Object` (ADR-021 F.7 and Appendix A; Foundation
  §1): the 42 corpus classes that were direct subclasses of `Object` beside `ValueObject` and
  `IdentityObject` re-parented to the homes the owner accepted (D37) — 34 under `IdentityObject` by
  a header change (the web server's connections, sockets, handlers and builders, `ToolSession`, the
  three system services, the fixtures, and the class-side-only classes whose protocol is external
  effects or mutation of its arguments), 6 class-side-only pure helpers as abstract value classes
  under `ValueObject` (`Base64`, `Hex`, `WebText`, `ExampleCardGateway`, `ExampleFault` and the
  generated `WebAssets`, whose header `web/embed.py`'s template now writes), and 2 as value classes
  by a small refactor: `SessionToken` (`#fields : [ #text ]`, built by `withText:` over `basicNew`,
  `setText:` and `complete`, compared by content, `matches:` and the text-hiding `printOn:`
  unchanged) and `WebSocketFrame` (`#fields : [ #fin, #opcode, #payload, #maskingKey ]`, one
  factory `fin:opcode:payload:maskingKey:` that `readFrom:timeout:`, the constructors and
  `maskedWith:` go through; reference-free, so a frame crosses boundaries as data; no caller
  changed). `Object subclasses` answers exactly the two roots; row `R-1-01` with
  `Conformance-Execution.ObjectBranchesTest` (the first leg passing, the second — a run-time class
  definition under `Object` refused before effect — skipping until WS-A11.1, so the row stays
  `planned`); the rule stated in `CONTRIBUTING.md`, `docs/development.md`, `corpus/README.md` and
  as a dated note on ADR-009's Decision 3; the D27 boundary-capture warning of `manytalk lint` now
  applies to the moved identity classes — no finding on the corpus (the only boundary send on an
  instance side of a moved class, `HttpServer`'s connection task, passes bindings), the warning
  shown live on scratch probes; `SessionTokenTest` and `WebSocketFrameTest` gain one test of the
  value form each.
- ADR-021's sixteen questions decided by the owner on 2026-10-23 (roadmap decision D37), the record
  staying Proposed: the textarea editor; an error-report viewer, no debugger; a §34.4 target of M4
  parity for 10 µs bodies inside one transaction (at least 8× on 15 workers), which brings ADR-020
  Q.2's structural levers into 0.1; the form word inside the declaration string with `once` as the
  `WriteOnce` facility; the release profile by the rule; size L with three cuts (`diag.workers` and
  `lifecycle.actors` to a 0.1.x, `inspect.elements` paging, the `--cancel` leg); the repository
  private past 0.1; `0.1.0`, "ManyTalk 0.1"; `--sources-dir` and `--open` built; the tag budget's
  horizon published and the reissue in M8; `docs/history.md` added by the owner; new versions of
  classes with subclasses refused; the Rust path for doits; the fixpoint only; an unsigned archive;
  a run-time class's forms allocated by the declaration path into region 0; Appendix A's 42 homes
  accepted as tabled.
- ADR-020 is accepted as built, with the departures in its implementation notes and the amendments
  made at the merges, after the acceptance review of 2026-10-23 (roadmap decision D36). WS-A10.2's
  two open departures stay as built until a measurement or a row asks; F-34.3-194's broken reference
  ("§3.1 item 3") waits for the next revision of the Foundation; M6's stream worktrees are removed.
- Slice WS-F4.2 (2026-10-22): the default speculation window is 16, so members inside a
  transaction run ahead of their turn; tests that asserted serial readiness read the window
  (`FamilyDiagnosticsTest`, the family leg of `ToolSessionTest`, `TransactionalCollectionTest`'s
  serial order, reduction order and counterexample order, E.5's waits). `Collection`'s,
  `Transaction`'s and `RuntimeDiagnostics`' class comments, the parallel protocol's method
  comments and getting-started say that later members run ahead.
- `leaseReturn` and `leaseTemporaryFootprints` are transactional inside an attempt, each with an
  attempt function that refuses an ordinary lease (slice WS-A10.2; ADR-020 H.5, H.7, O), so no
  row of the effect registry is staged any more; `RuntimeDiagnostics leases` records gain a
  seventh field, the transaction of a transaction-local lease (`nil` for an ordinary one, I.8).
  The stage-6 checkpoint vocabulary gains `awaitBeforeAccess` (ADR-020 R.5), the arrival a queued
  shared-storage access passes before it performs.
- Inside a transaction, a parallel collection or reduction is no longer refused (slice WS-F4.1,
  ADR-020 H.1): `TransactionTest >> testEffectsWithoutATransactionalVariantAreRefused` now expects
  its results. `parallelCollectTransfer:`, its empty input included, and the task scopes stay
  refused, with messages naming §11.9.6 and §10.6 (H.7).
- `ConformanceMixedVersionProbe`'s writer moves its pair at most 16 times a round (slice WS-F4.1).
  Unbounded, it starved the rounds it raced, so F-34.3-059's Rust companion never ended (ADR-019
  B.9 promises no progress under indefinite contention).
- ADR-019 is accepted as built, with the departures in its implementation notes and the
  amendments made at the merges, after the acceptance review of 2026-10-21 (roadmap decision
  D34). The commit clock stays one `GVC` ticked by writing commits. Thin LTO stays out of the
  release profile: M7's §34.4 baseline first tries `#[inline]` on the heap accessors that shared
  reads cross crates for. The reference executor's clear of a moot wake from the blocking-service
  pool goes to fix slice WS-K5, and WS-D5's five open ambiguities to M6 and M7.
- The twelve transaction-local-grant rows that need closed children — F-34.3-080 to F-34.3-089,
  F-34.3-091 and R-34.3-01 — move from stage 5 to stage 6 (the owner's decision on ADR-019's open
  question 1, 2026-10-20): a transaction-local grant arises only through the callbacks of a parallel
  collection or reduction inside a transaction, which are closed child transactions (§4.16.5,
  §20.1). Stage 5 keeps 37 rows, stage 6 has 50 live rows; M5 still builds the coordination
  mechanism and tests it in the Rust harness. The owner also decided ADR-019's questions 2 to 8 as
  recommended (roadmap D32): `Transaction atomic:`, one TM in both executors — so reference mode
  runs TL2 deterministically instead of the first plan's global mutex (`docs/conformance.md`) —,
  waiting on transaction-local grants, one ticking commit clock until measured, D19's transactional
  rules, one reserved failure per abort boundary, striped orecs subject to a measurement, and
  `afterCommit:`; question 9 through a revision of the Foundation's §18.1 (Specification, roadmap
  D33).
- The admission ledger's slabs keep a live bitmap (slice A15, 2026-10-20; Foundation §29.1,
  roadmap D31): the walks of their records — sweeps, snapshots and the collector's root trace —
  skip the 64-slot runs that hold no record. After a burst of 65 536 children with three live, the
  ledger's root trace takes 0.42 µs instead of 34.5 µs; a full slab is unchanged (106 µs against
  108.8 µs).
- The ledger's slab walks take one step per live record (slice A16, 2026-10-20, after a review of
  A15): A15's walks still tested every bit position of a word that held a record, so the scattered
  survivors of a burst cost a trace what the full scan did, and a dense sweep a fifth more. A
  slab of 65 536 slots with 1 024 survivors, one per 64 slots, is now walked in 1.5 µs instead of
  40 µs (A15 and before); a full one in 57 µs (55 µs with A15, 52–55 µs before). The endpoint
  records count their recipients by bucket of pids, so a settling process that receives no
  endpoint skips the sweep for its abandoned endpoints, which every member of a transfer
  collection took over all the collection's endpoints: `(1 to: 16384) asArray
  parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ]` runs in 0.19 s on the
  reference executor (0.49 s with A15, 0.39 s before). `Ledger::scopes_owned_by` (the settlement of
  a process that ends fatally) walks the live scope records only.
- An actor spawned without a capacity declaration — `Actor spawn:`, a spec without `capacity:` —
  has a mailbox of 1024 queued messages that rejects a send beyond it with `MailboxFull`
  (slice A14), where it used to be unbounded and let one flooded actor take the child records of
  the shared admission ledger from unrelated work. The web listener and the actor `Kernel-Tests`
  persists have the default now; the services keep their declared waiting mailboxes.
- Capture refusals name the capture (slice A13): the `BoundaryViolation` and `InvalidCapture` of
  futures, tasks, generators, forks, collection callbacks and safe callables say which binding or
  `self` was refused, its class, why, and what to write instead, where they said only "a
  process-owned object cannot cross the boundary" or "every mutable capture needs a snapshot";
  `safeCallableCreate` signals `InvalidCapture` itself instead of failing into the body's generic
  text. `manytalk build`'s summary counts warnings. The web workspace's failed evaluation shows the
  exception's class name and message text (`ToolSession >> failureText:`), where it showed
  `description` — for most errors only the class name.
- ADR-018 is accepted as built, with the departures in its implementation notes and the
  amendments made at M4's close, after the acceptance review of 2026-10-19 (roadmap decision
  D18). Its open questions are answered as recommended: the G.5 number is met, borrowed lexical
  cells stay rejected, dynamic bindings are inherited when admissible, `Pool` is deferred again,
  and reissuing retired tags and the in-image compiler's `parallelCollect:` go to M7. The
  questions of M4's first slice and its fix streams are decided in ADR-017 and ADR-011, and
  ADR-011's amendment of the handshake's waits is accepted with ADR-018.
- ADR-018's two amendments of 2026-10-19 — default allocation leases and redelegation without a
  depth (slice A9, roadmap D20) and scoped results observed per fork (slice A10, D21) — are
  accepted as built, with their implementation notes, by the owner on 2026-10-19.
- Value identity and the numeric domain follow the specification's revision of 2026-10-19
  (ADR-001 amended). `==` on a value is representation identity
  (`mt_values::representation_identical`): `1 == 1.0`, `0.0 == -0.0` and `1 == (Fraction
  numerator: 1 denominator: 1)` are false, two separately built `(1/2)` or `2 raisedTo: 100`
  are true, and so is a value and its copy across a boundary; it used to answer `=`. Every NaN is
  stored as one canonical NaN, so `Float nan == (0.0 / 0.0)`. `Fraction numerator:denominator:`
  keeps a denominator of 1 (`(1/1)` prints so, equals and hashes like 1, `isInteger` false), while
  arithmetic and `Integer >> /` answer the canonical rational (`Fraction >> reduced`).
  `< > <= >= max: min:` follow one total order for every pair of numbers, NaN above every other
  number (`Float nan max: 1` is NaN, `Float nan <= Float nan` true); IEEE comparison is
  `ieeeLessThan:` and `ieeeLessOrEqual:`, new beside `ieeeEquals:`, with `isNegativeZero`. New
  primitive `numberCompare`; `floatCompare` and `integerCompare` compare any two numbers
  exactly. `ValueEqualityTest` covers F-34.3-189, F-34.3-200 and F-34.3-201; one
  `ReferenceFreeValueTest` assertion now expects equal values with different non-key fields not
  to be `==`.
- `tools/spec_matrix.py` keeps requirement identifiers stable across revisions of the
  specification (docs/conformance.md: "Identifiers never change meaning"): a bullet keeps the ID
  of the matrix row that carries its text, and a bullet a revision adds gets its family's next
  free number. The extractors number by position, so the specification's revision of 2026-10-19,
  which inserted eleven bullets in the middle of §34.3, would otherwise have renumbered 122 rows
  and every pragma naming them. Five tool tests (`StableIdTests`).

- Conformance matrix (ADR-018 review): F-34.3-142 is re-staged from 4 to 8, since every scenario
  of §27.6.10 includes rows 3 and 6 (its stage-4 rows are X-27.6.10-04, -05 and -07), and
  R-4.22.11-01 from 4 to 6, since its pattern includes transactional rollback (its ordinary parts
  are E-33.6-12 to -14); stage 4 has 75 rows and the stage-4 gate covers 173.
- ADR-017 is accepted as built, with the departures in its implementation notes, after the
  acceptance review of 2026-10-18 (roadmap decision D17). Its open questions are answered as
  recommended: freeing actor records is M4's first slice, the unused `STATE` slot of
  `ActorReference` goes at the next runtime layout bump, an `#actorClosed` checkpoint and per-turn
  roles go to M4's design round, and no priority band is reserved for system services (ADR-011's
  question deferred to M3).
- ADR-001 to ADR-005, ADR-007, ADR-008 and ADR-011 are accepted, and ADR-006 in part (its
  instrumentation rule and day-one hooks; the transaction design stays Proposed until M5), after
  the acceptance review of 2026-10-18 (roadmap decision D16). Every open question of these
  records is answered or assigned to M3, M4, M5, M7 or M10. ADR-008 now states that no command,
  option or primitive can bind the server beyond the loopback address (`mt-net`'s unused
  internal `allow_remote` parameter was removed afterwards; see Removed).
- `asSafeCallableUnder:` with an argument that is neither a plan nor an Array of Symbols signals
  `InvalidArgument` (its predecessor `asSafeCallableSnapshotting:` signalled `InvalidCapture`).
- Region-0 storage — `var` class variables, class-side cells, `#globals` instances — is read and
  written with sequentially consistent single-word operations under both executors, as every
  shared access (§3.3–3.4, ADR-015 §1); `Smalltalk at:put:` rebinds and seals inside the
  code-modification world stop (ADR-014 §3, ADR-015 H7).

- `Transcript addListener:` rejects a listener that may not cross into shared storage (an
  ordinary block is process-owned); a `SafeCallable` is accepted. The web transcript's fan-out
  runs through `transcriptTake` and per-connection queues instead (ADR-011 H.5).
- `Transcript` output is asynchronous (M3, ADR-017 J): `show:` and the rest of the stream protocol
  send one-way messages to the `Transcript` service, ordered per sender; `manytalk run` drains
  the service before it prints the result and `manytalk test` after every test, so their output
  stays complete; code that reads the transcript after writing it sends `Transcript flush`. The
  line of a failed one-way actor message without a reporter now comes from the service:
  `actor (unnamed): …` for an unnamed actor, where the runtime wrote the table index.
- The web server is no longer an acceptor process: `WebTools serveOn:` spawns the listener actor
  and answers its reference instead of running a loop (`HttpServer >> run` is gone), and the hint
  under `manytalk serve`'s URL names how to stop it. A connection record keeps its task's
  observation and cancellation capability, the session subscribes its own queue with the
  `Transcript` service (the session protocol's `transcriptQueue:control:` became `listener:`),
  and the accept wait is 250 ms per slice.
- `SharedDictionary`'s class comment documents the single-writer convention as M3's answer
  (unenforced) and the actor-owned `Dictionary` as the multi-writer pattern.

- `SchedulerTest`'s two boundary tests import the owned object and the `Task` through a
  binding block (an immutable binding): an unnamed mutable cell is `InvalidCapture` before any
  boundary check (F-34.3-036).
- A child process starts in its creator's band (§6.2; slice 1 put every child in band 1), and
  `Process >> priority` answers the band the scheduler holds, which `Task >> priority:` may have
  changed. `RuntimeDiagnostics processes` rows gain the process's pool as a seventh element.
- Under the parallel executor with several workers, a collection forced by a full space also
  doubles the threshold when the workers ran for less than eight pauses since the previous
  collection, up to 8 MB per worker by default (a fixed threshold made the single-threaded
  collection N times as frequent under N allocating workers); requested collections never grow
  it by time, and one worker keeps the space-based rule, so reference mode collects where it
  did.
- The symbol table's lock moved from the interpreter's `World` to `SharedHeap::symbols_lock`,
  shared by the interpreter and the live compiler (`mt-boot`).
- The processes tool shows each process's pool: `diag.processes` rows carry `pool` (`default`,
  or `secondary` under `--secondary-pool N`; §6.6) and `<mt-processes>` has a Pool column. The
  `manytalk test` summary reports a secondary pool's workers apart ("3 workers + 2 in the
  secondary pool" instead of "5 workers").
- `--ledger-actors N` bounds the actors that exist at once rather than the actors a session ever
  spawns (M4 slice 0, ADR-017 amendment). `manytalk test` closes the actors a test spawned that
  are still accepting and idle when the test ends, so their records are reclaimed and a soak needs
  no `--ledger-actors` and stays linear in its seeds. Runtime layout version 4: `ActorReference`
  has two slots (the unused `STATE` slot is gone), persisted root 1 holds the idle accepting
  actors only and root 2 adds the actor table's slot marks; images of version 3 are rebuilt.
  `diag.actors` answers `reclaimed` and `capacity` beside `total` and `terminated`, and the
  processes tool's totals line shows them. The runtime's line for a failed or discarded message
  of an unnamed actor without a reporter reads `actor (unnamed)`, as the `Transcript` service's,
  instead of a table index.
- `TestCase >> assert:equals:` builds its failure description — `'Expected …'` with both
  operands' `printString` — only when the assertion fails (WS-D4, M4; ADR-017 WS-K2 owner
  question 2); a failure's description is unchanged. Printing large operands was most of the
  suite's time: the whole suite takes 1.6 s instead of 12.6 s under each executor
  (`WebSocketFrameTest` 5.0 s → 0.4 s). `Kernel-Tests` `TestRunnerTest >>
  testAssertEqualsDescribesOnlyAFailure` with `AssertionOperandFixture`, an operand that refuses
  to be printed, pins both sides.
- `TestRunner isolated` runs each test as the single fork of a `TaskScope` of its own, owned by a
  `Task` whose outcome the runner awaits as data (WS-C5, M4; ADR-018 F.7): the scope settles the
  test's structured descendants before the outcome is recorded, and a test that ends cancelled —
  which a scope delivers to its owner as outcome-mediated cancellation — is recorded as an error
  while the run goes on. `TestCase >> runCase` reports a `ScopeFailure` whose cause is a
  `TestFailure` or a `TestSkipped` (an assertion or a skip inside a scope the test opens, §10.8)
  as that failure or skip, in every runner and under `manytalk test`. SUnit requires
  Kernel-Structured.
- Every `CapturePlan` is made in the creating process's own region whatever allocation domain is
  selected — its constructors, `,`, `build:` with its builder, a request's `asCapturePlan` — and
  its facets are read-only Arrays (WS-C5, M4; ADR-018 "Implementation notes (WS-C5)", ADR-013
  amended, answering its open question 4): a builder composes its descendants' plans while it
  allocates under its lease, a plan of names is a shareable constant however it was made, and the
  accessors hand the facets out as they are. A request stored into a container the program
  allocates under a lease is still refused — the destination's graph may not hold a lease handle —
  now with a `BoundaryViolation` that says to assemble the plan outside the lease selection
  (`Violation::PlanUnderLease`, ADR-011 amended).
- A parallel collection or reduction over empty input checks what its plan declares before it
  answers (M4 round 3, WS-C5's question 1; ADR-018 "Implementation notes (integrator, round 3)";
  §11.2): `exclusiveEach:` with more footprints than positions is `InvalidArgument` and a mutable
  capture without a snapshot `InvalidCapture` over `#()` as over `#(1)`, where both answered the
  empty result. What the plan would lend or issue is still judged for a holder only, and an empty
  operation has none — an invalid footprint, a sealed destination or a descendant request from a
  lease with no depth left answers over `#()` (§4.15.3 step 1, §4.22.12.1), as §4.22.11's
  builders need at their leaves. `StructuredPlanTest >>
  testAnEmptyOperationChecksWhatItsPlanDeclares`; the suite: 897 tests, 869 passing and 28 skipped
  under each executor, all 897 passing in the fault-injection build.
- The safepoint handshake's waits spin 256 looks and then yield their thread between looks (M4
  close; ADR-011 amended, ADR-018 "Implementation notes (integrator, M4 close)"): on a machine
  with more runnable threads than cores, waiters spinning on every core kept the worker a round
  waited for off its core, and a test that stops the world for every claim took 0.3 s a seed under
  32 busy loops and timed out now and then (0.05 s on a quiet machine). Nobody sleeps; on a quiet
  machine the timings are as before.
- Region retirement may run a second batch beside a running one once the pending pids reach twice
  the threshold, and one more per further threshold (M4 close; ADR-018 G.3 amended): a batch
  whose worker the system deschedules — up to 21 ms under load — no longer holds every other
  batch back, so the live regions stay within two batches of where they were. A forced batch (a
  host forgetting a process) still runs alone.
- Structured children no longer allocate in a region of their own by default (slice A9, the
  Foundation revision of 2026-10-19): they allocate under their default allocation lease, and
  private allocation is the plan element `AllocationRequest private`. Example 1 and the tests of
  F-34.3-092 and F-34.3-096 ask for it; `CapturePlan >> asStructuredPlanFor:` accepts it at most
  once. A store a child makes into its own default storage is not validated, as a store into its
  own region was not; stores into borrowed storage and into an explicit lease's fresh storage keep
  their validation.
- Redelegation is bounded by structured lifetimes alone: an allocation lease record carries a
  `delegable` flag instead of a depth, and a descendant request through a nondelegable lease is
  `OwnershipError` before acceptance (ADR-018 A9.3). The ledger's lease record counts the default
  leases beneath an explicit lease (`default_children`), and the scope record and operation view
  carry the operation's default allocation (ADR-003 amended).
- Runtime layout version 6 (ADR-005): `allocation_request::MODE` replaces `DEPTH`,
  `allocation_lease::KIND` replaces the handle's depth slot, one well-known class fewer (73); the
  kernel table has 131 + 12 + 12 primitives. Images of layout 5 are rebuilt.
- The objects the runtime allocates for a child with a default lease — closures, exceptions, a
  `doesNotUnderstand:` message, capture templates, descriptors, the reserved `ResourceExhausted` —
  are its default storage and never charged to a quota (`AllocRequest::for_runtime`).
- `ScopedResult >> value` and `outcome` answer once their fork has settled, before or after the
  scope settles, and wait for the fork before — a cancellation point that neither closes the
  scope nor begins its settlement — instead of signalling `ScopeStateError` until the scope had
  settled (slice A10; Foundation §10.3 as revised). An owner may consume results while siblings
  run and fork more children afterwards; the scope's arbitration is unchanged. The two
  primitives are suspensions now (§30.1). F-34.3-193's and F-34.3-166's tests expect the wait.
- Observing a cancelled independent producer no longer cancels the observer (slice A11; Foundation
  §8.8, §9.3 and §4.19.3 as revised on 2026-10-19): `Future >> value`, `join`, `result`, `Task >>
  join` and `TransferReceiver >> claim` signal `ProducerCancelled` instead of delivering the
  producer's cancellation as control, and `Future >> exception` answers the condition; the
  observer's own pending cancellation is still delivered first. The holder of a task's
  cancellation capability can no longer cancel the task's observers, and cancellation no longer
  spreads down a chain of observers. Scope joins and the cancellation-only settlement of
  collections and reductions keep delivering cancellation, which now always belongs to the
  invoker's own domain. A collection callback that observes a cancelled future fails its
  operation (F-34.3-067); the cancellation-only tests (F-34.3-068 to F-34.3-070, F-34.3-077) cancel
  the invoker while a callback holds.

### Removed

- `mt-net`'s internal `allow_remote` parameter of the listen operation (`Operation::Listen`,
  `SyncNet::listen`), which no caller passed: `mt-net` now refuses every address other than
  loopback unconditionally, so no switch, flag or parameter can bind the server elsewhere
  (ADR-008, SECURITY.md; owner request, 2026-10-18).
- `transcriptTake` (M2): the primitive, `TranscriptStream >> privateTake`, `Host::transcript_take`
  and the CLI's 1 MiB take buffer — the `Transcript` service writes the device and fans the output
  out to its subscribers itself (ADR-008 M3 notes).
- With the redelegation depth (slice A9; ADR-018 A9.3, A9.5): `AllocationDelegationDepthExceeded`,
  `AllocationRequest into:named:redelegationDepth:` and `fromLease:named:redelegationDepth:`,
  `AllocationLease >> remainingRedelegationDepth`, `MAX_REDELEGATION_DEPTH` and
  `AllocationRefusalKind::DepthExceeded`; the examples 13 (`Example13DepthExhaustion`), 27
  (`Example27DelegationPolicies`) and 28 (`Example28LocalConstruction`) with their documents,
  `ExampleContext` and `ConformanceTreeBuilder`. The matrix keeps the withdrawn rows' identifiers
  with the status `withdrawn`: F-34.3-095, F-34.3-140, F-34.3-141, F-34.3-158, F-34.3-159,
  E-33.6-13, E-33.6-27, E-33.6-28, R-4.22.11-01 and R-4.22.12.5-01.
- The parallel sequential fold (slice A12; Foundation §12.2 as revised on 2026-10-19; ADR-018
  amendment "no parallel sequential fold"; roadmap D26): `parallelFold:initial:` and
  `parallelFold:initial:under:` on `Collection` and `ValueSequence`, the reduction structure
  `#fold` of `reductionRun`, `ScopeKind::Fold` and `Topology::fold` in `mt-ledger` and the `#fold`
  kind of `StructuredFailure`; `ReductionTest >> testAFoldCombinesInInputOrder` and
  `ConformanceCollectionTest >> testACancelledFoldNodeSubstitutesNothing`. A fold whose every step
  depends on its predecessor's result is `inject:into:`. The fold's other tests — a failed and a
  cancelled node, an intermediate judged for its consumer, a reduction under a read-only and
  under a sequential plan — use the fixed tree; F-34.3-070 keeps its tree test.

### Fixed

- Round 3's fixes (slice WS-K7, 2026-10-27; ADR-021's "Implementation notes of slice K7"), the
  five defects rounds 1 and 2 recorded in other slices' files. A reader of `manytalk`'s output
  that closes early — `manytalk inspect <image> | head` — no longer makes the command panic
  ("failed printing to stdout: Broken pipe", exit status 101): every command ends quietly at its
  next write, with exit status 141 as a shell reports a process `SIGPIPE` stopped, and nothing on
  standard error. `PackageManager`'s method changes find their class as its class changes do, the
  class bound to the name, so a save or a removal naming a removed class, or a name whose
  versions were all unbound, is refused before effect (`notFound`) instead of reaching a class no
  name reaches; the classes of a package come from the global table instead of a walk of the
  class hierarchy (a package removal 7.5 ms → 3.4 ms in release, 11.6 s → 1.0 s under
  `MANYTALK_GC_STRESS=17` in a debug build). `MethodCompiler warningsFor:in:` reads the boundary
  declarations of the selectors the method sends alone — the browser's table, moved into
  Kernel-Compiler — with the same warnings (0.13 s → 9.5 ms in release, 282 s → 5.6 s under the
  stress). The release archive carries `spec/` and `CONTRIBUTING.md`, which the README links, and
  `scripts/package.sh` fails when a relative link of the staged Markdown does not resolve inside
  the archive.

- `WebSocketFrame class >> readFrom:timeout:` (2026-10-24, found by WS-E8.1): a client frame whose
  16-bit extended length is exactly 127 was read as carrying a 64-bit length, because the decoder
  tested the length it had just replaced instead of the 7-bit field, so a 127-byte browser message
  ended its connection with `WebSocketError` (RFC 6455 section 5.2; present since M1).
  `WebSocketFrameTest >> testSixteenBitLengthsAtTheBoundaries` round-trips every size around the
  boundaries, masked and unmasked.

- `RuntimeDiagnostics attempts` and `processes` answer a process's `String` name as a copy
  (slice WS-E7.1). A family member names itself inside its own attempt. A snapshot kept past the
  discard of that member's contribution therefore held a reference into discarded chunks, which
  the collector cleared, and `MANYTALK_GC_STRESS` failed B.7's debug check.
- A family's owner could deliver an operation whose member had doomed the transaction and settled
  abandoned between the owner's doom check and its read of the operation's state (parallel
  executor): the owner now re-checks the doom when it finds the operation settled and abandons it
  (slice WS-A10.2's finding in WS-F4.1's acceptor). The frozen view of a family being admitted is
  kept in the roots across the world stop that installs the plan's grants, and thawed back into
  the parent when the installation is refused (WS-A10.2).

- A session's synchronous blocking-service operations (`netListen`, `netLocalPort`, `netShutdown`,
  `netClose`, the clocks, `entropyBytes`) no longer leave their ids among the scheduler's early
  completions for the session's lifetime, three per connection `manytalk serve` served: they bypass
  the pool's completion waker (WS-K6, M5; ADR-011 "Fix notes (WS-K6, M5)", found by WS-K5).

- Under the reference executor, a blocking-service completion that arrived while its process was
  about to park could in theory be lost, its wake clearing the remembered-wake flag after the park
  had published `Waiting`, and the process would then wait for ever on a completed operation
  (WS-K5, M5; ADR-011 "Fix notes (WS-K5, M5)", found by WS-K4, decided in D34). A completion's
  wake now leaves the flag for the next park, as the parallel executor's wakes do; the reference
  worker's own wakes are unchanged, so seeded runs replay as before.

- `manytalk serve` could exit with a `deadlock:` report while its listener served, when an
  evaluation had left work parked for good, such as `tools/browser_check.py --actor-cycle`'s actor
  cycle (WS-K4, M5; ADR-011 "Fix notes (WS-K4, M5)", found by WS-E6.2). A completion of the
  blocking-service pool dropped its operation from the pending ones before its process was queued,
  and the reference executor's report, asked in that window, saw nothing that could run. The
  operation now stays pending until its process is queued, and the report reads the services
  first. The executor test of WS-A7's A7.3 waits for its last driver to retire, instead of failing
  under load ("every driver retired: left 1", found by WS-D5's round 2).

- The return of a borrow over a `SharedStorage` restored the storage's marks only after it had
  released the authority tables' lock, so an access admitted in between still saw the grant's
  `STATE`: its write went into the cell in place, as the holder's does — no orec lock, no new
  version, inside a transaction visible before the commit and undone over later commits — and a
  transaction's read of a `Granted` cell stayed out of its read set, losing updates (§16.3,
  §17.2). The marks are now restored in the step, under the lock, that removes the grant
  (ADR-018 B.6; found in M5's slice WS-A9.2b).

- Workers opening allocation chunks at the same time could append them to the chunk table out
  of address order, while the collector looks an object's chunk up by halves: with transaction
  attempts on several workers, a collection met an object "in no chunk" and stopped. A worker
  now bumps the space and appends its chunk as one step under the table's lock (found at the
  merge of M5's slice WS-T1.1; ADR-006 hook 11).

- Mixed numeric comparisons converted their other operand to a Float, so `(1/3) >
  0.3333333333333333` answered false although the two are not equal, `Float infinity > (2
  raisedTo: 2000)` false, and `Float infinity negated < (2 raisedTo: 2000) negated` false; and
  NaN compared false with everything, `Float nan <= Float nan` included, while `Float nan = Float
  nan` is true. Comparisons are now exact for every pair and NaN has its place in the order
  (the specification's revision of 2026-10-19, §1.8.4).

- `parallelDo:` over a receiver that is not an Array — an `Interval`, an `OrderedCollection` —
  answered the snapshot Array instead of the receiver, the completion value the corpus defines
  (§11.6); it answers the receiver (M4 WS-A7 slice A7.3, ADR-018 G.5).
- A collection or reduction under `BorrowRequest readOnly:` validated its one read-only grant once
  per position against every earlier position, so its admission was quadratic in the positions
  (12 s for 100 000); the request is resolved and validated once (M4 WS-A7 slice A7.3, ADR-018
  B.7, G.5).
- Three rooting bugs that predate the parallel executor, found by its collector stress mode:
  `processes_snapshot`, the safe-callable activation of `childCreate` and
  `transferReceiverCreate` each used a reference read before an allocation, which a moving
  collection may have made stale.
- `Compiler evaluate:` (and so the web workspace) reported a generic `cannot compile: <source>`:
  the `compilerEvaluate` primitive dropped the compiler's message. It now signals
  `CompilationError` with the message, which names the line, column, problem and fix.

- `CompiledMethod >> primitiveName` always answered `nil` (the lowering excludes `primitive:`
  from PRAGMAS); `CompiledMethod >> pragmas` answered arrays the corpus could not read
  (`OwnershipError`); `ExceptionEscapeSchema for:` always answered `nil`.
- Parallel safety of the code paths that change runtime tables (found in the review of the
  slice-2 merge): the live compiler's symbol interning took no lock while the interpreter's
  took the world's — both now share `SharedHeap::symbols_lock`, never held across an
  allocation, and every lookup takes it (the interpreter's lookup is a binary search, as the
  live compiler's was, instead of a linear scan); a value class declared at run time appended
  to `SUBCLASSES` and grew the class table with plain stores — it is now published as a code
  modification inside a world stop, with the code-modification epoch advanced. Built with the
  slice-2 binary, the new `RuntimeTablesTest` fails within the first seeds. `bindingsSeal`
  retags inside a world stop too (ADR-015 §5.2).
- Every allocation of slice 2 read the heap's worker-slot `RwLock` (the TLAB size), a shared
  lock on the allocation fast path; the count is an atomic and the size is computed only when a
  TLAB is refilled.
- The review of the actor core (WS-A4, A4.7; ADR-017 notes "Review fixes"): a request's reply
  handle read before the envelope stop could go stale (parallel); closing kept the `#discarded`
  Symbol across the reports' allocations; a denied init turn left the actor accepting with its
  class as the behaviour (it now closes and reports, E.1); the reply handles and a transfer
  reply's producer are bound inside the acceptance's critical section; the senders' index
  changes only under the actor's lock; the reference's state cache is dropped. Five primitives
  read a caller-supplied argument Array without the barrier — `actorSend`,
  `perform:withArguments:`, both `valueWithArguments:` and `fromFields:` — so a retained alias
  into an actor-owned unit delivered its contents; they now signal `OwnershipError` first.
- More primitives that touched application storage without the access barrier, the same defect
  as the argument Arrays above (WS-K1, M3; ADR-002, the note on primitives in its ADR-017
  amendment). An object sent to an actor in a transfer envelope faulted on a plain `at:`
  through the sender's retained alias, but these primitives still read or wrote it through the
  same alias. Each now signals `OwnershipError` before any effect (§4.1, §4.11.4):
  - `ValueObject >> complete`, which completed the foreign storage and so made it a value that
    every execution could read;
  - `StringBuilder >> nextPut:` and `nextPutAll:`, which wrote into, or on growth copied out
    of, a `ByteBuffer` that a reflective store had made foreign;
  - `Exception >> signal`, which recorded its context in a foreign exception and ran that
    exception's handlers;
  - `Error >> defaultAction`, which handed a foreign exception's `messageText` to the host's
    report;
  - the host primitives `netWrite`, `fileRead` and `valueClassDeclare`, whose arguments the host
    read without an authority context, so the primitive now authorizes what the host reads;
  - `scheduleInstall` (its Arrays now read with A4.7's `read_arguments`), `checkpointReach`,
    `checkpointAwait` and `faultInject`, which read the names and Arrays they were given.

  A `StringBuilder` in region 0 now refuses a process-owned buffer (`BoundaryViolation`). A
  byte count planted beyond the buffer with `instVarAt:put:` makes the primitive fail; before,
  it read past the buffer and stopped the runtime with a Rust panic. The rule — a primitive
  reads and writes the application storage it receives through the barrier, and the trusted
  accessors serve runtime-protected objects, completed values and storage already authorized —
  is stated on `mt_authority::Trusted`. `Kernel-Tests` `PrimitiveBarrierTest` (9 tests, in the
  stage-3 soak selection) holds one regression test per primitive and one for the byte count;
  each fails on the previous build.
- The stage-3 soak grew quadratically with its seeds (WS-K2, M4; ADR-017, "Fix notes (WS-K2,
  M4)"): 7.3 s for 10 parallel seeds, 76 s for 40 and 540 s for 200, of which
  `TranscriptServiceTest >> testContentsKeepsTheRecentOutput` took 421 s. The test searched
  `Transcript contents`, the service's buffer of everything the session wrote (up to 16384
  characters), so each seed's search was longer than the one before until the buffer was full,
  and each position of it cost about 100 µs: `String >> at:` and `size` (`stringAt`,
  `stringSize`) copied and decoded the whole string at every call, and `indexOfSubstring:` copied
  the candidate at every position. Both primitives now read the bytes in place — the byte itself
  when the bytes before it are ASCII, a lazy decode otherwise, the byte count of an ASCII string —
  with unchanged answers; `indexOfSubstring:` compares in place (a Symbol argument now finds its
  characters); the test writes a fresh marker at every run. The soak takes 5.1 s, 20.6 s and
  112.7 s for 10, 40 and 200 seeds. Every character loop over a long string was quadratic, so
  `manytalk serve` gains as well: rendering and parsing a 50 KB JSON string took 0.79 s and 1.50 s,
  now 0.15 s and 0.18 s, and the whole suite takes 12.5 s instead of 88 s (`WebSocketFrameTest >>
  testSixtyFourBitLength` 62 s → 5 s), passing under `--parallel` at the default timeout.
- `OrderedCollection` doubled its Array whenever it reached an end, even when most of the Array
  was free, so a collection used as a queue grew with every element that ever passed through it —
  the `Transcript` service's buffer of recent output had 131 072 slots for 16 384 pieces after
  100 000 writes, without bound in a long-running `manytalk serve`. It now makes room in an Array
  of the same size while its elements fill at most half of it (`roomFor:`), within four times the
  largest size; `OrderedCollection >> capacity` answers the Array's size.
- `ActorMailboxTest >> testClosingWhileSendersAwaitCapacity` (C-6-009) failed about once in 1600
  parallel seeds: closing could cancel the second holding turn before its process reached its
  first send. The test waits until that turn runs.
- Regression checks for the above: `crates/manytalk/tests/test_cmd.rs` (a seed of
  `TranscriptServiceTest` over 64 seeds costs at most four times a seed over 4: 1.4 times now,
  9.3 times with the previous corpus), `Kernel-Tests` `StringTest` and `OrderedCollectionTest` (3
  tests each), and unit tests of the `stringAt` helpers against `String::from_utf8_lossy`.
- `Future >> awaitOutcome` kept the state Symbol it had read before materialising a packed
  minimal failure or cancellation, which allocates: after a moving collection at that allocation
  the `Outcome`'s `VARIANT` could refer into the inactive semispace (a debug build stops at the
  heap's assertion). Found in slice M4.0 by `MANYTALK_GC_STRESS` over the fault-injection build's
  `ConformanceExhaustionTest` (F-34.3-027), on 04fccdd as well; the variant is now the
  interpreter's Symbol, read after the allocation, and the unit test of the packed record's 48-bit
  origin observes under collector stress.
- `SystemClock sleepMillis:` under `manytalk serve` could last until the server stopped, in a
  workspace evaluation or in a child it forked (WS-K3, M4; ADR-011 "Fix notes (WS-K3, M4)", found
  by WS-E5). The reference executor ended a sleep on its virtual clock, which advances only while
  no service operation is pending, and a served image always has one: the listener actor's
  accept, or a connection's read poll. Under `manytalk run` a sleep returned at once instead,
  having nothing to wait for. The clock is now the command's (`mt_sched::Clock`,
  `Scheduler::with_clock`): `manytalk test` and the boot phase keep the virtual clock, a test
  device whose sleeps replay with the seed; `run` and `serve` sleep on the monotonic clock, as the
  parallel executor always has, with the reference executor's idle wait ending at the earliest
  deadline (`Scheduler::until_next_timer`). On the monotonic clock a sleep no longer ends up to
  1 ms early. `manytalk test`'s output is unchanged byte for byte, the seed-7 checkpoint trace
  included. New tests: the reproduction at the executor (a sleep beside a pending accept), a
  forked 200 ms sleep in a served image ending in real time while the listener waits
  (`crates/manytalk/tests/serve.rs`; it fails after 20 s on the old rule), `run` sleeps under both
  executors, and the scheduler's monotonic clock.
- Exceptions reconstructed from failure descriptions stayed alive for the whole session
  (WS-F3.6, M4; ADR-011 amended, ADR-018 "Implementation notes (WS-F3, round 2)"): the record that
  makes them non-resumable (F-34.3-185) was a root, so every reconstruction kept its signal context
  and what that reached — about 340 objects per seed of the soak, more with the structured
  operations' failures. It is now a weak table: a record lasts as long as its exception.
- The parallel executor could report a deadlock while a structured operation's driver was
  materialising an invocation across a collection or a world stop (WS-F3.6, M4): the confirmed
  check counted processes only, and the invocation's process had no slot yet. No deadlock is
  reported while a driver lives.
- A borrow of a dead temporary descriptor — its allocation lease returned, or its holder released
  it — was refused with `OwnershipError` for every issuer but the owner (M4 WS-A8 slice A8.5;
  ADR-018 "Implementation notes (WS-A8)"): it is `InvalidFootprint` for every issuer (§4.23.6-
  4.23.7), checked before the issuer's authority, which every other footprint still meets first.
  `ConformanceTemporaryFootprintTest >> testDescendantTemporaryDescriptorsDieWithTheirLease`
  (F-34.3-137) runs; the suite: 866 tests, 839 passing and 27 skipped under each executor, all 866
  passing in the fault-injection build.
- `manytalk test` left the processes of a test that timed out, deadlocked or exhausted its step
  budget running into the next seeds (M4 close; ADR-018 "Implementation notes (integrator, M4
  close)"): the one session every test shares kept them, a test that stops the world for every
  claim then timed out seed after seed while its leftovers piled up, and two soaks run at once on
  a loaded machine spun for two hours without output. The runner now cancels the test's process
  and every independent child started after it (`Ledger::request_cancel_since`), runs them for
  the time limit once more, and skips the test's remaining seeds — saying so in its message —
  should some still live. Forced short timeouts that failed nine seeds in clusters fail one.
- `ActorTest >> testRejectingMailboxRefusesWhenFull` raced its own last message (M4 close): it
  settled the actor with requests right after filling the mailbox of capacity 1, and a request
  sent before that message's turn started was refused with an unhandled `MailboxFull` (once in
  1000 loaded seeds). It now waits for the message in the log. The two region-retirement tests
  of `ConcurrencyFacilitiesTest` allow for one batch held back by a descheduled worker, and
  `RuntimeTablesTest >> testDefinitionsAndInterningInterleave`'s assertions say what they saw.
- A process that obtained another process's block — from a slot lent to it, say — could evaluate
  it with the block's captured mutable cells, and one holding another process's `Context` could
  write its temporaries (latent since M2): activating a foreign block whose environment names a
  mutable cell, and `tempAt:`/`tempAt:put:` on a foreign context, now signal `OwnershipError`
  before any effect (§6.8.1, §6.8.11; ADR-018 A9.1, slice A9).
- `ConformanceScopeTest >> testARequestWaitingForAForkIsACancellationPoint` (F-34.3-211, slice
  A10) raced its own fork: it cancelled the owner as soon as the owner waited, sometimes before the
  fork had started, whose `ensure:` then never ran (2 of 4000 parallel seeds). It now cancels the
  owner once the fork has started.

### Specification

- 2026-10-17: `foundation_specification.md`, `companion.md` and `mission_statement.md` moved
  unchanged into `spec/`.
- 2026-10-19: an editorial revision of `foundation_specification.md` by its owner. Typos fixed
  ("Full baseline conformance", "completion operations", "an immutable value", "established
  child failure"); §4.22.12 and §19.11 became headings; the two notes that asked for an
  insertion were carried out — the bullets on depth-bounded redelegation and lease-tree
  settlement are now part of §4.11.1's list, and the actor wait-chain diagnostics are now part
  of §31 (without a heading of their own; this repository cites them as §31.1, as the note
  did); the start of Part V, which stood inside §15, now follows §15.9; a weaker duplicate of
  the protected equality-domain sentence in §1 and a duplicate of §10.1's "Each fork creates a
  distinct logical child process" in §10.2 were removed. §34.3 gained eleven required interaction
  tests, F-34.3-189 to F-34.3-199: cross-class equality without substitution and NaN/−0.0 (stage
  1), a cancelled future and a scoped result observed before the join, and an actor terminating
  while children borrow its storage and a transfer is pending (stage 4), three transaction cases
  (stage 5), nested parallel collections in a transaction (stage 6, conditional on §3.1 item 3),
  two speculation cases (stage 7) and replay fidelity (stage 9). No requirement changed its
  identifier.
- 2026-10-19 (second revision, drafted with the owner): value identity and the baseline numeric
  domain. §1.1: `==` on values is representation identity — the same class with identical
  completed representations; it implies `=`, not the converse (`1 == 1.0` and `0.0 == -0.0`
  false). §1.2 defines identical representations by representations, never allocations, and
  limits substitution and coalescing to them; §1.7.1 notes that values differing outside the
  equality key are equal but not `==`. §1.5 names the IEEE protocol (`ieeeEquals:`,
  `ieeeLessThan:`, `ieeeLessOrEqual:`, `isNaN`, `isInfinite`, `isNegativeZero`) and, in the
  owner's words, makes `Fraction numerator: 1 denominator: 1` a Fraction of its own while
  `Integer >> /` answers an Integer when exact. The new §1.8.4 states the numeric domain: exact
  rational equality, `-0.0 = 0.0 = 0`, NaN equal to every NaN, hashes from the exact value, one
  canonical NaN, and one total order consistent with `=` with NaN above every number. §34.3 gained
  F-34.3-200 (representation identity) and F-34.3-201 (the total numeric order), both stage 1.
- 2026-10-19 (third revision, drafted with the owner): §4.9.1 names five forms of global and
  class-side bindings — constant (no shared-access protocol, no transactional tracking),
  write-once (the first store wins, an optional initialization rule, read as a constant once
  bound), shared cell, process-local (per-process state that may hold owned objects), and dynamic
  — with typical uses for defaults, caches, settings, context and registries; §4.9.2 constrains
  an extension that allocates class-side objects as shared managed storage. ADR-014 is amended
  (Proposed) with the plan: `local`, `dynamic` and `once` markers and a `SharedCache` with the
  main corpus work, the transactional questions in M5's design round (roadmap D19).
- 2026-10-19 (fourth revision, drafted with the owner after their review of the ownership
  facilities, approved by them): default allocation leases and redelegation without a depth.
  §4.3: a structured child allocates under a default allocation lease in the allocation domain
  its invoker selected at acceptance; only the child reaches those allocations until it settles,
  and its invoker reaches what survives afterwards. §4.21: private allocation becomes a request
  (§4.21.2); a nondelegable selected lease gives the children private allocation; the child's
  stores into its own default storage are not validated (§4.21.5), constructors of fresh storage
  under an explicit lease are (§4.21.7). §4.22: redelegation has no depth bound, lifetimes bound
  it; a lease may be nondelegable (§4.22.2); §4.22.12 (depth policies, exhaustion and the local
  fallback) is removed. §6.8.11: a block evaluated by another process signals `OwnershipError`
  when its environment includes a mutable cell. With it §7.5's table, §11.4, §11.9.1, §16.6,
  §27.6.2–27.6.3, §33.1, §33.6 (example 30 new; 13, 27 and 28 withdrawn), §35, §36 and Companion
  §2.1. §34.3 gained F-34.3-202 to F-34.3-209 (stage 4) and withdrew F-34.3-095, F-34.3-140,
  F-34.3-141, F-34.3-158 and F-34.3-159; R-4.22.11-02 replaces R-4.22.11-01, and R-4.22.12.5-01
  is withdrawn. ADR-018's amendment A9 records the design (roadmap D20).
- 2026-10-19 (fifth revision, drafted with the owner, approved by them): scoped results observed
  per child. §10.3: a successful result is observed once its child has settled — it has a
  terminal outcome and its required authority has returned, which happens when it ends, whether
  or not the scope has begun settling —; a result request before that waits for the child, a
  cancellation point that neither closes the scope nor begins scope settlement; the owner may
  inspect whether a child has settled without waiting; an early observation does not change
  scope arbitration, its effects are not undone, and it may refer to storage still borrowed by
  another child. §10.2: an open scope's owner may observe settled children's results. §34.3
  gained F-34.3-210 to F-34.3-212 (stage 4). Recorded as ADR-018's amendment of E.7 (roadmap
  D21).
- 2026-10-19 (sixth revision, drafted with the owner after their review of cancellation
  contagion, approved by them): observing a cancelled producer. §9.3: `value`, `join` and the
  observation of an actor-request future on a cancelled producer signal the defined
  cancelled-producer condition — an ordinary, non-resumable failure of the observer carrying a
  safe cancellation description, which handlers may handle and which, unhandled, fails the
  observer instead of cancelling it —, an observation that answers the failure without signalling
  answers the condition, and cancellation directed at the observer and pending when it observes a
  cancelled producer is delivered instead. §8.8: outcome-mediated cancellation is limited to
  structured observation, whose cancellation belongs to the observer's own domain; observing an
  independent producer's cancellation is not among its sources. §4.19.3: a claim of a cancelled
  endpoint signals the condition. §9.8.1 follows. §34.3 gained F-34.3-213 and F-34.3-214 (stage
  2). Recorded as ADR-011's amendment (roadmap D22).
- 2026-10-19 (seventh revision, drafted with the owner after their review of the fail-fast and
  wait asymmetry between ordinary and transaction-local grants, approved by them): suspended and
  waiting shared-storage access. §4.11.4 adds `AccessSuspended`, a refinement of `OwnershipError`
  for authority suspended by a live ordinary grant; §4.15.6 signals it. §4.14.2 adds `awaitAt:`
  and `awaitAt:put:`, which wait instead — a managed wait and cancellation point, in waiting
  order, revalidated before linearization, at once `AccessSuspended` when the suspending grant is
  held by the waiter or one of its structured ancestors, and without a progress promise against
  ordinary grants, which the runtime does not preempt; §4.11.3 admits that wait. §31 presents a
  waiting access as a known wait dependency. §34.3 gained F-34.3-215 to F-34.3-218 (stage 5,
  built in M5; roadmap D23).
- 2026-10-19 (eighth revision, drafted with the owner after their review of nested `atomic:`
  flattening, approved by them): synchronous closed child transactions. §18.1 and §20.1 keep
  synchronous nested `atomic:` flattened and say what that means for a handled inner exception —
  the inner block's preceding writes are committed with the outer transaction — and introduce
  `atomicNested:`, whose new §20.14 makes it a closed child of the enclosing attempt in the
  invoking process: merged on success, discarded and exported on an escaping exception (resumption
  across it `TransactionBoundaryError`), cancellation continuing outward, invalidation recovered
  at least by retrying the outer attempt, `atomic:` outside a transaction. §34.3 gained F-34.3-219
  to F-34.3-223 (stage 6, built in M6a; roadmap D24).
- 2026-10-19 (ninth revision, drafted after the owner's review of `parallelFold:`, approved by
  them): no parallel sequential fold. §12.2 withdraws the sequential-fold contract and keeps its
  number: a recurrence whose every step depends on its predecessor's result has no parallelism,
  so it is an ordinary sequential fold such as `inject:into:`, evaluated in the invoking process,
  on which Level 0 may speculate (Part VI). §12.5 and §12.7 lose the fold's order inside a
  transaction, its outcome column and its aggregation order. No §34.3 bullet changed (roadmap
  D26).
- 2026-10-19 (tenth revision, drafted after the owner's question whether the minimum shared
  storage is still arrays only, approved by them): shared regions of ordinary objects. The new
  §4.14.5 creates a shared region empty (`SharedRegion create`) with a boundary-shareable
  capability to allocate into it and an owner-bound management capability; allocations made
  while it is selected with `allocateDuring:` belong to it, constructors included, and existing
  objects are never converted (§4.5). Every execution may read and write the slots of its
  objects, each slot access a shared access under §4.14.2 whether by a method, reflection or a
  primitive, unless an accepted borrow suspends it; a slot holds only data admissible for
  repeated sharing, references to shared-region objects included, and any other store fails
  with `BoundaryViolation` before changing the slot; compound operations are atomic only in a
  transaction; the region is never a transfer unit or owned storage; creating one inside a
  transaction is forbidden and allocating into one is tentative. §4.9.2 makes shared class-side
  objects a use of §4.14.5 instead of an extension; §4.14.1 points to it; the boundary tables of
  §6.8.7, §6.9 and §7.5 gain rows for shared-region objects and the allocation capability.
  §34.3 gained F-34.3-224 to F-34.3-228 (stage 5, built in M5; roadmap D25).
- 2026-10-19 (eleventh revision, after the owner's review of borrowed lexical cells, approved by
  them): live-cell policies are extensions. §6.8.5 required three capture policies for a mutable
  lexical cell but let a facility support none of the live ones, and never said how a cell
  becomes registrable storage. It now requires snapshot capture only; live shared and borrowed
  bindings are extensions, rejected before acceptance where a facility does not provide them. An
  extension providing borrowed bindings must define the region and subdivision of a lendable
  cell, how the source activation's own accesses are suspended while it is lent, its lifetime
  against its activation's and its rollback; the minimum's idiom — state in an object of
  registrable storage, its footprint borrowed — is shown. §6.8.10 follows. No §34.3 bullet
  changed; F-34.3-040 still distinguishes a borrowed referent from the cell (roadmap D28).
- 2026-10-19 (twelfth revision, after the owner's review of the strong-isolation strategy,
  approved by them): instrumentation follows authority. §3.4 permitted ownership and compiler
  analysis to eliminate instrumentation; the new §3.4.1 makes ownership the baseline's mechanism
  for confining it. Conflict detection, read validation and the participation of ordinary
  accesses in the isolation protocol are required only where more than one execution can hold
  access authority at once: deeply immutable storage needs no tracking; process-owned and
  actor-owned storage, dynamic and process-local bindings, lexical cells and the attempt's
  allocations need rollback coverage only; shared storage, shared regions, mutable globals and
  live shared cells need full conflict detection, and their ordinary accesses take part in the
  isolation protocol. The class of an access follows from its authority and is fixed for an
  attempt; lent storage keeps its class within closed-child families; an implementation may
  instrument more but should not impose conflict detection on owner-only storage; Level 0 keeps
  its own tracking (§23). §17.2 limits a cell shared across processes to the live-shared-binding
  extension; §34.4 measures rollback coverage and conflict detection apart. The matrix gains the
  hand-chosen R-3.4.1-01 (stage 5, Rust harness; roadmap D29).
- 2026-10-19 (thirteenth revision, Foundation and Companion, after the owner's review of mailbox
  admission, approved by them): mailbox capacity and admission outcomes. The new Foundation
  §15.10 gives every mailbox a finite admission capacity, bounds a mailbox created without a
  declaration by a published default with rejecting admission, and lists the outcomes a send ends
  in before acceptance — accepted, mailbox full, waiting, actor unavailable, resource failure,
  validation failure; runtime admission resources are never waited for. §15.1 names capacity
  among the admission conditions; §27.6.2 counts accepted actor messages and requires published
  capacities; §27.6.10 gains a message-acceptance row. Companion §3.1, §3.6 and §3.7 follow, and
  §6 requires three tests. Row 1 of §27.6.10 keeps its wording (a reworded row would have
  withdrawn X-27.6.10-01; the message case is the new row). New rows C-6-017 to C-6-019 and
  X-27.6.10-08 (stage 3, built as slice A14; roadmap D30).
- 2026-10-19 (fourteenth revision, after the owner's review of the stop-the-world collector,
  approved by them): collection cost under parallel execution. The new §29.1 notes that a
  stop-the-world pause grows with the live heap and the root set, not with the workers, while
  collections grow more frequent with the aggregate allocation rate, so collection bounds
  parallel speedup; conformance requires no concurrent, parallel or incremental collector, but a
  parallel implementation should measure the cost. Runtime structures are roots — accepted
  obligations including actor messages, grant, lease, footprint and endpoint state, transaction
  logs, checkpoints, read records and witnesses, speculative state — and their contribution
  should follow live obligations, not declared capacities or past peaks; a transaction family
  keeps its evidence until publication or abort; bounded admission capacities bound these roots.
  §34.4 measures collection apart. No §34.3 bullet changed (roadmap D31).
- 2026-10-20 (revision after the owner proposed combining ADR-019's two options for exceptions at
  the abort boundary, approved by them): §18.1 now states which exceptions cross an abort boundary.
  A `Warning` or `Notification` that no handler within the transaction accepts does not cross: its
  handler search ends at the boundary and its default action runs at the signal point within the
  transaction (§16.6). A handler within the transaction may forward the exception it handles with
  `pass`, `outer`, or `signal`, and a forwarded exception that no further handler within the
  transaction accepts crosses under §18.2. Every other exception that no handler within the
  transaction accepts crosses under §18.2. §34.3 gained F-34.3-229 (an unhandled warning or
  notification leaving its transaction running) and F-34.3-230 (a forwarded warning aborting the
  transaction and arriving outside non-resumable), both stage 5 (ADR-019 open question 9; roadmap
  D33).
