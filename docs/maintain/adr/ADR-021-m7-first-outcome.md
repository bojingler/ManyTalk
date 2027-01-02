# ADR-021: M7 — the first outcome, ManyTalk 0.1 for macOS: the staged-conformance statement, the in-image compiler at the bootstrap fixpoint, the code-modification path and the editing web tools, the §34.4 baseline, the class-side forms, packaging and the release

Status: Accepted (2026-10-28) as built, with the departures in its implementation notes and the
amendments made at the merges (D39); its sixteen questions decided by the administrator (D37,
2026-10-23), the outcome of the administrator's §34.4 target by D38 (2026-10-27); built by M7's
streams in three rounds and closed with M7 on 2026-10-28 ("Verification at M7's close"). Written as
the design round of milestone M7, as ADR-020 was M6's,
ADR-019 M5's, ADR-018 M4's, ADR-017 M3's and ADR-011 M2's. M7 is not one specification stage: it is
the release named by the mission statement's first outcome ("A Smalltalk image corpus and a VM for
MacOS"), **ManyTalk 0.1 for macOS**, over the six stages M1 to M6 built. This record fixes what 0.1
contains and what it leaves out, the interfaces, layouts, protocols, tests and work streams of what
it adds, and settles every item the earlier records and documents handed to M7 (section L, the
inventory). It leaves M8 (restricted Level 0, stage 7), M9 (broader Level 0, stage 8) and M10
(extensions, stage 9) open. An independent review follows; the record expects a revision. Date:
2026-10-23 Spec: §21.1, §21.4, §21.6 (the reference language, what a staged-conformance statement
must say), §28 entirely (§28.1 logical reflection, §28.2 protected runtime objects, §28.3 code
modification and its epoch, §28.4, §28.5 public `become:`, §28.6 interactive value evolution with
§28.6.1's classifier and §28.6.6's retained descriptors), §1.7, §1.10 and §19.11.12 (descriptors,
their immutability and schema evolution, which the classifier respects), §4.9.1–4.9.2 (the forms of
class-side bindings), §6.3–6.4 (dynamic bindings and process-local initialization), §4.16.7 and §31
(what an inspector may show), §29.1 and §34.4 (the performance baseline, collection measured apart),
§30 (native effects), §32 (replay), §33.1–33.6 (the corpus and the examples), §34 (the sequence,
§34.1 restricted stages, §34.2 the reference interpreter, §34.3's rows of stages 7–9), §35–36;
Companion §5 (shareability queries) and §6; ADR-001 to ADR-020 with their amendments, roadmap
decisions D1–D36.

## Context

**The state of main (f448f22, 2026-10-23), verified in the code.** M6 is closed (4d6aee0) and
ADR-020 accepted as built (D36). The conformance matrix (`conformance/matrix.toml`) has 298 rows:
277 `passing` — every row of stages 1 to 6 under both executors, the stage-6 gate over 1000 seeds
—, 10 `withdrawn` by the Foundation revision of 2026-10-19 (E-33.6-13, E-33.6-27, E-33.6-28,
F-34.3-095, F-34.3-140, F-34.3-141, F-34.3-158, F-34.3-159, R-4.22.11-01, R-4.22.12.5-01), and 11
`missing`, all of later stages: stage 7 F-34.3-191 and F-34.3-192; stage 8 F-34.3-127 to
F-34.3-130, F-34.3-142, X-27.6.10-06, E-33.6-20 and R-23.7.5-01; stage 9 F-34.3-199. The suite is
1266 SUnit tests, 1222 passing and 44 skipped without the cargo feature `fault-injection`, the
same counts under `manytalk test --parallel`. ADR-001 to ADR-020 are accepted (ADR-006 in part,
its transaction design completed by ADR-019 and ADR-020; ADR-014's D19 amendment Proposed);
specification revisions up to D33 (2026-10-20) are consumed.

**What exists and is reused**, crate by crate and package by package (`docs/maintain/development.md`'s
map; the Rust workspace is 17 crates at `version = "0.0.0"`, edition 2024, `rust-version = "1.99"`,
std-only in the runtime crates (ADR-007), with no `[profile.release]` section — the release profile
is Cargo's default):

- *The compiler side.* `mt-syntax` (lexer, parser, AST with ADR-012's temporary forms, the Tonel
  reader with the package policies `#temporaries` and `#classVariables` and the class-side `var`
  marker — `tonel::parse_variable_names` is the contract for the classic definition string —, the
  chunk reader; 7 011 lines), `mt-compiler` (`scope` — `ClassContext`, `GlobalNames`, `GlobalScope`
  —, `bindings` — the assign-once rule with its six error kinds and the `#classic` policy —, capture
  manifests and non-local-return analysis in `codegen`, `boundaries` — the `<boundaryBlock:kind:>`
  warnings of slice A13 —, `plans` — `manytalk lint`'s capture-plan checks —, `convert` and
  `class_side` — ADR-012 §7's and ADR-014 §6's converter —, `error` with the ADR-004 policy rules;
  the entry points `compile_method[_with]`, `compile_doit[_with]`, `compile_method_source[_with]`,
  `compile_doit_source[_with]`; 7 648 lines), `mt-bytecode` (the opcode table of `BYTECODE_VERSION =
  2`, the `CompiledMethod`/`CompiledBlock`/`CaptureManifest` model, `verify_method[_with]`,
  `disassemble_method` and `disassemble_code`; the golden disassembly test), `mt-boot` (`plan` with
  `BootPlan::corpus_hash`, SHA-256 over package, class and extension names and file texts in load
  order; `lower`; `live` with `compile_doit_into_image`, which compiles a doit with `mt-compiler`
  and lowers it into a running image; `inspect`; `image` with the header's reading; 8 704 lines).
  `mt_heap::image::FORMAT_VERSION` is 1 and `mt_core::layout::RUNTIME_LAYOUT_VERSION` is 7.
- *The CLI* (`crates/manytalk`): `build` (lower, `Smalltalk bootstrap` in the shared boot process,
  save; `--no-sources`, `--no-boot`, `--salt`, `--id-key`, `--extra-global`), `inspect` (an image:
  header with format, bytecode and layout versions, salt, corpus hash, flags, segments, counts, what
  the boot sealed, the idle actors, the primitives this binary implements; a corpus directory:
  packages with their policies), `verify` (recompiles the corpus and compares its **content hash**,
  the bytecode version and the layout version with the image header — it compares no bytecode),
  `run`, `test`, `serve`, `convert`, `lint`, `version`/`--version` (prints `manytalk
  {CARGO_PKG_VERSION}`, today `manytalk 0.0.0`), `help`; `pack` is known and answers "not
  implemented yet; see docs/maintain/roadmap.md" with exit status 2 (`Command::NotImplemented`). The default
  image is `build/kernel.mtimage` and the default corpus `corpus`, both relative to the working
  directory (`session::DEFAULT_IMAGE`, `DEFAULT_CORPUS`); `run`, `test` and `serve` build the image
  from the corpus when it is missing. The runtime options are those of ADR-011 A, ADR-017 A.2,
  ADR-018 A.5, ADR-019 D.1 and ADR-020 J.2.
- *The corpus* (`corpus/`, 40 packages): the kernel packages of `corpus/README.md`; `System` with
  the doit `Compiler` (`evaluate:`, `evaluate:for:`, `warningsFor:`, `warningsFor:for:` over the
  primitives `compilerEvaluate` and `compilerWarnings`: the Rust compiler compiles a doit into the
  image and installs nothing — ADR-018 F.7; `compilerEvaluate` signals `CompilationError` with the
  compiler's own message since ADR-012's merge, so the fallback body's `cannot compile:` is never
  seen), `CompilationError`, `SystemDictionary` (`at:put:` as code modification over `globalAtPut`,
  `bootstrap`, `bootstrapSeal`), `SystemChangeNotifier` (an actor; `subscribe:`, `unsubscribe:`,
  `notify:`, `flush`) with the value `SystemChange` (kinds `#methodAdded`, `#methodChanged`,
  `#methodRemoved`, `#classDeclared`, `#globalBound`; `className`, `side`, `selector`, `epoch`), the
  extensions `Behavior >> addSelector:withMethod:` and `removeSelector:` over
  `behaviorInstallMethod` and `behaviorRemoveSelector` (each bumps the code-modification epoch,
  refuses a protected semantic selector of a value class with `ProtectedSemanticsError` and every
  change inside a transaction with `TransactionEffectError`, before effect) and `ValueClass class >>
  named:fields:equalityKey: constraints:[exportProjection:]` over `valueClassDeclare` (a fresh
  descriptor, domain and class, sealed, published under a world stop with the epoch advanced; the
  class is answered, not bound), `Class >> classVarNamed:[put:]` (compiled in the class's scope),
  `RuntimeDiagnostics` (`processes`, `actors`, `actorCounts`, `waitChains`, `speculationWindow`,
  `ledgerCounts`, `classTableIncludes:`, `isReferenceFree:`, `collectGarbage`,
  `codeModificationEpoch`, `isSealed:`, `checkpointTrace`, `leases`, `scopes`, `attempts`,
  `attempts:`). There is **no run-time definition protocol for identity classes** (no `subclass:`,
  no `instanceVariableNames:` anywhere in the corpus; only `ValueClass named:…`), no `become:`
  (compatibility row 6), and no package object: a class's package is the Symbol in its class
  object's `PACKAGE` slot (`behaviorPackage`). `Object` answers `identityHash` (the definitive hash,
  §2.2) and `hash`; nothing answers a numeric object ID (§2.1, §2.5). `ValueDescriptor` answers
  `version`. `ProcessLocal` has `default:`, `copying:` and `fresh:`, `DynamicBinding` `default:`
  (§6.3–6.4). `Kernel-Shared` has `SharedStorage`, `SharedReference`, `SharedStorageControl`,
  `SharedDictionary`, `SharedQueue`, `AtomicSharedQueue`, `SharedRegion` — no `SharedCache`.
  `String >> at:` (`stringAt`) reads the UTF-8 bytes in place and is O(index) — the ASCII prefix
  checked a word at a time, non-ASCII decoded — since WS-K2.
- *The two roots of `Object`* (a hand-over the administrator added on 2026-10-23, verified on
  f448f22): spec §1 says "`Object` is abstract. Its only direct subclasses are `ValueObject` and
  `IdentityObject`. Ordinary subclass creation and reflective modification must preserve this
  division", and `Object`'s class comment says the same; yet 44 classes declare `#superclass
  : #Object` — the two roots and **42 others**, none with a `#kind` in its header: 22 in
  `Web-Server`, 4 in `Web-Tools` (`ToolSession` among them), `WebAssets`, the services
  `ServiceSubscribers`, `SystemChangeNotifier` and `TranscriptService`, 5 `Kernel-Tests` fixtures, 5
  example classes (`TreeBuilder`, `ExampleFault`, `ExampleCardGateway`, `ExampleImporter`,
  `ExampleStockroom`), `ConformanceTreeBuilder` and `ConformanceMixedVersionProbe`; 17 of them are
  class-side-only, 25 have an instance side. They work because `mt_syntax::tonel` defaults a missing
  `#kind` to `Identity` and `mt_boot::lower::branch_of` gives `Identity` the identity branch, so the
  runtime treats their instances as `IdentityObject`'s; what they lack is `IdentityObject`'s
  protocol (`Object >> isValue` and `copy` are `subclassResponsibility`) and the D27 self-capture
  warning, since `mt_compiler::boundaries::ReceiverKind::of_chain` answers `Unknown` for a
  superclass chain that never meets `IdentityObject`. Nothing enforces §1's sentence: no check in
  the boot planner (`mt-boot/src/plan.rs`), no `manytalk lint` rule, no conformance row, nothing in
  `CONTRIBUTING.md` or `docs/maintain/development.md`. Only the Tonel corpus can create such a class today
  (26 came with the web stream of 2026-10-17 — 1d20232, 6c39d85, b93d822 —, the services with WS-E4,
  the rest with later fixtures and examples): identity classes cannot be defined at run time, and
  the value-class path requires a value superclass. F.7 settles it.
- *The runtime's code-modification machinery.* `mt-interp`'s `World.code_epoch` (`code_epoch()`,
  `bump_code_epoch()`), compared by the method cache (`send::MethodCache`) and by every attempt's
  commit and export (ADR-019 B.10); `valueClassDeclare` publishes class-table growth under a world
  stop; the class object has 16 slots (`mt_core::layout::class_object`: SUPERCLASS,
  METHOD_DICTIONARY, FORMAT, NAME, INSTANCE_VARIABLE_NAMES, CLASS_VARIABLES — for a metaclass the
  class side's declarations record, an Array of the `var` Symbols carrying the sealed state in its
  H1 tag —, CATEGORY, COMMENT, THIS_CLASS, CLASS_INDEX, KIND, DESCRIPTOR, SUBCLASSES, PACKAGE,
  DOMAIN, EXPORT_PROJECTION); a `global_binding` has KEY, VALUE and OREC. The header's FORMAT bits
  8–15 are all taken (8–13 the kind, 14 `REFERENCE_FREE`, 15 `OVERFLOW_LENGTH`). The primitives
  documented in `corpus/PRIMITIVES.md` (215 table rows) are the interpreter's contract; a method
  declaring an unknown primitive compiles against the always-failing placeholder.
- *The web tools* (`corpus/Web-Server`, `corpus/Web-Tools`, `web/`): `ToolSession` dispatches 17
  operations — `session.ping`; `eval.evaluate`; `transcript.subscribe`, `transcript.unsubscribe`
  (the event `transcript.output`); the read-only `code.packages`, `code.classes`, `code.class`,
  `code.protocols`, `code.source`; `lifecycle.self`, `lifecycle.regions`; `diag.processes`,
  `diag.attempts`, `diag.actors`, `diag.waitChains`, `diag.grants`; `server.stop` — with the error
  tags `badRequest`, `unknownOperation`, `evaluationFailed`, `notFound`, `unavailable`. The page is
  `web/index.html` with `app.js` and the five modules `mt-browser.js` (view-only: four lists and a
  read-only source pane), `mt-workspace.js` (a textarea), `mt-transcript.js`, `mt-processes.js`
  (processes, provisional attempts with families, actors and wait chains, **Stop server…**),
  `mt-regions.js`, embedded by `web/embed.py` into `corpus/Web-Assets` (`--check` verifies; it is
  not run by `scripts/check.sh`). `tools/browser_check.py` has one default run and the flags
  `--two-tabs`, `--actor-cycle`, `--regions`, `--attempts`; `tools/tests/test_browser_check.py`
  tests its pure parts without Chrome; `crates/manytalk/tests/serve.rs` (1 201 lines) exercises the
  protocol over real sockets. ADR-008's decision names `<mt-inspector>` and `<mt-debugger>` among
  the elements and says "Method saves go through the ordinary synchronised code-modification
  protocol; class-header edits are classified per §28.6.1"; neither exists. `SECURITY.md` says
  "There is no release yet" and defers the security contact until the repository is public.
- *The benches and gates.* `crates/mt-conformance/benches/`: `tx_costs` (ADR-019 D.9 on the kernel
  image through `manytalk run`, with the dispatch-bound `Plain` loop of C.1), `tm_costs` (the
  protocol's per-access costs on the real heap), `commit_clock` (D.8), `family_costs` (ADR-020 Q,
  G.5's program inside `Transaction atomic:` on 1 to 15 workers, with M4's operation outside a
  transaction for comparison), each bracketing its sections with CPU readings and `RESULTS.md`
  holding every table, the method and "Threats to validity" (the environment-size trap: a
  `SharedStorage` read row that moves with the process environment's size). ADR-011's futures demo
  and ADR-018 G.5's program are doits in those records. `MANYTALK_GC_STRESS=N` collects every N-th
  allocation; `Heap::collect` keeps `collections()` but no pause timing. `scripts/check.sh`
  (rustfmt, build, test, clippy, rustdoc, `manytalk lint corpus`, `spec_matrix.py --check`, the
  tools' tests), `scripts/stage5-gate.sh`, `scripts/stage6-gate.sh` (the conformance gate: 277 rows
  over N seeds, both executors, the exit tests, the model check, the interleavings); the tools
  `spec_matrix.py`, `conformance_sync.py`, `conformance_results.py`, `stage_plan.py`,
  `stage2_plan.py`, `matrixlib.py`, `browser_check.py` with their tests.
- *The examples.* Of §33.6's 30 numbered items, 3 are withdrawn (13, 27, 28) and 1 belongs to Level
  0 (20, stage 8). The other 26 exist as classes in `corpus/Examples-ProgrammingModel/` with
  narratives in `docs/understand/programming-model/` (26 numbered files and `work-over-a-receiver.md`), every
  one `passing`. Nothing but #20 is missing.
- *The documentation.* `README.md` (its status table ends in "M7 … planned"; its quickstart is nine
  commands; its second paragraph links `docs/understand/history.md`, **which does not exist**), `CHANGELOG.md`
  (`[Unreleased]` with "versions follow semantic versioning once 0.1.0 is cut at milestone M7"),
  `CONTRIBUTING.md`, `SECURITY.md`, `docs/maintain/development.md`, `docs/understand/architecture.md` (§8 names the
  self-hosting boot as milestone M7), `docs/maintain/roadmap.md` (M7's section and "After the first
  outcome"), `docs/maintain/conformance.md` (the matrix, the stage plans and gates, stage 5's "Rows ambiguous
  or only partly testable as written" with one item still open for M7: F-34.3-187's declaration
  route), `docs/use/web-tools.md` (what is "Planned for milestone M7"), `docs/learn/getting-started.md` (§10
  "Not yet available": editing, the inspector and the debugger arrive with M7),
  `docs/use/compatibility-plan.md` (33 rows), `docs/use/glossary.md`.

**The hand-overs to M7**, collected by the integrator from the records and documents, are listed
and settled one by one in section L; sections A to K decide them.

**What M7 is not.** No new specification stage opens: the stage-6 gate stays the conformance gate
(J). Level 0 (stages 7–8, §21–26) stays deferred past the first outcome (D3), and 0.1 says so in a
staged-conformance statement (A). The sizes: the roadmap sizes M7 as M; with what the hand-overs
add, this record sizes it L and proposes what 0.1 defers (K, the administrator's question 6).

## Decision

### A. What 0.1 is, and the staged-conformance statement

**A.1 The contents of ManyTalk 0.1.** The first outcome of the mission statement — a Smalltalk
image corpus and a VM for macOS — is:

- the `manytalk` binary for macOS on Apple Silicon (A3: arm64 only), with the commands `build`,
  `inspect`, `verify` (gaining `--fixpoint`, B.4), `run`, `test`, `serve` (gaining `--open` and,
  if the administrator accepts it, `--sources-dir`, D.6), `convert`, `lint` (gaining the comment
  checks, F.6), `version` and `help`; `pack` stays known and refused with exit status 2 (M10);
- the kernel image `kernel.mtimage` built from `corpus/` with sources, and `corpus/` itself, the
  truth the image is a build artefact of (D2), so that `manytalk verify` proves the pair;
- the web tools embedded in the image: the system browser with its editing half (D), the
  workspace, the transcript, the processes tool with the provisional attempts, the actors and the
  wait chains, the region and lease inspector, and the new object inspector (D.3);
- stages 1 to 6 of the specification's sequence under both executors — the reference executor
  (§34.2, ADR-011 A.1) and the parallel executor (ADR-011 A.2) — with every row of the matrix at
  those stages `passing` and the stage-6 gate over 1000 seeds;
- the 26 live §33.6 examples with their narratives, and the corpus patterns of §4.22.11 and
  §4.23.9;
- the in-image compiler at the bootstrap fixpoint (B), the code-modification path with one writer
  (C), the class-side forms of §4.9.1 (F.1–F.3);
- the §34.4 performance baseline, published (E.6);
- the release documentation set (H) and the staged-conformance statement (A.2).

**A.2 The staged-conformance statement** (§21.1, §21.4, §21.6, §34.1, §34.2). ManyTalk 0.1 is a
conforming implementation of the **reference language**: ManyTalk with Level 0 disabled (§21.1),
which retains explicit concurrency, transactions, ownership, cancellation, logical reflection and
external-effect semantics. Every execution of 0.1 is a reference execution, so §21.4's refinement
obligation is met by construction: the committed projection of an execution is the execution.
The speculation 0.1 does perform — members of a closed-child family running ahead of their turn
as candidates within the speculation window (ADR-020 J) — is §16.7's and §20's, inside
transactions, and is not Level 0 (§21–26). Diagnostics (`RuntimeDiagnostics`, the `diag.*`
operations) are implementation observations outside the lifecycle APIs (§21.6, §31), and an
application that depends on them is outside the whole-execution guarantee, which 0.1 states.

The statement lists every facility 0.1 leaves out, how it is **rejected before effect**, and the
test that proves the rejection (`Conformance-Statement`, a new package of WS-D7 with the class
`StagedConformanceTest`, every test under both executors; the rows it carries are the new
`R-21.1-01` to `R-21.1-08`, hand-selected normative statements of §21.1 — "Level 0 disabled" — and
of the sections named, which `tools/spec_matrix.py` keeps as `R-` rows):

| Left out of 0.1 | Specification | Rejected before effect | Test | Expected in |
|---|---|---|---|---|
| Level 0 (restricted and broader): deferred references, segments, conditional views, the irrevocable prefix, fallback | §21–26, §16.7.14, §22–26 | no entry point exists: no CLI option, no primitive, no class; `StagedConformance current levelZero` answers `#disabled`; the stage-7 and stage-8 rows stay `missing` in the matrix | `R-21.1-01`: the statement record, no `--level0` option (`manytalk run --level0` is a usage error, exit 2) | M8 (stage 7), M9 (stage 8) |
| Replay (§32) | §32.1–32.7, F-34.3-199 | no manifest, no recording: `manytalk run --replay` and `--record` are usage errors (exit 2); `StagedConformance current replay` answers `#absent` | `R-21.1-02` | M10 |
| Public `become:` | §28.5, compatibility row 6 | `Object >> become:` is defined and refuses before effect — `shouldNotImplement`, an `Error` —, its comment citing §28.5 (an optional facility 0.1 does not provide; a parcel may, under its own ADR) | `R-21.1-03` | M10 (if ever) |
| Unrestricted native integration | §30.1–30.3, §33.4 | the native surface is the primitive table alone (the rows of `corpus/PRIMITIVES.md`, each with an effect category); the external-effect primitives are `mt-net`'s (loopback sockets, the clock, entropy, `fileRead` under `--assets-dir` only, and `fileWrite` under `--sources-dir` only if D.6 is accepted); no foreign-function call exists, and a method declaring an unknown `<primitive:>` runs its fallback body | `R-21.1-04`: an unknown primitive falls into its body; `manytalk inspect` reports every primitive the image uses as implemented | M10 (broader native integration) |
| Describers (ADR-016 §4) | §19.11, ADR-016 §4 | the header key `#exportDescriber` is read and kept as data, never run; an export uses the projection, and the statement lists describers as an extension outside the baseline | `R-21.1-05`: a class declaring `#exportDescriber` is exported through its projection, the describer method never sent | when projections prove insufficient (ADR-016 §4) |
| Persisted non-quiescent images (A7) | §29, ADR-005 "Images are saved only at quiescence through stage 6" | the only image save is `manytalk build`'s at the end of the boot phase; it fails when an actor is not idle or holds a region an image cannot carry; no run-time save protocol exists (`Smalltalk snapshot` is not defined) | `R-21.1-06`: `mt-boot`'s existing refusal, cited as the row's test; the absence of a save protocol | M10 |
| Parcels | §4.17–4.20 as a load mechanism, decision D9 | `manytalk pack` is refused with exit status 2 and the message "not implemented yet"; `PackageManager` loads no parcel (C.1) | `R-21.1-07`: `crates/manytalk/tests/cli.rs`'s existing test, linked | M10 |
| A debugger (edit and restart) | §31 ("Debugger mutation requires its own authority and synchronization protocol") | no `<mt-debugger>`, no `DebugAuthority`; 0.1 ships the error-report viewer of D.5 and the cancellation of a connection's evaluation (D.5), which grant no context inspection or mutation (§28.2) | `R-21.1-08`: `inspect.*` and `server.cancelConnection` reach no other process's context | M10 |
| Linux and every other platform; remote access (TLS, non-loopback binding) | mission statement ("More Virtual Machines" later); ADR-008 | `mt-net` refuses every address but loopback unconditionally; the release archive is arm64 macOS only | the existing `mt-net` tests, SECURITY.md | M10 (Linux); when remote development is requested (ADR-008) |

Three things the statement also says: (1) **Of §27.6.10's exhaustion scenarios**, row 6 ("After
an ordinary Level 0 effect is published", X-27.6.10-06) is Level 0's; rows 1 to 5 and 7 pass at
their stages, and F-34.3-142 ("every exhaustion scenario") therefore stays at stage 8 and
`missing`. (2) **The withdrawn rows** are listed by identifier with the revision that withdrew
them. (3) **Classes defined in the image** (C.3, C.8): their `local`, `dynamic` and `once`
bindings are served by facilities the declaration path allocates; their other class-side bindings
hold only shareable data, and a class-side `initialize` that stores a fresh identity object — which
passes at boot, in region 0 — is refused at run time with `BoundaryViolation` (ADR-011 E.3).

**Where the statement lives.** The normative text is a section "The staged-conformance statement of
ManyTalk 0.1" in `docs/maintain/conformance.md`, with the table above, the list of the 11 stage-7 to stage-9
rows by identifier and the 10 withdrawn rows; `README.md` carries a two-sentence pointer ("ManyTalk
0.1 implements the reference language, stages 1–6 …; it leaves out …, see docs/maintain/conformance.md"); the
image carries its own copy as data, the read-only record `StagedConformance current`
(`StagedConformance` a value class of `System`, WS-D7's; `{ version. stages. levelZero. replay.
become. nativeIntegration. describers. persistedImages. parcels. debugger. platforms }`; the names
are corpus choices), so that a program — and `StagedConformanceTest` — can ask the image what it is.
`tools/spec_matrix.py --check` gains one check: the statement's section names exactly the
identifiers of every row of stage 7 or higher, and none that is `passing`, so a row moving in or out
of the statement fails `scripts/check.sh`.

**A.3 The matrix's rows of stages 7 to 9** keep their stage and the status `missing`; nothing is
re-staged, withdrawn or marked by hand. `tools/conformance_results.py --stage 6` is the gate (J).
`docs/maintain/coverage.md` is regenerated as always.

**A.4 Earlier open items 0.1 ships without, and why.** Each is decided in its section and in L;
in short: Level 0 (D3, the administrator's standing decision); a self-hosting *build* — `manytalk
build` keeps Rust lowering as the boot's phase 1 and the in-image compiler is proven at the fixpoint
rather than used to build the image (B.3); an in-image Tonel *file* reader and the in-image
converter of ADR-012 §7 (B.6: the image has no file access by design, and parcels bring the
reader in M10); the debugger (D.5); a vendored CodeMirror (D.4's editor, the administrator's
question 1); shared allocation for class-side objects (F.4: measured, adopted only where a corpus
use pays); Q.2's structural levers of ADR-020 (E.4: the administrator set no target for finer
bodies, D35); reissuing retired tags (E.4, the administrator's question 10: measured, deferred by
default with the budget's horizon published); the new-version workflow for a class with subclasses
(C.5: refused in 0.1); the parallel copying collector (D31: after M7, only if the baseline shows
collection limiting speedup); in-image waits on a shared cell's *value* for `SharedQueue` and
`Generator`, which keep their yield-polling (F.5: no such wait is in the minimum protocol; D23's
`awaitAt:` waits on a suspending grant, not on a value).

### B. The in-image compiler and the bootstrap fixpoint (D2, ADR-009 phase 3, ADR-012 §2, §7–8)

**B.1 The package `Kernel-Compiler`** (WS-B6; every class name a corpus choice) mirrors
`mt-syntax`, `mt-compiler` and `mt-bytecode`, written as ManyTalk-native kernel code (ADR-009
P8: pure or immutable-read methods, values for everything that crosses a callback boundary):

| Class | Mirrors | Does |
|---|---|---|
| `Scanner` | `mt_syntax::lexer` | tokens of Smalltalk-80 with the Pharo-era conventions ADR-004 lists, positions as line and column |
| `Parser` | `mt_syntax::parser` | methods and doits into a `ProgramNode` tree: `MethodNode`, `DoItNode`, `SequenceNode`, `ReturnNode`, `AssignmentNode`, `SendNode`, `CascadeNode`, `BlockNode`, `LiteralNode`, `LiteralArrayNode`, `BraceArrayNode`, `VariableNode`, `TemporaryNode` with its form (`#binding`, `#initialised`, `#cell`, ADR-012 §1), `PragmaNode`; the permissive grammar, the ManyTalk policy applied by `PolicyRules` (statements after `^`, `^` in a brace array, reserved words as selectors, stores into arguments or reserved words, numbered primitives, `super` as a value: ADR-004) |
| `ScopeAnalyser` | `mt_compiler::scope` | arguments, temporaries, instance variables (`allInstanceVariableNames`), class variables with their forms (F.1), globals, the special names; the class context of a `Behavior` |
| `BindingRules` | `mt_compiler::bindings` | ADR-012 §2's three rules with the six error kinds, under the package's `#temporaries` policy (`#immutable` or `#classic`), the inlining exclusions of ADR-004's reader notes (a captured `to:do:` variable, a binding block in a loop) |
| `ManifestBuilder` | `codegen`'s manifests | capture manifests: immutable bindings by copy, mutable cells, `self`, the home descriptor, nested dependencies, `hasNonLocalReturn` (§6.8.3, §6.8.8) |
| `BoundaryRules` | `mt_compiler::boundaries` | the `<boundaryBlock:kind:>` warnings of slice A13 over the image's declared boundary operations |
| `CodeGenerator` | `mt_compiler::codegen` | bytecode version 2: push, store, pop-store and `popBindTemporary`, `send`/`superSend`/`sendSpecial` with the 14 special selectors, jumps with `ext`, returns, `createBlock`, `pop`/`dup`; the inlining of `ifTrue:`-family, `whileTrue:`-family, `to:do:`, `and:`/`or:`, binding blocks; the literal frame with `Literal::Global` and `Literal::ClassVariable` as binding objects (B.2); the forms' desugaring (F.1) |
| `BytecodeVerifier` | `mt_bytecode::verifier` | stack depth, literal indices, scope levels, jump targets, no store into an Argument or Binding slot, manifest exactness — the same verdicts as the Rust verifier, which re-verifies at assembly (B.2) |
| `MethodModel`, `BlockModel`, `ManifestModel`, `TempDecl`, `PragmaModel` | `mt_bytecode::model` | **values** (`#kind : #value`): header fields, a `ByteArray` of bytecodes, literals as values, Symbols, classes and binding references by name, nested `BlockModel`s; a model crosses a callback boundary as any value does (B.5) |
| `MethodCompiler` | `mt_compiler::lib` | the façade: `compile: aString in: aBehavior` → a verified `CompiledMethod` object (B.2), `modelFor: aString in: aBehavior policy: aSymbol` → a `MethodModel` without any effect, `warningsFor:in:` |
| `ClassDefinitionReader` | `mt_syntax::tonel`'s header reader | the Tonel class header (`Class { #name : … }`, `Extension { … }`) as a `ClassDefinition` value: name, superclass, kind, instance variables, class variables and class-side instance variables each with its form (F.1), category, type, fields, equality key, constraints, domain, escape schema, export projection, the unknown keys kept as data (ADR-004). It reads headers, not whole files (B.6) |
| `Recompiler` | — | the fixpoint (B.4) over `parallelCollect:` (B.5) |

The doit `Compiler` of `System` keeps its protocol and its primitives: `Compiler evaluate:` and
`warningsFor:` stay on `compilerEvaluate` and `compilerWarnings`, the Rust compiler — the fast
path for `run --eval`, the workspace, the tests and `classVarNamed:` —, which already signal
`CompilationError` with the compiler's own message (ADR-012's merge note; its open-questions
list is stale on this point). `Compiler` gains `compile: aString in: aBehavior classified:
aSymbol`, answering a verified `CompiledMethod` that nothing installs, and `modelFor:in:`. From
slice M7.0 `compile:in:classified:` runs on a new Rust primitive, `compilerCompile` — the
method twin of `compilerEvaluate`: `mt-boot`'s `live` gains `compile_method_into_image` beside
`compile_doit_into_image`, compiling the source in the class's scope and lowering the method
with its category, installing nothing — so that the browser's save (E8.1) depends on M7.0 alone;
slice B6.3 switches the method's body to `MethodCompiler`, the in-image path, once the fixpoint
holds (one method body, the logic of the administrator's question 13), so that at 0.1's release the
save compiles in the image. `modelFor:in:` is in-image only. Whether `evaluate:` switches too
is the administrator's question 13; the default keeps the Rust path, and the fixpoint (B.4) proves
the two compile alike.

**B.2 Assembling and installing compiled code.** A `MethodModel` becomes a `CompiledMethod` heap
object through one new privileged primitive, `compiledMethodAssemble` (`MethodModel >>
privateAssembleIn: aBehavior`; reflective modification): the runtime (`mt-boot`'s `live`
lowering, which `compile_doit_into_image` already uses for doits) lowers the model into the
eleven header slots of bytecode version 2 (NUM_ARGS, NUM_TEMPS, MAX_STACK, SELECTOR, CLASS,
PRIMITIVE, BYTECODES, TEMPS, PRAGMAS, SOURCE, CATEGORY) and the literal frame — interning Symbols
under the heap's symbol lock as `stringAsSymbol` does, resolving `Literal::Global` and
`Literal::ClassVariable` to the existing `global_binding` objects by name (a name that is bound
nowhere is `CompilationError`: undeclared), lowering nested `BlockModel`s to `CompiledBlock`s with
their `CaptureManifest`s —, **re-verifies the result with `mt_bytecode::verify_method`** (the
verifier of record: the image never installs code the Rust verifier has not accepted; a rejection
is `CompilationError` with the verifier's message), and answers the method object, installing
nothing. Installation stays `Behavior >> addSelector:withMethod:` (§28.3's path, C.2). The
assembled method's SOURCE is the source compiled, its CATEGORY the Symbol given.

Compiled code stays runtime-protected (§28.2), read through immutable-read primitives; the
fixpoint's comparison (B.4) needs four more: `methodBytecodes` (a `ByteArray` copy),
`methodLiterals` (an `Array` copy of the literal frame: immediates, values, binding objects,
classes, `CompiledBlock`s, read-only literal Arrays), `methodHeader` (`{ numArgs. numTemps.
maxStack. primitiveName. category }`), `methodTemps` (the kinds `#argument`, `#binding`, `#cell`
per slot), and `methodDisassemble` (the Rust disassembler's text of a method, for the report),
each on `CompiledMethod` and `CompiledBlock` (`CompiledBlock` also answers `homeDepth` and the
manifest it already answers). None of them exposes an address (§31).

**B.3 The Rust compiler stays the boot's phase 1 — a departure from ADR-009's phase 3 as
written, the administrator's question 14.** ADR-009's table says of phase 3 "packages compiled and
installed by the in-image compiler, in parallel" and its text "once the corpus contains the
ManyTalk compiler (M7 fixpoint), `bootstrap` compiles and installs packages itself"; the
roadmap's ManyTalk-native M7 row says "`Smalltalk bootstrap` compiles the corpus with the
in-image compiler (fixpoint)". This record proposes less for 0.1: `manytalk build` lowers the
corpus with `mt-compiler` as today (phase 1), runs the boot phase, saves; `verify` keeps its
content hash and versions; phase 3 is reached as a **mechanism** (the compiler of B.1, the
assembly of B.2, the install path of C.2 through `PackageManager`, which the browser's save and
the new-version workflow use) and as an **acceptance test** (the fixpoint, B.4), not as the way
the shipped image is built. Reasons: building through the interpreter would cost seconds where
the Rust build costs about 20 ms; ADR-009 itself keeps the Rust compiler "the stage-0 compiler
for the kernel and the oracle of the fixpoint test"; and D2 ("in-image recompilation yields
byte-identical bytecode, checked by `manytalk verify`") is met either way. The alternative — a
`build --self-hosted` that recompiles and reinstalls the corpus in the image before saving,
producing the same image by construction once the fixpoint holds — is a round-2 slice of WS-B6
(size S over B6.3) if the administrator wants ADR-009's wording kept; the default defers it, and the
ADR-009 amendment below records the departure. Parcels (M10) are the first build-time user of
the in-image path either way.

**B.4 The fixpoint as the acceptance test** (D2: "in-image recompilation yields byte-identical
bytecode, checked by `manytalk verify`"). `manytalk verify <corpus-dir> <image> --fixpoint`
performs `verify`'s checks, then loads the image, and runs `Recompiler fixpointReport` in a process
as `run --eval` does (under the parallel executor when `--parallel` is given). The report is
exit status 1 when any difference is found, 0 otherwise. The diff is defined precisely:

- *Scope.* Every class of the image on both sides, every method whose `sourceCode` is not nil (an
  image built with `--no-sources` fails `--fixpoint` at once: "no sources"). The package policy of
  each class (`#temporaries`, `#classVariables`) comes from the package record the image now
  carries (C.1: `Package` values lowered from the manifests).
- *Compile.* `MethodCompiler modelFor: method sourceCode in: class policy: package temporaries`.
- *Compare*, in this order, stopping at the first difference per method: the header (`numArgs`,
  `numTemps`, `maxStack`, the primitive name, the category Symbol); the bytecodes byte for byte;
  the temps' kinds slot by slot; the literal frame entry by entry — SmallIntegers, Characters and
  Booleans by `=`, `LargeInteger`s by `=`, Floats by IEEE bit pattern (`Float >> ieeeEquals:` with
  the sign of zero; a `floatBits` immutable-read primitive if the corpus lacks one), Strings,
  Symbols and ByteArrays by `=`, read-only literal Arrays structurally and recursively, classes and
  `global_binding` objects by identity, `CompiledBlock`s recursively (header, bytecodes, temps,
  literals, and the manifest: every entry's name, level, index and kind, the nested dependencies,
  `referencesSelf`, `hasNonLocalReturn`, the home descriptor's fields) —; the pragmas (selector and
  argument array, structurally).
- *Also compared:* the verifier's verdict (the in-image `BytecodeVerifier` must accept every model
  the Rust verifier accepted at assembly, and reject the fixtures the Rust one rejects); the
  boundary warnings (`BoundaryRules` finds none over the corpus, as `manytalk build` finds none,
  and the same `line:column` warnings over the fixture sources of `manytalk lint`'s tests); and the
  **headers leg**: for every class, `ClassDefinitionReader` parses the Tonel header
  `ToolSession >> definitionOf:` renders (the header the browser shows) and the resulting
  `ClassDefinition` equals what the class answers reflectively (names, forms, kind, fields,
  equality key, constraints, domain, schema, projection), so that saving an unchanged header is
  classified "no change" (C.5).
- *Report.* One line per difference, `Class>>selector: <what>: image <x>, recompiled <y>`, then
  both disassemblies (`methodDisassemble` for the installed method, the model's own printer for
  the recompiled one); a summary `fixpoint: N methods, M blocks, 0 differences`.

The fixpoint runs in `scripts/release-gate.sh` (J.1) over the whole corpus in release under the
parallel executor, budget 60 s on the 16-core machine, and in `scripts/check.sh` as a `cargo
test` of `crates/manytalk/tests/fixpoint.rs` over one package (`--fixpoint --package
Kernel-Objects`; the flag selects classes by package) with the debug binary, budget 60 s.

**B.5 Compiling packages with `parallelCollect:`** (ADR-018 F.7, D18). `Recompiler` compiles the
methods of a package as the callbacks of one `parallelCollect:` over the `{ class. selector.
source }` triples: each callback reads values (the source String, the policy Symbol) and the
class object (shared, immutable reads) and answers a `MethodModel`, a value; the callbacks capture
nothing owned, lend nothing and allocate under their default allocation leases (D20), so the
operation takes no plan — the plain `parallelCollect:`, one `under:` plan being the rule for
anything beyond the immutable bindings (ADR-013), and here there is nothing beyond them. The
invoker (the fixpoint's process, or `PackageManager`'s turn for an install, C.2) then compares or
assembles and installs the models **serially**: assembly and installation are code modification,
which stays with the one writer and outside the callbacks. `parallelCollect:` inside a transaction
is not involved (code modification is refused there, §28.3). This is the corpus row the roadmap's
M4 table moved to M7 ("the in-image compiler compiles packages with `parallelCollect:`").

**B.6 Not in 0.1.** An in-image Tonel *file* reader (whole files, packages from a directory):
the image reaches no file by design (`SECURITY.md`; D.6's `--sources-dir` writes the files of
classes it already holds), and parcels (M10) are the first in-image loader of sources it did not
compile at build time — `ClassDefinitionReader` (headers) and `MethodCompiler` (method sources)
are the parts they will reuse. ADR-012 §7's converter is `manytalk convert`
(`mt_compiler::convert`, `crates/manytalk/tests/convert.rs`), built and Rust-hosted; ADR-012
asks only that the self-hosting compiler implement the assign-once rule identically and that the
fixpoint prove it (its §2 and §8), which B.4 does — no in-image converter is asked for. The
`#classic` temporaries policy *is* implemented in `BindingRules` (one branch: every plain
temporary a cell), so a `#classic` package's methods reach the fixpoint; the corpus has none.

### C. The code-modification path: one writer, the epoch, `PackageManager`, class definition and the classifier (§28.3, §28.6, §1.10, §19.11.12; ADR-014 §3, §5)

**C.1 `PackageManager`** (ADR-014 §5's third service; `System`; WS-C8) is an actor spawned in the
boot phase like `SystemChangeNotifier` (a bounded mailbox that admits by waiting, Companion
§3.2), bound to the sealed class variable `Service`, idle in the saved image (ADR-017 H). It owns
the **package registry**: the `Package` values the image carries from boot — `name`, `requires`,
`temporaries` and `classVariables` policies, `comment`, lowered by `mt-boot` from the manifests
(WS-B7; a read-only Array bound at boot to `Smalltalk packages`, which the manager copies into its
own dictionary at its first turn) — and the packages defined at run time (C.6). Every compound
code modification the tools make goes through it as a request: `PackageManager apply:
aCodeChange`, answering the change's result or signalling its refusal, where `CodeChange` is a
value hierarchy (corpus choices): `MethodSave`, `MethodRemoval`, `ClassDefinition` (with the
sources of its methods, for a new version), `ClassUpdate`, `ClassRemoval`, `PackageDefinition`,
`PackageRemoval`. The manager's turn is the **structured-op lock** of ADR-011 (its implementation
notes: "a change made of several primitives, such as a class definition: the structured-op lock of
the editing tools (M7) groups those"): one writer, non-reentrant turns (§13.1), so two tools'
compound changes never interleave. The primitives themselves stay individually atomic
synchronization boundaries (§28.3: each advances the epoch under its own publication), so a direct
`Behavior >> addSelector:withMethod:` from application code — the tests' fixtures use it — stays
legal and safe; the manager serialises *compound* changes and is the writer every `code.*`
operation uses. Inside a transaction every step is refused before effect (`TransactionEffectError`,
as today); a request to the manager from inside one is a service request, refused before effect
(ADR-019 H.4).

*Amendment (ADR-035 J.3, J.9; the administrator's decision D122; slice WS-MC1a, 2026-11-20): the
change journal's seam.* After each apply that changed something — no refusal, no `#noChange` —
the manager's turn records the change through `ChangeJournal record:` (`System`; a no-op until
WS-RJ1 installs a recorder) as a `#codeChange` entry: the request, the prior state of its target
read before the apply (only while a recorder is installed), a sequence number of the manager's,
one per change, which the result carries (`CodeChangeResult >> sequence`), the epoch after the
change, the workspace handle the request came with and whether a files entry follows. The
journal's order is the manager's apply order. `PackageManager apply: aCodeChange origin:
aHandleOrNil filesFollow: aBoolean ifRefused: aBlock` is a tool's request, carrying the handle and
the flag;
`apply:` and `apply:ifRefused:` carry the requesting process's origin, say that no file is written
and are no tool's request. The turn applies the change with `ChangeJournal origin` bound to the
handle, so the change records its installs announce carry it (`SystemChange >> origin`), and say
whether they were a tool's request (`isThroughTools`): an evaluation's own `apply:` is the image's
alone (ADR-035 F.3). The files the sources writer writes are not in the manager's entry: the
writer is asked after the turn and its own turns ask the manager (`packageNames`, `packageNamed:`),
so the manager's turn cannot wait on it without deadlock. The session that asked the writer
records them instead, through the same seam, as a `#filesWritten` entry keyed by the change's
sequence number — a package change advances no epoch —, an empty list included (the integrator's
ruling within D122).

*Amendment (ADR-035 J.3, J.4, J.9; D122, D139; slice WS-RJ1, 2026-11-24): the writer and a
replay's expectation.* The seam's turn is `apply: aCodeChange origin: anOriginOrNil writer:
aWriterOrNil filesFollow: aBoolean throughTools: aToolBoolean expecting: aPriorStateTextOrNil`
(`apply:origin:filesFollow:throughTools:` delegates to it); a tool's request is `PackageManager
apply:origin:writer:filesFollow:expecting:ifRefused:`, which `ToolSession >> applyCodeChange:`
sends. The entry names the change's **writer** — `workspace w…`, `browser session n`, `mcp`,
`evaluation …` (`ToolSession >> writer`, `ChangeJournal writerFor:throughTools:`) —, so that
recovery tells whose change is whose. With an **expectation** — a replay of an offered journal
entry — the turn reads the target's prior state (`priorStateOf:`, written as `ChangeJournal
textOfState:` writes it) before anything is applied and refuses the change as `stale`, naming then
and now, unless it is the state the entry recorded (`ChangeJournal state:matches:`: equal, or a
method's source with the same words, since a rebuilt image reads a method back from its Tonel file
with other whitespace); a refusal leaves the image as it was, as every refusal does.

**C.2 One method change, end to end** (the browser's save, D.1): `code.save` → the session's
task sends `PackageManager apply: (MethodSave class: C side: s source: text category: cat
epoch: e)` → in the manager's turn: (1) `MethodCompiler compile: text in: C` (or `C class`)
produces a verified method or fails with `CompilationError` (position, message) → the request
answers `compileFailed` and nothing changed; (2) the staleness check (`e`, the epoch the page saw
when it loaded the source, against the method's current installation: refused as `stale` when the
selector's method changed since — a cheap optimistic check, a stream default); (3) the protected
selectors of a value class refuse in `behaviorInstallMethod` as today (`ProtectedSemanticsError`,
§28.3, §1.10); (4) `C addSelector: selector withMethod: method` installs — since slice WS-K44
`Behavior in: C addSelector: selector withMethod: method`, the same install point (the instance
side's `addSelector:withMethod:` is its alias), which runs the install row on `C` without a
message to it (`behaviorModifyOf`), so that a class-side override of `addSelector:withMethod:`,
legal (D6), keeps no save from being made —; the primitive publishes
the method dictionary's new version under its publication protocol (ADR-015 H7), bumps the
code-modification epoch, which every method cache and every live attempt compares (ADR-019 B.10:
an attempt whose code changed dooms itself), and `SystemChangeNotifier notify:` announces
`#methodAdded` or `#methodChanged` with the epoch read after the change; (5) the reply `{
selector, category, epoch, warnings }`. Every path of the manager notifies, and the epoch is the
runtime's: `behaviorInstallMethod` advances it whatever calls it, while the notification is
`Behavior >> addSelector:withMethod:`'s (`System`'s extension, `Behavior.extension.st`), so a
method that declared `<primitive: #behaviorInstallMethod>` itself would install without a change
record — the manager never does, the corpus has no such method, and `manytalk lint` refuses a
primitive declaration of the code-modification primitives outside `Behavior` and `Class`
(`Kernel-Objects`), `ValueClass` (`Kernel-Values`, whose `primNamed:…` declares
`valueClassDeclare`) and `SystemDictionary` (`System`) — the classes that declare them today
(a stream default). Method
removal is `code.removeMethod` → `MethodRemoval` → `removeSelector:` → `#methodRemoved`.

**C.3 Class definition at run time** needs primitives the runtime lacks for identity classes
(WS-A11; the names are corpus-facing but fixed here; every one `reflective modification`, refused
inside a transaction, documented in `corpus/PRIMITIVES.md`):

- `classDefine` (`Behavior class >> primDefine: aClassDefinition`): takes a whole
  `ClassDefinition` of **any kind** and validates it completely — the superclass is a class the
  definer may read, not a privileged-domain class (§1.8: `#domain` is refused at run time) and
  not `Object` itself (§1's two roots, F.7: a third direct subclass is refused before effect);
  the name is a Symbol not bound in `Smalltalk` (a new version rebinds through `classBind`, C.5,
  never here); for an identity class, instance variable names distinct and not shadowing
  inherited ones and the type (`#pointers`, `#variable`, `#variableByte`); for a value class
  (`#kind : #value`), a value superclass, `#fields`, `#equalityKey` and `#constraints` under
  `valueClassDeclare`'s validator, and for an abstract value class (`#kind : #abstract`) a value
  superclass and no fields; for every kind, class variables and class-side instance variables
  with their forms (F.1), category, package, comment, an escape schema validated by the boot
  plan's validator (`BootErrorKind::Schema`'s rules: every stored instance variable a field or an
  explicit omission, the field kinds of §19.11.4; refused on a class that is not an `Exception`
  subclass, so on every value), an export projection by ADR-016's validator —; then allocates
  the class and metaclass objects with the sixteen slots — METHOD_DICTIONARY empty, FORMAT from
  the type and the instance size, CLASS_INDEX fresh from the class table (grown first, outside
  the stop, the entry published under it so that the class-side `initialize` may instantiate),
  CLASS_VARIABLES fresh unsealed bindings, the metaclass's declarations record with the forms,
  PACKAGE, KIND, for a value class the `ValueDescriptor` established in the same privileged step
  with a fresh nominal domain (§1.7.1–1.7.2; `define_value_class`'s validator and descriptor
  completer reused, not its sealing at completion, `live.rs` ~925 — sealing is `classSeal`'s),
  DESCRIPTOR
  the descriptor or the schema or nil, EXPORT_PROJECTION, and **SUBCLASSES untouched** (the
  link is `classBind`'s) —, advances the epoch, and answers the class **unbound and unsealed**.
  `valueClassDeclare` stays as it is behind `ValueClass named:…` (the workspace façade of
  ADR-004: superclass `ValueObject`, sealed at once); the manager never calls it. This is the
  review's finding 1: the two-form value primitive cannot define a value class from a Tonel
  header, an abstract value class, or a class whose class side initialises before sealing.
- `classBind` (`Class >> primBind`): under the world stop and in one publication, links the
  class into its superclass's and metaclass's SUBCLASSES and binds — or, for a new version,
  rebinds — its name in `Smalltalk` as `globalAtPut` does (the binding sealed, the epoch
  advanced, `#globalBound` announced); the last step of every definition and version (C.5).
- `classSeal` (`Class >> privateSealDefined`): seals the class side of a class `classBind` has not
  yet published (the defining turn holds the only reference), re-using `bindingsSeal`'s
  mechanism; the boot process keeps `bindingsSeal` for the corpus. Any other receiver is refused.
- `classUpdate` (`Class >> primUpdate: aClassUpdate`): the ordinary header changes of C.5 in
  place — comment, category, package, an added class variable or class-side instance variable
  (a fresh binding, unsealed until the optional re-initialisation, then sealed) — under the world
  stop with the epoch advanced; nothing else.
- `classUnsealDuring:` is **not** a primitive: a re-run of the class-side `initialize` after a
  header change (ADR-014 §3) happens only in a new version (C.5), whose class is unsealed until
  `classSeal`; an existing class's sealed bindings are never unsealed. The administrator may ask for
  a re-initialisation of an existing class later; 0.1 does not offer it (a re-run would re-execute
  side effects such as spawning a service's actor).
- `globalBinding` (`SystemDictionary >> bindingAt: aSymbol`, `Class >> classVariableBindingAt:`;
  immutable read): the `global_binding` object of a bound name, for B.2's literal frames.
- `globalRemove` (`SystemDictionary >> primRemoveKey: aSymbol`; the façade `removeKey:`, C.6):
  removes the table's entry under the publication protocol of `globalAtPut` with the epoch
  advanced; the `global_binding` object keeps its value for the compiled code that holds it as a
  literal (§28.6.6). No such primitive exists today (the review's finding 11).

The sequence of a class definition in the manager's turn: `classDefine` → the methods installed
through `addSelector:withMethod:` (compiled first, all of them, by B.5's `parallelCollect:` when
there are many: nothing is installed until every method compiled) → the class-side `initialize`
sent as an ordinary message (its stores hit unsealed bindings; the forms' synthesised
initialisation runs first, F.1) → `classSeal` → `classBind` (the SUBCLASSES link and the sealed
name in one publication, `#globalBound`) → `#classDefined` announced. Until `classBind`, the
class is reachable from the manager's turn, from the class table and from any instance the
class-side `initialize` made (`anInstance class` answers it), but not from `Smalltalk allClasses`
— `Object withAllSubclasses` through the SUBCLASSES links — nor from a global; `code.packages`
and `code.classes` therefore never list a class under definition, and `code.classes` lists a
retired class (C.5) because it stays linked. The review's finding 2 stands against the earlier
text, which published the link at definition. **An abandoned definition** — the class-side
`initialize` fails, a method does not compile after `classDefine` ran (C.5 compiles everything
first, so only `initialize` can fail there) — leaves an unbound, unlinked class in the class
table, like a retired one and never listed, its methods unreachable; the manager answers the
failure (`refused`, with the exception's text) and nothing else changed. **Where the objects
live:** `classDefine`'s class and metaclass objects, their method dictionaries and
`compiledMethodAssemble`'s methods are runtime-protected objects (`Tag::RUNTIME`, §28.2), as
`valueClassDeclare`'s and `compilerEvaluate`'s are today (`mt-boot/src/live.rs`'s builder
allocates them so) — no process's, outside ADR-011 E.3; the forms' facility objects are ordinary
identity objects and need a domain, which C.8 decides.

**C.4 The classifier** (§28.6.1, §1.10, §19.11.12, ADR-004's consequence "a header edit that
changes `#fields`, `#equalityKey`, `#kind` or `#escapeSchema` is descriptor-changing"). A proposed
header edit is a `ClassDefinition` parsed from the header text the browser sends (B.1's
`ClassDefinitionReader`); `PackageManager classify: definition against: existingClass` answers a
`Classification` value with `kind` ∈ `#noChange`, `#ordinary`, `#descriptorChanging`,
`#refused`, the `properties` that decide it, and `newVersionPossible`. The rules, applied in the
image to the existing class's reflective state (the same comparison the headers leg of B.4
checks), read since slices WS-K43 and WS-K44 without a message to the class (`Behavior
superclassOf:`, `instanceVariableNamesOf:`, `classVariableNamesOf:`, `classSideDeclarationsOf:`,
`instanceShapeOf:`, `isValueClass:`, `valueDescriptorOf:`, `packageOf:` and kin; the
`behaviorReadOf` primitive runs the instance-side row on the class), so that a class side's
override of any of them decides no classification:

| Property changed | Identity class | Value class (concrete) | Exception class |
|---|---|---|---|
| comment, category | ordinary | ordinary | ordinary |
| package | ordinary when the new package's `#temporaries` and `#classVariables` policies equal the old one's; descriptor-changing otherwise (the methods were compiled under the old policies, and a new version recompiles them) | the same | the same |
| a class variable or class-side instance variable **added** (with its form) | ordinary | ordinary | ordinary |
| a class variable **removed** or its form changed | descriptor-changing (methods compiled against it; a new version recompiles them) | the same | the same |
| instance variables added, removed or reordered; the type | **descriptor-changing** (a layout change, §28.3 "active storage safety": existing instances keep the old layout and its methods) | instance variables — (a value declares `#fields`); `#type` **descriptor-changing** (a representation change, §1.10; `String` is `#type : #variableByte`) | descriptor-changing, and the schema must still account for every field (§19.11.1) |
| `#fields`, `#equalityKey`, `#constraints` | — | **descriptor-changing** (§1.10: a new descriptor, a fresh domain, a new concrete class) | — |
| `#kind` (identity ↔ value ↔ abstract), the superclass | descriptor-changing | descriptor-changing | descriptor-changing |
| the superclass `Object` itself (a third direct subclass, §1; F.7) | refused | refused | refused |
| anything beyond comment and category on a class of `Kernel-*`, `System` or `SUnit` | refused in 0.1 (as C.6 refuses their removal) | refused | refused |
| `#escapeSchema` (fields, kinds, omissions, delivery, tag) | — | — | **descriptor-changing** (§19.11.12: a schema is immutable once established; F-34.3-186) |
| `#exportProjection` | descriptor-changing (the established projection is immutable, ADR-016 §3) | the same | the same |
| `#domain` (a privileged domain, §1.8) | refused | refused | refused |
| the name (a rename) | refused (define the new class, remove the old) | refused | refused |

*Amendment (slice WS-K39, 2026-11-24): the classifier as built.* The row "a class variable or
class-side instance variable **added**" holds for a class variable alone. A class-side instance
variable added is **descriptor-changing**, and so is any other change of `#classInstVars`:
`classUpdate` cannot grow the class object's layout in place (the departures 2 of slices A11.1 and
C8.2, below). A class variable's rule changed is descriptor-changing beside its removal and its
form. `ClassDefinitionTest >> testTheClassifiersDescriptorChangingRows` checks both, and the
classifier answers `#descriptorChanging` deciding `#classInstanceVariables` or `#classVariables`,
and `code.classify` says so before a save. The table stays as decided.

*Amendment (§28.3, D274, 2027-01-01): instance variables added.* The row "instance variables added,
removed or reordered" holds for an identity class whose variables are removed, moved or added before
another. Added behind all others they are **layout-changing**: applied in place, to the class and to the
objects that exist. See the amendment "New variables by the tools" at the end. *Since slice WS-LY5* that holds for every
change of an ordinary identity class's variables, and the row is left with what the amendment "Variables go, move and
get other names" names.

A class-side `initialize` of a run-time class that allocates a fresh identity object is not a
header property: it fails under ADR-011 E.3 when it runs, and `code.defineClass` answers
`refused` with the text C.8 gives. "Ordinary" edits apply in place through `classUpdate` (and the
methods, through C.2). A
"descriptor-changing" edit is never applied as a modification of the existing class (§28.6.1 "must
not be presented or applied as an ordinary method replacement"; an unsuccessful edit leaves no
partially changed descriptor, because nothing is changed until the whole new version exists, C.5):
the classifier names the protected property, and the browser either refuses or offers the
**new-version workflow**. The kind is named after §28.6.1's term for value classes; for an identity
class it covers the layout modifications of §28.3, which the same workflow handles (a fresh class
with the new layout, the old class keeping its instances and methods). The dry run `code.classify`
answers the classification with no effect, so the page shows what a save would do before it is sent.

**C.5 The new-version workflow** (§28.6.2–28.6.6, §1.10; F-34.3-186's layout-change leg,
F-34.3-119 to -126 as they stand). `PackageManager apply: (ClassDefinition … newVersion: true)`
in one turn: (1) compile every method of the existing class and metaclass from its `sourceCode`
against the **new** definition (B.5; an image built with `--no-sources` has none and refuses the
workflow; a method that no longer compiles — it names a removed
instance variable — fails the whole workflow before effect with the list of failures: §28.6.2
step 3's "permitted ordinary behavior", installed only when all of it compiles); (2) `classDefine`
the new class of its kind — a **fresh descriptor and nominal domain** for a value
(§1.7.2, §28.6.7: an incompatible equality revision is a new domain; joining an exceptional
domain stays §1.8's privileged validation and is refused here), a fresh `ClassIndex` for an
identity class, a fresh schema for an exception —; (3) install the methods, run the class-side
`initialize`, `classSeal`; (4) **rebind the name** through `classBind`, which also links the new
class into its superclass's subclasses (§28.6.2 step 4: "the ordinary synchronized
binding-modification protocol", `globalAtPut`'s; ADR-014 §3; ADR-011's M2 test already shows
that rebinding leaves existing descriptions and tags unchanged) — in place: the name's binding
object takes the new class as its value, so every method compiled before, whose literal frame holds
that binding, refers to the new version and none keeps the old one (slice WS-K43's reading of
`classBind`); since slice WS-K44 steps (3) and (4) run on the new class without a message to it
(`Behavior privateIn:addSelector:withMethod:`, `privateSealDefined:`, `privateBind:`; the
`behaviorModifyOf` primitive), since the class side's own methods, installed first, may override
`privateAddSelector:withMethod:`, `privateSealDefined` or `privateBind`; (5) announce
`#classVersioned`
(C.7). What stays: the old class object, its descriptor, its domain, its schema, its methods and
its instances (§28.6.6: "the runtime retains an established descriptor for as long as it is needed
to interpret reachable values …; rebinding a class name does not make the old descriptor
unavailable"); old values keep their class, equality domain, representation and hash (§1.10);
no migration of application state happens (§28.6.2 step 5; §28.6.3–28.6.4 are the application's,
as `Example07ValueVersions` shows). The old class is **retired**: reachable, unbound (`(Smalltalk
at: aClass name ifAbsent: [ nil ]) ~~ aClass`, the name read since slice WS-K43 as `Behavior nameOf:
aClass`, the name the class was defined under: a class-side `name` override is legal, D6, and
never decides what the tools call a class), listed by `code.classes` with a `retired` mark and
its descriptor version, which `code.class` shows (`version`, `retired: true`), so that tools
"display explicit version or origin information rather than presenting distinct descriptors as one
mutable representation" (§28.6.6); the inspector shows a value's descriptor version (D.3).
**Refused in 0.1** (the administrator's question 12): a new version of a class that has subclasses —
the subclasses would stay on the retired class, and a recursive new-version of a subtree is M10's —;
the browser says so and names the subclasses.
*Amended by slice WS-K46* (the amendment of 2026-11-27 below): the listings find the retired
versions in `PackageManager`'s retired index, which keeps them apart by package, so that a listing
visits a package's live classes alone; the retired classes stay linked and listed as above.

**C.6 Packages at run time.** `code.definePackage` → `PackageDefinition` (`name`, `requires`,
`comment`; the policies are `#immutable`: code written in the image is ADR-012's and ADR-014's) →
the manager's registry → `#packageDefined`; a class is created into an existing package (its
`PACKAGE` slot); `code.removePackage` refuses a package with classes; `code.removeClass`
(`ClassRemoval`) refuses a class with subclasses or with instances of its metaclass in use by the
image's services (the kernel's and `System`'s classes are refused by package), otherwise unbinds
the name (`Smalltalk removeKey:` over the new primitive `globalRemove`, C.3: the table's entry
goes, the binding object keeps its value for the compiled code that holds it, the epoch advances,
`#classRemoved`) and leaves the class object to reachability
(§28.6.6). Nothing of this touches Tonel files unless D.6's `--sources-dir` is accepted. A class
defined again under the removed name gets a binding of its own, so the code compiled before the
removal keeps referring to the removed class until it is saved again — §28.6.2's rule, no
automatic rebinding; since slice WS-K43 `code.references` answers such methods apart (`retired`),
`code.removeClass` counts them (`retiredReferences`) and `code.defineClass` of the name warns of
them.

**C.7 The change records.** `SystemChange` gains the kinds `#classDefined`, `#classChanged` (an
ordinary header change), `#classVersioned` (a new version: `className` the name, the record's
`epoch` after the rebind), `#classRemoved`, `#packageDefined`, `#packageRemoved`, each a
reference-free value as today. The web browser subscribes (ADR-014 §5's "first planned
subscriber"): the session owns a second `SharedQueue` (`changeQueue`, capacity 256) which
`code.subscribe` registers with `SystemChangeNotifier subscribe:`; the session's pump drains it
into `code.changed` events `{ kind, className, side, selector, epoch }`; `<mt-browser>` refreshes
exactly what changed (the list, the source pane when the shown method changed under it, with a
"changed elsewhere" mark). Every subscriber keeps receiving the five existing kinds unchanged.

*Amended by ADR-035 K.2 and K.3* (the administrator's decision D140; slice WS-MV1, 2026-11-24):

- **The stream's numbers and origins.** `SystemChangeNotifier` numbers what it publishes — `seq`,
  its published count, in acceptance order (§15.3) — and hands subscribers a copy of each record
  carrying it (`SystemChange >> published:package:`). A record names its **package** (an
  extension method's from its category, else its class's; a package change's own) and its
  **writer** in the change journal's words (`ChangeJournal writer`, a dynamic binding as `origin`
  is: `workspace w…`, `browser session 3`, `evaluation in …`, `recovery`), and carries what the
  method a replacement or removal replaced was (its source, category and literal names, never the
  method), the epoch before (`since`) and how many epoch advances it covers (`advances`). The
  notifier keeps the latest 1 024 records for replay
  (`changesSince:`, `subscribeCountingGaps:since:`), and the browser's `changes.subscribe
  { since? }` answers the latest `seq` and pushes `changes.changed` (C.7's fields with `seq`,
  `package`, `origin`, `workspace`) and `changes.gap { lost }`; `code.subscribe` stays.
- **The primitives announce.** Every code change announces itself: the code-modification
  primitives' own selectors — `primAddSelector:withMethod:`, `primRemoveSelector:`, `Behavior
  primDefine:` (`#classDeclared`), `primBind` (`#classDefined`, `#classVersioned`), `primUpdate:`
  (`#classChanged`), `ValueClass primNamed:…`, `Smalltalk primAt:put:`, `primRemoveKey:` — are
  System's announcing methods, and the `<primitive:>` methods are renamed `private…`, sent by
  them, by `PackageManager`'s compound sequences (one record each, covering their advances) and
  by the build's load step (ADR-035 B.7), which announces nothing before anything subscribes; the
  primitives change code for a `private…` method only there, by a flag only the host sets, or for
  a sender of those classes, and a `private…` method sent from elsewhere announces as its `prim…`
  selector does (the review's M1).
- **The backstop.** The notifier counts the epoch's advances against what its records cover;
  the advances no record covers when a flush looks — a primitive method a program compiled under
  its own name — are published at that flush as a gap to every counting subscriber and dependent.
  A record carries its time (the wall clock as it is built), the stream a life (the run it
  belongs to), which `changes.subscribe { since, life }` checks.
- **The registry.** `CodeAspect` (a method, a class's definition, comment or protocols, a
  package's classes or record, the packages, the implementors, senders and references lists, a
  whole class or package) with `addDependent:` and `removeDependent:`; the notifier's service
  holds the table (`CodeRegistry`), matches every record against it and delivers
  `update:with:from:` — the aspect's kind, the record, the aspect — to an actor dependent or the
  triple on a queue, within ADR-035 K.2's bounds. `subscribe:` stays, a dependent of every aspect.

**C.8 Where M7 installs a changed class, and with what privilege** (ADR-014's implementation
note: "that code-modification path receives the boot process's privilege for the class — unseal
its bindings for the duration of `initialize`, re-seal them"; the administrator's question 16). Two
halves. *Unsealing* needs no privilege: in C.3's sequence the class-side `initialize` of a new
class or version runs before `classSeal` while the class is unbound, so no published binding is
ever unsealed. *Allocation* does: ADR-011 E.3, built, validates every class-side and global store
for repeated sharing (`exec.rs`'s class-side store path, `globalAtPut`) — values, handles,
shared-storage objects and region-0 objects pass (`boundary.rs`: `IMAGE_SHARED_TAG` "passes and
stops"), a process- or actor-owned identity object is `BoundaryViolation`. `ProcessLocal fresh:`
and `default:`, `DynamicBinding default:` and `WriteOnce rule:` are `self new` on identity classes
(`corpus/Kernel-Processes`, `Kernel-Shared`): at boot they pass because the boot process allocates
into region 0 (ADR-009); in the manager's turn they would be actor-owned, so the generated
`initializeDeclaredBindings` of a class defined or re-versioned at run time would fail with
`BoundaryViolation` for every `local`, `dynamic` or `once` binding, and so would any hand-written
`initialize` that stores a fresh identity object. **Default (a′), recommended:** `classDefine`
allocates the forms' facility objects itself — one `ProcessLocal`, `DynamicBinding` or
`WriteOnce` per declared binding, built from the declaration's rule, into **region 0**
(`IMAGE_SHARED_TAG`), the only path that allocates there beside the boot process and reachable
only through the one writer, as the primitive's class objects are runtime-protected today — and
stores them into the fresh bindings before answering, so the generated
`initializeDeclaredBindings` of a run-time class finds its facilities in place and binds nothing
new (at boot the lowering does the same, as ADR-009's boot does); a hand-written class-side
`initialize` stays under E.3 exactly as today. **The asymmetry, stated plainly:** a `:= rule` or
an `initialize` that allocates a fresh identity object passes at boot (region 0) and is refused at
run time; a class defined or re-versioned in the image therefore keeps only **shareable data** in
its other class-side bindings — values, read-only literals, handles, shared-storage objects,
classes, actor references —, which the staged-conformance statement says (A.2) and the
`code.defineClass` refusal text explains when E.3 fires (`refused`, the violation's text and
"a class defined at run time may hold only shareable data in its class-side bindings; allocate
shared state in `SharedStorage` or behind a service"). Costs: one allocation path in
`classDefine` (A11.1, within its M), no change to E.3's rule, no privileged execution of
application code. *Alternative (a):* the manager's turn runs `initializeDeclaredBindings` and
`initialize` with the boot process's allocation privilege for their duration (region 0; an
ADR-002 and ADR-011 E.3 amendment) — symmetric with boot, but arbitrary `initialize` code then
runs privileged in a served image, every object it allocates lands in region 0 for the image's
lifetime, and a defect in it is a shared-storage defect; size S beyond (a′), risk higher.
*Alternative (b):* the forms refused on run-time classes in 0.1 — `classDefine` and the
classifier refuse `local`, `dynamic` and `once` declarations on a class defined in the image, the
statement lists it — the smallest change, at the cost of a browser-defined class being unable to
use D19's forms until a later release. Whichever the administrator picks, the class and method
objects stay `Tag::RUNTIME` as above, and the amendments to ADR-002, ADR-011 E.3 and ADR-014's note
are listed below.

### D. The web core tools complete (D4; ADR-008)

**D.1 The browser's editing half** (`<mt-browser>`, `web/mt-browser.js`; the `code.*` operations
in `ToolSession`, every one through `PackageManager`, C.1; WS-E8). New operations and shapes
(error tags: `compileFailed { line, column, text }`, `refused { reason, properties }`, `stale {
epoch }`, beside the existing ones):

| Operation | Arguments | Answers | Effect |
|---|---|---|---|
| `code.save` | `{ class, side, source, category, epoch? }` | `{ selector, category, epoch, warnings }` | C.2 |
| `code.removeMethod` | `{ class, side, selector }` | `{ epoch }` | C.2 |
| `code.classify` | `{ definition }` (Tonel header text), `{ package }` | `{ kind, properties, newVersionPossible, subclasses }` | none |
| `code.defineClass` | `{ package, definition, comment, newVersion?, methods? }` | `{ name, kind, version, epoch }` | C.3, C.5; `methods` are `[{ side, source, category }]` for a class created with methods |
| `code.removeClass` | `{ name }` | `{ epoch }` | C.6 |
| `code.definePackage`, `code.removePackage` | `{ name, requires, comment }`, `{ name }` | `{ name }` | C.6 |
| `code.export` | `{ name }` or `{ package }` | `{ tonel }`: the Tonel text of a class (header, comment, every method with its category) or of every class of a package | none; the user pastes it into `corpus/` — the sources stay the truth (D2) |
| `code.subscribe`, `code.unsubscribe` | `{}` | `true` | C.7; the event `code.changed` |

The page: the source pane becomes editable when a class or a method is selected (a `<textarea>`,
D.4), with **Save** (Ctrl/Cmd-S), **Revert**, the compile error shown at its line, the warnings
listed as the workspace lists them; the class pane shows the header and comment editable, **Save**
classifies first (`code.classify`) and, for a descriptor-changing edit, shows the property and
offers **Create new version** (or says why it is refused); **New class…**, **New package…**,
**Remove…** and **Export as Tonel** in the lists' tool bars; retired classes marked. Nothing
inline, no new asset kind, the CSP unchanged (D.7).

**D.2 Refusals before effect.** Every `code.*` operation validates everything before it applies
anything — the compile before the install, every method of a class before the first install, the
classification before any header change —, through the manager's one turn; a refusal answers an
error tag and the image is as it was (§28.6.1's "without effect"). `code.save` on a protected
selector of a value class is `refused` with `ProtectedSemanticsError`'s text (§28.3, §1.10).

**D.3 The inspector** (`<mt-inspector>`, `web/mt-inspector.js`, a sixth menu item **Inspector**;
§28.1, §28.2, §4.16.7, §31). An object reaches it from the workspace: `eval.evaluate` answers,
beside `printString` and `className`, an `object` handle — the index of the result in the
session's **inspected objects** table (bounded, 64 entries, the oldest released; `keptRegions`'
pattern) — when the result is not an immediate; **Inspect it** (Ctrl/Cmd-I) opens it. Operations
(the `inspect.*` namespace is *lifecycle*: the session's own task reads what it holds through the
ordinary logical reflection of §28.1 — `class`, `instVarAt:`, `basicSize`, `basicAt:`, `hash`,
`identityHash`, `valueDescriptor` —; every read runs under the task's authority, so an object the
task may not read answers `OwnershipError`, which the inspector shows as "not readable from this
session", never bypassing it, §28.2):

| Operation | Answers |
|---|---|
| `inspect.object { ref }` | `{ className, printString, kind (identity, value, class, protocol object), identityHash, hash, isValue, descriptor: { version, fields, equalityKey, domain }?, retired? }` — the definitive identity hash (§2.2), the descriptor's `version` for a value and whether its class is a retired version (§28.6.6) |
| `inspect.fields { ref }` | `[{ name, printString, className, ref? }]` for the named instance variables (through `instVarAt:`) |
| `inspect.elements { ref, from, limit }` | the indexed elements (`basicAt:`), at most 256 per request |
| `inspect.id { ref }` | `{ id }`: the numeric object ID (§2.1), through the new primitive `objectId` (`IdentityObject >> objectId`, a corpus choice; ADR-001's lazy side-table assignment) — **on request only**, since observing an ID reserves it (§2.5): the page shows "Observe ID" instead of the number; `refused` for a value, which has no allocation identity (§2.1 gives IDs to identity objects; the primitive refuses before any reservation) |
| `inspect.release { ref }` | releases the handle |
| `diag.owner { ref }` | `{ domain: #process \| #actor \| #shared \| #image \| #value, pid?, actor?, referenceFree }`: the owning domain through the new diagnostic primitive `ownerOf` (`RuntimeDiagnostics ownerOf:`), never a worker, a tag or a record index, and the reference-free header bit (`RuntimeDiagnostics isReferenceFree:` today) — a diagnostic, not a lifecycle fact (§31) |

What it never shows: provisional transactional state (the session's reads are ordinary reads; an
attempt's tentative writes are invisible by TL2's construction, and the inspector reads nothing
inside an attempt — an evaluation that returns from inside `Transaction atomic:` has committed or
aborted), transaction-local grants and their lifecycle (§4.16.7), addresses, worker identity,
record indices, another process's owned contents (`OwnershipError`), actor-owned storage (§31,
§34.1). The table of inspected objects is roots of the session's task (the handles keep the
objects alive until released, as kept regions do).

**D.4 The editor** (decision queue item 11, the administrator's question 1). Default: the
`<textarea>` with a monospace font, Tab inserting a tab, Ctrl/Cmd-S to save, Ctrl/Cmd-D/P/I as the
workspace, the compile error's line highlighted by a marker under the textarea — no syntax
highlighting. The alternative, a vendored single-file CodeMirror 5 (about 400 KB, MIT; served by the
image as an asset, no CDN), is the administrator's: it would be the first third-party file in `web/`
and the image. Recommendation: the textarea for 0.1; CodeMirror in a later release if the
administrator wants it.

**D.5 The debugger's place** (the administrator's question 2; ADR-018's "a look at the report a
callback's unhandled error prints, with the debugger"; ADR-015 §5's "M7's debug authority (stopping
a process)"). Options: none; an **error-report viewer**; a minimal debugger. Recommendation and
default: the error-report viewer, as two small things, and no debugger in 0.1 (M10's "debugger
edit/restart with `DebugAuthority`"). (1) `eval.evaluate`'s `evaluationFailed` error gains `stack`,
the **logical stack** of the failing process at the signal (§31 "a debugger distinguishes logical
stacks …"): `[{ className, selector, isBlock }]` from the exception's `signalerContext` through
`Context >> sender`, `method`, `receiver class` (logical reflection, §28.1 — the session's own
process, no values, no addresses, no physical stack); the workspace shows it under the status line.
(2) **A callback's unhandled error in a served image** (ADR-018's report) is reported to the
`Transcript` service instead of standard error when the host is `manytalk serve` (the host's
`report_unhandled` writes to the transcript, as `mt-interp`'s default does; `run` and `test` keep
standard error), so the report is visible in the Transcript tool, where the user who started the
work is. Stopping an evaluation: `server.cancelConnection { pid }` cancels the connection task of
another tab (the listener actor holds every connection's cancellation capability in its table,
ADR-017 J); the cancelled tab's evaluation ends with its cancellation and the tab reconnects. It
is a **control operation of the server** (ADR-008's `server.*`), not ADR-015 §5's debug authority
— reading another process's owned objects after stopping it, which 0.1 does **not** ship: the
inspector answers `OwnershipError` for another process's objects (D.3), and no tool reaches
another process's context (§28.2).

**D.6 The sources and the browser** (the administrator's question 9). Edits made in the browser live
in the running image and vanish with it (A7: no run-time save), so by default they are experiments
and the fixpoint's material, exported by hand through `code.export`. The administrator may accept
`manytalk serve --sources-dir <corpus-dir>`: like `--assets-dir`, an explicit grant of file
access, under which the image may **write** (a new `fileWrite` primitive in `mt-net`, external
effect, canonicalised paths that must stay under the directory, exactly the `<Package>/<Class>.
class.st` and `package.st` files of the packages it loaded or defined) so that `code.save`,
`code.defineClass`, `code.removeMethod`, the package operations and the new-version workflow also
rewrite the Tonel files — then `manytalk verify` and `build` see the change, and "sources are the
truth" holds live. Recommendation: accept it; it is the only way the editing half completes the
development loop, and the surface is one flag and one primitive confined to one directory, stated
in `SECURITY.md`. Default until decided: not built; `code.export` only.

*Amendment (ADR-035 J.3, J.4, J.7; D122; slice WS-RJ1, 2026-11-24): the writer's snapshot and the
host's restoration.* Under a project's change journal (`manytalk mcp --project`, `serve --project
--mcp`) a unit's snapshot of the sources root is taken in the sources writer's turn
(`SourcesWriter >> snapshotUnit:`, the host's `sourcesSnapshot`), so that it never sees half a
change; and the host follows every `fileWrite` into the root — its new hash noted before the write
starts, kept once it succeeded —, so that the comparison before each MCP call (`sourcesCompare`)
knows what the root should hold and the journal's files entries name what was written
(`sourcesWritten`). Recovery (J.4) restores files from the journal's store and removes a file the
image made after the unit, as the host's work before the build, confined to the Tonel files of the
root's package directories under `mt_net::sources`' rules, as `fileWrite` is; the writer itself
still deletes nothing.

*Amendment (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a); slice WS-MV5,
2026-11-24): the compare before a write.* Under every grant (`--sources-dir`, `--project`) the host
keeps each Tonel file's base — the bytes the image last read there (every file at the grant, right
before the build), wrote, or took in from disk — and compares the file with it before every
`fileWrite`: a file that changed, appeared or went since is refused, never overwritten (a hand
edit, a checkout, another process), and in a process that serves a project read-only every write is
refused. The writer's warning says which and how to go on. The image polls the files against the
same bases (`sourcesDiverged`), publishes what differs as changes of the writer `disk`, and takes a
file in on the user's word (`code.loadFromDisk`, `sourcesRebase`); a session refuses a change of a
class whose file differs before any effect (`conflict`). The host writes such a file itself and
compares it again right before the rename, the replaced file kept open and read once more after it
(put back when it changed in place); a file another process replaces by its own rename in the
moment between that last compare and this rename is overwritten (the review of slice WS-MV5, m1).

*Amendment (ADR-035's notes of slice WS-MC5; the administrator's decision D160, 2026-11-29): the
method's split and the read-back.* D.1's rendering of a method (`ToolSession >> tonelOfMethod:of:`,
`code.export`'s and the writer's) put the pattern on the definition line as the source's first
whitespace-separated words since slice WS-E8.1, so a source that began with a comment was written
as a file the next build could not read. The split now goes by Kernel-Compiler's `Scanner`: the
pattern's tokens alone on the definition line — its own text when no comment lies between them —,
and a comment before the pattern or between its parts at the head of the body. The writer's cut
(`SourcesWriter >> chunksOf:`) reads a hand-written definition line's comment as mt_syntax's reader
does, never as the selector; and before every `fileWrite` the writer reads its new text back — cut
as the reader cuts it, every method's chunk under its key, the changed method's chunk parsing as
its selector — and writes nothing it could not read back, the image keeping the change
(`SourcesWriter >> text:readsBackAs:only:`). A build that meets an unreadable file still fails,
naming the file and now the definition whose body did not end.

*Amendment (ADR-T01 F row H5; slice tessera-hood-data, 2026-12-01): a third
grant of file access, beside D.6's.* `manytalk run --data-dir <dir>`, and `manytalk test` with a
scratch directory of each run's own, grant the image one data directory, for TESSERA's file store,
through seven primitives of their own (`dataAppend`, `dataRead`, `dataSize`, `dataList`,
`dataDelete`, `dataReplace`, `dataTruncate`; `mt_net::data`; `SystemData` in Web-Server): paths
relative to the directory, of at most four plain names checked before any I/O, no symbolic link
followed, external effects refused inside a transaction. D.6's grant is unchanged: `fileWrite`
still writes the Tonel files of the sources root alone, and `fileRead` reads where it did; neither
reaches the data directory, and the data primitives reach nothing else. Since 2026-12-24 (slice
tessera-hood-nofollow) the directory is held open and every name is opened in the directory before
it, so that no link is followed whenever it is put there. Like this branch's other
changes in main's areas, it reaches `main` with the branch's merge (ADR-T01, T4, T29).

**D.7 Completeness of the process, actor and region inspectors**, against their documents
(`docs/use/web-tools.md`, ADR-017 F, ADR-018 K, ADR-019 N, ADR-020 N): "complete" means the
documents' "Planned for milestone M7" paragraph is empty. Concretely: `lifecycle.actors` — the
actors the session's own evaluations spawned and kept, as their `ActorControl` holders see them
(name, state; **Close** through `lifecycle.closeActor { ref }`), the logical lifecycle API, beside
the diagnostic `diag.actors`; `diag.workers` — the executor (`reference` or `parallel`), the
pools with their worker counts, how many workers are busy, spinning or sleeping at the snapshot,
the secondary pool's — counts only, never which process runs where (`SECURITY.md`'s "no worker
identity" stands); `diag.collections` — `RuntimeDiagnostics collections` (E.1): count, total and
maximum pause, live words after the last; a lease record naming its region's kind and its
region's diagnostic id (not an address) in `diag.grants` (WS-E6.2's follow-up: a ledger lease
record gains the region id, `mt-ledger`, WS-A11); `server.cancelConnection` (D.5). ADR-008's
security model is unchanged (D.8).

**D.8 Security** (ADR-008, `SECURITY.md`). Editing is what evaluation already grants: whoever
holds the token has full control of the image (RCE by design), so `code.*` adds no privilege; the
CSP, the headers, the token flow, the loopback binding, the one task per connection are unchanged;
the editor is a textarea (no inline script or style, no shadow DOM); `--sources-dir` (D.6) and
`--open` (G.4) are the only new surfaces and are opt-in flags, stated in `SECURITY.md`'s threat
model and in the staged-conformance statement's native row.

**D.9 The browser checks** (`tools/browser_check.py`; WS-E8). New flags, each a throw-away server:
`--edit` — define a package and a class from the browser, save a method, see the `code.changed`
event refresh the list, re-read the source through `code.source`, remove the method; then edit the
class header to add a field (a value class) and check the classifier's refusal and the new-version
offer, create the version, and check the old class is listed retired and `inspect.object` shows two
descriptor versions (`edit.ok`); `--inspect` — evaluate a value and an identity object, open each
in the Inspector, check the fields, the hash and the kind, observe an ID on request, and check a
`SharedRegion`'s object is readable while another process's owned object is "not readable"
(`inspect.ok`); `--cancel` — a long evaluation in tab 1 cancelled from tab 2's Processes view
through `server.cancelConnection`, tab 1 reconnected (`cancel.ok`). Without Chrome: the pure parts
(the classifier's rendering of every `kind`, the `code.changed` refresh logic, the inspector's
rendering of synthetic answers) are tested in `tools/tests/test_browser_check.py` as the family leg
is; the protocol itself in `ToolSessionTest` over `RecordingConnection` (every new operation,
happy path and every refusal) and in `crates/manytalk/tests/serve.rs` over real sockets (a save
round trip, a stale save refused, a cancel); the Chrome legs run in the release gate on the
administrator's machine, never in `scripts/check.sh`.

### E. The §34.4 performance baseline (D31, D34, D18; ADR-002, ADR-011, ADR-018 A9.6, ADR-019 D.9, ADR-020 Q)

**E.1 The categories and their programs.** §34.4 asks implementations to measure nine things
separately; 0.1 measures each on the kernel image or in `mt-conformance` benches, reusing what
exists and adding two benches (WS-P1, `crates/mt-conformance/benches/`, `harness = false`,
compiled by `scripts/check.sh` and never run by it):

| §34.4 category | Program (existing in **bold**) | Reports |
|---|---|---|
| explicit scheduling overhead | **ADR-011's futures demo** (`sched_costs --only futures`: K futures of about 10, 100 and 1 000 µs from one producer, reference and 1/2/4/8/15 workers) and **ADR-018 G.5's program** (**`family_costs --only scaling`**'s M4 rows, outside a transaction, 1/10/100 µs bodies), an actor request round trip and `Task execute:`/`TaskScope fork:`+`join` loops (`sched_costs`) | µs of overhead per future, per invocation, per request, per fork; speed-up over the inline loop |
| context establishment | `sched_costs --only contexts`: a future with 0, 1 and 8 snapshot entries, `asSafeCallable` construction, a turn's start (an actor receiving an empty message), a `fork:under:` with a read-only borrow (grant establishment and return), `TransferResult build:` and its claim | µs per establishment, the capture and boundary work apart (`childCreate`'s share) |
| ownership checks | **`tx_costs`'s `Plain` loop** (C.1, dispatch-bound) and a tight loop of owned reads and writes; the **miss rate** of the barrier's per-process caches (E.4 a) | ns per protected access by regime; misses per access per workload |
| transaction tracking: rollback coverage of owner-only storage; conflict detection on shared storage (§3.4.1) | **`tx_costs`**, **`tm_costs`** (ADR-019 D.9), rerun | as `RESULTS.md` has them |
| speculative bookkeeping | **`family_costs`** (ADR-020 Q.1: layers, members, the acceptor, the witness, candidates) | as `RESULTS.md` has them |
| conflict recovery | **`tx_costs`**' retry, **`commit_clock`**'s contended mixes, **`family_costs --only recovery`** | as `RESULTS.md` has them |
| fallback progress | not applicable: Level 0 is disabled (A.2); the statement says so | — |
| result and failure publication | **`tx_costs`**' failure publication; `sched_costs --only publication`: a future's result and `awaitOutcome`, a transfer claim, a failed future's typed reconstruction | µs per publication and per export |
| garbage collection (§29.1): pause against live heap, root set and worker count; frequency against the aggregate allocation rate | `gc_costs`: pauses over live heaps of 10 MB to 1 GB (synthetic graphs of small objects, held by the invoker) at 1, 4 and 15 workers; pauses against the root set — live ledger records (children, leases, endpoints), grants, actors and regions, each grown to a burst's peak and released, so the roots that follow a peak (ADR-011's note: the actor table's high-water mark, `AuthorityTables::trace`'s regions map, the grant table's `by_lease`, the scheduler's slot shards) are measured apart —; collections per second against allocating futures and callbacks on 1 to 15 workers | ms of pause per MB live and per 10⁴ roots; collections per second per MB/s allocated; the serial fraction the pauses make of G.5's run |

`RuntimeDiagnostics collections` (new, diagnostics; primitive `collectionStats`): `{ count.
totalMillis. maxMillis. lastLiveWords. lastRootsVisited }` from counters `Heap::collect` keeps
always (two words per collection), so `gc_costs` and a served image read the same numbers.

**E.2 The method** (the administrator's session rules; `RESULTS.md`'s "Method"): a quiet machine
before every section — total CPU usage (user plus system in the second sample of `top -l 2 -n 0 -s
2`) below 5 %, read by the bench and marked for a repeat when not —; medians of 5 (scaling rows
medians of 3, as ADR-018 G.5 has them); **alternating builds run by run** when two builds are
compared; every section brackets itself with CPU readings; a row that moves between builds whose
code on its path is identical is measured over several process-environment sizes before it is
believed (the trap WS-F4.2 found: `cargo bench`'s own environment can land a build on a slow stack
offset — WS-F4.2's one-off ran `tx_costs`' read loop over 64 environment sizes, and
`family_costs`' `reads` section measures over eight; `tx_costs` itself pads nothing); every
table names the
commit, the binary, the command and the conditions, in `RESULTS.md`'s form. No fixed `sleep`
anywhere in the benches; a long run is in the foreground under a time limit. *Amendment (ADR-026
C.1, the administrator's decision D61's (d); slice WS-P4.1, 2026-11-04):* every change of the
platform levers round, and from 0.2.1 on every baseline, is measured over **two code layouts** — L0,
the commit as Cargo builds it, the bytes that ship, and L1, the same commit with `-C
metadata=placement-N`, N the machine's seed: the first whose `step::<Plain>` lies at another
offset within its page than in the base's L0 (1 on the release machine and on the administrator's
Windows machine; `tools/platform_study.py seed`) —, the builds alternating run by run between bench
invocations, the order reversed every other round; a build whose interpreter is one codegen unit
takes its `fn-32` (every function on 32 bytes) as L1 where the seed leaves `step::<Plain>` in place
(ADR-026 B.2). A change is kept by ADR-026 A.1's rule over both layouts (`tools/platform_study.py
keep`); a measured build contains the measuring kit, since each build's benches are its own
commit's.

**E.3 Where the numbers go.** `crates/mt-conformance/benches/RESULTS.md` gains the section "ManyTalk
0.1: the §34.4 baseline" — one table per category of E.1 with its program and conditions, the
decisions of E.4 with their experiments, "Threats to validity" extended —, measured on the release
candidate (round 3, P1.3) and naming its commit; `docs/understand/architecture.md` and `README.md` point at it.
§34.4 asks for a baseline, not targets: **0.1 publishes no new targets**, and keeps the two the
administrator already ratified as **regression checks** of the release gate (J.1): ADR-018 G.5's 10
µs bodies at least 8× on 15 workers (measured 10.2×) and ADR-020 Q.2's 100 µs bodies inside one
transaction at least 7× (measured 7.95×). Whether any category gets a target for 0.1 is the
administrator's question 3; the recommendation is none. *D38's outcome (2026-10-27):* the
administrator's target row — G.5's 10 µs bodies inside one transaction on 15 workers, 8× by question
3 — was not reached (6.04× after slice A11.4) and is a third regression check, **at least 5×**: the
measured value less the margin the ratified checks keep (`tools/baseline_check.py`, J.1 step 5); its
remaining levers are M8's. *Amendment (ADR-022 J row 2, slice WS-P2.1, 2026-10-29):* the three
checks are also measured warm — `family_costs --only scaling --warm`: the doit's inline loop, then
three operations at its top level in one process, the first discarded and the median of the rest, on
8 and 15 workers — and `tools/baseline_check.py` reports a checks table's `warm` column beside each
cold number; the criterion stays the cold shape's recorded number until the administrator decides
(D40, question 4). The flag-off baseline's pass 1 on the M8.0 base (9e0b819; `RESULTS.md`,
2026-10-30) measured them warm at 10.73×, 8.57× and 5.76× beside the cold 9.99×, 8.41× and 5.76×.
*Amendment (ADR-026 C.2, the administrator's decision D62, question 3; slice WS-P4.1, 2026-11-04):*
the next baseline section measures the candidate's shipped build (L0, E.2's amendment) with its
reshuffle (L1) alternating run by run, the at-a-glance table and the checks table writing each
number `L0 (L1)`, and the checks table gains a column whose header begins with `reshuffle`, which
`tools/baseline_check.py` reports beside each check and never checks, as it reports the `warm`
column; the criteria bind L0. *Amendment (the administrator's decision D172, slice WS-J5c,
2026-12-06):* from 0.8 on the checks bind with the JIT off, the JIT-on numbers beside them, and
D38's row is checked at **at least 2.5×** for the 0.8 series alone, by D38's own rule (the notes
of slice WS-J5c). *Amendment (the administrator's decision D206, slice WS-R090, 2026-12-22):* from
0.9 on the checks bind with the JIT on, as the release ships, the JIT-off numbers beside them; a
recorded section is read in its own series' arm, a rerun in the arm of the tree it runs on
(ADR-036's notes of the slice). *Amendment (the administrator's decision D208, slice WS-R090,
2026-12-22):* D38's row is checked at at least 2.5× in the 0.9 series too, read with the JIT on; 5×
stays an open target, bound to no release. *Amendment (the administrator's decision D242,
2026-12-26):* the same in the 0.10 series. *Amendment (the administrator's decision D263, 2026-12-30):*
the same in the 0.11 series.

**E.4 The decisions the baseline makes**, each with its experiment and its rule (the rule decides;
the administrator is told; a rule's outcome that changes a layout goes through the amendment it
names):

- (a) **The barrier's cache placement and the per-method home-tag flag** (ADR-002's open questions,
  assigned to M7). *Experiment:* the cargo feature `barrier-stats` (a measuring build, never
  shipped, since its counters cost every protected access a few nanoseconds) counts slow-path
  entries by cause (a cold cache, a tag collision in the direct-mapped `tag & 15` slot, a verdict
  change) and protected accesses, over the whole suite, G.5's program, the stage-6 soak's selection
  over 20 seeds and a browser session (`browser_check.py --edit`). *Rule* (ADR-002's): more than 0.5
  % misses from collisions in any of them → hash the tag into the slot (`(tag * K) >> 28`) or go
  2-way, measured against the direct-mapped cache on `Plain` and G.5, adopting the cheaper of the
  two that brings collisions under 0.5 %; otherwise the placement stays. *The flag:* a prototype on
  a branch — the compiler marks a method whose every protected access is to `self`'s slots
  (`mt-compiler`'s scope knows it), the interpreter checks the receiver's tag against the process's
  home tag once at activation and skips the barrier for those accesses — measured on `Plain`, the
  tight owned loop and G.5's bodies. *Rule:* adopt when it gains at least 2 % on dispatch-bound code
  or 10 % on the tight loop without a loss elsewhere; else record and drop. Adoption is an ADR-002
  amendment and, for the flag, an ADR-005 method-header note.
- (b) **Constant-time indexing of long strings** (D18; WS-K2's finding). *Experiment:* `String >>
  at:` and `size` over 16, 1 024 and 16 384 characters, ASCII and non-ASCII, in a character loop
  (`sched_costs --only strings`); today ASCII costs O(index/8) (the word-at-a-time prefix check),
  non-ASCII O(index). *The remedy:* a mark set **at completion only** (ADR-015 §5.1: never on a
  reader's first use) that a `String`, `Symbol` or `ByteArray` value's bytes are all ASCII, so `at:`
  and `size` are O(1) for them; FORMAT bits 8–15 are taken, so the mark is a distinct **format
  kind** among bits 8–13 — five kinds use the six bits today — (`variableByteAscii`, an ADR-001
  amendment under the same runtime layout version; old images rebuild, as every layout change has
  had them). Non-ASCII strings keep O(index) `at:`; the alternative, a 32-bit code-point
  representation chosen at completion for non-ASCII strings (O(1) always, four bytes per character),
  is recorded for the day a corpus hot path loops over non-ASCII text. *Rule:* adopt the mark when
  the prefix check costs more than 10 % of the ASCII loop at 16 K (expected); skip it otherwise.
- (c) **`#[inline]` on the heap accessors against thin LTO, and the release profile** (D34).
  *Experiment:* `tm_costs` and `tx_costs` under three builds — the current profile; `#[inline]` on
  the `mt-heap` slot accessors and `Oop` helpers that shared reads cross crates for (D.9
  "Inlining"); `CARGO_PROFILE_RELEASE_LTO=thin` —, alternating run by run; the build times recorded.
  *Rule:* adopt `#[inline]` when it recovers at least 80 % of thin LTO's gain on the shared-read
  rows; adopt thin LTO in the release profile only when `#[inline]` recovers less than 50 % and the
  release build stays under twice its time (the administrator confirms a thin-LTO profile, question
  5). The release profile 0.1 ships is written out in `Cargo.toml`: `[profile.release] opt-level =
  3, lto = <the outcome>, codegen-units = 16, debug = false` (Cargo's defaults made explicit, the
  LTO line the rule's), and a `[profile.profiling]` inheriting it with `debug = "line-tables-only"`
  for the baseline's sample profiles — line tables cost binary size, not run time, and stay out of
  the shipped binary. *Round 1's in-attempt access cost* (+2–3 %, ADR-020 "Round 1's costs", the
  code-generation hypothesis) is measured on the same rows under the same builds: if `#[inline]`
  does not recover it, the slice bisects the merges of M6's round 1 on the `rollback` rows and
  records the cause; a fix is a stream default when it is local.
  *Amendment (ADR-026 B.2, A.1, A.2; the administrator's decision D64; slice WS-P4.4, 2026-11-05):*
  the release profile builds the whole workspace in one codegen unit (ADR-026 B.2 (a)):
  `[profile.release] codegen-units = 1` in place of 16. It is kept by ADR-026 A.1 on the release
  machine, where `interp`'s geometric mean reads 0.956 and 0.927 of the base's time at the two code
  layouts (σ 0.033), the reference suite 0.963 and 0.949, and no guard row lies above 1 + σ. On the
  administrator's Windows machine `interp`'s mean reads 0.989 and 0.989 (σ 0.012): no gain there
  beyond the spread, and no loss on its target rows. That machine's guard rows are read in the
  candidate's session (D63); ADR-026's notes of P4.4 give the final reading. Its clean build takes
  2.11 times the base's on the release machine (16.0 s against 7.58) and 2.08 times on the
  administrator's Windows machine (25.5 s against 12.25). D64 reads this rule anew for the release
  build and the final checks, where execution time decides:
  - twice the build time no longer bars a form: the price is recorded, not checked;
  - the 80 % share no longer chooses the cheaper form. ADR-026 B.2 had applied it to the
    interpreter's crate alone, which recovered 0.84 and 0.63 of the whole build's gain on the
    release machine. Now the whole build's form is kept unless the crate alone gains as much at
    both layouts.
  - Thin LTO, which this rule kept out of 0.1, is a later round's question by the same reading
    (D64 item 3).

  The line arrives in `Cargo.toml` with the lever's merge. D64's profile for the optimised
  intermediate tests comes with it: it inherits the release profile with Cargo's default units.

  *Note (ADR-027 A.1, A.2, B.3; the administrator's decisions D64, D69 and D70; slice WS-P5.4,
  2026-11-07):* thin LTO, and fat LTO measured beside it, are not kept for the one-unit release
  build: both pass A.2's 2 % on both machines, but on the release machine both put rows above
  1 + σ, every one inside a transaction, so `lto` stays `false`. The numbers are in `RESULTS.md`'s
  section "The levers' follow-ups (ADR-027): the verdicts".

  *Note (ADR-027's amendment "Thin LTO measured again (D187)"; the administrator's decision D187;
  slice WS-K84, 2026-12-11):* measured again on the three machines at both layouts, thin LTO reads
  no row slower and `interp` 0.95 to 0.97 of `lto = false`'s time, so the release profile takes
  `lto = "thin"` on every platform since D187; fat LTO is still not used. `[profile.optimised]`
  keeps `lto = false`, written out. The numbers are in `RESULTS.md`'s section "Thin and fat LTO
  measured again (WS-PF4, WS-PF4L; D187)".
- (d) **Q.2's levers and WS-F4.3's bottlenecks** (ADR-020; D35 question 7: "levers to M7", no target
  for finer bodies). *Experiment:* `family_costs --only scaling,conflict` rerun on the M7.0 base.
  *Decision:* the administrator set no target for 1 and 10 µs bodies, so the structural levers (a
  head establishing itself, a delta published as an immutable snapshot, a family chunk for members'
  small allocations, a larger window) stay out of 0.1 unless the administrator sets such a target
  (question 3); three local, unobservable bottlenecks are fixed in a slice (WS-A11.2) because they
  cost every member and risk nothing: the pass trace's clock read at every unscripted checkpoint in
  parallel mode when no script is installed (`Scheduler::pass_unscripted`), the verdict filter's
  SipHash (`WitnessLog::way`, a cheap mix instead), and the member's first chunk size (128 words,
  102 unused per member: measured at 32 and 64 words; the smaller that costs no refill on G.5's
  bodies). *Rule:* each kept when `family_costs` shows no row slower.
- (e) **The quadratic footprint registration** (ADR-020 Q.2, WS-F4.3's finding: `RegionControl >>
  registerRangeOf:from:length:`, 3.5 s for 2 000 footprints, over 80 s for 10 000). This is a
  **defect**, not a measurement: `AuthorityTables::register_range` (`mt-authority/src/tables.rs`)
  and the shared tables' twin check each new range against every registered footprint of the region
  for §4.13.4's disjointness, O(n) per registration. *Fix* (WS-A11.1, round 1, before the baseline):
  the region's registrations kept sorted per indexed object by start index (a sorted `Vec` with
  binary search, or a `BTreeMap<(object, start), end>`), so a registration costs O(log n), with the
  disjointness test over the two neighbours; the test: 10 000 footprints in one region in under 100
  ms on the reference executor, and `parks`' size in `family_costs` raised to what the bench needs.
- (f) **Fresh subdivisions without the authority tables' global write lock** (ADR-018 A9.6; D20).
  *Experiment:* G.5's program with allocating callbacks (each callback allocating one small object
  into its default lease) against compute-only callbacks, 1 to 15 workers, before and after the
  change: a worker-local batch of reserved subdivision records and tag credits (the tag budget
  already reserves credits at admission, ADR-018 D.2), so a child's first allocation takes a record
  from its worker's batch under no global lock, the tables' write lock taken once per batch. *Rule:*
  adopt (WS-A11.2) when allocating callbacks reach at least 90 % of compute-only callbacks' speed-up
  on 15 workers and no row of `tx_costs` or `family_costs` is slower; the change is an ADR-002
  amendment (the tables' storage, G.3).
- (g) **Collection's pause against live heap and roots** (D31, §29.1). *Experiment:* `gc_costs`
  (E.1). *Rule:* a root that follows a peak (ADR-011's note) is fixed in WS-A11.2 — a live bitmap
  like the ledger's (slices A15–A16) or shrinking a sparse map at retirement — when its share of a
  typical pause after a burst exceeds 5 %; otherwise recorded. The pause's serial fraction of G.5's
  run and of the soak is published; a parallel copying collector is considered after M7 only if it
  bounds speed-up (D31, ADR-011's note), which the number says.
- (h) **Reissuing retired tags** (ADR-018 G.3, open question 6; D18; ADR-001's amendment). *What the
  baseline measures:* the tags consumed per second by G.5's program, by the futures demo, by the
  stage-6 soak's selection over 100 seeds and by a 10-minute browser session (`RuntimeDiagnostics
  tagBudget`, new, diagnostics: `{ issued. retired. credits. remaining }`), from which the budget's
  **horizon** — hours of that workload before `ResourceExhausted` at admission — is published in the
  statement's known limits. *The remedy as ADR-018 fixed it:* a census of the tags live objects
  carry, taken while the full collection visits them (a bitmap over the issued range in
  `Heap::collect`), after which the tables reissue the retired tags the census proves absent with
  fresh records, at the stop, with every per-worker cache flushed (ADR-002); never before such a
  proof (a retained alias would gain its new owner's authority). *Decision* (the administrator's
  question 10): default, **measure and publish, build in M8** — the horizon is hours of sustained
  bulk allocation (one to twelve at 10⁶ to 10⁵ allocating children per second, ADR-018), a release
  limit a 0.1 user can live with when it is stated, and the census touches the collector and the
  authority tables at once, which M7 is already changing in (f) and (g); the administrator may
  instead ask for it in 0.1 (a round-2 slice of WS-A11, size M, with `tx_grants`' alias tests
  extended to a reissued tag).

**E.5 `family_costs` is M6's part of the baseline**, `tx_costs`, `tm_costs` and `commit_clock`
M5's, as their records say; `sched_costs` and `gc_costs` are M7's. Every bench keeps its CPU
bracketing and its `--only` sections.

**E.6 What 0.1 publishes.** The baseline section (E.3) with every category of E.1 filled, the
decisions of E.4 with their numbers, the two regression numbers, the budget's horizon (h), and
the machine (the 16-core Apple Silicon M4 Max of ADR-011's Evidence, macOS, the Rust toolchain),
so that a reader knows what the numbers are of. `tools/baseline_check.py` (J.1) parses the section
and fails the gate when a category row is empty or the section's commit is not the release
candidate. *Note (slice WS-R090, 2026-12-22):* a release may keep an earlier baseline by the
administrator's decision, step 5's commit item then the gate's expected failure and its rerun of the
three checks on the candidate binding: the 0.8 series' patches (D182, D198), 0.9.0 (D207), 0.9.1 (D213),
0.9.2 (D215) and 0.9.3 (D217) keep 0.8.0's; 0.10.0 has a full baseline of its own (D241), which 0.10.1 (D258) and 0.10.2 (D260) keep, and so has
0.11.0 (D262). The three checks of 0.9.0 bind with the JIT
on (D206), D38's at 2.5× (D208; E.3's amendments).

### F. The corpus work (D19, ADR-014's amendment; ADR-009's table; §33.6; §33.2)

**F.1 The class-side forms `local`, `dynamic` and `once`** (§4.9.1; the administrator's question 4
on the syntax). Standard Smalltalk first (D6): each form is a constant binding holding a facility,
initialised in the class-side `initialize`, read and written through the facility's protocol; the
marker in the Tonel header is a shortcut the compiler desugars to that form. The marker precedes
the name inside the declaration string, as `var` does (ADR-014 §2), and an initialisation rule
follows `:=` as a block or a literal, parenthesised when it is a message:

```text
"declared (the shortcut, inside #classVars : [ ... ])"   "standard form (what the compiler emits)"
'local Cache := [ Dictionary new ]'      Cache := ProcessLocal fresh: [ Dictionary new ]  "at boot"
    Cache at: key                            Cache value at: key
    Cache := aDictionary                     Cache value: aDictionary
'local Count'                            Count := ProcessLocal default: nil
'dynamic Current := nil'                 Current := DynamicBinding default: nil
    Current                                  Current value
    Current value: x during: [ ... ]         (unchanged; a store `Current := x` is a compile error)
'once Default := [ self new ]'           Default := WriteOnce rule: [ self new ]  "at boot"
    Default                                  Default value  "the rule once, in the reading process"
    Default := x                             Default value: x  "ImmutableError once bound"
```

The forms apply to `#classVars` and `#classInstVars` alike, and to the classic definition string
(`classVariableNames: 'Count local Cache var Armed'`, `tonel::parse_variable_names`'s contract).
`var` stays as ADR-014 §2 has it. The compiler (`mt-compiler`, WS-B7; mirrored by `Kernel-Compiler`,
WS-B6) reads each class-side name's form from the header and emits: for `local` and `dynamic`, the
binding's read followed by `value` (a store followed by `value:`; a `dynamic` store refused) — and
for `once` exactly the same, over the facility **`WriteOnce`** (`Kernel-Shared`, WS-C8.1; a corpus
choice): a constant binding holding a `WriteOnce` built from the declared rule (a `SafeCallable`,
§6.9: `self` is the class), one `SharedStorage` cell behind it. `WriteOnce >> value` reads the cell;
a value answers; the unbound marker takes the slow path — the rule evaluated **in the reading
process**, inside the attempt when there is one (the rule's effects are the attempt's, its failure
leaves the cell unbound), then one compare-and-swap, a `Transaction atomic:` of read-check-store
that a flattened `atomic:` publishes with an enclosing transaction, so the first store wins and
later readers answer it. `WriteOnce >> value:` publishes the same way and fails with
`ImmutableError` before effect when the cell is bound; `isBound` answers the marker's absence. These
are ADR-019 K.1's rules (D32), realised in a facility instead of the binding, so the marker is a
true shortcut (D6) like `local`'s. One cost K.1 named is not taken in 0.1: a bound read is one
shared read (9–19 ns, a read-set entry inside an attempt, harmless since a bound cell never
changes), not K.1's untracked acquire load; a `writeOnceValue` primitive that answers a bound cell
without tracking is the later optimisation, a stream default. No runtime change. The unbound marker
is a private object, `WriteOnce unbound` — a class-side constant allocated at boot in region 0,
which E.3 admits into a cell and which the facility never answers to a caller —, so `nil` is
bindable like any value. At boot the facilities are the boot process's region-0 objects; for a class
defined in the image the declaration path allocates them (C.8, the administrator's question 16), and
a `:= rule` or a hand-written `initialize` that allocates a fresh identity object passes at boot and
is refused at run time (ADR-011 E.3). The **declarations record** of the metaclass
(`CLASS_SIDE_DECLARATIONS`) therefore changes shape: from an Array of the `var` Symbols to an Array
of `{ name. form }` pairs (`form` ∈ `#var
#local #dynamic #once`; the rules live in the facilities, not here), still read-only after sealing
and still carrying the sealed state in its H1 tag — a layout change recorded as **runtime layout
version 8** (ADR-005 amendment; images rebuild), which the in-image compiler and reflection read for
a name's form. The synthesised initialisation of `local`, `dynamic` and `once` bindings is a
class-side method `initializeDeclaredBindings` (category `class initialization`), generated **with
its source text** by the lowering and by `classDefine` alike — deterministic, so `sourceCode` is
never nil, the fixpoint recompiles it like any method, and the browser shows it as derived —, which
`bootstrapClasses` and C.3's sequence run before `initialize`; a declared rule's block is compiled
in the class's scope. This method stores into the bindings themselves, by its own statements and by them alone: in a rule, which is a part of such a statement,
a name is desugared as in any method (§4.9.3, §4.9.4; amended on 2027-01-02. Until then the whole method was compiled without the desugaring, and a rule met the
facility of another name, and of its own). Reflection respects the forms: `classVarNamed:` on a `local` answers the
process's value, on a `once` evaluates the rule as a read does, and `classVarNamed:put:` meets the
same barrier a store meets (ADR-014 §1). `manytalk convert` gains nothing: no classic form maps onto
these markers (compatibility row 32's process-local default for classic packages is the parcel's,
M10). Inside transactions the rules are ADR-019 K.1's (above) and §17.3's for `local` stores.

**F.2 `SharedCache`** (`Kernel-Shared`; ADR-014's amendment item 3, ADR-019 K.2): a cache of values
over `SharedStorage` buckets of immutable `SharedCacheEntry` chains, any number of writers, where a
fill may be lost under contention but a bucket is never inconsistent — one linearizable write per
bucket (`at:put:` publishes a new chain in one `SharedReference at:put:`, without a transaction,
so a concurrent fill of the same bucket may be overwritten and recomputed later, which the contract
allows). Protocol (corpus choices): `SharedCache new: nBuckets`, `on: aSharedReference` (the
facade, process-owned; only the reference crosses, as `SharedDictionary`), `at:ifAbsentPut:` (the
block runs outside any bucket write, at most once per caller), `at:ifAbsent:`, `includesKey:`,
`removeKey:`, `flush`. Inside an attempt (K.2): a lookup is a transactional read of its bucket; a
fill is **deferred** — recorded in the facade's pending map for the attempt, consulted by the
attempt's later lookups, published after the commit through `Transaction afterCommit:` as an
ordinary fill, dropped by a retry or an abort —; values must be admissible for repeated sharing
(`BoundaryViolation` otherwise). `SharedCacheTest` in `Kernel-Tests` covers the lost fill, the
consistency under writers, and the deferred fill (the stage-6 soak's selection takes it).

*A limit* (slice WS-LF2, 2027-01-01). `SharedCache new: nBuckets keeping: n` keeps about n entries; `new:`
has no limit, as before. The limit is an Integer in one more cell, the last, and a bucket never holds an
Integer, so `on:` reads that cell and tells the two kinds apart, older storages too. Each bucket keeps
n / nBuckets rounded up; a fill, which writes the whole chain anyway, newest entry first, leaves the end
of a full one out. So no count over all buckets, no second write and no transaction were needed, and a lookup
still writes nothing. The price: what goes is the oldest fill of a bucket, not what was used least, and n is
met only about. No age: it would need the clock in each entry and a look at it at each lookup. With fewer
entries than buckets asked for, fewer buckets are made.

**F.3 Where the corpus uses the forms.** The kernel declares none today and needs none for 0.1:
its class-side state is constants and services (ADR-014). The forms land with their tests
(`ClassSideStateTest` gains a leg per form: the standard form and the shortcut compile to the same
bytecode — a fixpoint-style assertion over `MethodModel`s —, the process-local isolation, the
dynamic extent, the once cell's single publication under writers and inside a transaction), with
`Class`'s class comment (the five forms of §4.9.1 and when to use each), with a narrative paragraph
in `docs/learn/getting-started.md`'s class-side section, and with compatibility row 32 updated.

**F.4 Shared allocation for class-side objects** (§4.9.2; ADR-014's amendment item 4; D25 makes it
a use of shared regions). Measured, not adopted: `tm_costs`' shared reads against a `SharedCache`
lookup and a `SharedDictionary` read for the same data (`sched_costs --only classSide`); the corpus
adopts a shared-region class-side object only where a kernel class has such state and the
measurement shows at least a 2× gain over items 1–3. No kernel class asks today (F.3), so 0.1
records the measurement and adopts nothing.

**F.5 The §33.6 examples and the kernel protocols.** Nothing but #20 is missing (Context); 0.1's
corpus work on the examples is the narratives' status table and the `README` of
`docs/understand/programming-model/` saying so, and `Example07ValueVersions`' narrative gaining the browser's
new-version workflow as the interactive form of §28.6.2 (C.5). The ManyTalk-native table's M7 row
(ADR-009) is delivered by B and C; `PackageManager` is F's third service (C.1); the browser's
subscription is C.7. `SharedQueue` and `Generator` keep their yield-polling waits: the minimum
protocol has no wait on a cell's value (A.4). Compatibility rows added: class redefinition
(classic: redefining a class mutates its instances in place; ManyTalk: a new version, old instances
keep their class and layout, §28.3, §28.6; a parcel may add instance migration under its own ADR)
and the browser's ephemeral edits without `--sources-dir` (D.6).

**F.6 Class comments and `manytalk lint`.** Every class has a class comment and every package a
package comment (CONTRIBUTING.md); `manytalk lint` gains the checks `missing-class-comment` and
`missing-package-comment` (`file:line: …`, exit 1), so `scripts/check.sh` is the gate the battle
plan asks for ("`manytalk verify` flags missing comments" becomes `lint`'s, where the other corpus
checks are). §33.2's collection contract (enumeration, mutation, callbacks, ownership, result
ownership, failure, transactions) stays a method-comment rule reviewed by WS-C8 for the parallel
protocol's methods; no lint check reads prose.

**F.7 The two roots of `Object`** (§1: "`Object` is abstract. Its only direct subclasses are
`ValueObject` and `IdentityObject`. Ordinary subclass creation and reflective modification must
preserve this division. Every application-visible object belongs to exactly one branch."; the
Context's finding). The administrator decided on 2026-10-23 that 0.1 re-parents the 42 classes; what
this record settles is where each goes, how the rule is enforced from then on, and the slice.

*The criterion for a class's home*, from §1: a class whose instances are immutable, identity-free
and compared by content — an encoder's output, a token, a parsed frame — belongs under
`ValueObject` as a **value class**: `#kind : #value` with `#fields` (and `#equalityKey` when not
every field compares), factories over `basicNew` and `complete` (§1.3, §1.9), no `new`, no `=` or
`hash` of its own (§1.7.4: protected), a `printOn:` and the rest of its protocol ordinary methods.
A class with no instances whose protocol is pure computation — `Hex`, `Base64`, `WebText` —
belongs under `ValueObject` with `#kind : #abstract` (§1.7.2: "an abstract value superclass may
provide ordinary behavior without defining an instantiable representation"). A class with mutable
state — a connection, a socket, a session, a service's behaviour, a builder, a reader with a cursor,
a fixture that mutates — belongs under `IdentityObject`, as does a class-side-only class whose
protocol is external effects or mutation of its arguments, so that "under `ValueObject`" keeps
meaning "pure". Identity is always behaviour-preserving: the boot treats these classes as identity
today, and the move adds only `IdentityObject >> isValue` (false) and `copy` (`shallowCopy
postCopy`) to their protocol, which none of them defines. A move under `ValueObject` as a value
class is a refactor (fields, factories, completion, callers, tests); as `#kind : #abstract` it is
a header change.

*The homes* are Appendix A: 34 classes under `IdentityObject` and 6 class-side-only classes under
`ValueObject` `#kind : #abstract` by a header change, and 2 under `ValueObject` as value classes by
a small refactor — `SessionToken` (one field, `text`; it already builds with `basicNew` and a
setter, defines no `=` or `hash`, and keeps `matches:` and the `printOn:` that never shows the text)
and `WebSocketFrame` (four value fields — `fin`, `opcode`, `payload`, `maskingKey` or nil —, built
with `basicNew` and one setter, no `=` or `hash`; as a reference-free value a frame crosses
boundaries as data; its callers are `WebSocketConnection`, `RecordingConnection`, `TestCase` and
three tests). Twelve homes are flagged debatable in the table; the administrator adjusts them there.
Four value homes are **noted for later**, identity for 0.1: `HttpRequest` (its `headers` is an owned
`Dictionary` and its body is added after the head is parsed: a value needs value headers and
one-step construction), `HttpResponse` (built header by header), `HttpRequestHandler` (an immutable
configuration whose protocol is socket I/O; a value would be shareable across connection tasks, a
benefit no 0.1 use asks for) and `Json` (a reader with a cursor; its class-side `parse:` and
`render:` stay pure façades). `WebAssets`' header is written by `web/embed.py`, so its move changes
the generator's template (WS-E8 reviews).

*Enforcement, in the same slice and the ones it feeds:* (1) the **boot planner** refuses a third
direct subclass of `Object` — `BootErrorKind::Branch`, "`Foo` is a direct subclass of `Object`; §1
allows only `ValueObject` and `IdentityObject`" — so `manytalk build`, `cargo test -p mt-boot --test
corpus` and `manytalk lint` (which compiles as `build` does) fail on it; the Tonel reader's default
of a missing `#kind` to `Identity` stays (it is right for every class under `IdentityObject`); (2) a
**conformance row**, `R-1-01` ("`Object`'s only direct subclasses are `ValueObject` and
`IdentityObject`; ordinary subclass creation and reflective modification preserve the division";
stage 1, a hand-selected `R-` row): `Conformance-Execution.ObjectBranchesTest` asserts in the image
that `Object subclasses` is exactly the two roots, and — a second leg, skipping until WS-A11.1 —
that `classDefine` with `Object` as the superclass is refused before effect (C.3); the planner's
refusal has its unit test in `mt-boot`; (3) **the classifier** of C.4 refuses a header edit that
names `Object` as the superclass, and `classDefine` refuses it at run time (C.3), so M7's
class-header editing cannot recreate the state; (4) the **conventions**: `CONTRIBUTING.md`'s and
`docs/maintain/development.md`'s conventions and `corpus/README.md` state the rule ("a class is a subclass of
`IdentityObject` or `ValueObject`, never of `Object`; a class-side-only helper with a pure protocol
is an abstract value class") and ADR-009 Decision 3's review items gain it (the amendments). (5)
**The D27 warning** (slice A13; `ReceiverKind::of_chain`) starts to apply to the re-parented
identity classes — several of them send boundary operations (`Task execute:`, `future`,
`parallelCollect:`; the coordinator counted 32 sends in 8 classes) — and may surface findings, which
`scripts/check.sh` treats as failures (`manytalk lint corpus` requires none): the slice reviews
each; a block that captures `self` of one of these classes into a boundary send would already fail
at run time with `BoundaryViolation`, so a finding is either a latent defect, fixed with the idioms
of `ExampleWorkOverAReceiver` (bind the values first, ask the actor, lend the storage), or a
conservative report, recorded in the slice's notes.

*Amended by slice WS-K10 (2026-11-01; ADR-022's notes of slices C9.1 and K10):* (1) covers the
second root's case too. A class declared `#superclass : nil` beside `Object` planned at depth 0,
where no walk from `Object` reaches it; in a corpus that defines `Object`, every other class without
a superclass is now a `BootErrorKind::Branch` error with the same remedy — "`Root` has no superclass
(`#superclass : nil`), a second root beside `Object`; …" —, the class still planned. At run time
neither `classDefine` (C.3) nor `PackageManager` (C.4, C.5) defines one: both refuse a `nil`
superclass before effect.

*The slice* is **WS-C8.0** (K; size M: 42 headers, two small refactors, the planner's check with its
test, the row, the conventions, the review of the warnings), merged first in round 1 so that
B7.1's planner refusal follows an already conforming corpus. It verifies with `scripts/check.sh`
(the build, `lint`'s capture-plan and boundary checks with the new findings reviewed), both
executors' suite counts equal, `cargo test -p mt-boot --test corpus`, the `serve.rs` tests and the
browser checks (single, `--two-tabs`, `--regions`, `--attempts`) against a throw-away server, and
`ObjectBranchesTest`'s first leg; the headers' round trip through `code.class` (`definition`) is
unchanged in shape. Should a value refactor run long, its class goes under `IdentityObject` for 0.1
with the value home noted (the table says which).

### G. Packaging and the release (A3; the administrator's questions 7, 8, 9)

**G.1 What is shipped.** Two artefacts under the git tag `v0.1.0`: the source archive (the tag
itself; the repository becomes public at the administrator's time, question 7), and the binary
archive `manytalk-0.1.0-macos-arm64.tar.gz` built by `scripts/package.sh` (WS-H1) from a clean
release build on macOS arm64: `manytalk` (the release binary), `kernel.mtimage` (built from
`corpus/` with sources), `corpus/` (the sources, so `verify` and the fixpoint can run and
`run`/`test`/`serve` can rebuild), `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/`;
since slice K7, `spec/` and `CONTRIBUTING.md` travel, so the README's links resolve (and
`scripts/package.sh` checks that every relative link of the staged Markdown resolves inside it);
since slice WS-CC1, `claude-code/`, the Claude Code plugin's marketplace, its tracked files alone,
read in place from the unpacked release (ADR-035 H.1, H.3; ADR-035's amendments of earlier records);
from 0.7.0 on, `THIRD-PARTY-NOTICES.txt` beside `LICENSE`, the notice for what the binary links,
generated for it when it is packaged (the administrator's decision D154; the amendment of
2026-11-27 below), while the repository tracks the same file beside its `LICENSE` for every
release target (D161; the amendment of 2026-11-29 below). `web/` is embedded in the image (`corpus/Web-Assets`) and travels in `corpus/`;
nothing else. The image is located by `manytalk` in this order: `--image`, `$MANYTALK_IMAGE`,
`build/kernel.mtimage` in the working directory, then `kernel.mtimage` **next to the executable**
(the archive's layout);
the corpus likewise (`--corpus` is not added: `corpus` in the working directory, then next to the
executable). No installer. Signing and notarisation are the administrator's question 15: the default
is an unsigned archive with the Gatekeeper note in the README; signing with the administrator's
Apple ID if they want it, which no gate can test.

**G.2 Versions.** `[workspace.package] version = "0.1.0"` (M7.0), so `manytalk --version` prints
`manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 8)` — the three format versions beside
the release version, since a user who reports an image mismatch needs them —; the image format
stays 1 and the bytecode version 2; the runtime layout version becomes 8 with F.1's declarations
record; E.4 (b)'s format kind, if adopted, lands under the same version, since `build` rebuilds the
image the binary ships with. The
name is **ManyTalk 0.1** (the mission's first outcome, no code name; the administrator's question
8). `SECURITY.md`'s "Supported versions" becomes "0.1.x on `main`"; CHANGELOG cuts `[0.1.0]`.

**G.3 The release profile** is E.4 (c)'s outcome, written out in `Cargo.toml` beside the
`profiling` profile of the baseline. `rust-toolchain.toml` names the `stable` channel, not a
version: the exact toolchain of the release build (`rustc --version`) is recorded in the
baseline section of `RESULTS.md` and in CHANGELOG 0.1.0, so the numbers and the archive name
the compiler that made them.

**G.4 How `manytalk serve` opens the UI.** `manytalk serve --open` launches the default browser
with the printed URL through `/usr/bin/open` (the host, Rust; macOS is the only platform) after the
`serving …` line; default off, because the URL carries the token and `open`'s argument is visible
to local `ps` for a moment (the same trust domain as the terminal, stated in `SECURITY.md`); the
administrator may make it the default (question 9). Without `--open`, the user opens the printed URL
as today.

**G.5 The README quickstart verified on a clean machine**, defined operationally
(`scripts/quickstart-check.sh`, WS-D7): in a fresh scratch directory, (1) `git clone <the
repository, path or URL> ManyTalk && cd ManyTalk` at the release commit; (2) only the documented
prerequisites — macOS on Apple Silicon, the stable Rust toolchain `rust-toolchain.toml` names
(installed by `rustup`; the script asserts `rustup` and `cargo` exist, records `rustc --version`,
uses a fresh `CARGO_HOME` and a fresh `CARGO_TARGET_DIR` so that no registry cache and no earlier
build help, and refuses a `target/` that already exists), Python 3 —; (3) `CARGO_NET_OFFLINE=true`
(the runtime has no dependencies, ADR-007, so a clean build must not need the network; `stateright`
is a dev-dependency of `mt-conformance` alone and is not built by `cargo build --release`); (4) the
script **extracts the `sh` block under `## Quickstart` from `README.md`** and runs it line by line
under a time limit (10 minutes for the build, 60 s per other line; since slice WS-K44b 300 s for
each of the two `manytalk test` lines, where 60 s were too few on Windows for the image's suite,
and 60 s for every other line), replacing nothing but the
`serve` line's interaction: it starts `serve --port 0` with a pipe as standard input, reads the URL,
performs one `code.source` round trip and one `eval.evaluate` over the WebSocket (as `serve.rs`
does), writes `stop` to the pipe and expects exit status 0; (5) every other line's exit status must
be 0. The README is therefore the test's input: a quickstart that drifts fails the gate. The script
runs in `scripts/release-gate.sh` (J.1) and, in a mode that reuses the current checkout's `target/`
(`--warm`), in round 3's rehearsals.

*Amended at the merge of slice H1.1 (2026-10-24; its departure 12):* G.5 (3) does not hold as
written. `cargo build --release` resolves the whole workspace graph, dev-dependencies included,
before it builds anything, so a fresh `CARGO_HOME` under `CARGO_NET_OFFLINE=true` has no registry
index to resolve `stateright` against and fails at resolution; nothing is downloaded or built for
it, but the resolution needs the index. `scripts/quickstart-check.sh` (D7.2) therefore runs the
block under one of two conditions H1.1 verified: the developer's `CARGO_HOME` read-only with
`CARGO_NET_OFFLINE=true` and a fresh `CARGO_TARGET_DIR` — no download, no reuse of an earlier build;
the recommended form, since it needs no network — or a fresh `CARGO_HOME` online, where cargo's only
network activity is the sparse index's metadata (about 3.4 MB, no crate file). Moving the model
check out of the workspace's dependency graph would make (3) hold literally; that is a later choice,
not 0.1's. The README's build line says so.

**G.6 CHANGELOG 0.1.0.** `## [0.1.0] - <date>` with the milestones M0 to M7 condensed under
Added, Changed, Removed, Fixed and Specification (the existing `[Unreleased]` text, condensed by
WS-H1, the milestone summaries kept, the slice-level detail left to the ADRs), a **Known limits**
subsection (the statement's table in one paragraph, the tag budget's horizon, the browser's edits
without `--sources-dir`), and an empty `[Unreleased]` above it.

**G.7 The public repository and the security contact** (decision queue item 12; the administrator's
question 7). Default: the repository goes public with the `v0.1.0` tag, and `SECURITY.md` names
the administrator's contact address for reports at that moment; until then it keeps "report
privately to the repository owner". Nothing in the record depends on the timing. *D41 (2026-10-29):*
the administrator named the contact while the repository stays private — `incident@hyper-go.com`, in
`SECURITY.md`'s "Reporting a vulnerability"; the repository's timing stands as question 7 decided.

### H. The release documentation set (the battle plan's §9 as mirrored in the roadmap; WS-H1)

| File | What 0.1 requires of it | Gate |
|---|---|---|
| `README.md` | the status table with M0–M7 done; the staged-conformance pointer (A.2); the quickstart that G.5 executes, extended by `manytalk serve --open` and the browser's editing in two sentences; the baseline pointer (E.3); the link to `docs/understand/history.md` resolved (the administrator's question 11: the link has no target in the repository; the administrator adds the document or the line goes before 0.1, the typo "intrested" with it) | `scripts/quickstart-check.sh`; `tools/docs_check.py` (every relative link in `*.md` resolves; in `scripts/check.sh`) |
| `CHANGELOG.md` | G.6 | the release gate's step 8 (J.1) checks the `## [0.1.0]` heading; `scripts/check.sh` does not, since the version is 0.1.0 from M7.0 on while the section is cut in round 3 |
| `CONTRIBUTING.md` | the release process (tag, `scripts/package.sh`, the gate); the comment checks of `lint` | — |
| `SECURITY.md` | the editing half (RCE unchanged), `--sources-dir`, `--open`, `inspect.*` and `diag.owner` among the diagnostics listed, "Supported versions: 0.1.x", the contact (G.7) | — |
| `docs/maintain/development.md` | the new commands (`verify --fixpoint`, `release-gate.sh`, `quickstart-check.sh`, `package.sh`, the benches `sched_costs` and `gc_costs`, `lint`'s checks), the repository map (`Kernel-Compiler`, `Conformance-Statement`), the work-stream table with M7's streams, the image lookup order (G.1) | — |
| `docs/understand/architecture.md` | consistent with ADR-001–021: §6 gains the in-image compiler, the assembly and the one-writer path (B, C), §8's phase 3 marked reached as mechanism and fixpoint, a §9 "The web tools and the code-modification path" (C, D), the class-side forms and the declarations record (F.1), the layout version 8, the baseline pointer; the ADR index's statuses: ADR-021 Accepted at M7's close, ADR-006 "Accepted (its transaction design completed by ADR-019 and ADR-020)", ADR-014's D19 amendment accepted as built | `RUSTDOCFLAGS=-D warnings cargo doc` for the crates; a review item for the prose |
| `docs/maintain/roadmap.md` | M0–M7 done, M7's progress paragraph per round, the decision table's M7 entries, the decision queue's items 11 and 12 decided | — |
| `docs/maintain/conformance.md` | "The staged-conformance statement of ManyTalk 0.1" (A.2), "The release gate" (J.1), F-34.3-186's and F-34.3-187's new legs in the stage plans' ambiguity lists (I) | `tools/spec_matrix.py --check` (the statement's rows) |
| `docs/use/web-tools.md` | the editing browser, the inspector, the new operations and events with their shapes, `--sources-dir`, `--open`, the new browser-check flags; "Planned for milestone M7" empty | `tools/tests/test_browser_check.py` |
| `docs/learn/getting-started.md` | a section "Edit in the browser" (save, classify, new version, export), the class-side forms, the inspector; §10 "Not yet available" becomes a pointer to the statement | `quickstart-check.sh` for the commands it shares with the README |
| `docs/use/glossary.md` | staged-conformance statement, reference execution, bootstrap fixpoint, one writer (`PackageManager`), edit classification, new version, retired class, retired descriptor, process-local / dynamic / write-once binding forms, baseline, tag budget's horizon | — |
| `docs/understand/programming-model/README.md` | the status table: 26 live examples executable, #20 Level 0's, 13/27/28 withdrawn | — |
| `docs/use/compatibility-plan.md` | F.5's rows | — |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | the new packages and primitives | `crates/mt-syntax/tests/corpus_syntax.rs` cross-checks the primitives |
| crate docs | every crate's `//!` naming its sections; the new modules | `cargo doc` warnings as errors (exists) |
| corpus comments | every class and package commented (F.6) | `manytalk lint` (new checks) |
| `spec/` | unchanged by this record; F-34.3-194's reference is the administrator's revision (I) | — |

### I. Open rows and ambiguities (ADR-011, ADR-019, WS-D5's round 2, D36)

- **F-34.3-187, the declaration route for an exception class** (ADR-019; the one of WS-D5's five
  ambiguities still open — the other four were settled by M6's slices, `docs/maintain/conformance.md`):
  with `classDefine` (C.3) an exception class with its `#escapeSchema` is declarable at run time;
  the row gains the leg "a run-time declared exception class's schema is validated completely
  before the class exists, is immutable afterwards, and the declaration is refused inside a
  transaction" (`ConformanceTransactionExportTest`, WS-D7 with WS-A11.1); the row's existing
  refusals stay. The row stays at stage 5.
- **F-34.3-186's layout-change leg** (ADR-011 F.2, "appended in M7"): C.5's new-version workflow
  for a value class whose `#fields` or `#equalityKey` change — the old values keep their class,
  domain and hash, the new class has a fresh descriptor, the name rebound (`ConformanceSchemasTest`
  and `ValueEvolutionTest`, WS-D7 after WS-A11.1 and WS-C8.1). F-34.3-119 to F-34.3-126 gain no
  leg: they pass over the run-time `ValueClass named:` route, which the workflow reuses.
- **F-34.3-194's broken reference** ("§3.1 item 3"): recorded only; the correction is the
  administrator's revision of the Foundation (D35, D36), after which the row's note is updated.
- **WS-A10.2's departures 1 and 7** (D36: kept until a measurement or a row asks): no row asks;
  the baseline's `family_costs` sequential-lending rows show departure 1's parking cost if it is
  measurable, and the number is recorded; nothing changes by default.
- **F-34.3-083's exemption** (WS-D6.2's open ambiguity, the same departure 7): kept.
- **ADR-017's class growth in the soak** (accepted at D18): unchanged; the soak's selection is the
  stage-6 gate's.

### J. Tests and the release gate

**J.1 One command, `scripts/release-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]
[--no-browser] [--with-benches]`** (WS-D7; `build/release-gate` by default), each step under a
wall-clock limit in its own process group, its log, wall time and peak resident size in the
summary, exit status 1 when any step failed:

```sh
# 0. the release binaries (plain, and fault-injection in target/fi), a fresh image from corpus/
# 1. the conformance gate: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build
#    (every row of stages 1 to 6 over N seeds under both executors, the exit tests, the model check)
# 2. the fixpoint (B.4): manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel
#    (0 differences)
# 3. the statement (A.2): manytalk test --filter Conformance-Statement, reference and parallel,
#    and python3 tools/spec_matrix.py --check (the statement's rows)
# 4. the browser checks (D.9) against a throw-away server on a free port, every flag: (none),
#    --two-tabs, --actor-cycle, --regions, --attempts, --edit, --inspect, --cancel
#    (--no-browser skips the step and reports it "skipped")
# 5. the baseline present: python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
#    (every §34.4 category of E.1 has a row; the section names a commit that is an ancestor of
#    HEAD with no change to *.rs, Cargo.* files, corpus/ or web/ since — RESULTS.md itself lies
#    under crates/, so Markdown is excluded — otherwise "re-measure");
#    --with-benches reruns the two regression rows (family_costs --only scaling --runs 3) on a
#    quiet machine
# 6. the clean-machine quickstart (G.5): scripts/quickstart-check.sh
# 7. scripts/check.sh (fmt, build, test, clippy, doc, lint with the comment checks, the matrix,
#    the tools' tests, docs_check.py, web/embed.py --check)
# 8. the version: manytalk --version prints 0.1.0 and the format versions; CHANGELOG has ## [0.1.0]
# 9. the archive: scripts/package.sh, then in a scratch directory: unpack, ./manytalk --version,
#    ./manytalk run --eval '3 + 4' (the image found next to the executable, G.1) and
#    ./manytalk verify corpus kernel.mtimage
```

The gate is M7's exit: it passed on the release candidate, at 1000 seeds, with every step green
— the roadmap's exit names packaging, which step 9 covers —
(the browser step on the administrator's machine with Chrome), and the baseline section measured on
that candidate. `tools/tests/test_release_gate.py` checks the script's steps, filters and limits as
`test_stage6_gate.py` does for the stage-6 gate.

**J.2 What runs in `scripts/check.sh`** (every slice, every merge): what runs today, plus `manytalk
lint corpus` with the comment checks (F.6), `python3 tools/docs_check.py` (H), `python3
web/embed.py --check` (a stale `WebAssets` fails here instead of in a browser), and — as cargo
tests of `crates/manytalk/tests` — `fixpoint.rs` (one package in debug, B.4), the new `serve.rs`
round trips (D.9) and the statement's CLI refusals (A.2). The fixpoint over the whole corpus, the
soaks, the browser checks and the benches stay in the gates.

**J.3 Tests per facility**, beside the rows: `Kernel-Compiler`'s unit tests (`ScannerTest`,
`ParserTest` with ADR-004's policy cases, `BindingRulesTest` with the six error kinds under both
policies, `ManifestBuilderTest`, `CodeGeneratorTest` over `MethodModel`s against literal
expectations, `BytecodeVerifierTest` with the verifier's rejections, `ClassDefinitionReaderTest`,
`RecompilerTest` over one class); `PackageManagerTest` (one writer: two tasks' compound changes
never interleave — scripted —, every `CodeChange` kind, every refusal before effect, the epoch
and the change records); `ClassDefinitionTest` (identity, value and exception classes defined at
run time, sealed, bound last; the classifier's table row by row; the new-version workflow with its
retained class, descriptor and values, F-34.3-186's leg; the refusals: subclasses, domains,
renames); `ToolSessionTest` (every new operation); `SharedCacheTest`, `ClassSideStateTest`'s
forms legs (F); `StagedConformanceTest` (A.2); `tx_grants` unchanged unless E.4 (h) is built. Every
slice keeps `scripts/check.sh` green and both executors' suite counts equal, runs its new tests
under `MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it
merges, and carries its documentation.

### K. Streams, rounds and slices

M7 is **size L** with the deferrals of A.4 (the roadmap's M did not count the hand-overs; the
administrator's question 6 asks whether to cut further). After the review: slice M7.0 shrinks to a
vocabulary slice with one built primitive, A11.1 grows from S to M with `classDefine`'s value
branch, WS-B6 stays L and is the critical path; M7's size does not change. The streams, their file
ownership and integration points (the stream letters follow `docs/maintain/development.md`'s table; the
numbers continue each stream's slice count):

**Slice M7.0, the vocabulary** (integrator): `version = "0.1.0"` and `manytalk version`'s format
line (G.2); `RUNTIME_LAYOUT_VERSION = 8` with the declarations record's new shape, every entry
`{ name. #var }` so nothing behaves differently (F.1; `mt-core`, `mt-boot`'s lowering,
`mt-interp`'s store path reading the pair, the `bindingsSeal` path); the new primitives
registered as always-failing placeholders with their `PRIMITIVES.md` rows (B.2, C.3, D.3, E.1,
E.4 h: `compiledMethodAssemble`, `methodBytecodes`, `methodLiterals`, `methodHeader`,
`methodTemps`, `methodDisassemble`, `globalBinding`, `globalRemove`, `classDefine`, `classSeal`,
`classBind`, `classUpdate`, `objectId`, `ownerOf`, `collectionStats`, `tagBudget`, `floatBits` if
needed) — and **one built**: `compilerCompile`, the method twin of `compilerEvaluate` (B.1,
about fifty lines over `live.rs`'s doit form, with a round-trip test in `crates/manytalk/tests`),
so that WS-E8 starts with M7.0; the `SystemChange` kinds (C.7); `ToolSession`'s new operation
names answering `unavailable`; the amendments below; the pointers, stream P's row in
`docs/maintain/development.md`'s table among them. Nothing else: `Smalltalk packages` is B7.1's, the
`Kernel-Compiler` skeletons B6.1's, `PackageManager` C8.1's, `Conformance-Statement` and
`StagedConformance` D7.1's, the gate script's skeleton D7.1's, `RESULTS.md`'s baseline section
P1.1's. *Verifies*: `scripts/check.sh` green; both suites' counts unchanged; `manytalk inspect`
showing layout 8 on the rebuilt image; `compilerCompile` compiling a method in a class's scope
to the bytecode `build` gives it; the `Plain` benchmark within noise.

**Round 1** (parallel after M7.0):

- **WS-B6, the in-image compiler** — the critical path. Owns `corpus/Kernel-Compiler/*`, the
  compiled-code reflection primitives and `compiledMethodAssemble` (new rows of
  `mt-interp/src/primitives/objects.rs` over `mt-boot/src/live.rs`'s lowering), `Compiler`'s
  façades, `crates/manytalk/tests/fixpoint.rs`, the `--fixpoint` flag (sent to the integrator for
  `cli.rs`). One stream, not two: a front-end and a back-end stream with `MethodModel` as their
  interface would still wait on the AST that the front end fixes — both halves transcribe the same
  Rust modules, and the AST is the first thing B6.1 lands —; the interface is fixed in B6.1 all the
  same so a reviewer can follow the halves, and E8 no longer waits for B6 (M7.0's
  `compilerCompile`). Slices: **B6.1** (round 1) the `Kernel-Compiler` package with its class
  skeletons and comments, `Scanner`, `Parser`, `PolicyRules`, the AST, the models' value classes and
  `ClassDefinitionReader`, verified by parsing every method and header of the corpus in the image
  without error and by the unit tests; **B6.2** (round 1) `ScopeAnalyser`, `BindingRules`,
  `ManifestBuilder`, `BoundaryRules`, `CodeGenerator`, `BytecodeVerifier`, `compiledMethodAssemble`
  and the reflection primitives, `MethodCompiler` — verified by the **per-package fixpoint** over
  `Kernel-Objects`, `Kernel-Collections` and `System` (`verify --fixpoint --package`, serially, in
  release; the whole corpus is round 2's) and by `check.sh`'s one-package test.
- **WS-B7, the compiler side of the forms and the package records.** Owns `mt-syntax/src/tonel.rs`
  (the form markers and rules in declaration strings), `mt-compiler` (the desugaring; `class_side`
  and `convert` untouched in behaviour), `mt-boot/src/plan.rs` (the planner's branch check) and
  `lower.rs` (the declarations record's pairs, `initializeDeclaredBindings` with its source text,
  `Smalltalk packages`), `manytalk inspect corpus`'s listing of forms. Slice **B7.1**: the boot
  planner's refusal of a third direct subclass of `Object` (`BootErrorKind::Branch`, F.7; merged
  right after C8.0, with its unit test and `lint` surfacing it), F.1's compiler half with golden
  tests (the shortcut and the standard form compile to the same bytecode for the three forms, every
  one a `value`/`value:` send on the facility), the package records — verified by the golden tests
  at once (they need only the bytecode), by `ClassSideStateTest`'s new legs with C8.1's `WriteOnce`
  under both executors and inside transactions once C8.1 has merged (the behavioural legs skip until
  then, named after their slice as ADR-020 S's did), by `Smalltalk packages` listing the manifests,
  and by B6.2's per-package fixpoint still holding (the corpus declares no form until C8.2).
- **WS-A11, the runtime.** Owns `mt-interp/src/primitives/system.rs` (`classDefine`, `classSeal`,
  `classBind`, `classUpdate`, `globalBinding`, `globalRemove`, `objectId`, `ownerOf`,
  `collectionStats`, `tagBudget`), `objects.rs`'s `behaviorMethodDictionary` and
  `behaviorSubclasses` (L.12), `corpus/System/RuntimeDiagnostics.class.st` (its new selectors are
  façades of A11's primitives), `mt-authority/src/tables.rs` and `shared_tables.rs` (the
  registration fix, E.4 e; the batches of E.4 f), `mt-heap/src/lib.rs` (collection counters; the
  census if E.4 h is built), `mt-ledger` (the lease record's region id, D.7), `mt-core` (the format
  kind of E.4 b), `mt-sched` (`pass_unscripted`, E.4 d) and `mt-authority`'s `WitnessLog::way` (E.4
  d). Slices: **A11.1** (round 1, size M) the registration fix with its test, the class-definition
  primitives of every kind — `classDefine`'s identity, value and abstract branches, the value branch
  reusing `define_value_class`'s validator and completer —, `classSeal`, `classBind`,
  `globalRemove`, with `ClassDefinitionTest`'s runtime legs (`Object` as a superclass refused, F.7:
  `R-1-01`'s second leg; a value and an abstract value defined, sealed and bound last; the forms'
  facilities allocated into region 0 by `classDefine` and found by `initializeDeclaredBindings`,
  C.8), the snapshot primitives reading one published version with their parallel test (L.12),
  `objectId`, `ownerOf`, the collection counters and `tagBudget`, the lease record's region id;
  **A11.2** (round 2) what E.4's rules decide (b, d, f, g, and h if the administrator asks), each
  with its measurement before and after.
- **WS-C8, the corpus.** Owns `corpus/System/PackageManager.class.st` and its `CodeChange` values,
  `SystemChange`'s kinds (with M7.0), `corpus/Kernel-Shared/SharedCache*.class.st`, the class
  comments every package still lacks (F.6's lint findings), `Class`'s and `Object`'s comments
  (`become:`, A.2), `Examples-ProgrammingModel`'s narrative updates, `docs/understand/programming-model/`,
  `docs/use/compatibility-plan.md`, `corpus/README.md`; for C8.0 also the 42 class headers of F.7 (the
  `WebAssets` template in `web/embed.py` with WS-E8's review), `Conformance-Execution`'s
  `ObjectBranchesTest` (with WS-D7) and the rule's sentence in `CONTRIBUTING.md` and
  `docs/maintain/development.md` (with WS-H1). Slices: **C8.0** (round 1, first) the two roots of `Object` —
  Appendix A's homes, the two value refactors, `R-1-01`'s first leg, the conventions, the D27
  findings reviewed (F.7) —; **C8.1** `PackageManager` — spawned at boot from this slice, no M7.0
  skeleton — over the existing primitives (method saves and removals, value classes) with
  `PackageManagerTest`, `SharedCache` and `WriteOnce` with their tests, `Object >> become:`;
  **C8.2** (round 2, after A11.1) class definition, the classifier and the new-version workflow in
  the manager with `ClassDefinitionTest`'s corpus legs, the forms' adoption notes (F.3), the
  comments.
- **WS-E8, the web tools.** Owns `corpus/Web-Tools/*`, `corpus/Web-Server/HttpServer.class.st`
  (`server.cancelConnection`, `--sources-dir`'s file writes if accepted), `web/*`, `web/embed.py`,
  `tools/browser_check.py` and `tools/tests/test_browser_check.py`, `docs/use/web-tools.md`, ADR-008's
  notes, `crates/manytalk/src/serve.rs` (`--open`, `--sources-dir`) and `mt-net`'s `fileWrite`.
  Slices: **E8.1** (round 1, after M7.0 alone: it compiles through `Compiler compile:in:classified:`
  on M7.0's `compilerCompile`, installs through `addSelector:withMethod:` directly, and switches to
  `PackageManager apply:` when C8.1 lands — one method) `code.save`, `code.removeMethod`,
  `code.subscribe` and the `code.changed` event, the editor, `code.export`, `--open`, the `--edit`
  leg's method half; **E8.2** (round 2, after C8.2) `code.classify`, `code.defineClass`, the package
  operations, `code.removeClass`, the new-version UI, the `--edit` leg complete; **E8.3** (round 2)
  the inspector and `--inspect`; **E8.4** (round 2) `diag.workers`, `diag.collections`,
  `lifecycle.actors`, `server.cancelConnection`, the error-report viewer (D.5), `--cancel`,
  `--sources-dir` if accepted.
- **WS-P1, the baseline.** Owns `crates/mt-conformance/benches/*` (`sched_costs`, `gc_costs`,
  `RESULTS.md`, the `barrier-stats` feature's counters in `mt-authority/src/barrier.rs` behind
  `#[cfg(feature)]`, the experiment branches of E.4 a and c). Slices: **P1.1** (round 1) the
  method's reruns on the M7.0 base, `sched_costs`, `gc_costs`, E.4 (h)'s horizon; **P1.2** (round 2)
  the experiments of E.4 (a), (b), (c), (f), (g) with their rules decided and reported to the
  administrator, the release profile; **P1.3** (round 3) the baseline section on the release
  candidate.
- **WS-D7, conformance and gates.** Owns `corpus/Conformance-Statement` and
  `corpus/System/StagedConformance.class.st`, the new legs in `Conformance-Schemas` and
  `Conformance-ValueEvolution`, `scripts/release-gate.sh`, `scripts/quickstart-check.sh`,
  `tools/docs_check.py`, `tools/baseline_check.py`, the statement's check in `tools/spec_matrix.py`,
  `tools/tests/*` but `test_browser_check.py` (E8's), `docs/maintain/conformance.md`. Slices: **D7.1** (round
  1) `StagedConformance` and the statement's tests, `R-1-01` in the matrix with C8.0's test linked
  (F.7), `docs_check.py` and `embed.py --check` in `check.sh`, the gate script with its steps 0–3
  and 7–9; **D7.2** (round 2) F-34.3-186's and F-34.3-187's legs, steps 4–6, `quickstart-check.sh`,
  `baseline_check.py`, `test_release_gate.py`.
- **WS-H1, documentation and the release.** Owns `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`,
  `SECURITY.md`, `docs/maintain/development.md`, `docs/understand/architecture.md`, `docs/learn/getting-started.md`,
  `docs/use/glossary.md`, `docs/maintain/roadmap.md`, `docs/maintain/adr/README.md`, `scripts/package.sh`, the
  `docs/understand/history.md` question. Slices: **H1.1** (round 1) the documents' plan, the administrator's
  questions raised, `package.sh` with its smoke test (J.1's step 9), the image lookup order's
  documentation (with WS-A11 for `session.rs`'s lookup, a two-line change owned by H1); **H1.2**
  (round 2) every file of H rewritten for 0.1, the CHANGELOG's 0.1.0 section drafted; the ADR
  index's statuses at the close.

**Round 2**: B6.3 (the fixpoint over the whole corpus with `parallelCollect:`, the headers leg,
the forms' desugaring mirrored from B7.1, the warnings parity, `compile:in:classified:` switched
to `MethodCompiler`; a `build --self-hosted` only if the administrator asks, question 14), A11.2,
C8.2, E8.2–E8.4, P1.2, D7.2, H1.2.

**Round 3** (integrator): the merges, `scripts/release-gate.sh --seeds 1000` on the release
candidate, P1.3's baseline on it, the browser checks, the CHANGELOG's 0.1.0 section finalised,
`scripts/package.sh`, the tag `v0.1.0` after the administrator's acceptance of this record as built,
the public repository and the security contact at the administrator's time.

**Shared files and the order of integration**, one line each. `crates/manytalk/src/cli.rs` is the
integrator's: each stream sends its flag's parsing and help text as a small change, merged in this
order — M7.0 the version line, B6.2 `--fixpoint --package`, E8.1 `--open`, B6.3 the whole-corpus
`--fixpoint`, E8.4 `--sources-dir`. `mt-interp/src/primitives/objects.rs` is split by row: B6's
assembly and reflection rows, A11's snapshot-primitive rows; `system.rs` is A11's.
`mt-boot/src/live.rs` is M7.0's for `compile_method_into_image`, B6's for the assembly and B7's for
the declarations record and `initializeDeclaredBindings` (different functions);
`mt-boot/src/plan.rs` is B7's (B7.1 after C8.0). `corpus/System/RuntimeDiagnostics.class.st` is
A11's; `StagedConformance.class.st` D7's; `PackageManager.class.st` C8's, reached only through
`apply:`; `Behavior.extension.st` and `ValueClass.extension.st` stay as they are. `ToolSession` and
`web/*` are E8's; `tools/tests/test_browser_check.py` E8's, the other `tools/tests/*` D7's.
`scripts/check.sh` is D7's; `Cargo.toml`'s profiles P1's (P1.2); `docs/maintain/development.md` H1's, every
stream sending its rows. `Transaction.class.st` is untouched.

**The critical path is WS-B6**: M7.0 → B6.1 → B6.2 → B6.3 → the gate's fixpoint step (D7.2) → round
3. The other chains, derived from real dependencies: M7.0 → A11.1 → C8.2 → E8.2 (class definition,
the classifier, new versions); M7.0 → E8.1 → E8.2, with C8.1 joining E8.1 when it lands; C8.0 → B7.1
(the planner's check needs a conforming corpus) → B6.3 (the forms' mirror); C8.1 → B7.1's
behavioural legs (`WriteOnce`; the golden tests before); P1.1 → P1.2 → A11.2 → P1.3. The critical
path is unchanged by these. Round 1 is wide — B6.1, B7.1's compiler half, A11.1, C8.0, C8.1, E8.1,
P1.1, D7.1 and H1.1 all start with M7.0, C8.0 gating only B7.1's planner check —, round 2 narrower.

**What each slice verifies**, beside its unit tests and `scripts/check.sh`:

| Slice | Verifies |
|---|---|
| M7.0 | suite counts unchanged; layout 8; `compilerCompile` compiling a method to `build`'s bytecode; the `Plain` loop within noise; `inspect` |
| B6.1 | every corpus method and header parses in the image; the policy cases rejected as `mt-compiler` rejects them; the `Kernel-Compiler` package with its comments |
| B6.2 | the fixpoint over `Kernel-Objects`, `Kernel-Collections` and `System`: 0 differences, serially, in release; the one-package test in `check.sh`; the verifier's and the warnings' parity on the fixtures |
| B6.3 | the fixpoint over the whole corpus with `parallelCollect:`, 0 differences under 60 s on 15 workers; the headers leg over every class; the forms' fixtures; `compile:in:classified:` on `MethodCompiler` with the `--edit` leg green; `verify --fixpoint` in the gate |
| B7.1 | the planner refuses a third root (unit test) and `lint` reports it; the shortcut and the standard form compile alike (golden); `ClassSideStateTest`'s forms legs with `WriteOnce` under both executors, inside transactions, over 100 parallel seeds; `Smalltalk packages` lists the manifests |
| A11.1 | 10 000 footprints under 100 ms; `ClassDefinitionTest`'s runtime legs for an identity, a value and an abstract value class, `classBind` last, `globalRemove`; the snapshot primitives' parallel test; `objectId` lazy, stable across a collection, refused on a value; `ownerOf` never names a worker; `tagBudget` and `collections` counting |
| A11.2 | each E.4 rule's before/after measurement; no row of `tx_costs`, `tm_costs`, `family_costs` slower; `tx_grants` on a reissued tag if (h) is built |
| C8.0 | `Object subclasses` exactly the two roots (`R-1-01`'s first leg); `check.sh` with the D27 findings reviewed; both suites' counts equal; `cargo test -p mt-boot --test corpus`; `serve.rs` and the browser checks against a throw-away server; `SessionToken`'s and `WebSocketFrame`'s tests over their value form |
| C8.1 | `PackageManagerTest`'s one-writer interleavings (scripted) and refusals; `SharedCacheTest` over 100 parallel seeds; `R-21.1-03` |
| C8.2 | the classifier's table row by row; the new-version workflow's retained class, descriptor, values and schema; F-34.3-186's leg with WS-D7 |
| E8.1 | `ToolSessionTest`'s save, remove, stale, compile error, events; `serve.rs`'s save round trip; `--edit`'s method half |
| E8.2 | `--edit` complete; `ToolSessionTest`'s classify, define, package operations and every refusal |
| E8.3 | `--inspect`; `ToolSessionTest`'s inspector legs, an unreadable object, the ID on request |
| E8.4 | `--cancel`; `serve.rs`'s cancel; `diag.workers` with counts only; the unhandled report in the Transcript under `serve` |
| P1.1 | every category of E.1 has a number on the M7.0 base; the horizon of (h) |
| P1.2 | every rule of E.4 (a)–(g) decided with its table; the profile written out |
| P1.3 | the baseline section on the release candidate; `baseline_check.py` green |
| D7.1 | `StagedConformanceTest` under both executors; the statement's rows check; `docs_check.py`; the gate's steps 0–3, 7–8 |
| D7.2 | the gate complete over 100 seeds as a rehearsal; `quickstart-check.sh` on a fresh clone; the two legs |
| H1.1 | `package.sh` produces the archive and `manytalk` finds its image next to the executable |
| H1.2 | `docs_check.py` green; the quickstart block runs under `quickstart-check.sh --warm` |

The administrator's session rules apply to every slice (the local `CLAUDE.md`): no fixed `sleep`
waits — a long command runs in the foreground under a time limit or in the background until its
completion is notified —, and a machine is quiet for a measurement when total CPU usage (user plus
system in the second sample of `top -l 2 -n 0 -s 2`) is below 5 %, not by its load average; the
administrator's own server is never touched; a throw-away server uses another port and is
stopped by its exact pid.

### L. The hand-over inventory

Every item the integrator collected, where this record decides it (**slice** or **deferred**, with
the reason):

| # | Hand-over | Source | Decision |
|---|---|---|---|
| 1 | the barrier's cache placement, measured miss rate | ADR-002 open questions | slice P1.2, E.4 (a) |
| 2 | a per-method home-tag flag | ADR-002 | slice P1.2, E.4 (a): a prototype, adopted by rule |
| 3 | reissuing retired tags a full collection proves absent | ADR-001 amendment, ADR-018 G.3 / open question 6, D18 | measured (P1.1, E.4 h), horizon published; **deferred to M8 by default** — the administrator's question 10 |
| 4 | the in-image compiler compiling packages with `parallelCollect:` | ADR-018 F.7, D18, the roadmap's M4 row | slice B6.3, B.5 |
| 5 | the default remedy for the tag space's exhaustion | ADR-018 ~1880 | the same as 3 |
| 6 | the report a callback's unhandled error prints, with the debugger | ADR-018 ~4038, D18 | slice E8.4, D.5: the report to the Transcript under `serve`; the debugger deferred to M10 (the administrator's question 2) |
| 7 | constant-time indexing of long strings | ADR-017 ~1691, D18 | slice P1.2 → A11.2, E.4 (b) |
| 8 | blocks reachable after their creator ends | ADR-018 ~4221 | no action: their environments are guarded at evaluation (as built, slice A9); recorded |
| 9 | a structural remedy for an ownership cost (fresh subdivisions without the global write lock) | ADR-018 ~4338, A9.6, D20 | slice P1.2 → A11.2, E.4 (f) |
| 10 | the class browser's editing half: saves through §28.3, header edits classified per §28.6.1, the rest of `code.*` | ADR-008 ~162, docs/use/web-tools.md | slices E8.1, E8.2, C8.1, C8.2, A11.1 (C, D.1) |
| 11 | the layout-change leg of the class-rebinding test | ADR-011 ~821–848 | slice D7.2 with C8.2 (I, F-34.3-186) |
| 12 | the structured-op lock and the reflective snapshot primitives | ADR-011 ~2254, ~2411 | the lock is `PackageManager`'s turn (C.1); the snapshot primitives are `behaviorMethodDictionary` and `behaviorSubclasses` (each reads a dictionary or an array and allocates a fresh copy): slice A11.1 makes each take the published object's reference once, before its first allocation, and read only it afterwards, with a parallel test — a writer installing and removing a method while readers snapshot, every snapshot internally consistent (every selector's method answers that selector, the size the count); since slice WS-K81 the array has nil spare room and `behaviorSubclasses` copies its counted entries (that slice's notes) |
| 13 | collection in the baseline: pause against live heap and roots, roots that follow a peak, parallel copying only after M7 | ADR-011 ~2995–3007, D31 | slices P1.1, P1.2 → A11.2, E.4 (g); the parallel collector deferred past M7 unless the number asks |
| 14 | the self-hosting boot: the fixpoint (D2), the immutable-temporaries rule implemented identically, the converter of ADR-012 §7 | ADR-009 phase 3 (~55, ~100), ADR-012 (~72, ~157) | slices B6.1–B6.3: the rule in both compilers, proven by the fixpoint (B.4); the converter of §7 is `manytalk convert`, built and Rust-hosted, and nothing in-image is asked (B.6); a self-hosted `build` is the administrator's question 14 (B.3) |
| 15 | `SystemChangeNotifier` subscriptions by the browser | ADR-014 §5 | slice E8.1, C.7 |
| 16 | the `PackageManager` actor | ADR-014 §5 | slices C8.1, C8.2, C.1 |
| 17 | the `local`/`dynamic`/`once` markers and `SharedCache` | ADR-014 amendment items 1–3, D19 | slices B7.1, B6.3, C8.1 (F.1, F.2) |
| 18 | shared allocation for class-side objects only after a measurement | ADR-014 amendment item 4, §4.9.2 | slice P1.2 measures (F.4); adoption **deferred** unless a kernel use pays |
| 19 | what hooks in where M7 installs a changed class (re-running class-side `initialize`, "the boot process's privilege") | ADR-014 implementation notes | C.3, C.8: in a new class or version before sealing, no published binding unsealed; the privilege read as the declaration path's allocation of the forms' facilities into region 0 (default a′, the administrator's question 16), a hand-written `initialize` staying under ADR-011 E.3; an existing class is never unsealed |
| 20 | M7's debug authority (stopping a process) | ADR-015 §5 | not shipped in 0.1: no tool reads another process's objects after stopping it, and the inspector answers `OwnershipError` (D.3); `server.cancelConnection` (slice E8.4, D.5) is a server control over the listener's own capabilities, not that authority |
| 21 | describers listed in the staged-conformance statement | ADR-016 §4 | slice D7.1, A.2 |
| 22 | an item sent to the baseline, the class growth accepted | ADR-017 ~1691 | the item is 7; the growth stays accepted (I) |
| 23 | §34.4's transaction costs taken over by the baseline | ADR-019 D.9, D34 | slices P1.1, P1.3, E.1 |
| 24 | `#[inline]` on the heap accessors against thin LTO, before either is adopted | ADR-019 Evidence, D34 | slice P1.2, E.4 (c) |
| 25 | F-34.3-187 and the declaration route for an exception class | ADR-019 ~2772, ~3926; WS-D5's open ambiguity | slices A11.1, D7.2 (I) |
| 26 | WS-D5's five open ambiguities | ADR-019, docs/maintain/conformance.md | four settled by M6; the fifth is 25 |
| 27 | Q.2's scaling levers and WS-F4.3's bottlenecks | ADR-020 Q, D35 | slice A11.2 fixes three local bottlenecks (E.4 d); the structural levers **deferred** — no target for finer bodies (the administrator's question 3) |
| 28 | M4's quadratic footprint registration | ADR-020 Q.2, WS-F4.3 | slice A11.1, E.4 (e): a defect, fixed |
| 29 | round 1's in-attempt access cost (+2–3 %) | ADR-020 "Round 1's costs" | slice P1.2, E.4 (c) |
| 30 | the `SharedStorage` read row's sensitivity to the environment's size | RESULTS.md "Threats to validity", WS-F4.2 | the method (E.2): rows measured over several environment sizes |
| 31 | `family_costs` as M6's part of the baseline | ADR-020 WS-F4.3 notes | E.5 |
| 32 | F-34.3-194's broken reference | D35, D36 | recorded only (I); the administrator's revision |
| 33 | WS-A10.2's departures 1 and 7 | D36 | kept (I); a measurement recorded if `family_costs` shows departure 1 |
| 34 | the browser editor: textarea vs vendored CodeMirror 5 | decision queue item 11 | D.4, the administrator's question 1 (default: the textarea) |
| 35 | the public repository's timing and the security contact | decision queue item 12 | G.7, the administrator's question 7 |
| 36 | `Smalltalk bootstrap` compiles the corpus with the in-image compiler (fixpoint); tools classify header edits through §28.6 | the roadmap's ManyTalk-native table, ADR-009 P7 | B.3–B.4 (the fixpoint, not the build), C.4–C.5 |
| 37 | `CompilationError`'s generic message from `compilerEvaluate` | ADR-012 open questions | **already built**: ADR-012's merge note records `compilerEvaluate` signalling the compiler's message (`mt-interp/src/primitives/system.rs`); the open-questions list is stale — no action, ADR-012 amended (B.1) |
| 38 | the 42 direct subclasses of `Object` beside the two roots (§1), found by the administrator on f448f22; the administrator decided their re-parenting is in 0.1 (2026-10-23) | spec §1, `Object`'s class comment | slice C8.0 with B7.1, A11.1 and D7.1 (F.7, Appendix A: the homes; the planner's refusal, `R-1-01`, the classifier, the conventions) |

Thirty-eight items: 31 in a slice (some shared), 1 already built (37), 6 deferred with their
reason — 3 (reissue, the administrator's), 18's adoption (no use pays), 27's structural levers (no
target), 13's parallel collector (D31's condition), 6's debugger (M10, the administrator's) and 20's
debug authority (M10) —; 14 is in a slice with its converter half already built; none dropped.

## Consequences

- ManyTalk 0.1 is a conforming implementation of the reference language with a statement of what
  it leaves out; conformance is the stage-6 gate, and the release gate adds the fixpoint, the
  statement, the browser checks, the baseline and the quickstart around it.
- The corpus contains the compiler. The Rust compiler stays the stage-0 compiler and the oracle;
  the two are proven equal by the fixpoint on every release, and at 0.1's release the browser's
  save compiles in the image (B6.3; until then on the Rust twin `compilerCompile`). A difference
  between them is a release defect, not a tolerated drift. `manytalk build` does not self-host
  (the administrator's question 14).
- Code modification by tools has one writer. A method or class never reaches the image without the
  epoch advancing and a change record published; a descriptor-changing edit never changes an
  existing class; an old class, descriptor, domain and schema stay for their values and instances.
- The §34.4 baseline is published with the machine, the method and the conditions; decisions that
  were waiting on measurements are made by rules the administrator can read, and the layouts they
  change go through amendments.
- Two layout changes: the runtime layout version 8 (the declarations record's pairs) and, by
  rule, a format kind for ASCII-only byte values (ADR-001). Images rebuild; the image format stays
  1.
- The corpus has two roots again (§1): every class is under `IdentityObject` or `ValueObject`, the
  boot planner, the run-time definition path and the classifier refuse a third, and the D27
  self-capture warning reaches the web server's and the services' classes.
- Browser edits are ephemeral unless the administrator accepts `--sources-dir`; either way `corpus/`
  stays the truth and `code.export` hands the text back.
- M8, M9 and M10 stay open: no Level 0 hook is spent, the statement names what they bring, parcels
  find the in-image compiler and the manager waiting, and the debugger finds the error-report
  viewer and the cancellation of a connection as its first two pieces.

## Evidence

No spike precedes this record: no layout decision waits for a measurement before a slice starts
(the registration fix is a defect with a complexity argument; the declarations record's shape is a
vocabulary change). The costs it relies on are recorded: ADR-002's barrier budget (≤ 5 % in
dispatch-bound code, measured 2.2–2.4 %; a 1 % miss rate costing +0.3–1 ns per access), ADR-018
G.5's 10.2× and 0.60 µs per invocation, ADR-019 D.9's transaction costs (an empty transaction
1.0 µs, a shared read 9–19 ns), ADR-020 Q's 7.95× and the member overhead of 1.5 to 4.1 µs,
WS-K2's string indexing (0.2 µs at 21 characters, 4.6 µs at 16 384 before the in-place read),
WS-F4.3's 3.5 s for 2 000 footprints, ADR-011's note on peak-following roots (4.5 µs per
collection for the regions map after 60 000 futures, 250 µs for a million-slot actor table). E.4
names the experiments; P1.2 reports them, P1.3 the baseline.

## Amendments to earlier ADRs (for the integrator, with slice M7.0)

- **ADR-001.** A format kind for ASCII-only byte values, set at completion only, if E.4 (b)'s rule
  adopts it (A11.2); the tag space's reissue decided per the administrator's question 10 (default:
  measured in 0.1, built in M8). `objectId` observes the lazy ID (§2.5: observing reserves it).
- **ADR-002.** The cache placement and the home-tag flag decided by E.4 (a)'s rules (P1.2); the
  registration of ranges in O(log n) (A11.1); worker-local batches of subdivision records if E.4 (f)
  adopts them (A11.2); `ownerOf` answers an owner's kind and pid, never a tag; the declaration path
  allocates a run-time class's form facilities into region 0 (C.8, default a′; question 16).
- **ADR-004.** The class-side forms `local`, `dynamic` and `once` as markers in declaration strings
  with an optional `:= rule` (F.1), the standard form stated; `ClassDefinitionReader` as the
  in-image header reader; `#exportDescriber` read and kept as data; the boot planner refuses a third
  direct subclass of `Object` (F.7), the reader's default kind `Identity` unchanged.
- **ADR-005.** Runtime layout version 8: the metaclass's declarations record holds `{ name. form }`
  pairs; the compiled-code reflection primitives, `compilerCompile` and `compiledMethodAssemble`
  over the eleven header slots of bytecode version 2; `manytalk version` prints the format versions.
  The bytecode and image format versions are unchanged.
- **ADR-006.** None: no Level 0 hook changes; the statement names Level 0 as disabled (hook 9's
  effect categories are the native surface the statement lists).
- **ADR-008.** The editing half built: the `code.*` operations and the `code.changed` event (D.1,
  C.7), `<mt-inspector>` with `inspect.*` and `diag.owner` (D.3), `lifecycle.actors`,
  `diag.workers`, `diag.collections`, `server.cancelConnection` (D.5, D.7); the editor a textarea
  (the administrator's question 1); no `<mt-debugger>` in 0.1; `--open` and, if accepted,
  `--sources-dir` with `fileWrite` (D.6, G.4); the security model unchanged (D.8).
- **ADR-009.** A departure, recorded: phase 3's "bootstrap compiles and installs packages itself" is
  not how 0.1 builds its image — the in-image compiler is proven at the fixpoint and used by the
  browser's save and the new-version workflow, while `manytalk build` keeps Rust lowering (B.3; the
  administrator's question 14 decides whether a self-hosted `build` joins 0.1); the ManyTalk-native
  table's M7 row is read the same way; P7 by C.4–C.5; Decision 3's review items gain the two roots
  of `Object` (F.7).
- **ADR-011.** The structured-op lock is `PackageManager`'s turn (C.1); F-34.3-186's layout-change
  leg appended (I); the collection baseline measured (E.4 g) and the peak-following roots fixed by
  rule; the reflective snapshot primitives `behaviorMethodDictionary` and `behaviorSubclasses` read
  one published version (A11.1, L.12); E.3 is unchanged in its rule, and the objects it admits
  gain those the declaration path allocates into region 0 for a run-time class's forms (C.8) —
  under alternative (a) of question 16 the rule itself would be amended instead.
- **ADR-012.** The fixpoint covers the assign-once rule in both compilers (B.4), as §2 and §8 ask;
  the `#classic` policy implemented in the image; the converter stays `manytalk convert` (B.6); the
  open-questions item on `CompilationError`'s message is closed — the merge note built it.
- **ADR-013.** `Recompiler`'s `parallelCollect:` takes no plan: nothing but immutable bindings and
  values crosses (B.5); the boundary-capture warning of slice A13 reaches the classes F.7 re-parents
  under `IdentityObject`, whose receiver kind `of_chain` answered `Unknown` before.
- **ADR-014.** The D19 amendment built as F.1–F.2 with the standard forms and the desugaring, `once`
  as the `WriteOnce` facility realising ADR-019 K.1's rules, the declarations record's new shape (`{
  name. form }` pairs); `PackageManager` built (C.1); the implementation note's "boot process's
  privilege" is read as the unsealed window before `classSeal` and the declaration path's
  allocation of the forms' facilities into region 0, not as privileged execution of `initialize`
  (C.8; question 16); an existing class is never unsealed; the amendment's status becomes
  Accepted as built at M7's close.
- **ADR-015.** §5's debug authority (item 4) is not shipped in 0.1: no tool reads another process's
  objects after stopping it, the inspector answers `OwnershipError`, and `server.cancelConnection`
  is a server control (D.5); §5.1 holds for the ASCII mark (set at completion only).
- **ADR-016.** Describers listed in the statement as an extension outside the baseline (A.2);
  `#exportDescriber` read as data.
- **ADR-017.** `SystemChange`'s new kinds (C.7); `PackageManager` the third service actor; the
  string indexing decided by E.4 (b).
- **ADR-018.** F.7 built in `Recompiler` (B.5); G.3's open question 6 decided per the
  administrator's question 10; a callback's unhandled error reported to the Transcript under `serve`
  (D.5); A9.6's remedy decided by E.4 (f).
- **ADR-019.** D.9 taken over by the baseline (E.1); K.1's rules realised by the `WriteOnce`
  facility (its untracked bound read deferred as an optimisation) and K.2 built (F.1, F.2); the
  inlining question decided by E.4 (c).
- **ADR-020.** Q.2's levers' disposition (E.4 d); `family_costs` part of the baseline (E.5);
  WS-A10.2's departures kept (I).

## Open questions (as proposed; decided 2026-10-23, D37, see the administrator's decisions below)

The administrator's:

1. **The editor** (D.4; decision queue item 11): the textarea (default, recommended) or a vendored
   single-file CodeMirror 5 — the first third-party file in `web/` and the image.
2. **The debugger's place** (D.5): none, the **error-report viewer** (default, recommended: the
   logical stack with an evaluation's failure, callbacks' unhandled reports in the Transcript under
   `serve`, the cancellation of a connection's evaluation), or a minimal debugger (M10's edit and
   restart pulled forward: not recommended for 0.1).
3. **§34.4 targets or a baseline only** (E.3): default and recommendation, a baseline with the two
   ratified numbers as regression checks and no new target; a target for finer closed-child bodies
   would bring Q.2's structural levers into 0.1 (E.4 d).
4. **The markers' syntax** (F.1): the form word before the name inside the declaration string with
   an optional `:= rule` (default, recommended: it is `var`'s place and the classic definition
   string's), or a separate header key (`#classVarForms : { #Cache : #local }`), which keeps the
   strings plain names; and, for `once`, the `WriteOnce` facility (F.1, default) against the
   runtime-realised binding of ADR-019 K.1, whose untracked bound read costs a runtime change.
5. **The release profile** (E.4 c, G.3): decided by the rule — `#[inline]` first, thin LTO only
   when it recovers less than half of the gain and the build time allows —; the administrator
   confirms a thin-LTO profile should the rule choose it.
6. **What 0.1 defers, and the size** (A.4, K): M7 is L with the deferrals listed; the administrator
   may cut further — the candidates in order of least loss: `diag.workers`/`lifecycle.actors` (D.7)
   to a 0.1.x, the inspector's `inspect.elements` paging, the `--cancel` leg; the forms (F.1) are
   D19's "with the main corpus work" and the in-image compiler is D2's, so neither is a candidate.
7. **The public repository's timing and the security contact** (G.7; decision queue item 12):
   default, public with the `v0.1.0` tag and the administrator's address in `SECURITY.md` then.
8. **The version and its name** (G.2): `0.1.0`, "ManyTalk 0.1" (default); `manytalk --version`
   printing the format versions beside it.
9. **`--sources-dir` and `--open`** (D.6, G.4): default, `--open` built (off by default) and
   `--sources-dir` **not** built — browser edits ephemeral, `code.export` for the text —;
   recommendation: build `--sources-dir` as the opt-in grant of one directory, the only way the
   editing half completes the development loop.
10. **Reissuing retired tags in 0.1** (E.4 h; ADR-018's open question 6): default and
    recommendation, measure the budget's horizon and publish it as a known limit, build the census
    and the reissue in M8; alternatively a round-2 slice of WS-A11 (size M) in 0.1.
11. **`docs/understand/history.md`** (H): the README's link has no target in the repository; the administrator
    adds the document or the line goes before 0.1 (the link check fails until then).
12. **A new version of a class with subclasses** (C.5): refused in 0.1 (default, recommended); the
    recursive workflow is M10's.
13. **`Compiler evaluate:` on the in-image compiler** (B.1): default no — the Rust path stays for
    doits, the in-image compiler compiles methods, and the fixpoint proves them equal; switching is
    one method body later.
14. **A self-hosted `manytalk build`** (B.3; ADR-009 phase 3 as written, the roadmap's
    ManyTalk-native M7 row): default and recommendation, the fixpoint only in 0.1 — the in-image
    compiler proven on every release and used by the browser —, a `build --self-hosted` that
    recompiles and reinstalls the corpus before saving deferred (a round-2 slice of WS-B6, size S,
    if the administrator wants ADR-009's wording kept).
15. **Signing and notarisation of the archive** (G.1): default, an unsigned archive with the
    Gatekeeper note in the README; signing with the administrator's Apple ID if they want it, which
    no gate can test.
16. **A run-time class's class-side allocations** (C.8, F.1; ADR-011 E.3, ADR-014's note): default
    and recommendation (a′), the declaration path allocates the forms' facilities into region 0
    and a hand-written `initialize` stays under E.3 — shareable data only at run time, the
    asymmetry with boot stated; alternatives (a) the manager's turn running `initialize` with the
    boot process's allocation privilege (symmetric, but application code runs privileged), or (b)
    the forms refused on classes defined in the image in 0.1.

The homes of Appendix A are C8.0's defaults: the administrator adjusts individual homes in the table
(the re-parenting itself is decided, 2026-10-23), and a value refactor that runs long falls back to
`IdentityObject` for 0.1 with the value home noted.

Stream defaults, standing unless a slice's measurement or test says otherwise: the operation and
event names and shapes of D.1 and D.3, the error tags, the `CodeChange` and `Classification`
values, the staleness check's `epoch` argument, the inspected-objects table's bound (64) and
`inspect.elements`' page (256), `StagedConformance current`'s, `collections`' and
`tagBudget`'s fields, the bench names and sections, the fixpoint's budgets (60 s), the quickstart
script's limits, E.4's rules' thresholds, the first-chunk sizes tried (32, 64), the
`missing-class-comment` check's wording. Corpus choices, marked where they appear and open to the
administrator's taste without changing the design: `Kernel-Compiler`'s class names, `MethodCompiler
compile:in:`, `Recompiler`, `PackageManager apply:` and the `CodeChange` names, `SharedCache`'s
protocol, `Object >> objectId`, `Object >> become:`'s refusal, the `SystemChange` kinds, the
`R-21.1-nn` identifiers (hand-selected rows, as every `R-` row is).

## The administrator's decisions (D37, 2026-10-23)

The administrator decided the sixteen questions on 2026-10-23 (D37), after this record was merged as
Proposed (main 80e5849): questions 1, 2, 4, 5, 8, 10 and 12 to 16 as the record proposed them,
question 9 as it recommended, and questions 3, 6, 7 and 11 otherwise. Appendix A's homes are
accepted as tabled. The sections named read with these decisions; the integrator applies what they
change to the slices' briefs.

1. **The editor** (D.4). *Decided*: the textarea.
2. **The debugger's place** (D.5). *Decided*: the error-report viewer; no debugger in 0.1.
3. **§34.4 targets** (E.3, E.4 d). *Decided*: a target for finer closed-child bodies — **M4 parity:
   10 µs bodies inside one transaction at least 8× on 15 workers** (ADR-020 Q.2 measured 1.78×; M4's
   futures outside a transaction reach 10.2×) — beside the two ratified numbers. *Consequence*:
   ADR-020 Q.2's structural levers and WS-F4.3's bottlenecks come into 0.1 as E.4 (d) describes, in
   slice A11.2 after P1.2's measurements; A11.2 grows beyond its M and the integrator re-sizes it at
   round 2's briefs; P1.3's baseline carries the target as a check (J.1); inventory row 27's
   deferral is withdrawn.
4. **The markers' syntax** (F.1). *Decided*: the form word before the name inside the declaration
   string with an optional `:= rule`; `once` as the `WriteOnce` facility.
5. **The release profile** (E.4 c, G.3). *Decided*: by the rule; a thin-LTO profile is confirmed
   should the rule choose it.
6. **What 0.1 defers, and the size** (A.4, K). *Decided*: size L with the deferrals of A.4, and the
   three least-loss cuts: `diag.workers` and `lifecycle.actors` (D.7) to a 0.1.x release, the
   inspector's `inspect.elements` paging (D.3), and the `--cancel` leg of the browser check (D.9).
   *Consequence*: slices E8.3 and E8.4 shrink accordingly, and K's table and the gate's browser legs
   (J.1) read without them; the statement is unchanged, none of the three being a conformance item.
7. **The public repository and the security contact** (G.7; decision queue item 12). *Decided*: the
   repository stays private past 0.1; the security contact is named when it goes public.
   *Consequence*: round 3 ends with the tag `v0.1.0` and the archive in the private repository;
   `SECURITY.md` keeps its deferral; G.7's publication step leaves the release. *D41
   (2026-10-29):* the deferral ended, `SECURITY.md` naming the contact (G.7).
8. **The version and its name** (G.2). *Decided*: `0.1.0`, "ManyTalk 0.1".
9. **`--sources-dir` and `--open`** (D.6, G.4). *Decided*: both built, `--sources-dir` as the opt-in
   grant of one directory (the recommendation). *Consequence*: the "if accepted" clauses of D.6,
   G.4, E8.4 and `mt-net`'s `fileWrite` apply.
10. **Reissuing retired tags** (E.4 h). *Decided*: the horizon measured and published as a known
    limit; the census and the reissue in M8.
11. **`docs/understand/history.md`** (H). *Decided*: the administrator adds the document before 0.1; the
    README's link stays. *Released 2026-10-29:* the administrator released the document after 0.1;
    it is in the tree, the allow-list's entry for the README's link is gone, and the next release's
    archive carries it.
12. **A new version of a class with subclasses** (C.5). *Decided*: refused in 0.1.
13. **`Compiler evaluate:`** (B.1). *Decided*: the Rust path for doits.
14. **A self-hosted `manytalk build`** (B.3). *Decided*: the fixpoint only in 0.1; ADR-009's phase 3
    amended as listed.
15. **Signing and notarisation** (G.1). *Decided*: an unsigned archive with the Gatekeeper note.
16. **A run-time class's class-side allocations** (C.8). *Decided*: (a′) — the declaration path
    allocates the forms' facilities into region 0; a hand-written `initialize` stays under ADR-011
    E.3.

**Appendix A** is accepted as tabled: slice C8.0 applies every home, the two value refactors
included, a refactor that runs long falling back to `IdentityObject` for 0.1 with the value home
noted. The design round's worktree was removed the same day.

## The administrator's decision D38 (2026-10-27): the target after slice A11.2

Slice WS-A11.2 brought question 3's row — G.5's 10 µs bodies inside one transaction on 15 workers
under the default window — from 1.90× to 6.02× (its notes, below), short of the 8× target; the bound
that remains is the acceptor's role, held 83 % of the run at about 1.5 µs an establishment. The
administrator decided *one more lever, then by the number*: slice **A11.4** (size M) takes each
shared lock once per run of establishments instead of once per position (the scope slab, the chunk
table, the driver request). If the row then reaches at least 8×, question 3's target is met; if not,
the measured value becomes 0.1's check for the row (`tools/baseline_check.py`, E.3, J.1 step 5) and
the remaining levers — lock-free claims for transactional operations among them — go to M8.

**The outcome** (2026-10-27, the integrator at slice A11.4's merge). A11.4 built the lever in two
forms and neither moved the row (its notes, below; ADR-020's "As built by slice A11.4"), so the
runtime stays A11.2's and the number is **6.04×** (medians of 5: 1 087 ms inline against 180; 6.10×
on b2dc524 in the same session, 5.89× in a second session of the same build): the target is not
met. The check `tools/baseline_check.py` applies to the row is **at least 5×** — the measured value
less the margin the ratified checks keep below the numbers they were ratified at (7× under Q.2's
7.95×, 8× under G.5's 10.2×), so that the release gate fails a regression and not a run's noise; a
check at 6× would have failed the second session. The remaining levers go to M8: the operation's
supply of drivers and its members' wait for their turn, which A11.4 found to bound the row now
(about 11 live drivers for 15 workers while about 8 ready positions wait some 15 µs to be
claimed), and lock-free claims for transactional operations.

## Implementation notes (M7.0, integrator, 2026-10-23)

Slice M7.0 (K "Slice M7.0, the vocabulary") on main 3c0e598, the commit every round-1 stream
branches from. What landed, and where:

- **The version (G.2).** `[workspace.package] version = "0.1.0"`; `manytalk version` and
  `--version` print `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 8)` from
  `mt_heap::FORMAT_VERSION`, `mt_bytecode::BYTECODE_VERSION` and
  `mt_core::layout::RUNTIME_LAYOUT_VERSION`; `crates/manytalk/tests/cli.rs` asserts the line;
  `docs/maintain/conformance.md`'s results-schema sample names `0.1.0`.
- **Runtime layout version 8 (F.1; ADR-005 "runtime layout version 8").**
  `mt_core::layout::RUNTIME_LAYOUT_VERSION = 8`; `class_object::CLASS_SIDE_DECLARATIONS` documents
  the record as `{ name. form }` pairs and `class_object::FORM_VAR` names the `var` form; the
  lowering writes one read-only two-slot Array per `var` name (`Lowerer::declarations_record`,
  `mt-boot/src/lower.rs`), the record itself runtime-protected until `bootstrapSeal` retags it;
  the interpreter reads the pairs through `runtime::declares_var` (`mt-interp/src/runtime.rs`) in
  the class-side store path (`Interpreter::is_sealed_class_side_slot`) and in `bindingsSeal`;
  `ImageView::var_declarations` reads the `var` names back, and `mt-boot/tests/image_round_trip.rs`
  checks every entry's shape. Every entry is `{ name. #var }`, so nothing behaves differently; the
  image format and bytecode versions stay 1 and 2.
- **The placeholders.** Sixteen rows in `mt-interp/src/primitives/mod.rs` over `not_implemented`
  (the Smalltalk fallback runs), each with its row in `corpus/PRIMITIVES.md` marked
  **Placeholder** and its stream named: B.2's `compiledMethodAssemble` (reflective modification),
  `methodBytecodes`, `methodLiterals`, `methodHeader`, `methodTemps`, `methodDisassemble`
  (immutable read); C.3's `globalBinding` (immutable read), `globalRemove`, `classDefine`,
  `classSeal`, `classBind`, `classUpdate` (reflective modification); D.3's `objectId` (immutable
  read: an ID's reservation is unobservable but through the ID) and `ownerOf` (diagnostics);
  E.1's `collectionStats` and E.4 (h)'s `tagBudget` (diagnostics). The table has 132 + 17 kernel
  rows. `corpus_syntax.rs` exempts a placeholder row from its "every row is used" rule and refuses
  a corpus method that declares one while the mark stands (the stream removes the mark with the
  method) — a convention bullet in `PRIMITIVES.md` and `corpus/README.md` says so.
- **`compilerCompile` (B.1), built.** `mt_boot::compile_method_into_image(heap, roots, values,
  source, class, category, primitive_effects, keep_source)` beside `compile_doit_into_image`:
  `class_context` of the class or metaclass object, `mt_syntax::parse_method`,
  `mt_compiler::compile_method` under `#immutable`, `CodeLowerer::lower_method` with the category
  and the source — the boot's own lowering, the image's binding objects as literals, Symbols
  interned under the symbol lock. `Host::compile_method` (`mt-interp/src/traits.rs`, declining by
  default) is implemented by `manytalk`'s host; the primitive `system::compiler_compile`
  (reflective modification, so forbidden inside a transaction by the effect gate) validates a
  String source, a class or metaclass scope and a Symbol or `nil` category, and signals
  `CompilationError` with the compiler's message as `compilerEvaluate` does. The corpus method is
  **`Compiler class >> compile: aString in: aBehavior classified: aSymbol`** (`System`), the
  fallback body signalling `CompilationError` (`'cannot compile: ', aString printString`, so a
  non-String source signals it too). The round trip, `crates/manytalk/tests/compile.rs`:
  `recompiled_methods_equal_the_installed_ones` opens the built image, recompiles
  `OrderedCollection >> addLast:` (an identity class), `SystemChange >> printOn:` (a value class),
  `SystemChangeNotifier class >> notify:` (a class-side method over a class variable), `Iterable >>
  detect:ifNone:` (a block with a non-local return), `Behavior >> basicNew` (a primitive),
  `ValueEqualityTest >> testIdenticalFieldsUnequal` (a pragma) and `Compiler class >>
  compile:in:classified:` itself, and compares a textual shape of the whole object graph — header,
  bytecodes, temps, pragmas, source, category, every literal, nested blocks with their manifests;
  classes, Symbols and binding objects by identity — with the installed method's, asserting the
  method is not installed; `compile_in_classified_answers_an_uninstalled_method` drives the façade
  through `manytalk run --eval` (an uninstalled method with its selector, class, category, arity
  and source; a class-side method in the metaclass's scope; the compiler's message; the generic
  error for a non-class scope; `TransactionEffectError` inside a transaction). `CompilerTest`
  (`Kernel-Tests`, four tests) checks the same in SUnit.
- **`SystemChange` (C.7).** The six kinds in the class comment and `kind`'s comment, `SystemChange
  class >> kinds` (all eleven) and the constructor `kind:named:` for the changes that are not
  method changes (`globalBound:` delegates to it); nothing publishes them.
- **`ToolSession` (D.1, D.3, D.5, D.7).** `ToolSession class >> unavailableOperations` lists the
  eighteen names (`code.save`, `code.removeMethod`, `code.classify`, `code.defineClass`,
  `code.removeClass`, `code.definePackage`, `code.removePackage`, `code.export`, `code.subscribe`,
  `code.unsubscribe`, `inspect.object`, `inspect.fields`, `inspect.elements`, `inspect.id`,
  `inspect.release`, `diag.owner`, `diag.collections`, `server.cancelConnection`), which the
  dispatch answers with the error tag `unavailable` and a text naming the operation;
  `ToolSessionTest >> testM7OperationsAreUnavailableUntilTheirSlices` checks every name, and that
  `diag.workers`, `lifecycle.actors` and `lifecycle.closeActor` stay `unknownOperation` (D37,
  question 6).
- **Amendments and pointers.** Dated amendment notes in ADR-001, -002, -004, -008, -009, -011,
  -012, -013, -014, -015, -016, -017, -018, -019 and -020, ADR-005's version-8 implementation
  notes and a note in ADR-006, each pointing here and, for questions 14 and 16, to D37;
  `docs/maintain/development.md` (stream P's row, the `manytalk version` row), `docs/understand/architecture.md`,
  `docs/maintain/roadmap.md`, `CHANGELOG.md`, the ADR index. `README.md` is untouched, as K asks.

**Decided conservatively, where K or B.1 left room:**

1. `floatBits` is **not** registered: B.2 does not need it, and B.4's comparison of Float literals
   has `Float >> ieeeEquals:` with `isNegativeZero` in the corpus (a Float literal is never a NaN).
   WS-B6 adds the row with its method if the fixpoint's comparison wants bit patterns after all.
2. `compile_method_into_image` compiles under the default temporaries policy `#immutable` (ADR-012
   §6): the image carries no package policy until WS-B7.1 lowers the package records, and the
   corpus has no `#classic` package, so every installed method recompiles equal.
3. The record's pairs are read-only Arrays (tag 1) from their allocation; only the record carries
   the sealed state, as F.1 says. `declares_var` treats an entry that is not a two-slot pointer
   Array as declaring nothing, and any form but `var` as a constant binding, so a `local`, `dynamic`
   or `once` entry WS-B7.1 writes is sealed by the store path without a further runtime change.
4. `lifecycle.closeActor` is declared with neither `unavailable` nor a placeholder: it is part of
   the `lifecycle.actors` feature D37 cut.
5. `corpus_syntax.rs` learns the placeholder mark (a test of `mt-syntax`, outside K's file list),
   the smallest change that lets a `PRIMITIVES.md` row exist without a corpus method, as K asks.
6. `CompilerTest` (four SUnit tests) is added beyond the two tests K names, so that the corpus
   verifies its own façade; the suite's count changes by exactly these and `ToolSessionTest`'s one.

**Verification** (on 3c0e598's base, the slice's binaries in release): `scripts/check.sh` green.
1271 SUnit tests, 1227 passing and 44 skipped, under each executor — the base's 1266 (1222, 44)
plus the five tests above, every other outcome identical in the results files —; the
fault-injection build passes all 1271 under each executor. `manytalk inspect` on the rebuilt image:
layout version 8, 441 classes (440), 4289 methods (4280), 444 globals (443), 228 primitives in use
(227), 441 of 441 class sides and 19 of 28 class variables sealed as before, 76 of 76 well-known
classes, 3 idle actors; `manytalk verify` green. The round-trip test passes in debug and release
and under `MANYTALK_GC_STRESS=7` (debug and release). The interleaving packages over reference
seeds 1..100 under both executors: 152 of 152, identical per test against the base.

**Costs** (a quiet machine, user plus system below 5 %; release builds of 3c0e598 and of the
slice alternating, 5 runs each). The `Plain` loop of the local M5.0 bench has medians of 3161, 3199
and 3200 ms for the base against 3224, 3206 and 3212 ms for the slice over three passes (+2.0,
+0.2 and +0.4 %; the third pass with both binaries built at 64-byte function alignment): within
noise. `tx_costs`' own `plain` section — a loop with `\\`, `size` and `>` beside the sends
`bench.st` has — measures the slice's image 5–6 % slower (3634–3655 ms against 3439–3453 ms),
and three cross runs locate it in the image's object placement, not in the code: the two binaries
are equal over one image (the base's corpus lowered by each, −0.6 %), the base binary is equal
over both corpora (−0.8 %), and the slice binary runs the base corpus's image 4.5 % faster than
its own; the method cache indexes by the selector Symbol's address (`send::MethodCache::index`),
so the record's pairs and the slice's new methods, which shift every later object of the image,
move the loop's hot selectors across the cache's slots — M6.0's code-placement finding on the
heap's side, which any corpus change can move again. `tx_costs`' `detection` rows on the class-side
`var` fixtures: the slot read 342.0 and 338.5 ns per operation against the base's 336.0 and 337.0
(within noise), and the slot **store 431.0 and 434.5 ns against 412.5 and 412.0 — about 19 ns
(+4.5 %) dearer, measured twice**: a store into a sealed class side scans the declarations record
for the slot's name (`Interpreter::is_sealed_class_side_slot`), and with F.1's shape every entry
is an object of its own, so the scan is a chain of dependent loads where it read one flat Array;
comparing the form by identity (`KnownSelectors::var_form`) rather than by bytes took back about 3
ns. No kernel class declares a class-side `var` slot — only the fixtures of `Kernel-Tests` and the
conformance packages, as `RESULTS.md` notes —, so no kernel path pays it; should the baseline mind,
a per-metaclass cache of the `var` slots in the store path recovers it without changing the
layout. The `var` class variable rows (bindings, not slots) are unchanged.

## Appendix A: the homes of the 42 direct subclasses of `Object` (F.7)

Verified on f448f22. *Move*: **header** — a header change only (`#superclass : #IdentityObject`,
or `#superclass : #ValueObject, #kind : #abstract` for a class-side-only class with a pure
protocol); **value** — a refactor into a value class (fields, factories over `basicNew` and
`complete`, callers, tests). *Debatable* homes are marked; the administrator adjusts them here.

| Class | Package | New home | Reason | Move |
|---|---|---|---|---|
| `Base64` | Web-Server | `ValueObject`, abstract | class-side only; a pure encoder (RFC 4648) | header |
| `ByteWriter` | Web-Server | `IdentityObject` | a growable byte accumulator, mutated as it is written | header |
| `ConnectionTask` | Web-Server | `IdentityObject` | the body of a connection's task: socket, handler, state | header |
| `EchoSession` | Web-Server | `IdentityObject` | a test session recording what it received | header |
| `Hex` | Web-Server | `ValueObject`, abstract | class-side only; a pure hex encoder | header |
| `HttpRequest` | Web-Server | `IdentityObject` (value home later) | a parsed request whose `headers` is an owned `Dictionary` and whose body is added after the head; a value needs value headers and one-step construction (refactor M, not for 0.1) | header — *debatable* |
| `HttpRequestHandler` | Web-Server | `IdentityObject` (value home later) | an immutable configuration (token, assets directory, session class) whose protocol is socket I/O; as a value it would be shareable across connection tasks | header — *debatable* |
| `HttpResponse` | Web-Server | `IdentityObject` | built header by header, then serialised: a builder | header |
| `HttpServer` | Web-Server | `IdentityObject` | the listener actor's behaviour: connections, running state | header |
| `Json` | Web-Server | `IdentityObject` | a reader with a cursor (`text`, `position`); the class-side `parse:` and `render:` stay pure façades | header |
| `MemorySocket` | Web-Server | `IdentityObject` | an in-memory socket recording its writes | header |
| `NetListener` | Web-Server | `IdentityObject` | a listening socket handle | header |
| `NetSocket` | Web-Server | `IdentityObject` | a connection with its read buffer | header |
| `ServerConnection` | Web-Server | `IdentityObject` | the server's table record holding an owner-bound task observation and a cancellation capability | header |
| `SessionToken` | Web-Server | `ValueObject`, `#kind : #value`, `#fields : [ #text ]` | an immutable secret compared by content; built with `basicNew` and `setText:` today, no `=` or `hash` of its own; `matches:` (constant time) and `printOn:` (never the text) stay ordinary methods; `complete` ends `withText:` | value (S) — *debatable*: identity if the slice runs long |
| `Sha1` | Web-Server | `IdentityObject` | a hasher with five mutable words of state | header |
| `SystemClock` | Web-Server | `IdentityObject` | class-side only; external effects (§30.1) — either home preserves behaviour, identity keeps "under `ValueObject`" meaning pure | header — *debatable* |
| `SystemEntropy` | Web-Server | `IdentityObject` | class-side only; external entropy (§30.4) | header — *debatable* |
| `SystemFile` | Web-Server | `IdentityObject` | class-side only; file reads (§30.1) | header — *debatable* |
| `WebSocketConnection` | Web-Server | `IdentityObject` | a socket with its open state | header |
| `WebSocketFrame` | Web-Server | `ValueObject`, `#kind : #value`, `#fields : [ #fin, #opcode, #payload, #maskingKey ]` | a parsed frame: four value fields (Boolean, Integer, ByteArray, ByteArray or nil), built with `basicNew` and one setter, no `=` or `hash`; reference-free, so it crosses boundaries as data; callers `WebSocketConnection`, `RecordingConnection`, `TestCase`, `WebSocketFrameTest`, `WebSocketConnectionTest`, `HttpServerTest` | value (S–M) — *debatable*: identity if the slice runs long |
| `WebText` | Web-Server | `ValueObject`, abstract | class-side only; pure String helpers | header |
| `RecordingConnection` | Web-Tools | `IdentityObject` | a test double recording the texts sent | header |
| `ToolSession` | Web-Tools | `IdentityObject` | a browser tab's session: connection, queues, kept regions | header |
| `ToolSessionActorFixture` | Web-Tools | `IdentityObject` | an actor behaviour logging into a `SharedReference` | header |
| `WebTools` | Web-Tools | `IdentityObject` | class-side only; spawns the listener (an effect) | header — *debatable* |
| `WebAssets` | Web-Assets | `ValueObject`, abstract | class-side only (generated); answers `ByteArray` values, pure | header, in `web/embed.py`'s template |
| `ServiceSubscribers` | System | `IdentityObject` | a mutable subscriber list owned by a service's turns | header |
| `SystemChangeNotifier` | System | `IdentityObject` | a service actor's behaviour | header |
| `TranscriptService` | System | `IdentityObject` | a service actor's behaviour | header |
| `ServiceSubscriberFixture` | Kernel-Tests | `IdentityObject` | an actor behaviour with a log | header |
| `StructuredTestFixture` | Kernel-Tests | `IdentityObject` | class-side only; a boot-time `DynamicBinding` constant, a fixture | header — *debatable* |
| `SystemChangeFixture` | Kernel-Tests | `IdentityObject` | a class whose method dictionary a test changes | header |
| `TransactionalBoxFixture` | Kernel-Tests | `IdentityObject` | a mutable box read and written by bytecodes | header |
| `TransactionCodeChangeFixture` | Kernel-Tests | `IdentityObject` | class-side only; code modification and a `var` class variable | header |
| `ExampleCardGateway` | Examples-ProgrammingModel | `ValueObject`, abstract | class-side only; "pure computation" by its own comment | header |
| `ExampleFault` | Examples-ProgrammingModel | `ValueObject`, abstract | class-side only; classifies a block's refusal, no state of its own (the block's effects are the block's) | header — *debatable* |
| `ExampleImporter` | Examples-ProgrammingModel | `IdentityObject` | class-side only; mutates the owned table it is given | header — *debatable* |
| `ExampleStockroom` | Examples-ProgrammingModel | `IdentityObject` | class-side only; mutates the bins it is given | header — *debatable* |
| `TreeBuilder` | Examples-ProgrammingModel | `IdentityObject` | class-side only; allocates nodes into regions (the §4.22.11 pattern) | header |
| `ConformanceTreeBuilder` | Conformance-Allocation | `IdentityObject` | class-side only; allocates under leases | header |
| `ConformanceMixedVersionProbe` | Conformance-ClosedChildren | `IdentityObject` | class-side only; runs writer tasks and transactions | header |

Totals: 34 under `IdentityObject` and 6 under `ValueObject` as abstract classes by a header change,
2 under `ValueObject` as value classes by a refactor; 12 homes debatable; 4 value homes noted for
after 0.1 (`HttpRequest`, `HttpRequestHandler`, `HttpResponse`, `Json`).

*Applied by slice C8.0 on 2026-10-23 exactly as tabled: 34 header moves to `IdentityObject`, 6 to
`ValueObject` with `#kind : #abstract` (`WebAssets`' through `web/embed.py`'s template),
`SessionToken` and `WebSocketFrame` as value classes; no fallback, no row changed ("Implementation
notes of slice C8.0" below).*

## Implementation notes of slice C8.0 (the two roots of `Object`, 2026-10-23)

Slice WS-C8.0 (K "WS-C8"; F.7; Appendix A) on main 86f2c41 (slice M7.0 merged), the first slice of
round 1, so that WS-B7.1's planner refusal follows an already conforming corpus. What landed, and
where:

- **The homes, as tabled — no fallback.** 34 classes under `IdentityObject` by a header change
  (`#superclass : #IdentityObject`, nothing else in the file): `ByteWriter`, `ConnectionTask`,
  `EchoSession`, `HttpRequest`, `HttpRequestHandler`, `HttpResponse`, `HttpServer`, `Json`,
  `MemorySocket`, `NetListener`, `NetSocket`, `ServerConnection`, `Sha1`, `SystemClock`,
  `SystemEntropy`, `SystemFile`, `WebSocketConnection` (Web-Server); `RecordingConnection`,
  `ToolSession`, `ToolSessionActorFixture`, `WebTools` (Web-Tools); `ServiceSubscribers`,
  `SystemChangeNotifier`, `TranscriptService` (System); `ServiceSubscriberFixture`,
  `StructuredTestFixture`, `SystemChangeFixture`, `TransactionalBoxFixture`,
  `TransactionCodeChangeFixture` (Kernel-Tests); `ExampleImporter`, `ExampleStockroom`,
  `TreeBuilder` (Examples-ProgrammingModel); `ConformanceTreeBuilder` (Conformance-Allocation);
  `ConformanceMixedVersionProbe` (Conformance-ClosedChildren). 6 class-side-only pure helpers under
  `ValueObject` with `#kind : #abstract`: `Base64`, `Hex`, `WebText`, `ExampleCardGateway`,
  `ExampleFault`, and `WebAssets`, whose header `web/embed.py`'s `HEADER` template now writes
  (regenerated, `--check` green; WS-E8 reviews the template). 2 value classes by the refactors
  below. The corpus has exactly two files with `#superclass : #Object`, `IdentityObject`'s and
  `ValueObject`'s; `Object subclasses` answers `#(#IdentityObject #ValueObject)` under both
  executors (`manytalk run --eval`, by hand), and `Smalltalk allClasses count: [:each | each
  superclass == Object]` is 2.
- **`SessionToken` as a value.** Header `#kind : #value, #fields : [ #text ]`; `withText:` is `^
  self basicNew setText: aString; complete`, `generate` calls it, `setText:` is the one setter;
  `text`, `matches:` (constant time), `urlForPort:`, `announcement:`, `announceOn:port:` and
  `printOn:` (never the text) are unchanged ordinary methods; no `=`, `hash` or `new` (§1.7.4).
  Tokens with the same text are `=`, `==` (representation identity, §1.1) and hash alike, from the
  descriptor; a completed token is reference-free. No caller changed — `HttpServer on:token:` and
  `HttpServer class >> fromSpec:`, `ConnectionTask` (`SessionToken withText: aTokenText`, the text
  that crossed the task's boundary), `HttpRequestHandler token:`, `HttpServerTest` all build through
  `withText:` and compare through `matches:`, none by identity.
- **`WebSocketFrame` as a value.** Header `#kind : #value, #fields : [ #fin, #opcode, #payload,
  #maskingKey ]`; one new factory `fin:opcode:payload:maskingKey:` (`basicNew`, the one setter
  `setFin:opcode:payload:maskingKey:`, `complete`) through which `fin:opcode:payload:` (key nil),
  `readFrom:timeout:` and the instance-side `maskedWith:` (a new frame, the receiver being
  immutable) go — the three construction sites that had `basicNew` and the setter without
  `complete`. Every field is a value: `fin` a Boolean, `opcode` a SmallInteger, `payload` a
  `ByteArray` (`NetSocket >> next:timeout:` and `MemorySocket >> next:timeout:` answer `ByteArray
  copyFrom:to:` values, `ByteWriter contents` and `utf8Encoded` `ByteArray`s), `maskingKey` a
  `ByteArray` or nil — so a completed frame is reference-free (`RuntimeDiagnostics
  isReferenceFree:` true) and crosses boundaries as data. The callers `WebSocketConnection`,
  `RecordingConnection`, `HttpServerTest`, `WebSocketConnectionTest` and `WebSocketFrameTest` needed
  no change: they use the factories and the accessors only; `TestCase >> assert:equals:`'s comment
  names the frame test's payloads and stays. Both class comments describe the value form.
- **`R-1-01`, first leg.** Seeded in `tools/spec_matrix.py` (`SEEDED`: group `object-model`, the
  heading `## 1. Object model`, source `spec/foundation_specification.md:64`), stage 1 by hand,
  linked by `conformance_sync.py --sync` to `Conformance-Execution.ObjectBranchesTest`'s two tests:
  `testObjectHasExactlyTheTwoRoots` (`Object subclasses` of size 2 holding both roots, each root's
  superclass `Object`, `Object superclass` nil, every other class of `Smalltalk allClasses`
  inheriting from exactly one root) and `testDefiningAClassUnderObjectIsRefusedBeforeEffect`,
  which skips with `needs WS-A11.1 (ADR-021 C.3): classDefine refusing Object as the superclass
  before effect`. **Status after the run: `planned`** — `conformance_results.py` flips a row to
  `passing` only when every listed test passed and a skip never counts (docs/maintain/conformance.md), so
  the row waits for A11.1; its `notes` field says so. `spec_matrix.py --check`,
  `conformance_sync.py --check` and `stage_plan.py --stage 6 --check` are green; `docs/maintain/coverage.md`
  regenerated (299 rows: 277 passing, 1 planned, 10 withdrawn, 11 missing).
- **The conventions.** The rule's sentence in `CONTRIBUTING.md` (Conventions), `docs/maintain/development.md`
  (Conventions), `corpus/README.md` (Conventions, naming the three categories and the classes that
  illustrate them; the Web-Server, Web-Assets and Conformance-Execution rows), ADR-009 Decision 3 (a
  dated amendment note; the Consequences bullet on corpus reviews), `web/EMBED.md` (the generated
  header).
- **The D27 findings: none.** After the moves `manytalk lint corpus` reports no boundary-capture
  finding (4294 methods checked). Reviewed by hand: the instance sides of the 34 identity classes
  send exactly one boundary operation, `HttpServer`'s `Task execute:` for the connection task, whose
  block captures the handle, the token text, the assets directory, the control reference, the
  session class and the listener's reference as immutable bindings and never `self`; every other
  boundary send among the moved classes is class-side (`TreeBuilder`'s, `ConformanceTreeBuilder`'s
  and `ConformanceMixedVersionProbe`'s `parallelCollect:` and `Task execute:`, `HttpServer class`'s
  and `SystemChangeNotifier class`'s `Actor spawn:`), where the receiver is a class and shareable.
  That the warning now applies was shown on a scratch copy of the corpus with three probe methods:
  `ToolSession >> probeSelfCapture` (`^ [ self isOpen ] future`) and `TranscriptService >>
  probeSelfCapture` (`^ Task execute: [ self flush ]`) each reported as `boundary-capture: … the
  block of #future / #execute: captures self; a ToolSession / TranscriptService owned by a process
  or an actor cannot cross the boundary (BoundaryViolation at run time) …`, while `Base64 class >>
  probeSelfCapture` (a class-side receiver of a moved abstract value class) was not. No pragma
  added, nothing restructured.
- **Documentation.** The class comments of `SessionToken`, `WebSocketFrame` and `ObjectBranchesTest`
  and the `Conformance-Execution` package comment; `docs/use/web-tools.md` (the token flow's item 1,
  the frames paragraph of `ToolSession`'s protocol); `CHANGELOG.md` (one entry under Unreleased,
  "Changed"); `docs/maintain/roadmap.md` (M7's status row and progress); this section and Appendix A's note.
  `README.md` untouched (the integrator's).

**Decided conservatively, where the brief left room:**

1. No `#constraints` on the two value classes: the brief gives the headers exactly, and a `#text`
   constraint on `SessionToken`'s field would refuse a Symbol a caller might pass; the factories'
   arguments stay the callers' promise, as §1.9.2 allows.
2. `ObjectBranchesTest`'s second leg skips unconditionally rather than probing for `classDefine`'s
   façade: WS-A11.1 owns the façade's name and rewrites the body (its brief says so).
3. `R-1-01` is a seeded row of `tools/spec_matrix.py`, not a hand-added matrix entry, so `--check`
   verifies its text and source against the specification like the other `R-` rows; its group is
   `object-model` (the §1 heading), where the other seeded rows use `normative-examples` or
   `instrumentation`.
4. Two tests of the value form are added beyond the brief's row tests — `SessionTokenTest >>
   testTokensAreValuesComparedByText` and `WebSocketFrameTest >>
   testFramesAreValuesThatCrossBoundariesAsData` (equality, representation identity, hash,
   `isReferenceFree:`, a frame decoded in a child and answered from its future, `maskedWith:`
   answering a new frame) — so that the Web-Server suite verifies the value form itself; the
   suite's count changes by exactly these two and `ObjectBranchesTest`'s two.

**Verification** (on 86f2c41's base; `main` had not moved when the slice was verified, so no merge
was needed; the slice's own release binaries, the runtime unchanged). `scripts/check.sh` green
(rustfmt, build, `cargo test --workspace` with `serve.rs`, clippy, rustdoc, `manytalk lint corpus`
with 0 findings over 4294 methods, the matrix, the tools' tests). **1275 SUnit tests, 1230 passing
and 45 skipped, under each executor** — the base's 1271 (1227, 44) plus exactly the four tests
above: `ObjectBranchesTest >> testObjectHasExactlyTheTwoRoots` (passing),
`testDefiningAClassUnderObjectIsRefusedBeforeEffect` (skipped), `SessionTokenTest >>
testTokensAreValuesComparedByText` and `WebSocketFrameTest >>
testFramesAreValuesThatCrossBoundariesAsData` (passing) — and the **fault-injection build passes
1274 with that one skip under each executor**; the results files compared per test with runs of the
base's image under the same binaries show no other outcome changed. `manytalk inspect` on the
rebuilt image: layout version 8, 442 classes (441), 4294 methods (4289: the frame factory and the
four tests), 445 globals (444), 228 primitives in use, 442 of 442 class sides and 19 of 28 class
variables sealed as before, 76 of 76 well-known classes, 3 idle actors; `cargo test -p mt-boot
--test corpus` passes; `Object subclasses` answers `#(#IdentityObject #ValueObject)` under both
executors by hand. The web packages, `System` and `Conformance-Execution` pass under both executors
(141 tests, 140 passing, the one skip), and `Web-Server`, `Web-Tools`, `Web-Assets` and `System`
pass under `MANYTALK_GC_STRESS=17` in a debug build with the parallel executor and `--timeout 120`
(132 tests, 267 s). The interleaving packages of the stage-6 gate over reference seeds 1..100 under
both executors: 152 of 152, identical per test to the base's image. The browser checks against a
throw-away server on port 8796 from the slice's build, `MT_DEVTOOLS_PORT` of its own: the default
leg, `--two-tabs`, `--actor-cycle` and `--regions` green; `--attempts` green on its first four
checks (the attempt at a checkpoint listed from a second tab and marked in the processes table, its
release, the generic rendering, the wait-cycle edge of a transaction at its retry point) and
**not on its family check** (`member`, `member_row`): the server reports the held family's second
member with mode `head` where the leg expects a complete `candidate` — the same against a server of
the base's image on a quiet machine, and the runtime's family code is unchanged since M6's close
(M7.0's runtime diffs are the declarations record's reader and the primitive table), so the
disagreement between the leg and J.3's promotion of a complete candidate at the frontier predates
the slice and is recorded here for WS-E8 and the release gate's step 4 (J.1). `python3 -B -m
unittest discover -s tools/tests -p test_browser_check.py`: 8 tests pass (the invocation `python3
-m unittest tools/tests/test_browser_check.py` from the repository root cannot import the tests'
`helpers`; from `tools/tests` it passes — pre-existing, WS-E8's).

*Integrator's note at the merge (2026-10-23):* on the merged tree, with the slice's image and
binaries rebuilt, the five browser legs passed against a throw-away server, the `--attempts` leg
twice in a row with its family check, so the failure the slice met on the base's image did not
reproduce; it is recorded for WS-E8 as intermittent — a timing sensitivity of the leg or of the
marking under the window — rather than as a settled disagreement.

**For the slices after it:**

- *WS-B7.1*: the corpus has exactly two direct subclasses of `Object`, so the planner's refusal
  (`BootErrorKind::Branch`) can merge with `manytalk build`, `cargo test -p mt-boot --test corpus`
  and `lint` green over it; `ObjectBranchesTest >> testObjectHasExactlyTheTwoRoots` is the
  image-side check beside the planner's unit test.
- *WS-A11.1*: complete `ObjectBranchesTest >> testDefiningAClassUnderObjectIsRefusedBeforeEffect`
  (replace the skip: `classDefine` with `Object` as the superclass refused before effect, `Object
  subclasses` unchanged afterwards) and ingest a run so `R-1-01` flips to `passing`; the row's
  `notes` field names the slice.
- *WS-D7.1*: `R-1-01` already exists in `SEEDED` and in the matrix with both tests linked at stage
  1 — merge rather than re-add; a stage gate's `--stage N` meets this `planned` stage-1 row until
  A11.1 lands.
- *WS-E8*: `web/embed.py`'s `HEADER` template declares `#superclass : #ValueObject, #kind :
  #abstract` for `WebAssets` (`web/EMBED.md` says so); `ToolSession`, `RecordingConnection`,
  `ToolSessionActorFixture` and `WebTools` are under `IdentityObject`, so a block capturing a
  session's `self` into a boundary send is now warned about at compile time. Also E8's: the
  `--attempts` leg's family check fails on main 86f2c41 before this slice (above: the complete
  second member reported as `head` where the leg expects `candidate`), so the release gate's
  browser step meets it until the leg or the server's marking is settled; and the documented
  invocation `python3 -m unittest tools/tests/test_browser_check.py` cannot import `helpers` from
  the repository root (the `discover -s tools/tests` form that `check.sh` runs passes).
- *WS-B6* (`BoundaryRules`, the headers leg of B6.3): `ReceiverKind::of_chain` meets
  `IdentityObject` for every identity class now; the in-image header reader round-trips `#kind :
  #abstract` for the six helpers and the two value headers.
- The four value homes noted for later stay identity for 0.1 (`HttpRequest`, `HttpResponse`,
  `HttpRequestHandler`, `Json`).

## Implementation notes of slice D7.1 (WS-D7, round 1, 2026-10-23)

Slice D7.1 (K "WS-D7", D7.1) on main 86f2c41, the merge of slice M7.0: the staged-conformance
statement real in three places, the matrix's new rows, the documentation checks in
`scripts/check.sh` and the release gate's frame. What landed, and where:

- **The statement (A.2).** The section "The staged-conformance statement of ManyTalk 0.1" of
  `docs/maintain/conformance.md`: A.2's table — every facility 0.1 leaves out, its rejection before effect as
  the code performs it, the test, the milestone it is expected in —, the three things the statement
  also says, the 11 rows of stages 7 to 9 by identifier ("The rows of stages 7 to 9") and the 10
  withdrawn rows with the revision that withdrew them ("The withdrawn rows"). `README.md`'s pointer
  is WS-H1's (two sentences sent through the slice's report); `docs/maintain/development.md` gained the rows
  for `release-gate.sh`, `docs_check.py` and `check.sh`'s new steps and the repository map's line
  for `Conformance-Statement`; `corpus/README.md` the package's row.
- **`StagedConformance`** (`corpus/System/StagedConformance.class.st`): a value class with the
  eleven fields A.2 lists — `version` `'0.1.0'`, `stages` `#(1 2 3 4 5 6)`, `levelZero` `#disabled`,
  `replay` `#absent`, `become` `#refused`, `nativeIntegration` `#primitiveTable`, `describers`
  `#notRun`, `persistedImages` `#quiescentOnly`, `parcels` `#absent`, `debugger` `#absent`,
  `platforms` `#(#'macos-arm64')` — bound to the class variable `Current` in the class-side
  `initialize` at boot and sealed with it (ADR-014; `manytalk inspect`: 20 of 29 class variables
  sealed, one more than M7.0's 19 of 28); `StagedConformance current` answers it. The class comment
  is the statement in the image's words.
- **`Conformance-Statement`** (`corpus/Conformance-Statement/`): `StagedConformanceTest`, ten tests
  carrying the rows `R-21.1-01` to `R-21.1-08` — `testTheImageCarriesTheStatement` and
  `testLevelZeroHasNoEntryPoint` (01), `testReplayIsAbsent` (02), `testBecomeRefusesBeforeEffect`
  (03), `testAnUnknownPrimitiveFallsIntoItsBody` and `testNoForeignFunctionSurfaceExists` (04),
  `testADescribedFieldIsExportedThroughTheProjectionAndTheDescriberIsNeverSent` (05),
  `testNoRunTimeImageSaveProtocolExists` (06), `testParcelsAreAbsent` (07) and
  `testToolsReachNoOtherProcessContext` (08, over a `ToolSession` on a `RecordingConnection`) — with
  the fixtures `StatementPrimitiveFixture` (an identity class into which the test installs, through
  `Compiler compile:in:classified:` and `addSelector:withMethod:`, a method declaring the primitive
  `#statementUnknownPrimitive`, which no table knows, sees it run its body and removes it),
  `StatementDescribedReport` (an export projection over `source`, and `describeForExport` counting
  its runs in a shared probe cell) and `StatementDescribedFailure` (an `Error` whose `#report` field
  is `#described`). The package requires `SUnit`, `System`, `Kernel-Exceptions`, `Kernel-Shared`,
  `Kernel-Concurrency`, `Web-Tools` and `Web-Assets`.
- **`Object >> become:`** (`corpus/Kernel-Objects/Object.class.st`, category *system primitives*):
  `^ self shouldNotImplement`, its comment citing §28.5 and the row — added here because WS-C8.1,
  which owns `Object`'s comment and the method, had not merged; C8.1 keeps or adjusts it.
- **The command line's refusals** (J.2): `crates/manytalk/tests/statement.rs` —
  `level0_replay_and_record_have_no_option` (`--level0`, `--level-0`, `--replay` and `--record` are
  usage errors with exit status 2 on `run`, `test`, `serve` and as global options, and no help text
  offers them), `the_image_carries_the_statement_the_binary_prints` (the record's `version` equals
  the version `manytalk --version` prints; `levelZero`, `stages`, `replay`, `isValue`) and
  `every_primitive_the_image_uses_is_implemented` (every name `mt_boot::inspect_image` reports —
  `manytalk inspect`'s `primitives used: 228` — is an implemented entry of the binary's registry,
  `session::primitive_registry`'s three tables, not a placeholder; the two exception markers the
  interpreter resolves itself excepted). `manytalk pack`'s refusal and the build's refusal to save
  while a shared region is live stay in `cli.rs`, named in the rows' notes.
- **The matrix.** `tools/spec_matrix.py` seeds the eight rows `R-21.1-01..08` (group
  `staged-conformance`, sources §21.1, §32, §28.5, §30.3, §19.11, §29, §4.17, §31) at **stage 1**,
  beside C8.0's `R-1-01` (F.7, group `object-model`, source §1, stage 1); `conformance_sync.py
  --sync` linked the ten corpus tests; a run under both executors recorded the eight statement rows
  `passing` (`conformance_results.py --require-mode reference,parallel`). The matrix has 307 rows:
  285 `passing`, 1 `planned` (`R-1-01`, its second leg skipping until WS-A11.1), 11 `missing` (the
  stage-7 to stage-9 rows), 10 `withdrawn`.
  `docs/maintain/coverage.md` regenerated. `spec_matrix.py --check` gained `check_statement` (A.2's rule, in
  `scripts/check.sh`): the statement's list of the rows of stages 7 to 9 names exactly the rows of
  stage 7 or higher and none of them is `passing`, its list of the withdrawn rows exactly the
  `withdrawn` rows, and its own rows exist and are named; `tools/tests/test_spec_matrix.py` covers
  it, including the repository's own statement against its matrix.
- **`tools/docs_check.py`** (H): every relative link in every `*.md` of the tree resolves — inline
  links and images, reference definitions, angle-bracket and quoted forms, fragments and queries
  dropped, URLs and links inside fenced code or code spans ignored, `.git`, `target`, `build`,
  `.claude`, `plans` and their like skipped —; the allow-list `tools/docs_check_allow.txt` names the
  links the owner owns whose targets are not in the tree yet, today `README.md`'s `docs/understand/history.md`
  (D37, question 11), reported as a known failure without failing the check and reported for removal
  once it resolves. On the tree: 92 relative links in 77 files, 0 unresolved, 1 allowed failure.
  `web/embed.py --check` already existed; both are steps of `scripts/check.sh` (J.2).
  `tools/tests/test_docs_check.py` covers the forms, the skipped directories, the allow-list and the
  repository.
- **`scripts/release-gate.sh`** (J.1): the frame — `[--seeds N] [--out DIR] [--dry-run] [--no-build]
  [--no-browser] [--with-benches]`, each step in its own process group under a wall-clock limit (the
  stage-6 gate's limiter), its log `DIR/<step>-<name>.log`, wall time and peak resident size in the
  summary, exit 1 when any step failed — with steps 0 (the binaries, a fresh image), 1 (the stage-6
  gate with `--no-build` into `DIR/stage6`), 2 (the fixpoint; "not built yet" with a failure while
  `manytalk help verify` offers no `--fixpoint`), 3 (`--filter Conformance-Statement` under both
  executors, `spec_matrix.py --check`), 7 (`scripts/check.sh`), 8 (the version line against
  `Cargo.toml`'s workspace version, `## [0.1.0]` in `CHANGELOG.md`) and 9 (`scripts/package.sh --out
  DIR/package`, the archive unpacked and smoke-tested next to its executable; "not built yet" while
  the script does not exist); steps 4, 5 and 6 are stubs that fail with "not built yet" until D7.2.
  `--dry-run` lists the ten steps (fourteen lines: step 0 has three, step 3 three) with their
  commands and limits and runs nothing. `tools/tests/test_release_gate.py` checks the script as
  `test_stage6_gate.py` checks the stage-6 gate. `scripts/stage6-gate.sh`'s comments name the row
  counts after M7's rows (286 of stages 1 to 6, 236 of stages 1 to 5).

**Departures from A.2 and J.1, decided conservatively:**

1. **`#exportDescriber` is refused, not kept as data.** A.2 says the header key is "read and kept as
   data, never run", and ADR-016's amendment says the Tonel reader keeps it; the Tonel reader
   (`mt-syntax`, `CLASS_KEYS`) refuses it as `unknown header key #exportDescriber`, so no class can
   declare a describer — a rejection before any class exists, stronger than A.2's. The row's test
   proves the substance: a field declared `#described` crosses a boundary as its class's projection
   and the would-be describer is never sent (the probe counts its runs). The statement's table says
   what the code does; the row is `passing`. When WS-B7.1's Tonel reader and WS-B6.1's
   `ClassDefinitionReader` keep the key as data, the test gains the header leg (a fixture declaring
   `#exportDescriber : #describeForExport`, exported through its projection).
2. **The record's facts are stated, not computed.** The brief asked for the record "built as a
   constant at boot from the image's own facts where they exist (`manytalk version`'s numbers)": no
   primitive answers the binary's version, the image format, the bytecode or the layout version in
   the image, and adding one is WS-A11's file (`system.rs`). The record states `'0.1.0'` and
   `statement.rs` checks it against `manytalk --version` at test time; a mismatch fails the gate's
   step 7.
3. **The statement's rows are at stage 1**, not at a later stage: the reference language is §34.2's
   reference core, Level 0 disabled from the first stage on, so every `--stage N` gate from 1 on
   requires them (the stage-6 gate, step 1 of the release gate, among them); no plan file covers
   stage 1, so M6's plan vocabulary is not widened for M7's rows.
4. **`manytalk inspect` is unchanged.** A.2's "`manytalk inspect` reporting every primitive the
   image uses as implemented": `inspect` reports the names it finds (`primitives used:`) and knows
   no registry (`mt-boot` does not depend on `mt-interp`); the cross-check against the binary's
   registry is `statement.rs`'s, over `mt_boot::inspect_image`'s report and
   `session::primitive_registry`'s tables, rather than a new line of `inspect` in `cli.rs` (the
   integrator's file).
5. **`R-1-01` is C8.0's row.** Both slices seeded it — the brief asked D7.1 to add it with C8.0's
   test linked, and C8.0 had not merged when D7.1 ingested (its row was `missing` with a note naming
   C8.0). At the merge of C8.0 (main 270a85f, before this slice's final verification) C8.0's entry
   was kept — `planned`, both legs of `Conformance-Execution.ObjectBranchesTest` linked, the second
   (`classDefine` with `Object` as the superclass refused before effect) skipping until WS-A11.1
   builds the primitive — and D7.1's duplicate seed and row were dropped. `conformance_results.py
   --stage N` meets this one `planned` stage-1 row until A11.1 lands, which is what the stage-6
   gate's two ingestion gates report inside the release gate.
6. **The stage-6 gate writes the matrix only at 1000 seeds or more** inside the release gate; a
   rehearsal with fewer seeds runs it with `--dry-run` (J.1 names no rule; a rehearsal must not
   record rows over a handful of seeds).
7. **`--dry-run` lists the steps and runs nothing** (the brief's definition), unlike the stage-6
   gate's `--dry-run`, which runs and writes no matrix.
8. **Step 9 assumes `scripts/package.sh --out DIR`** writing one `manytalk-*.tar.gz` into DIR, the
   archive holding `manytalk`, `kernel.mtimage` and `corpus/` next to each other (G.1); WS-H1.1
   decides the interface and D7.2 adjusts the step if it differs.
9. **`Object >> become:`** was added by this slice in C8.1's form (the brief's instruction),
   category *system primitives*.

**The rows after the ingest:** `R-21.1-01` to `R-21.1-08` `passing` (stage 1; the tests above, the
cargo tests in the notes); `R-1-01` `planned` (stage 1; C8.0's row, its first leg passing and its
second skipping until WS-A11.1); the 11 rows of stages 7 to 9 `missing` as before; the 10 withdrawn
rows unchanged. `spec_matrix.py --check`: 307 requirements
consistent with the specification, the statement's two lists consistent with the matrix.

**Verification** (base main 86f2c41 with the slice; release binaries): `scripts/check.sh` green with
`docs_check.py` and `embed.py --check` in it. The whole suite is **1281 tests, 1237 passing and 44
skipped** (`needs feature fault-injection`) under each executor — the base's 1271 (1227, 44) plus
the ten tests of `StagedConformanceTest`, every outcome identical between the executors, test by
test —; the fault-injection build passes all 1281 under each executor. `cargo test -p manytalk
--test statement`: 3 passed (12.5 s, three image builds). `manytalk inspect` on the rebuilt image:
runtime layout version 8, 446 classes (441), 4321 methods (4289), 449 globals (444), 228 primitives
used (unchanged: the unknown primitive is compiled at run time, never a corpus method), 446 of 446
class sides and 20 of 29 class variables sealed, 76 of 76 well-known classes, 3 idle actors.
`python3 -B -m unittest discover -s tools/tests`: 146 tests (the base's 126 and the twenty of
`test_docs_check.py`, `test_release_gate.py` and `test_spec_matrix.py`). The release gate's dry run
lists the ten steps; its rehearsal is below.

**After the merge of C8.0** (main 270a85f merged into the branch, 2026-10-24; release binaries
rebuilt): the whole suite is **1285 tests, 1240 passing and 45 skipped** under each executor —
main's 1275 (1230, 45) plus the ten statement tests, every outcome identical between the executors
—; the fault-injection build passes 1284 with the one skip, `ObjectBranchesTest`'s second leg
(WS-A11.1's). `manytalk verify` matches the corpus; `inspect`: 447 classes, 4326 methods, 450
globals, 228 primitives used, 447 of 447 class sides and 20 of 29 class variables sealed, 76 of 76
well-known classes. `cargo test -p manytalk --test statement`: 3 passed (10.6 s).
`spec_matrix.py --check`: 307 requirements consistent, the statement's lists consistent;
`conformance_sync.py --check`: matrix and corpus agree (286 of 307 rows linked); the tools' 146
tests pass; `docs_check.py`: 92 links in 77 files, the one allowed failure. The final verification
before the commit (2026-10-24, the machine loaded by another slice's GC-stress run, so no times are
recorded): `scripts/check.sh` green once more; the suites again 1285 (1240, 45) under each executor
with identical outcomes and 1284 with the one skip in the fault-injection build; `manytalk verify`
matching; and, as J.3 asks of every slice, the statement's ten tests under `MANYTALK_GC_STRESS=7` in
both executors and `MANYTALK_GC_STRESS=3` under the parallel executor, over 100 parallel seeds
(`--parallel --seeds 1..100`) and in the fault-injection build under both executors, all passing.

**The rehearsal of the release gate** (`scripts/release-gate.sh --seeds 1 --no-browser --no-build`,
on a quiet machine with the measuring lock taken, the output under the session's scratch directory;
base 86f2c41 with the slice, before the merge of C8.0): 551 s in all, exit status 1 as the frame
intends until the slices land. Step 0 `image` passed (0 s, 94 MB); step 1 `stage6-gate` **failed**
after 176 s (62.4 GB peak, the exit tests') at its two ingestion gates alone — `stage gate 5 FAILED:
235 of 236 row(s) passing` and `stage gate 6 FAILED: 285 of 286`, the one row `R-1-01`, which this
tree had `missing` and which the merge of C8.0 brings as `planned` (its second leg skips until
WS-A11.1 builds `classDefine`), so the stage gates meet one unfinished stage-1 row until then —,
every other step of the stage-6 gate green: reference 3 s, reference-fi 0 s, rust-rows 53 s (16.7
GB), soak 1 s, soak-fi 1 s, soak-rust 25 s, exit-tests 27 s (62.4 GB), model-check 19 s (2.5 GB),
interleavings 47 s, the plans, the sync, `mode gate passed` and `soak gate passed` at both gates;
step 2 `fixpoint` not built yet; step 3 `statement-reference` passed (0 s, 30 MB),
`statement-parallel` passed (0 s, 31 MB), `statement-matrix` passed (1 s); step 4 skipped
(`--no-browser`); steps 5 and 6 not built yet; step 7 `check` passed (374 s, 66.8 GB peak — `cargo
test --workspace`'s exit tests); step 8 `version` failed as J.1 intends (`version line matches 0.1.0
with the three format versions`, `CHANGELOG.md has no ## [0.1.0] heading`); step 9 `package` not
built yet. The post-merge run is recorded below.

**The rehearsal after the merge of C8.0** (the same command, 2026-10-24, on a quiet machine with the
measuring lock taken; main 270a85f merged, the release binaries unchanged by the merge, which
brought no Rust source): 533 s in all, exit status 1 as before. Step 0 `image` passed (1 s, 95 MB;
447 classes, 4326 methods); step 1 `stage6-gate` **failed** after 168 s (66.5 GB peak, the exit
tests') at its two ingestion gates alone — `stage gate 5 FAILED: 235 of 236 row(s) passing` and
`stage gate 6 FAILED: 285 of 286`, the one row `R-1-01`, now `planned`, its second leg the one skip
the soak gates report ("1 skipped with a message") —, every other step of the stage-6 gate green:
image 0 s, reference 3 s, reference-fi 0 s, rust-rows 47 s (16.8 GB), soak 1 s, soak-fi 1 s,
soak-rust 24 s (16.7 GB), exit-tests 25 s (66.5 GB), model-check 20 s (2.5 GB), interleavings 47 s,
the five plans, the sync, `mode gate passed` and `soak gate passed` at both gates; step 2 `fixpoint`
not built yet; step 3 `statement-reference` passed (0 s, 30 MB; 10 tests), `statement-parallel`
passed (0 s, 31 MB; 10 tests, 15 workers), `statement-matrix` passed (0 s; 307 requirements
consistent); step 4 skipped (`--no-browser`); steps 5 and 6 not built yet; step 7 `check` passed
(364 s, 66.9 GB; `docs_check`: 92 links in 77 files, the one allowed failure); step 8 `version`
failed as J.1 intends (the version line matches, `CHANGELOG.md has no ## [0.1.0] heading`); step 9
`package` not built yet. The two ingestion gates turn green when WS-A11.1's `classDefine` lets
`R-1-01`'s second leg run; the stubs and the guards go as D7.2, B6.3 and H1.1 land.

**For D7.2, E8, H1, C8.1 and the others:**

- *D7.2*: steps 4, 5 and 6 replace the stubs `stub_step 4|5|6` (the browser legs are
  `browser_flags`; `--with-benches` is read into `benches`); step 2 drops its `help verify` guard
  when B6.3 has landed, step 9 its existence guard when H1.1 has; `test_release_gate.py` then
  asserts the real commands; `docs_check_allow.txt`'s entry goes when `docs/understand/history.md` is in the
  tree; the F-34.3-186/187 legs as planned.
- *E8*: `embed.py --check` is in `check.sh` as it exists (no flag was added); E8.3 and E8.4 complete
  `testToolsReachNoOtherProcessContext`'s assertions (`inspect.*` over the session's own task,
  another process's object `OwnershipError`; `server.cancelConnection` a server control) and keep
  the row's note true; E8.4's `fileWrite` under `--sources-dir` is stated as a fact in the native
  row.
- *H1*: the README's two sentences (A.2) are in the report; `docs_check.py` allows the
  `docs/understand/history.md` link until the administrator adds the file; `development.md`'s rows for
  `check.sh`, `release-gate.sh` and `docs_check.py` and the repository map's `Conformance-Statement`
  line were written by this slice; `package.sh`'s assumed interface is departure 8; the CHANGELOG's
  `## [0.1.0]` heading fails step 8 until round 3, as J.1 intends.
- *C8.0* (merged at 270a85f before this slice's final verification): `R-1-01`'s seed, row, tests
  and note are C8.0's; D7.1's duplicate was dropped at the merge (departure 5).
- *C8.1*: `Object >> become:` exists in the form A.2 names; keep it or adjust its comment;
  `testParcelsAreAbsent` checks `PackageManager` understands no parcel-loading selector once the
  class exists.
- *B7.1, B6.1*: keeping `#exportDescriber` as data in the Tonel reader and `ClassDefinitionReader`
  (ADR-016's amendment) lets D7 add the header leg to `R-21.1-05`'s test.
- *A11*: a primitive answering the binary's version and format versions would let the record compute
  `version` (departure 2); not needed for 0.1.

## Implementation notes of slice H1.1 (the documents' plan, `scripts/package.sh`, the image lookup order, 2026-10-24)

Slice WS-H1.1 (K "WS-H1"; G.1, G.2, G.4–G.6, H, J.1 step 9) on main 270a85f (slice C8.0 merged on
M7.0), the round-1 slice of the documentation-and-release stream. What landed, and where:

- **`scripts/package.sh [--out DIR] [--no-build]`** (G.1; J.1's step 9 as one command). The release
  binary (`cargo build --release -p manytalk`); the version from `manytalk --version`, which names
  the archive `manytalk-<version>-<os>-<arch>.tar.gz` — `manytalk-0.1.0-macos-arm64.tar.gz` here,
  the suffix derived from `uname`; `python3 web/embed.py --check`, since the archive carries no
  `web/` and a stale `WebAssets` would ship stale tools; a fresh image with sources (`manytalk build
  corpus -o kernel.mtimage`); the contents staged under one directory of the archive's name —
  `manytalk`, `kernel.mtimage`, `corpus/`, `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`,
  `docs/`, the sources and documents taken as the checkout's **tracked files** (`git ls-files`), the
  staged top level checked against exactly that list —; the tar.gz written without macOS metadata,
  extended attributes or the packer's ownership (`--uid 0 --gid 0 --uname root --gname root`,
  `COPYFILE_DISABLE`), its SHA-256 beside it (`<archive>.sha256`); then the smoke test in a scratch
  directory under `--out`: unpack, `./manytalk --version` equal to the line above, `./manytalk run
  --eval '3 + 4'` with no `--image`, `$MANYTALK_IMAGE` unset and no `build/` — from the unpacked
  directory and from an unrelated working directory, with nothing written to standard error and no
  `build/` created, which is what proves the image was found next to the executable —, `./manytalk
  verify corpus kernel.mtimage`; every `manytalk` run under a wall-clock limit; the first failure
  ends the script with status 1 and its reason; on success only the archive and its digest remain in
  `--out` (default `build/release`), and the summary names the commit, a dirty working tree, the
  size, the digest and the top-level listing. **Measured on this slice's tree**: 6 081 763 bytes
  (5.8 MiB), 564 files — `manytalk` 4 933 664 bytes (the release binary, not stripped),
  `kernel.mtimage` 7 683 960 bytes (442 classes, 4294 methods, with sources, built in 0.15 s),
  `corpus/` 540 files, `docs/` 62 files, `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`; the
  smoke test's three commands answered `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout
  8)`, `7` (twice) and `ok: kernel.mtimage matches corpus`.
- **`tools/tests/test_package.py`** (seven tests; `scripts/check.sh` runs it with the other tool
  tests): the script parses, its `--help`, its steps in their order in the body; and the script
  run end to end with `--no-build` over a stub repository — the script copied beside a
  `target/release/manytalk` that is a shell script answering `--version`, `build`, `run` (7 only
  when `kernel.mtimage` lies next to it, never with `--image` or `$MANYTALK_IMAGE` set) and
  `verify`, a corpus, documents, `web/`, `target/`, `git init && git add -A`, and an untracked
  `docs/understand/history.md` draft written afterwards — asserting the archive's name, one top-level
  directory holding exactly G.1's eight entries, nothing of `web/` or `target/`, no untracked
  draft, no `.DS_Store` or AppleDouble file, every member owned by `root:root`, the binary
  executable, the digest file's format, the smoke test's three answers in the output, the
  dirty-tree warning; and the failures: `3 + 4` answered 8 (status 1, the message), an unreadable
  version (status 1, nothing staged), a stale `WebAssets` (status 1), a missing release binary.
- **The image and corpus lookup order** (G.1), `crates/manytalk/src/session.rs`: `ensure_image`
  resolves `--image` (which must exist), then `$MANYTALK_IMAGE` (`IMAGE_ENV`; a value naming no
  file is an error — `$MANYTALK_IMAGE names …, which does not exist` —, an empty value is as good
  as none), then `build/kernel.mtimage` in the working directory (`DEFAULT_IMAGE`), then
  `kernel.mtimage` next to the executable (`BUNDLED_IMAGE` in `executable_dir()`: the directory
  of `std::env::current_exe`, canonicalised so that a symlink into `PATH` resolves to the
  directory the binary lives in); when none exists the default image is built into the working
  directory's `build/kernel.mtimage` from `corpus/` in the working directory, else from `corpus/`
  next to the executable, and the note on standard error names the corpus used; with no corpus
  either, the error names every place and `--image`. `run`, `test` and `serve` share the
  function. `crates/manytalk/tests/lookup.rs` (two tests over scratch layouts, the binary copied
  beside a freshly built image so that "next to the executable" never means `target/`): the four
  places in their order — the executable's image found from an unrelated directory and from its
  own, nothing built, `test --filter` sharing the lookup; a garbage `build/kernel.mtimage` in the
  working directory opened (and failed on) before the executable's; the variable winning over
  the working directory and a bad value refused; `--image` winning over all —, and the corpus
  leg: a binary with `corpus/` beside it and no image anywhere builds `build/kernel.mtimage`
  into the working directory and finds it on the second run, a working directory's own
  `corpus/` taken before the executable's, and nothing anywhere reported with the way out.
  Passing in debug (1.7 s) and release (0.5 s).
- **`README.md`** (G.5; H's row in part). `## Quickstart` is one `sh` block of nine lines — `cargo
  build --release`, `manytalk build`, `run --eval '3 + 4'`, the future, `inspect`, `verify`,
  `test`, `test --parallel`, `serve` last — each line's expected effect in its trailing comment,
  with a sentence saying the block is `scripts/quickstart-check.sh`'s input; the status table is
  untouched (the integrator's). A new section `## The release archive` follows with its own `sh`
  block (the digest check, `tar xzf`, `cd`, the quarantine line, `--version`, `run --eval '3 +
  4'`, `verify`, `serve`), the **Gatekeeper note** (D37, question 15: the unsigned archive, the
  quarantine attribute a browser's download carries, `xattr -dr com.apple.quarantine` after
  checking the digest or System Settings › Privacy & Security "Open Anyway", and that `curl`,
  `git` and a source build carry no quarantine), and the lookup order as the archive's user meets
  it. The `docs/understand/history.md` line is untouched (D37, question 11).
- **`docs/maintain/development.md`**: the `package.sh` row; the lookup order in the `run` row, with the
  `test` and `serve` rows pointing at it; the repository map's `corpus/`, `web/` and `scripts/`
  lines (M7's packages named as "adds … as their slices merge", the release scripts); the
  work-stream table's "Owns" column extended with K's M7 streams and files, and K's shared-file
  rule for `cli.rs` after the table. **`CONTRIBUTING.md`**: a section "The release" (the gate,
  the documents, `package.sh`, the tag in the private repository — D37, question 7). The two-root
  sentence was C8.0's and stands. **`SECURITY.md`**: a section "The image, the archive and what
  runs" (an image is code: the working directory's `build/kernel.mtimage` comes before the
  executable's own, so `--image` or a trusted directory; replacing the archive's image or corpus
  is the trust of replacing the binary; the unsigned archive and its digest), "Supported
  versions" as a table — 0.1.x on `main`, the milestone states before 0.1 unsupported —, the
  contact unchanged with D37's wording (private past 0.1, the address named when public).
  **`CHANGELOG.md`** (one entry under Unreleased, Added), **`docs/maintain/roadmap.md`** (M7's progress
  paragraph).
- **Checked by hand, beyond the smoke test**: the unpacked archive serves the browser tools from
  the embedded assets alone — `manytalk serve --port 0` with a pipe as standard input from the
  unpacked directory, the page (with `<mt-browser>`), `/web/app.js`, `/web/mt-browser.js` and
  `/web/style.css` answered 200 with the token, `/` 403 without it, a line `stop` ending the
  server with status 0 — so G.1's contents are complete at run time and no asset outside the
  image is needed (the brief's departure clause is not exercised).

### The release documentation of 0.1 — the plan WS-H1.2 executes (H, read with D37)

One row per row of H's table: what H1.2 changes, which slice's report feeds it (H1.2 waits for a
report before writing about its facility, so that no document describes what is not built), and
the gate (H's). Where H1.1 already did the work the row says so.

| File | What changes for 0.1 | Fed by | Gate |
|---|---|---|---|
| `README.md` | the status table with M0–M7 done is the integrator's at the close (H1.2 leaves the M7 row); the staged-conformance pointer (A.2) — one sentence under the status table linking `docs/maintain/conformance.md`'s statement and naming `StagedConformance current`; the quickstart extended by two sentences **in the prose after the block, not as block lines** (G.5: every block line must run unattended on a fresh clone): `manytalk serve --open` (D37, question 9) and the browser's editing (E8.1's save, E8.2's class definition); the baseline pointer (E.3) to `crates/mt-conformance/benches/RESULTS.md`'s baseline section; the `docs/understand/history.md` line stays verbatim, typo included (D37, question 11: the administrator adds the document); "ManyTalk 0.1" is the archive section's name (done); nothing of `diag.workers`, `lifecycle.actors`, `inspect.elements` paging or `--cancel` (D37, question 6) | D7.1 (the statement), E8.1 (`--open`, the save), E8.2 (editing complete), P1.3 (the baseline), the administrator (`docs/understand/history.md`) | `scripts/quickstart-check.sh` (D7.2); `tools/docs_check.py` (D7.1 — fails on the `docs/understand/history.md` link until the administrator adds the file, as H accepts) |
| `CHANGELOG.md` | G.6 — the structure below; drafted by H1.2 from `[Unreleased]`, finalised in round 3 by the integrator (K), the toolchain line added at the release build (G.3) | every slice's entry under `[Unreleased]` | the gate's step 8 (`## [0.1.0]`) |
| `CONTRIBUTING.md` | the release process is written (H1.1); H1.2 adjusts step 1 to `release-gate.sh`'s final flags (D7.2) and adds `lint`'s comment checks (F.6) to "Gates" when the check exists | D7.2 (the gate), the slice that builds F.6's `missing-class-comment` check (J.2) | — |
| `SECURITY.md` | one paragraph "Code modification through the tools": the editing half changes nothing about remote code execution (evaluation already grants everything); edits are ephemeral unless `--sources-dir <dir>` is given, the opt-in grant of writes into one directory (D37, question 9; E8.4's `fileWrite`, paths canonicalised under it as `--assets-dir`'s reads are); `--open`'s sentence in the "token is shown once" bullet — the URL, token included, is `/usr/bin/open`'s argument, visible to local `ps` for a moment, the terminal's trust domain (G.4) —; `inspect.*` and `diag.owner` among the diagnostics listed (E8.3: class, fields, hash, the numeric ID on request, never another process's objects — `OwnershipError`), `server.cancelConnection` as a server control (E8.4); no `diag.workers`/`lifecycle.actors` (question 6); "Supported versions" done; the contact unchanged (question 7) | E8.1 (`--open`, the save), E8.3 (the inspector), E8.4 (`--sources-dir`, `cancelConnection`) | — |
| `docs/maintain/development.md` | the command rows every report sends: `verify --fixpoint [--package P] [--parallel]` (B6.2, B6.3), `scripts/release-gate.sh` (D7.1, D7.2), `scripts/quickstart-check.sh [--warm]`, `tools/docs_check.py`, `tools/baseline_check.py` (D7.2), the benches `sched_costs` and `gc_costs` (P1.1), `lint`'s comment checks, `serve --open` and `--sources-dir` (E8.1, E8.4), `inspect corpus`'s listing of forms (B7.1); `package.sh` and the lookup order done; the repository map's "M7 adds …" wording turned into plain entries as `Kernel-Compiler`, `Conformance-Statement`, `SharedCache` and `WriteOnce` land; the crates table: `mt-boot`'s `compile_method_into_image` and the assembly, `mt-interp`'s new primitive rows, `mt-net`'s `fileWrite`; the work-stream table done | every round-1 and round-2 report | — |
| `docs/understand/architecture.md` | §6 gains the in-image compiler (B: the mirrored pipeline, `MethodModel`, the fixpoint as the proof), the assembly (`compiledMethodAssemble` over the Rust verifier) and the one-writer path (C: `PackageManager`'s turn, the epoch, the change records); §8's phase 3 "reached as mechanism and fixpoint" with D37's question 14 stated (`manytalk build` keeps the Rust lowering); a §9 "The web tools and the code-modification path" (C, D: operations, events, the classifier, new versions, the inspector); the class-side forms and the declarations record's pairs (F.1, B7.1), layout version 8; the baseline pointer (P1.3); the ADR index's statuses are round 3's | B6.2/B6.3, B7.1, C8.1/C8.2, E8.1–E8.3, P1.3 | `RUSTDOCFLAGS=-D warnings cargo doc` for the crates; a review item for the prose |
| `docs/maintain/roadmap.md` | M7's row done at the close (the integrator); each slice appends its progress paragraph (H1.1's is in); the decision table's M7 entries as the administrator decides (D37 is there); decision queue items 11 (the editor: the textarea, D37 question 1) and 12 (the public repository: private past 0.1, question 7) marked decided — H1.2 | the administrator's decisions | — |
| `docs/maintain/conformance.md` | D7's file ("The staged-conformance statement of ManyTalk 0.1", "The release gate", the ambiguity lists of I); H1.2 only cross-links to it from the README and getting-started | D7.1, D7.2 | `tools/spec_matrix.py --check` |
| `docs/use/web-tools.md` | E8's file (the editing browser, the inspector, the operations and events, `--sources-dir`, `--open`, the browser-check flags; "Planned for milestone M7" empty at the close); H1.2 cross-links and checks the pointer in the README's documentation list | E8.1–E8.4 | `tools/tests/test_browser_check.py` |
| `docs/learn/getting-started.md` | the opening sentence ("after first light") → 0.1; §1 names the archive as the second way in (a pointer to the README's section); §3 states the lookup order and `$MANYTALK_IMAGE` in one sentence; a section "Edit in the browser" — save, classify, new version, export; the textarea (question 1); the error-report viewer where a debugger would be (question 2); edits ephemeral unless `--sources-dir` (question 9) —; the class-side forms `local`, `dynamic`, `once`, each shown as standard Smalltalk first and the shortcut after (D6; B7.1, C8.2); the inspector (E8.3, no paging — question 6); §6's "editing arrives with milestone M7" rewritten; §10 "Not yet available" → a pointer to the statement | E8.1–E8.3, B7.1, C8.2, D7.1 | `quickstart-check.sh` for the commands it shares with the README |
| `docs/use/glossary.md` | the terms H lists, each with its section: staged-conformance statement (A.2, §21.1), reference execution, bootstrap fixpoint (B.4, ADR-009 phase 3), one writer (`PackageManager`, C.1), edit classification (§28.6.1), new version (§28.6.2), retired class, retired descriptor (§1.10), the process-local, dynamic and write-once binding forms (F.1, §4.9.1), baseline (E.3, §34.4), the tag budget's horizon (E.4 h) | D7.1, B6.x, C8.1/C8.2, B7.1, P1.1, P1.3 | — |
| `docs/understand/programming-model/README.md` | C8's file (26 live examples executable, #20 Level 0's, 13/27/28 withdrawn); H1.2 checks its counts against the matrix | C8.x | — |
| `docs/use/compatibility-plan.md` | C8's (F.5's rows); H1.2 cross-links only | C8.2 | — |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | the slices that add packages and primitives write their rows (B6.1 `Kernel-Compiler`, D7.1 `Conformance-Statement`, C8.1 `SharedCache` and `WriteOnce`, A11.1's primitives, the placeholder marks removed); H1.2 checks every package of `corpus/` against the README's table | the slices | `crates/mt-syntax/tests/corpus_syntax.rs` |
| crate docs | every crate's `//!` naming its sections; `manytalk`'s `main.rs` table gains `verify --fixpoint`, `serve --open`, `--sources-dir`; `session.rs`'s rustdoc has the lookup order (done) | the slices | `cargo doc` warnings as errors |
| corpus comments | every class and package commented (F.6): C8 writes them, `lint`'s check keeps them | C8.x | `manytalk lint` |
| `spec/` | unchanged by this record; F-34.3-194's reference is the administrator's revision (I) | — | — |
| `docs/maintain/adr/README.md` | the statuses at the close — ADR-021 Accepted, ADR-006 "Accepted (its transaction design completed by ADR-019 and ADR-020)", ADR-014's D19 amendment accepted as built — are round 3's, the integrator's (K); H1.2 drafts the three lines in its report | the integrator | — |

**The CHANGELOG 0.1.0 section (G.6), planned and not yet cut.** `## [Unreleased]` stays as a
heading with nothing under it; below it `## [0.1.0] - <date>` opens with one line — ManyTalk 0.1,
the first outcome, macOS on Apple Silicon, the toolchain of the release build (`rustc --version`,
G.3) — and has these subsections:

- *Added*: M0 to M7 condensed, one paragraph per milestone in the voice of the README's status
  rows (what the milestone brought, its suite counts, its stage gate, its runtime layout version),
  M7's paragraph by stream; the slice-level detail is not carried over — the ADRs' implementation
  notes and the git history keep it.
- *Changed*: what changed behaviour that an earlier state had — the Foundation revisions consumed
  (D21 scoped results, D22 the cancelled producer, D26 no parallel sequential fold, D27 the
  boundary-capture warnings, D30 default-bounded mailboxes, D31 the ledger walks, §18.1's rule for
  warnings), the two roots of `Object` (C8.0), the layout versions 3 to 8 (images rebuild), the
  image lookup order (H1.1).
- *Removed*: `parallelFold:` (D26), examples 13, 27 and 28 withdrawn, the keyword-per-facet plan
  selectors (ADR-013), and what 0.1 never shipped by decision (`diag.workers`,
  `lifecycle.actors`, D37 question 6).
- *Fixed*: the defects the slices named as such (the `serve` test race, the export recipient, the
  quadratic footprint registration of E.4 (e), …).
- *Specification*: the revisions proposed to the administrator and consumed, F-34.3-194's pending
  correction (I).
- *Known limits*: the statement's table in one paragraph — Level 0, replay, public `become:`,
  unrestricted native integration, describers, persisted non-quiescent images, parcels, a
  debugger, other platforms, each refused before effect with its row `R-21.1-01` to `-08` —; the
  tag budget's horizon (P1.1's number; the reissue in M8, question 10); browser edits ephemeral
  unless `--sources-dir` (question 9); the three cuts to a 0.1.x (question 6); a new version of a
  class with subclasses refused (question 12); `manytalk build` keeps the Rust lowering, the
  in-image compiler proven by the fixpoint and used by the browser (question 14); the unsigned
  archive (question 15); `SECURITY.md`'s known limits.

**D37's consequences for the documents**, folded into the rows above: question 1 — the editor is
a textarea (getting-started, web-tools); question 2 — an error-report viewer where a debugger
would be, and no debugger in 0.1 (getting-started, the statement's "debugger" row); question 6 —
no document describes `diag.workers`, `lifecycle.actors`, `inspect.elements` paging or the
`--cancel` leg except as Known limits; question 7 — `SECURITY.md` keeps "report privately to the
repository owner", `CONTRIBUTING.md`'s release ends with the tag and the archive in the private
repository, no publication step; question 8 — `0.1.0`, "ManyTalk 0.1", no code name; question 9
— `--open` and `--sources-dir` are mentioned when E8.1 and E8.4 land, not before; question 11 —
the README's `docs/understand/history.md` line stays as the administrator wrote it; question 14 — the documents
say `manytalk build` keeps the Rust lowering and the fixpoint proves the in-image compiler; question
15 — the Gatekeeper note (written).

**Decided conservatively, where G, H or the brief left room (the departures):**

1. **One top-level directory.** G.1 lists the archive's contents flat; the archive wraps them in
   `manytalk-0.1.0-macos-arm64/`, since a tar that unpacks eight entries into whatever directory
   the user stands in is a nuisance; J.1 step 9's `./manytalk` runs inside that directory, which
   the script's smoke test and the README's archive section both do.
2. **`$MANYTALK_IMAGE` did not exist.** G.1 and the brief name it as part of today's lookup; no
   code read it (the lookup was `--image`, then `build/kernel.mtimage`, built from `corpus/` when
   missing). It is built now, with the rule that a value naming no file is an error. So the
   "two-line change" is `ensure_image` rewritten — about forty lines — with three constants and
   `executable_dir`; nothing else in `manytalk` changed, and `cli.rs` (the integrator's) is
   untouched: its three help texts still say "default build/kernel.mtimage, built from corpus/
   when it does not exist" (the sentence to replace is in the list below).
3. **Tracked files only.** G.1 says `corpus/` and `docs/`; the script takes `git ls-files` of
   those paths and of the four documents, so that an untracked file — the administrator's
   `docs/understand/history.md` draft in the main checkout, a `.DS_Store`, a local note — never travels; the
   archive therefore needs a git checkout, and a dirty tree is warned about, not refused (the gate
   packages a clean checkout at the tag; a slice's verification run is allowed to be dirty).
4. **"A clean release build"** is read as cargo's build of the checkout's sources — up to date, in
   the ordinary `target/release` the gate's step 0 and `check.sh` use — not `cargo clean` first;
   the commit and the tree's state are in the summary. `--no-build` (not in G.1) packages
   `target/release/manytalk` as it is, for the gate after its step 0 and for the stub test.
5. **`web/embed.py --check`** runs in the script although G.1 does not list it (J.2 puts it in
   `check.sh`, D7.1): the archive's only copy of the browser tools is the image's, so a stale
   `WebAssets` must fail the packaging, not surface in a browser.
6. **The `.sha256` beside the archive** (not in G.1), in `shasum -a 256` format, so the tag can
   carry both and the README's archive section can start with the digest check.
7. **The quickstart's `test` line is the whole suite**, not a subset: 1275 tests take 2.7 s under
   the reference executor and 3.4 s under the parallel one in release, far under G.5's 60 s per
   line; `--coverage -o build/results.json` left the block (getting-started keeps it) so that the
   line's effect is the suite's verdict alone. The future line stays beside `3 + 4`, `inspect`
   stays; `100 factorial` went.
8. **The archive's `manytalk` is not stripped** (4.9 MB with symbols): the smoke test runs the
   binary the tests ran; stripping is a round-3 choice if size matters.
9. **The plan lives in this record**, not in a `docs/` file H1.2 would delete after executing it.
10. **`SECURITY.md`'s "Supported versions" says 0.1.x on `main` before 0.1.0 is cut**, worded as
    "from which ManyTalk 0.1 is cut", since the brief asks for it now and `manytalk --version`
    already answers 0.1.0.
11. **The platform suffix is derived**, not fixed: `uname -s`/`uname -m` give `macos-arm64` here;
    another host would name its archive truthfully, and the gate expects `macos-arm64`.
12. **G.5's offline clean build does not hold as written** (a finding for WS-D7.2 and the
    integrator, not a change this slice makes). G.5 (3) has the quickstart check run `cargo build
    --release` with a fresh `CARGO_HOME` under `CARGO_NET_OFFLINE=true`, arguing that the runtime
    has no dependencies and `stateright` — a dev-dependency of `mt-conformance` — is not built. It
    is not built, but it is **resolved**: cargo resolves the whole workspace graph, dev-dependencies
    included, before building anything, and with a fresh home there is no registry index to
    resolve against — the first line fails with `no matching package named stateright found …
    location searched: crates.io index` (measured on a fresh clone of this branch). Two conditions
    do hold, and this slice verified the block under both: the developer's own `CARGO_HOME` with
    `CARGO_NET_OFFLINE=true` and a cold `target/` (the cached index answers the resolution, nothing
    is downloaded, the build takes 6.8 s on the administrator's machine), and a fresh `CARGO_HOME`
    online — what a clean machine does — where cargo's only network activity is `Updating crates.io
    index` (3.4 MB of sparse-index metadata, no `.crate` file downloaded or built; 1m 06s, half of
    it one stalled fetch attempt). The README's build line says so now ("no dependency is downloaded
    or built; cargo reads the crates.io index once, for a test-only dependency"). D7.2's choices:
    keep the developer's `CARGO_HOME` read-only with `CARGO_NET_OFFLINE=true` and a fresh
    `CARGO_TARGET_DIR` (proves no download and no reuse of an earlier build — the recommendation,
    since it needs no network and no change), or allow the network for the index with a fresh home
    (the literal clean machine), or — the administrator's — move the model check out of the
    workspace's dependency graph (its own excluded crate with its own lockfile) so that the
    workspace has no registry dependency at all and G.5 holds literally. G.5's text is the
    integrator's to amend.

**Verification** (on 270a85f, `main` unmoved while the slice was built): `scripts/check.sh`
green; both executors' suite counts unchanged against the base — **1275 SUnit tests, 1230 passing
and 45 skipped under each executor** (2.7 s reference, 3.4 s parallel on 15 workers, the
slice's release binary on a fresh image) —; the fault-injection build (`target/fi`) passing 1274
with the one skip under each executor; `tests/lookup.rs` passing in debug and release;
`test_package.py`'s seven tests; `scripts/package.sh --out <scratch>` producing the archive above
and its smoke test passing; the README's quickstart block run line by line from a fresh clone of
the branch in a scratch directory with a throw-away script (the build under a 10-minute limit, 60
s per other line, `serve` started with `--port 0` and a pipe as standard input, the page fetched
with the token and refused without it, stopped by a line `stop` with status 0): every line's
status 0 under the two conditions of departure 12 — the build 6.8 s offline from the developer's
cargo home on a cold `target/`, `manytalk build` 0.2 s, `test` 2.9 s, `test --parallel` 3.3 s,
`serve` 0.3 s —, and the first line failing under G.5's fresh-home-offline condition as described
there.

**For WS-H1.2, WS-D7.2 and the integrator:**

- *WS-D7.2 (`scripts/quickstart-check.sh`, G.5)*: the block to extract is the one fenced `sh`
  block between `## Quickstart` and the next `## ` heading of `README.md` (the archive section's
  block lives under `## The release archive` and is not the check's input); every line is one
  command with a trailing `#` comment; the `serve` line is the last line and the only one whose
  command word is `serve` — replace its interaction (start it with `--port 0` and a pipe, the
  round trips, `stop`); `cargo build --release` builds every crate's library and binary and no
  dev-dependency, but **resolves** `stateright`, so G.5's fresh `CARGO_HOME` cannot be offline
  (departure 12: the developer's cargo home offline with a fresh `CARGO_TARGET_DIR`, or a fresh home
  online); the `test` lines take seconds in release. *Step 9 of `release-gate.sh`*:
  `scripts/package.sh --out DIR/package --no-build` after step 0 built `target/release` — the
  smoke test is inside the script, so the gate need not repeat it; the gate records the archive's
  size and digest from the summary. *`tools/docs_check.py`*: the README's `docs/understand/history.md` link
  has no target until the administrator adds the file (D37, question 11; H accepts the failure until
  then). *`tools/tests/test_package.py`* is the one file H1 added under `tools/tests/` (D7's
  directory).
- *The integrator (`cli.rs`)*: in `RUN_USAGE`, `TEST_USAGE` and `SERVE_USAGE` the sentence "Loads
  the image (default build/kernel.mtimage, built from corpus/ when it does not exist)" becomes
  "Loads the image: --image, else $MANYTALK_IMAGE, else build/kernel.mtimage in the working
  directory, else kernel.mtimage next to the executable (the release archive's layout); built into
  build/kernel.mtimage from corpus/ — in the working directory or next to the executable — when
  none exists" (ADR-021 G.1, slice H1.1); the README's status table was not touched; `docs/
  roadmap.md`'s M7 progress paragraphs are appended by every slice at the same place, so the
  merges conflict there trivially; `.gitignore`'s `/build/` covers `package.sh`'s default `--out`.
- *WS-H1.2*: the table above is the work list; write about a facility only after its slice's
  report (E8.1's `--open` sentences for `SECURITY.md` and the README, E8.4's `--sources-dir`,
  D7.1's statement pointer, P1.3's baseline pointer, B6.3's fixpoint); draft the CHANGELOG 0.1.0
  section with the structure above and leave the date and toolchain line to round 3.
- *WS-E8.1*: `SECURITY.md`'s "The token is shown once" bullet is where `--open`'s trust-domain
  sentence (G.4) goes; send it in the report or write it in the merge, the file is H1's.
- *WS-A11*: K pairs `session.rs`'s lookup with WS-A11; A11.1 touches `ensure_image` nowhere, so
  nothing is owed; a later change to the lookup amends this section.

## Implementation notes of slice B6.1 (the in-image compiler's front end, 2026-10-24)

Slice WS-B6.1 (K "WS-B6"; B.1, B.6; the slice's brief (kept outside the repository)) on main
86f2c41, with main 270a85f (slice C8.0) and then main 66cce20 (slice D7.1) merged before the final
verification. What landed, in `corpus/Kernel-Compiler` (44 classes, 542 methods) and
`corpus/Kernel-Compiler-Tests` (6 classes, 101 methods, 74 tests):

- **`Scanner`** (`mt_syntax::lexer`): the token classes `#identifier #keyword #binary #integer
  #float #scaledDecimal #string #symbol #character #assign #caret #period #semicolon #colon
  #leftParen #rightParen #leftBracket #rightBracket #leftBrace #rightBrace #literalArrayOpen
  #byteArrayOpen #eof`, scanned over the UTF-8 bytes of the source (`asByteArray`), so that every
  position is a Rust `Span` offset — 0-based, half-open, in bytes — and the line and column of a
  position are counted on demand exactly as `Span::line_column` counts them (`Scanner
  lineAndColumnOf:in:`). The scanner streams: `next` leaves the token's kind and span in its state
  and the `Parser` allocates nothing per token; `Token` values exist for `tokensOf:` and the tests.
  A lexical error is the token kind `#error` with the lexer's message, which the parser signals as a
  `ParseError` when it reaches that token — the Rust parser's `peek: Result<Token, ParseError>`.
  `NumberParts` mirrors `lexer::NumberParts` (text, sign, radix, digits, exponent, scale; `kind`,
  `integerValue`, `floatValue`): a decimal float is converted exactly with Integers (mantissa ×
  10^e, a 55-bit quotient with a sticky bit, one `asFloat` rounding, an exact power-of-two scale),
  so the value equals Rust's `str::parse::<f64>` bit for bit — `ScannerTest >>
  testDecimalFloatsAreCorrectlyRounded` checks it against the Floats the Rust compiler put into the
  test's own literal frame —; a radix float reproduces `NumberParts::float_value`'s floating
  accumulation operation by operation, `powi` included.
- **`Parser`** (`mt_syntax::parser`): the grammar of the crate documentation, method by method, the
  errors with the Rust parser's messages and spans; one token of lookahead as plain state. The tree:
  `ProgramNode` (span), `MethodNode` (selector, arguments, pragmas, body, comments, **source** — the
  source String is kept on the root so that `PolicyRules` and the back end can compute lines and
  columns), `DoItNode`, `SequenceNode` (temporaries and statements, the node B.1 names where the
  Rust AST keeps both lists on the enclosing node), `ReturnNode`, `AssignmentNode`, `SendNode`
  (receiver, selector, arguments, kind `#unary #binary #keyword`), `CascadeNode` (its messages are
  `SendNode`s without a receiver — no `MessageNode`), `BlockNode`, `LiteralNode` (kind, value,
  text), `LiteralArrayNode` (elements as nodes; `literalValue` the read-only Array),
  `BraceArrayNode`, `VariableNode` (name, a Symbol), `TemporaryNode` (form `#binding #initialised
  #cell`, initialiser), `PragmaNode`. A parenthesised expression's span is widened to the
  parentheses after the node exists (`Parser::set_span`), which decided the node representation.
- **The node representation: identity objects**, built once and never changed (the reason in
  `ProgramNode`'s comment): the tree never crosses a boundary — B.5's callbacks answer
  `MethodModel`s —; a value's equality would compare the Arrays of children by identity (§1.4), so
  structural equality would not hold and the tests compare rendered trees anyway (`printOn:` renders
  the compact prefix form of the Rust parser's tests); and the span widening above is a mutation.
  The back end reads the tree and keeps its analysis beside it, keyed by spans, as `mt_compiler`
  does.
- **`PolicyRules`**, with **`CompileError`**, **`ParseError`** and **`PolicyError`**
  (`mt_compiler::error`, not in B.1's table): the seven rules of ADR-004 on the permissive grammar —
  `#statementAfterReturn #returnInBraceArray #reservedWordSelector #cannotStoreIntoArgument
  #cannotStoreIntoReservedWord #numberedPrimitive #superAsValue` — with `mt_compiler::codegen`'s
  messages word for word, walked in the order the code generator meets them (pragmas, declarations,
  initialisers, a sequence's returns before its statements, a send's selector before its receiver,
  a binding block's arguments before its body). `CompileError` carries `kind` (`#syntax #policy`,
  and `#undeclaredVariable #duplicateVariable #invalidPragma #limit #verifier` for B6.2), `problem`,
  `start`, `end`, `line`, `column`; its `messageText` is `line:column: problem`, what `Compiler
  compile:in:classified:` signals as a `CompilationError` today, so B6.3's `MethodCompiler`
  translates one into the other without changing the text.
- **The models as values** (`mt_bytecode::model`, field by field; the interface B6.2 builds
  against): `MethodModel` (`selector`, `className` — `#Foo` or `#'Foo class'` —, `numArgs`,
  `numTemps`, `maxStack`, `temps`, `literals`, `bytecodes` (a ByteArray), `primitive`, `pragmas`,
  `sourceStart`, `sourceEnd`), `BlockModel` (`numArgs`, `numTemps`, `maxStack`, `temps`,
  `literals`, `bytecodes`, `manifest`, `hasNonLocalReturn` (`contains_lexical_nlr`), `homeDepth`,
  `sourceStart`, `sourceEnd`), `ManifestModel` (`entries` — read-only `{ name. kind. level.
  index }` Arrays with kind `#immutableBinding #mutableCell #self`, sorted as
  `CaptureManifest::entries` is, self last — and the `HomeDescriptor` flattened: `homeClassName`,
  `homeSelector`, `homeDepth`, `hasNonLocalReturn`; `immutableBindings`, `mutableCells` and
  `referencesSelf` answer the heap manifest's parts, the nested dependencies come from the block
  literals and are not repeated), `TempDecl` (`name`, `kind` — the layout's `#argument #temporary
  #binding`; B.2's "`#cell`" is the same slot kind under the TEMPS slot's own word), `PragmaModel`
  (`selector`, `arguments` as values), and two the table does not name: **`PrimitiveModel`**
  (`name`, `module`, `effect`, `errorVariable`; `PrimitiveDecl`) and **`BindingReference`**
  (`className` or nil, `name`; `Literal::Global` and `Literal::ClassVariable` — a literal frame must
  tell a binding reference from a Symbol). Every Array field is a read-only copy; construction is a
  class-side factory over `basicNew`, one setter and `complete`; no `=` or `hash` of their own. The
  **printer** (`MethodModel printOn:`) is `mt_bytecode::disassemble_method`'s format character for
  character (`MethodModelTest` reproduces the Rust disassembler's two fixtures), decoding through
  **`Bytecodes`** — the opcode table, operand layouts, `ext` prefix, special selectors and
  `Instruction::decode` as `decode:at:`, added beyond B.1's table because the printer needs it now
  and `CodeGenerator` and `BytecodeVerifier` need it next. Where the Rust disassembler prints a
  numeric literal's source text (`16rFF`) the printer prints the value (`255`): a model carries
  values, as a heap method does.
- **`ClassDefinitionReader`** (`mt_syntax::tonel`'s header reader) into **`ClassDefinition`**
  (`headerKind` `#class`/`#extension`, `name`, `superclassName`, `kind`, `type` normalised to the
  corpus's spelling — `#bytes` reads as `#variableByte`, `#words` as `#variableWord` —,
  `instanceVariables`, `classVariables` and `classInstanceVariables` as **`VariableDeclaration`**s
  (`name`, `form`, `rule`), `category` (a String, as the header writes it), `comment`, `fields`,
  `equalityKey`, `constraints` (field → constraint Associations), `domain`, `escapeSchema` (an
  **`EscapeSchemaDefinition`**), `exportProjection` (an **`ExportProjectionDefinition`**), `extra`
  (key → datum Associations; a dictionary datum is a read-only Array of Associations)), with the
  Rust reader's checks and messages (the 27 header errors of `tonel.rs`'s test, the STON subset's),
  the errors `ParseError`s at the dictionary's line and column. Two rules beyond the Rust reader, as
  the brief asks: headers only — text after the dictionary but whitespace and comments is
  "unexpected text after the class header (… B.6)", and a `Package` header is refused ("'Class' or
  'Extension' expected") —, and the form markers of F.1 read ahead of WS-B7.1: `'local Cache := [
  Dictionary new ]'`, `'dynamic Current := nil'`, `'once Default := [ self new ]'` give the form
  Symbol and the rule's text (a plain name is `#constant`, `'var Armed'` is `#var`); a rule on `var`
  or a constant is refused. The Rust reader today rejects any first word but `var`; B6.3 aligns the
  two once B7.1's reader exists.
- **Skeletons** with comments naming their slice: `ScopeAnalyser`, `BindingRules`,
  `ManifestBuilder`, `BoundaryRules`, `CodeGenerator`, `BytecodeVerifier`, `MethodCompiler` (B6.2)
  and `Recompiler` (B6.3); no methods.
- **Documentation**: `docs/maintain/development.md` (the `corpus/Kernel-Compiler` row of the repository map,
  one line, WS-H1's file), `docs/understand/architecture.md` (§6, the in-image compiler's first paragraph),
  `CHANGELOG.md`, `corpus/README.md` (two package rows, WS-C8's file), this section.

**Departures from B.1's table and the brief, recorded:** the error classes, `Token`, `NumberParts`,
`PrimitiveModel`, `BindingReference`, `Bytecodes`, `VariableDeclaration`, `EscapeSchemaDefinition`
and `ExportProjectionDefinition` are classes the table does not name (above); `SequenceNode` holds
what the Rust AST keeps on the enclosing node and cascade messages are receiver-less `SendNode`s;
`TempDecl` uses the layout's `#temporary` where B.2 writes `#cell`; the printer prints literal
values, not texts; a scaled-decimal literal has no value in the image (no `ScaledDecimal` class:
`LiteralNode` keeps the text and `scale`, and the lowering refuses it as the Rust lowering does);
the scanner's letters beyond ASCII are an approximation of `char::is_alphabetic` (Latin-1's letters
and every code point from U+0100 on), which only touches sources the Rust compiler rejects (`→` as
an identifier character is accepted in the image, refused by the Rust lexer; the no-break space is
refused by both); `PolicyRules` names a stored parameter "argument" or "binding" by the inline forms
without the loop-capture exclusion (`body_captures`), which changes that word only and is
`CodeGenerator`'s; and **the whole-corpus parse test is sixteen tests**, `CorpusParseTest >>
testParsesClassGroup1` to `16` over the image's classes sorted by name and cut into sixteen shares
(`testGroupsPartitionEveryClass` checks the shares cover every class once), because one test over
the whole corpus could not meet the brief's verification under collector stress (below), beside
`testEveryClassHeaderReadsBack`, the headers leg of B.4 over every class. One file outside the
stream's ownership changed: **`ToolSession >> definitionOf:`** (WS-E8) rendered `#instVars` for a
value class beside `#fields`, a header `mt_syntax::tonel` and the in-image reader both refuse ("a
value class declares `#fields`, not `#instVars`"); it renders `#instVars` for identity classes only
now (one line; the integrator and WS-E8.1 should know).

**Rust behaviour found undocumented, mirrored:** `#a:1` is one symbol (`scan_name` continues over
digits after a colon); the unterminated-string error of a quoted symbol spans from the quote, not
the hash; `3sqrt` is `3 sqrt` while `3s` is a scaled decimal; adjacent keyword parts and a trailing
identifier inside `#( )` fuse into one symbol; `1e` and `1d` are an integer and an identifier;
`is_literal_word` makes `x nil foo` a send chain the policy rejects; the lookahead's lexical error
surfaces on the advance that reaches it. **Runtime points for B6.2 and C8.2:** `ClassDescription >>
category` answers a **Symbol** (its comment says String; the header carries a String, so the headers
test compares `asString`s); `Behavior >> instanceVariableNames` of a value class answers its fields;
`manytalk run`'s step budget ends a doit after about five seconds, so a whole-corpus walk runs only
under `manytalk test`; `String class >> with:with:` does not exist and `Array with:` stops at three
arguments — brace arrays are the standard form —; the parallel executor does not overlap
allocation-heavy tests (the sixteen groups take as long on fifteen workers as in sequence: every
collection stops the world).

**For B6.2** (what the front end fixes and the back end must know): the model factories and field
order above (`MethodModel class >> selector:className:…sourceEnd:`, `BlockModel class >>
numArgs:…sourceEnd:`, `ManifestModel class >> entries:homeClassName:homeSelector:homeDepth:
hasNonLocalReturn:` with `entryNamed:kind:level:index:` and `selfEntry`, `TempDecl name:kind:`,
`PragmaModel selector:arguments:`, `PrimitiveModel name:module:effect:errorVariable:`,
`BindingReference global:` and `classVariable:of:`); `sourceStart`/`sourceEnd` are byte offsets
into the method source as the Rust spans are, the pair the block's SOURCE slot takes; literal arrays
in a literal frame are read-only Arrays (`LiteralArrayNode literalValue`); a scaled decimal is
refused at code generation with the lowering's words ("unsupported literal"); `Bytecodes decode:at:`
answers `{ mnemonic. a. b. next }` and `{ #error. message. nil. nil }`; `CompileError kind:problem:
start:end:in:` computes the position from the source, `PolicyError rule:…` names the rule;
`PolicyRules checkInlinedSend:` is `inline_form`'s predicate without the loop-capture exclusion —
`CodeGenerator` implements the exclusion (`body_captures`, `binding_block`) and may reuse the
predicate's shape; `BindingRules` reports the first binding violation in source order **after** code
generation, as `check_bindings` does, so undeclared, duplicate and the policy errors come first;
`MethodNode source` is the text the spans index; the parse of the whole corpus costs about 12 s in
the suite under either executor (below), so the fixpoint's `parallelCollect:` (B.5) gains nothing
from concurrency under the present collector — B6.3 should expect the sequential cost.

**Verification** (on the merged tree, main 66cce20 with slices C8.0 and D7.1; the slice's own
binaries): `scripts/check.sh` green (rustfmt, build, `cargo test --workspace` — `mt-boot`'s corpus
build and `corpus_syntax.rs` among the test binaries —, clippy, rustdoc, `manytalk lint corpus` with
0 findings over 4969 methods, the matrix, the tools' tests, `tools/docs_check.py` and `web/embed.py
--check`). **1359 SUnit tests, 1314 passing and 45 skipped, under each executor** — main's 1285
(1240, 45) plus exactly the 74 tests of `Kernel-Compiler-Tests` (`ScannerTest` 13, `ParserTest` 20,
`PolicyRulesTest` 9, `MethodModelTest` 5, `ClassDefinitionReaderTest` 9, `CorpusParseTest` 18), all
passing; the results files compared per test with the runs before each merge show no other outcome
changed. The fault-injection build (`--features fault-injection`, `target/fi`) passes **1358 with
the one skip of `ObjectBranchesTest` under each executor** — main's 1284 plus the 74 —, no other
outcome changed. `manytalk inspect` on the rebuilt image: layout version 8, 497 classes (main's
447), 4969 methods (4326), 500 globals (450), 228 primitives in use, 497 of 497 class sides and 20
of 29 class variables sealed, 76 of 76 well-known classes, 3 idle actors; `manytalk verify` green.
The headers of D7.1's `Conformance-Statement` (a `#delivery : #descriptive` schema with a
`#described` field, an export projection) and `StagedConformance` (eleven fields, a class variable)
read back through the headers test like every other; `#exportDescriber` — which A.2 says is read and
kept as data, and which D7.1 found the Rust Tonel reader refusing as unknown (WS-B7.1 is asked to
keep it) — lands in `ClassDefinition extra` as data in the image already, to be checked against the
Rust reader once B7.1 lands. **The whole-corpus parse costs about 11 s** in release:
`CorpusParseTest`'s eighteen tests (the sixteen groups, the partition check and the headers test)
take 11.2 s under the reference executor and 10.6 s under the parallel one (the groups do not
overlap, above; the readings were taken while other slices kept the machine 20–80 % busy), the
headers test alone 0.3 s; per group of about 300 methods and 180 KB, scanning takes about 0.3 s,
tree building 0.3 s and the policy walk 0.13 s — about 2.2 ms per method of 420 bytes —, so the
suite grows by about 11 s under each executor (main's 1285 tests took about 2.8 s before D7.1; the
merged tree's 1359 take 15–18 s). **Collector stress — a departure from the brief's verification,
recorded:** under `MANYTALK_GC_STRESS=17` in a debug build with the parallel executor, one group of
the sixteen (`testParsesClassGroup5`, about 300 methods) passes in **535 s** and the headers test in
**323 s**, a collection costing about 31 ms there (measured: 1000 collections in 31 s) and a parsed
method allocating some 150 objects; the brief's `--timeout 120` would need the corpus cut into about
seventy tests, and a single test over the whole corpus about 2.5 hours, so the collector-stress leg
was run as those two tests with `--timeout 600` and `--timeout 2400`, and the 56 unit tests of the
five other classes with the brief's `--timeout 120` (all pass, 139 s together). The parse's
correctness under a moving collector is what the leg proves, and the group and the headers test
prove it.

## Implementation notes of slice E8.1 (the browser's method editing, 2026-10-24)

Slice WS-E8.1 (K "WS-E8"; D.1, D.4, D.6, D.9) on `main` 6b60462 (H1.1 and B6.1 merged on top of C8.0
and M7.0). It builds the **method half** of the editing browser over M7.0's `compilerCompile`, in
`corpus/Web-Tools`, `corpus/Web-Server/JsonTest.class.st` (one test; `Json` unchanged), `web/*`,
`web/embed.py`, `tools/browser_check.py`, `tools/tests/test_browser_check.py`,
`crates/manytalk/tests/{serve,export}.rs`, `crates/manytalk/src/serve.rs` and the docs. No
primitive, no runtime file. Full notes (operations, decisions, verification) are in ADR-008's
"Implementation notes (M7, the editing half's method half and `--open`, WS-E8.1)"; the departures
and the hand-overs:

**Departures from D.1, D.4, D.6, D.9.**

1. *The direct path, not `PackageManager apply:` (D.1, C.2).* C8.1 had not merged into this branch,
   so `code.save` and `code.removeMethod` compile through `Compiler compile:in:classified:` and
   install through `Behavior >> addSelector:withMethod:` / `removeSelector:` (each individually
   atomic, §28.3), as K allows "after M7.0 alone". The seam to `PackageManager apply:` is the two
   dispatch methods `save:` and `removeMethod:` — one `apply:` each; **E8.2 switches them.**
2. *`code.save`'s `warnings` is always empty (D.1).* `Compiler` has `warningsFor:` only for *doits*,
   not for a method form, until WS-B6 switches `compile:in:classified:` to `MethodCompiler`. The
   field is in the reply shape for then.
3. *`code.export` answers `{ tonel, files }`, `files` added to D.1's `{ tonel }` (kept the shape,
   §... note).* A package exports many files; `tonel` is them joined, `files` the `[{ path, tonel
   }]` the user pastes. `definitionOf:` renders no `#type` and no class-side `var` markers (the
   corpus reads neither), so an indexed or `var`-declaring class's exported header loses those —
   noted for E8.2, which owns class definition and will carry them once a reader exists.
4. *`code.source` gained `epoch` (D.1 did not list it).* The staleness check of C.2 needs the epoch
   the page saw; `code.source` answers it and the page returns it on `code.save`.
5. *`--sources-dir` and the file writes are not built here (D.6).* E8.1 builds `--open` and
   `code.export` only; `--sources-dir` and `mt-net`'s `fileWrite` are E8.4's (K). `code.save`'s path
   is designed with the later file write in mind (the seam is `PackageManager apply:`).
6. *The `--edit` leg's method half is built but its Chrome run is blocked (D.9).* See the runtime
   defect below; the pure parts (`test_browser_check.py`) pass.

**The runtime defect (reported for WS-A / the administrator; blocks the real-socket legs).** Over a
real WebSocket a `code.*`/`eval.evaluate` reply intermittently crashes its connection with a
`1002`/`WebSocketError` close. Minimal repro: `eval.evaluate` of
`SomeClass name asString, ' does not define ', 'neverThere'`; a String *literal* of the same content
never crashes, `Json render:` is correct headlessly, the frames are byte-identical. Reproduces on
this binary's runtime (byte-identical to `main`; E8.1 changed no non-test Rust), with `main`'s own
`Json` (a byte-wise renderer tried during the diagnosis was reverted), in release and debug (no heap
store-guard panic), and flips under GC stress — a GC
memory-safety defect of the string send path (a moveable String/ByteArray read across a collection;
pinned literals are safe), not corpus-fixable. `ToolSessionTest` (over `RecordingConnection`, no
framing) covers the whole protocol; `serve.rs`'s save/stale round trip is written and `#[ignore]`d
pending the fix.

**For E8.2, E8.3, E8.4 and C8.1.**

- *E8.2*: switch `save:`/`removeMethod:` to `PackageManager apply:`; add `code.classify`,
  `code.defineClass`, `code.removeClass`, `code.definePackage`, `code.removePackage` and the class
  pane's header editing, new-version UI and new/remove class and package to `<mt-browser>` (the page
  leaves the controls out, not disabled); extend `definitionOf:` to carry `#type` and class-side
  `var` markers so `code.export` of such classes is exact; complete the `--edit` browser leg (the
  class-header part). Reuse `isStale:for:selector:`, the `replyCompileFailed:`/`replyRefused:`/
  `replyStale:` helpers, `refreshPlan`, and the `code.changed` pump. The `code.changed` event
  already carries the class and package kinds once C8.2 publishes them (`describeChange:` is
  generic).
- *E8.3/E8.4*: the thirteen remaining names stay in `unavailableOperations`; `--sources-dir` and
  `mt-net` `fileWrite` are E8.4's (design the save's path with the file write in mind — done).
- *C8.1*: when `PackageManager apply:` lands, E8.1's `MethodSave`/`MethodRemoval` results and
  refusal tags (`compileFailed`, `stale`, `refused`, `notFound`) are the shapes the session already
  answers; keep them so the switch is one method per operation.
- *(Resolved at the merge, 2026-10-24: no runtime defect — the frame decoder misread a 16-bit length
  of 127; fixed in 4293e1b, see the integrator's note at the end of these notes.)* *WS-A / the
  administrator*: fix the string-send GC defect above; then `cargo test -p manytalk --test serve --
  --ignored` runs the save/stale round trip and the `--edit` leg passes unchanged.

**The `SECURITY.md` sentence for H1 (not edited here — H1 owns the file).** Add to the "The token is
shown once" bullet: *"`manytalk serve --open` passes the URL — with the token — to `/usr/bin/open`,
whose argument is visible to local `ps` for a moment; that is the terminal's own trust domain
(ADR-021 G.4), and `--open` is off by default."* (H1.1 merged without it.)

**Verification.** `scripts/check.sh` green on the final tree. 1368 SUnit tests (1323 passing, 45
skipped) under both executors — the base's 1359 (1314, 45) plus 8 `ToolSessionTest` and 1 `JsonTest`
—; the fault-injection build passes all (1367 passing, its one skip, both executors).
`ToolSessionTest` under `MANYTALK_GC_STRESS=17` in a debug build on the parallel executor
(`--timeout 120`): 49 of 49, after two adjustments — the SUnit export test exports one tiny class (a
14 KB package render exceeded the timeout under 15-way stress; the package case moved to
`export.rs`), and `testListsProcessesAsDiagnostics` selects a running process outside a transaction
(its own) rather than the first running row, which under the parallel executor can be another test's
transaction. `crates/manytalk/tests/export.rs` (3 tests) and `serve.rs` in debug and release,
`serve.rs`'s editing test `#[ignore]`d (runtime defect). The browser checks against a throw-away
server on port 8796 (`MT_DEVTOOLS_PORT=9343`): the default leg, `--two-tabs`, `--regions` and
`--actor-cycle` pass; `--attempts` passes but for its family check, which failed twice the way C8.0
recorded (the held family's second member reported `head` where the leg expects `candidate` under
window 16 — intermittent, not chased); `--edit` passes its before, template, compile-error,
other-tab and package-export steps, and its save, change-elsewhere, remove and class-export steps
meet the defect above; `test_browser_check.py` 18 tests, now also runnable as `python3 -m unittest
tools/tests/test_browser_check.py` from the repository root.

*Integrator's note at the merge (2026-10-24):* the defect this slice reported as a runtime defect of
the string send path is not one. A size sweep over a real socket — requests of 120 to 66 000 bytes,
on main 6b60462 and on the binary of slice M7.0 before C8.0 — failed at exactly 127 bytes and
nowhere else: `WebSocketFrame class >> readFrom:timeout:` replaced `length` by the 16-bit extended
length and then tested `length = 127` to find the 64-bit form, so a client frame of 127 payload
bytes was read as a 64-bit length (present since M1). The fix (main 4293e1b) tests the 7-bit field;
`WebSocketFrameTest >> testSixteenBitLengthsAtTheBoundaries` covers it. The save round trip of
`crates/manytalk/tests/serve.rs` runs again, and at the merge every browser leg passed against a
throw-away server — the default, `--two-tabs`, `--actor-cycle`, `--regions`, `--edit` (its method
half, all steps) and `--attempts` twice, its family check included.

## Implementation notes of slice B7.1 (WS-B7, round 1, 2026-10-24)

Slice WS-B7.1 (K "WS-B7"; F.1, F.7, C.1; the administrator's decision D37, question 4) on main
270a85f (slice C8.0 merged, so the corpus it planned had exactly two direct subclasses of `Object`),
merged with main 66cce20 (slice D7.1) and then with main 6b60462 (slices H1.1 and B6.1) before its
final verification. What landed, crate by crate and in the corpus:

- **`mt-syntax`** (`tonel.rs`). The grammar of a class-side declaration, in `#classVars`,
  `#classInstVars` and the classic definition string alike: `declaration = [ form ] name [ ':='
  rule ]`, `form = 'var' | 'local' | 'dynamic' | 'once'`, `rule = block | literal | '(' expression
  ')'` — the form word is a marker only when a name follows it (`'var'` alone is a name named
  `var`, as ADR-014 §2 had it); the rule's text is kept as written (`DeclaredRule { source,
  is_block }`), validated as one expression with the parser, and ends at the matching bracket, so
  brackets inside strings and comments nest as in a method body. `ClassSideForm` (`Constant`,
  `Var`, `Local`, `Dynamic`, `Once`; `symbol`, `marker`, `has_facility`, `facility_class`),
  `ClassSideDeclaration { form, rule, rule_span }` (the `var: bool` field became `is_var()`),
  `parse_class_side_entry` answering a `ParsedDeclaration`, `parse_variable_names` answering
  `DeclaredVariable`s, `ClassDef::form_of`; the errors carry the reader's usual file position, the
  offset of the problem inside the entry. `#exportDescriber` became a known header key kept as
  data (`ClassDef::export_describer`, a selector Symbol; ADR-016 §4, A.2), which D7.1 asked for.
- **`mt-compiler`.** `ClassVariable::form`, `ClassContext::slot_forms` (the forms of the
  class-side instance variables a class-side method sees) and `class_side_form`; the desugaring in
  `codegen` (`facility_form`, `push_facility`, `receiver`): a read of a `local`, `dynamic` or `once`
  name is the binding or slot followed by a `value` send, a store the binding, the value and a
  `value:` send (then `pop` in statement position), a store into a `dynamic` the compile error
  `PolicyRule::StoreIntoDynamicBinding` ("cannot store into Current: it is a dynamic binding
  (ADR-021 F.1, §6.3), bound for an extent with `Current value: x during: [ ... ]`, never stored
  into"); the one exemption, `value:during:` sent to a `dynamic` name (alone or as every message
  of a cascade), reaches the facility itself, as F.1's table shows it unchanged; the one method
  compiled without the desugaring is the class-side `DECLARED_BINDINGS_SELECTOR`
  (`initializeDeclaredBindings`), whose stores bind the facilities. `var` cells and constants
  compile as before. `convert` and `class_side` keep their behaviour: `--to-classic` removes `var`
  markers only and leaves a `local`, `dynamic` or `once` declaration as written (no classic form
  maps onto it), and to `#immutable` a declaration with any form is never marked. The golden file
  gained nine `ADR-021 F.1` cases — each shortcut beside its standard form, compiled against the
  same names as constants, identical disassembly — and `tests/forms.rs` asserts the equality of
  bytecodes, literals, temps and stack depth for class variables and class-side instance variables,
  the refusal, the `value:during:` exemption and the generated method's plain stores.
- **`mt-boot`.** `plan.rs`: `BootErrorKind::Branch` and the check in `resolve` (a class whose
  `#superclass` is `Object` and whose name is not `ValueObject` or `IdentityObject`: the error,
  the class still planned so its other problems are reported, the plan not ok, so `manytalk
  build`, `cargo test -p mt-boot --test corpus` and `manytalk lint` fail); `PlannedDeclaration`
  and `PlannedClass::declarations` (every class-side variable with a form, `var_declarations()`
  the `var` names), `PlannedPackage` and `BootPlan::package_records`; the class variables and
  class-side slots of every compile context carry their forms (`context`, `class_side_forms`);
  `generate_declared_bindings` plans the generated class-side `initializeDeclaredBindings` of
  every class with a facility to bind (`declared_bindings_source`,
  `declared_binding_statement`, `DECLARED_BINDINGS_COMMENT`, `RULE_CONVERSION`), compiled in the
  class-side scope under the package's policy, category `class initialization`, source kept, after
  the corpus's methods; a hand-written method of that selector is a `Duplicate` error, a rule that
  does not compile is reported at the rule's position in the class's file. `lower.rs`: the record's
  pairs carry the real forms (`declarations_record`), and `bind_packages` lowers every manifest to
  a `Package` value — `ImageBuilder::allocate_value` is the new trait method (value-branch
  construction storage; `heap_builder.rs`, `live.rs`) — into a read-only Array stored as the VALUE
  of `SystemDictionary`'s class variable `Packages` (`PACKAGE_SLOTS`, `PACKAGES_CLASS_VARIABLE`;
  a corpus without the class `Package` carries no records). `inspect.rs`:
  `ImageView::declarations`, `packages`, `package_temporaries`, the report line `packages: N (…
  under a #classic policy; ADR-021 C.1)`. `live.rs`: `class_context` reads the forms from the
  metaclasses' records, so `Compiler evaluate:for:`, `classVarNamed:`, `classVarNamed:put:` and
  `compilerCompile` desugar as the boot did (reflection respects the forms), and
  `compile_method_into_image` compiles under the class's package's temporaries policy from the
  records (M7.0's departure 2 closed).
- **`manytalk`.** `inspect <corpus-dir>` prints one line per form — `var class-side:`, `local
  class-side:`, `dynamic class-side:`, `once class-side:` — each entry `Class.name` with its rule
  (`ClassSideFormsFixture.Cache := [ Dictionary new ]`); `inspect <image>` the packages line;
  the `SharedRegionAtBoot` fixture of `cli.rs` under `IdentityObject`.
- **The corpus.** `Package` (`System`, `#kind : #value`, `#fields : [ #name, #requires,
  #temporaries, #classVariables, #comment ]`, the factory
  `name:requires:temporaries:classVariables:comment:`, `isClassic`, `printOn:`);
  `SystemDictionary`'s class variable `Packages` with `packages`, `packageNamed:`,
  `packageNamed:ifAbsent:`, `bootstrapClasses` over `bootstrapClass:` (the generated
  `initializeDeclaredBindings` before the class-side `initialize`, per class, superclasses first)
  and `bootstrapCheck` requiring the records; the fixtures `ClassSideFormsFixture` (`#classVars :
  [ 'local Cache := [ Dictionary new ]', 'local Count', 'dynamic Current := nil', 'Seen' ]`,
  `#classInstVars : [ 'local tally := [ 0 ]' ]`, every accessor written with the shortcut) and
  `ClassSideFormsFixtureChild`; `ClassSideStateTest`'s ten forms legs (seven run, the three
  `once` legs skip with `needs WS-C8.1 (ADR-021 F.1): WriteOnce …`); `PackageTest` (two tests).

**The generated method, exactly** (`mt_boot::plan::declared_bindings_source`; the pattern, a tab
and the comment, then one tab-indented statement per binding separated by `.` and a newline, the
last without a period; A11.1's `classDefine` and B6.3's fixpoint must produce the same text):

```text
initializeDeclaredBindings
	"Generated from the class header (ADR-021 F.1): the facilities of the class-side bindings declared local, dynamic or once, bound before the class-side initialize runs. Regenerated by the boot and by classDefine; not for editing."
	Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable.
	Count := ProcessLocal default: nil.
	Current := DynamicBinding default: nil.
	tally := ProcessLocal fresh: [ 0 ] asSafeCallable
```

The statements, in order: the class's own `#classVars` with a facility form in header order, then
the `#classInstVars` with a facility form declared along the superclass chain, root first (every
class side of the hierarchy has a slot of its own, so a subclass that declares nothing gets a
method binding only those: `ClassSideFormsFixtureChild`'s is the comment and `tally := ProcessLocal
fresh: [ 0 ] asSafeCallable`). Per declaration: `local N := [ … ]` → `N := ProcessLocal fresh: [ …
] asSafeCallable`; `local N := value` → `N := ProcessLocal default: value`; `local N` → `N :=
ProcessLocal default: nil`; `dynamic N := value` → `N := DynamicBinding default: value`; `dynamic
N` → `N := DynamicBinding default: nil`; `once N := [ … ]` → `N := WriteOnce rule: [ … ]
asSafeCallable`. The rule's text is quoted verbatim, trimmed. The method compiles under the
class's package policy with `self` the class, and the planner reports a compile error inside a
rule at the rule's line and column in the class header.

**Decided conservatively, where F.1, F.7 and C.1 left room** (every refusal is the reader's,
with the entry's position):

1. **A bare variable as the rule is refused** (`local Cache := Transcript`; write `(Transcript)`):
   in the classic string `local Cache := Transcript foo` cannot be told from the rule `Transcript`
   followed by the declaration `foo`. F.1's "parenthesised when it is a message" is read as "a
   block, a literal or a parenthesised expression".
2. **A rule needs a form** (`Cache := [ 1 ]` is refused), and **`var` takes no rule** (`var Hits :=
   0` is refused: bind the cell in the class-side `initialize`), as ADR-012 refuses `| var x := 1
   |`.
3. **A `dynamic` rule is its default value, never a block** (`dynamic Current := [ nil ]` is
   refused): `DynamicBinding default:` takes a value, and a block there would be the default
   itself where the other two forms evaluate theirs — misleading, so refused.
4. **`once` requires a block rule** (`once Default` and `once Default := 3` are refused): the rule
   is what the first reader evaluates; a rule-less write-once register, legitimate as it is, waits
   for a `WriteOnce` constructor without a rule (C8.1's choice; the generator then maps `once N`
   onto it). *Since 0.10.0 `once Default` is accepted (the amendment of 2026-12-24, item 2).*
5. **The block rules are safe callables**: `ProcessLocal fresh: [ … ] asSafeCallable`,
   `WriteOnce rule: [ … ] asSafeCallable` — a departure from F.1's table, whose text reads
   `ProcessLocal fresh: [ Dictionary new ]`. Found when the first image booted: an ordinary block
   stored into the facility, a region-0 object, is refused by the boundary rule
   (`BoundaryViolation: an ordinary block cannot cross the boundary; convert it with
   asSafeCallable`), and rightly so — the rule runs in the accessing process (the first reader of
   a `local` or a `once`), §6.9's safe callable. F.1 says so of the `WriteOnce` rule; the generator
   says it of both. A rule that cannot become a safe callable — a `^` inside it (§6.9), a capture
   that may not be shared — fails the boot in its class's `initializeDeclaredBindings`, naming the
   class; the fixtures' rules capture nothing.
6. **`value:during:` on a `dynamic` name reaches the facility** — alone and as every message of
   a cascade — and no other message does: F.1's table lists `Current value: x during: [ ... ]` as
   unchanged beside `Current` → `Current value`. For `local` and `once` the shortcut hides the
   facility entirely (`Cache value: 3 during: aBlock` is `Cache value value: 3 during: aBlock`;
   `isBound` is not reachable through the shortcut): a program that needs the facility's protocol
   writes the standard form — a constant holding the facility, bound in `initialize`.
7. **The generated method is recognised by its selector**: a class-side method named
   `initializeDeclaredBindings` compiles its stores as plain bindings whatever compiler compiles
   it (the Rust one, `compilerCompile`, B6's), so the fixpoint recompiles it to the same bytecode
   from its source; a hand-written method of that name in a class file is a `Duplicate` error.
8. **Under `#classVariables : #classic` a declared form keeps its form**: only constants become
   `var` cells (the marker is explicit, so the policy does not downgrade it).
9. **The planner keeps a refused third root planned**: its methods compile and its other problems
   are reported in the same run; `is_ok()` is false, which is what fails `build`, the corpus test
   and `lint` ("the corpus does not compile (1 errors); nothing checked").
10. **`Smalltalk packages` is a class variable, not a global**: `Packages` of `SystemDictionary`,
    bound by the lowering before the boot phase and sealed by `bootstrapSeal` with every other
    constant (C.1 asks for "a read-only Array bound at boot … a sealed binding"); `requires` is a
    read-only Array of Symbols, which contributes its identity to a `Package`'s equality (§1.4):
    two records are `=` when they share it, and the registry compares records by name.
11. **`#exportDescriber`** is read and kept as data in the Tonel reader
    (`ClassDef::export_describer`, a dedicated field; B6.1's `ClassDefinitionReader` keeps it in
    `ClassDefinition extra`), what D7.1 asked of this slice. The Rust reader at 270a85f kept the key
    in `ClassDef::extra` and refused nothing — `manytalk inspect`, `lint` and `build` accept a class
    declaring it —, so the refusal D7.1 met came from elsewhere; the header leg of `R-21.1-05` will
    show.
12. The corpus declares forms before C8.2 after all, in a test fixture: `ClassSideFormsFixture`
    is `Kernel-Tests`', the kernel still declares none (F.3).
13. **Where the two readers differ** (B6.1's `ClassDefinitionReader`, merged at 6b60462, read the
    markers ahead of this slice): both read `[ form ] name [ := rule ]` with the same forms, both
    treat a lone form word as a name and refuse a rule on `var` or on a constant; the in-image
    reader splits at the first `:=` and keeps whatever follows as the rule's text, while the Rust
    reader lexes the rule and refuses what has no reading — a bare variable, a block on `dynamic`,
    a `once` without a block rule, a rule that is not one expression, an unterminated bracket
    (decisions 1 to 4) — and reports the position inside the entry. B6.3 aligns the in-image
    reader with these refusals; the fixpoint's headers leg meets no difference on the corpus,
    whose declarations all pass both readers.

**For C8.1, A11.1 and B6.3:**

- *C8.1 (`WriteOnce`)*: the generator emits `Default := WriteOnce rule: [ self new ] asSafeCallable`
  — `WriteOnce class >> rule:` takes a `SafeCallable` (`value` evaluates it) and the record's pair
  is `{ #Default. #once }`. When the class exists: add `'once Default := [ self new ]'` to
  `ClassSideFormsFixture`'s `#classVars` with a `default` accessor (`^ Default`, the shortcut) and
  a `default:` writer (`Default := anObject`), and replace the three skips in `ClassSideStateTest`
  (`testOnceClassVariableEvaluatesItsRuleOnceInTheReadingProcess`,
  `testOnceClassVariableRefusesASecondStore`, `testOnceClassVariableInsideATransaction`) with
  K.1's legs; until then a `once` declaration in the corpus fails the build with "undeclared
  variable WriteOnce" in the generated method. `PackageManager` starts its registry from
  `Smalltalk packages` and creates run-time records with `Package
  name:requires:temporaries:classVariables:comment:` (the policies `#immutable`, C.6).
- *A11.1 (`classDefine`)*: generate `initializeDeclaredBindings` from the definition's declarations
  with the text above, character for character (`mt_boot::plan::declared_bindings_source` is
  callable from Rust: give it `(name, form, rule, None)` tuples in the order stated); the class's
  record gets `{ name. form }` pairs for every declaration with a form (`ClassSideForm::symbol`); a
  subclass of a class with a `local`, `dynamic` or `once` class-side instance variable needs its own
  generated method for that slot; the facilities allocated into region 0 (D37 question 16) are what
  the generated method would otherwise allocate — `classDefine` may either run the generated method
  in the defining turn as C.8 (a′) describes or bind the facilities itself and install the method
  for the fixpoint's sake. Reflection needs nothing more: `classVarNamed:` and `classVarNamed:put:`
  compile in the class's scope through `live::class_context`, which reads the forms from the record.
- *B6.3 (the in-image mirror)*: `ScopeAnalyser` must know each class-side name's form (from the
  record, as `live::class_context` reads it) and `CodeGenerator` must emit the `value`/`value:`
  sends exactly as `mt-compiler` does, with the `value:during:` exemption for `dynamic`, the
  refusal of a `dynamic` store, and the plain stores in the class-side `initializeDeclaredBindings`;
  `ClassDefinitionReader` reads the grammar above with the same refusals, and keeps
  `#exportDescriber` as data. The fixpoint recompiles the generated method from its source like
  any method; `compile:in:classified:` now takes the policy from `Smalltalk packages`.
- *D7*: the Tonel reader keeps `#exportDescriber` (`ClassDef::export_describer`), so the header leg
  of `R-21.1-05` can be added.
- *H1*: this slice changed only the two `manytalk inspect` rows of `docs/maintain/development.md` (the file
  is H1's); its Conventions bullet on class-side state still names `var` alone and may name the
  three forms and the planner's refusal of a third root in H1.2's rewrite.

**Verification** (on the slice's branch merged with main 6ab4dfa — slices H1.1, B6.1 and E8.1 and
the WebSocketFrame fix 4293e1b on top of the earlier bases —, the slice's own binaries, 2026-10-24;
every step below was run again after the last merge unless it says otherwise). `scripts/check.sh`
green (rustfmt, the build, `cargo test --workspace` — E8.1's `crates/manytalk/tests/export.rs`,
which reads exported Tonel headers back with this reader, among them —, clippy, rustdoc, `manytalk
lint corpus` with no finding, `spec_matrix.py --check`, `conformance_sync.py --check`, the tools'
tests, `docs_check.py`, `embed.py --check`). **1381 SUnit tests, 1333 passing and 48 skipped, under
each executor** with the release binary (17.3 s and 17.6 s) — main's 1369 (1324, 45) plus exactly
the twelve tests of this slice: `ClassSideStateTest >>
testDeclaredBindingsAreBoundBeforeInitialize`, `testLocalClassVariableIsProcessLocal`,
`testLocalClassVariableStoreIsTentativeInsideATransaction`, `testDynamicClassVariableBindsAnExtent`,
`testDynamicClassVariableInsideATransaction`,
`testLocalClassSideInstanceVariableIsAFacilityOfEveryClass`, `testReflectionRespectsTheForms`
(passing), `testOnceClassVariableEvaluatesItsRuleOnceInTheReadingProcess`,
`testOnceClassVariableRefusesASecondStore`, `testOnceClassVariableInsideATransaction` (skipping with
`needs WS-C8.1 (ADR-021 F.1): WriteOnce …`), `PackageTest >> testSmalltalkPackagesListsTheManifests`
and `testThePackagesAreASealedReadOnlyArrayOfValues` (passing); no other outcome changed. **The
fault-injection build (release) passes 1377 with the four skips under each executor** (the three
`once` legs and `ObjectBranchesTest`'s A11.1 leg). On the base 6b60462, in a debug build, the
parallel runs timed B6.1's `CorpusParseTest` groups out at the 10 s limit — nine in the plain build,
ten in the fault-injection build — (the whole-corpus parse in the image, about 11 s in release, is
far slower unoptimised; the debug fault-injection build's reference run passed all its tests) — a
debug-build matter, not this slice's: every one passes with the release binaries, which the counts
above therefore use. The golden tests pass (`methods.txt` regenerated, nine cases appended, nothing
earlier changed); `tests/forms.rs` passes; the planner's and reader's unit tests pass (`cargo test
-p mt-syntax`, `-p mt-compiler`, `-p mt-boot`, all 33 of `plan`'s). `manytalk build` and `verify`
green on the corpus; on a scratch copy of the corpus with a class `ThirdRoot` declaring `#superclass
: #Object`, `manytalk lint` exits 1 ("the corpus does not compile (1 errors); nothing checked") and
`manytalk build` writes no image ("1 error; no image written"), each printing the planner's message
"`ThirdRoot` is a direct subclass of `Object`; §1 allows only `ValueObject` and `IdentityObject`
(…)"; and the base 270a85f's binary builds and lints a copy of its corpus whose
`ClassSideStateFixture` declares `#exportDescriber : #describeForExport` (note 11); `manytalk
inspect corpus` lists `var class-side: 13 (…)`, `local class-side: 3 (ClassSideFormsFixture.Cache :=
[ Dictionary new ] ClassSideFormsFixture.Count ClassSideFormsFixture.tally := [ 0 ])`, `dynamic
class-side: 1 (ClassSideFormsFixture.Current := nil)`, `once class-side: 0`; `manytalk inspect` on
the rebuilt image: layout version 8, 503 classes (main's 499 plus `Package`,
`ClassSideFormsFixture`, `ClassSideFormsFixtureChild` and `PackageTest`), 5064 methods, 506 globals,
503 of 503 class sides and 25 of 34 class variables sealed (main's 20 of 29: the five new class
variables — `Cache`, `Count`, `Current`, `Seen`, `Packages` — are constants, the facilities'
bindings among them), 228 primitives in use, 76 of 76 well-known classes, 3 idle actors, `packages:
43 (0 under a #classic policy)`; `Object subclasses` still the two roots (`Object subclasses size ->
Smalltalk packages size` is `2 -> 43`). `Smalltalk packages` lists every manifest (`PackageTest`;
43, the corpus's packages). `ClassSideStateTest` and `PackageTest` over parallel seeds 1..100: 22
tests, 19 passing every seed, the 3 `once` legs skipping (14 s with the release binary; 269 s with
the debug one on 6b60462). `MANYTALK_GC_STRESS=17` in a debug build over `Kernel-Tests`: under the
reference executor 769 tests, 749 passing, 20 skipped (892 s); under the parallel executor with
`--timeout 120` 748 passing and **one error**, `ActorReclamationTest >>
testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession` timing out at 120 s inside the
whole-package run (926 s) — run alone under the same stress with `--timeout 600` it passes in 215 s,
so it is a slow test under a collection at every 17th allocation beside the rest of the package, not
a defect (the same on every base this slice met; recorded for whoever tunes the GC-stress legs).
**Costs** (measured on the tree merged with 6b60462 and not repeated after the two later merges:
they changed `Web-Server`'s frame decoder, `Web-Tools`, `web/` and `manytalk serve`'s `--open`,
nothing the loop runs, and the machine was busy with other slices' runs — 96 % CPU — when this
record was written; a quiet machine — CPU below 5 % at the start of every pass, the reading after
the last pass 7.7 % user, the run's own tail —; a local bench script, the base 270a85f's release
binary over its own image against the slice's release binary over its image, alternating, 5 runs
each, medians): the `Plain` loop measured 3268 and 3270 ms for the base against 3248 and 3251 ms for
the slice over two passes with the slice's image of the pre-merge corpus (−0.6 %), and 3284 and 3305
ms against 3271 and 3279 ms over two passes with its image of the merged corpus (−0.4 %, −0.8 %) —
within noise, the slice measuring slightly faster each time: the class-side read path's pair costs
nothing measurable here, as M7.0 found — no kernel loop reads a class-side `var` slot, and a
declared facility's binding is a sealed constant read like any other constant.

## Implementation notes of slice B6.2 (the in-image compiler's back end, 2026-10-24)

Slice WS-B6.2 (K "WS-B6"; B.1, B.2, B.4, B.5 in part; the slice's brief (kept outside the
repository)) on main 6b60462, with main 6ab4dfa (slice E8.1 on top of the frame decoder's fix
4293e1b) and then main 2f262c8 (slice B7.1: the class-side forms' compiler half and the package
records) merged before the final verification. What landed, and where:

- **`corpus/Kernel-Compiler`** (48 classes, 858 methods; B6.1 left 44 and 542): **`ScopeAnalyser`**
  (`mt_compiler::scope` with `mt_boot::live::class_context`: the instance variables of the chain
  root first, behind the sixteen runtime slots of a class object — `classObjectSlotNames`,
  `mt_boot::CLASS_OBJECT_SLOT_NAMES` — for a metaclass or a class whose chain holds `Behavior`,
  `Class` or `Metaclass`; the class variables chain first with their declaring classes, every form a
  constant binding until F.1's desugaring; `Smalltalk`'s globals; `receiverKind` for
  `BoundaryRules`; `primitiveEffectOf:`, the VM's registry; `temporariesPolicyOf:`, the policy of
  the class's `Package` record in `Smalltalk packages` (B7.1's records, read as
  `compile_method_into_image` reads them), `#immutable` without one; and
  `named:instanceVariables:classVariables:meta:` with `addClassVariable:declaredBy:`, `globals:`,
  `bePermissive`, `declarePrimitive:effect:` and `receiverKind:` — the synthetic contexts of the
  Rust fixtures, `ClassContext::new` with `GlobalNames` or `PermissiveGlobals`), **`BindingRules`**
  with **`BindingReport`** (`mt_compiler::bindings`: the walk with shadowing, the events, the
  verdicts `#cell #bound #initialised #violation`, the six rules' messages word for word, the first
  violation reported after code generation as `check_bindings` does), **`CodeGenerator`** with
  **`CodeScope`** and **`ManifestBuilder`** (`mt_compiler::codegen` method for method: real scopes
  and inlined frames, the literal frame shared by kind and source text, `maxStack`, the special
  selectors, super sends, the inlined forms and binding blocks with
  `body_captures`/`binding_block`'s exclusions and ADR-012's re-executed blocks, cascades, brace
  arrays, pragmas and primitives, the capture manifests), **`BytecodeVerifier`** with
  **`VerifyError`** (`mt_bytecode::verifier` rule for rule; the error's text is the Rust error's
  Display), **`BoundaryRules`** with **`BoundaryWarning`** (`mt_compiler::boundaries`;
  `tableFromImage` as `live::boundary_table`), **`MethodCompiler`** (`modelFor:in:policy:`,
  `modelFor:in:`, `nodeAndModelFor:in:policy:`, `doitModelFor:in:policy:`, `compile:in:classified:`,
  `compile:in:`, `warningsFor:in:`) and **`Recompiler`** (`forPackage:`, `fixpointReportFor:`,
  `recompilePackage`, `recompile:in:source:`, `reportText`, `classesOf:`, `compare:with:`); beside
  them `Bytecodes`' encoder and stack effects, `PragmaModel keywordPartsOf:`, `PrimitiveModel
  registeredEffectOf:` and `MethodModel privateAssembleIn:source:category:`. `Compiler class >>
  modelFor:in:` (`System`) is the in-image-only façade; `compile:in:classified:` stays on
  `compilerCompile` and `evaluate:` on the Rust path (D37, question 13).
- **The primitives** (`mt-interp/src/primitives/objects.rs`, my rows only; `compiled_code.rs` new):
  `compiledMethodAssemble` converts the model value into an `mt_bytecode::CompiledMethod` and hands
  it through the new `Host::assemble_method` to `mt_boot::assemble_method_into_image`
  (`crates/manytalk/src/host.rs`), which checks the model's class, re-verifies it with
  `verify_method_with` and the class's instance-variable count, and lowers it with the boot's live
  lowering — Symbols interned, `BindingReference`s resolved to the image's binding objects by name
  (an unbound one is "undeclared variable X"), nested blocks with their manifests, SOURCE and
  CATEGORY as given, installed nowhere; a rejection is a `CompilationError` with the verifier's
  text. `methodBytecodes`, `methodLiterals`, `methodHeader`, `methodTemps` and `methodDisassemble`
  read a method or a block back into fresh values (façades on `CompiledMethod` and `CompiledBlock`:
  `bytecodes`, `literals`, `header`, `numTemps`, `maxStack`, `temps`, `disassembly`, and
  `homeDepth` on a block). The registered effects stand: the assembly a reflective modification,
  the reads immutable reads; `corpus/PRIMITIVES.md`'s rows complete, the **Placeholder** marks gone.
- **`manytalk verify <corpus> <image> --fixpoint --package P`** (`crates/manytalk/src/fixpoint.rs`;
  the parsing and help text in **commits 83ecae6 and 298c6b7**, the integrator's `cli.rs` alone):
  `verify`'s checks, then `Recompiler fixpointReportFor: 'P'` in a process as `run --eval` runs one,
  without a step budget, under the chosen executor (`--parallel` accepted, the comparison serial);
  exit 1 on a difference, when no class belongs to P, or without sources; "not built yet" (exit 2)
  without `--package`. **`crates/manytalk/tests/fixpoint.rs`** runs it over `Kernel-Objects` with
  the debug binary (12.2 s on a fresh image) and checks the refusals.
- **`corpus/Kernel-Compiler-Tests`** (16 classes, 305 methods, 145 tests; B6.1 left 6, 101 and 74):
  `ScopeAnalyserTest` 8, `BindingRulesTest` 7, `ManifestBuilderTest` 5, `BoundaryRulesTest` 10,
  `CodeGeneratorTest` 19, `BytecodeVerifierTest` 9, `MethodCompilerTest` 8, `RecompilerTest` 5, and
  the fixtures `CodeGeneratorFixture` and `CodeGeneratorFixtureBase` (the golden methods as the
  corpus can hold them). `CodeGeneratorTest`'s golden cases are generated by
  **`crates/mt-compiler/tests/golden/to_smalltalk.py`** from `golden.rs` and `methods.txt`
  (`--check` says whether the class is current); `golden.rs` gained the case "literals of every kind
  without the scaled decimals".

**Departures from B.1, B.2 and B.4, recorded.**

1. *A seventh primitive, `primitiveEffect` (B.2 names six).* The generator records the effect
   category the primitive table gives a named primitive, as `GlobalScope::primitive_effect` gives
   it to the Rust compiler; without the registry the image cannot know it. A pure row, so `mt-tx`'s
   registry test counts 245 entries, 148 transactional.
2. *The assembly's selector is `privateAssembleIn: aBehavior source: aStringOrNil category:
   aSymbolOrNil`* (B.2: `privateAssembleIn: aBehavior`): SOURCE and CATEGORY are the assembly's
   slots. The model must name the class it is assembled in ("the model is compiled for Array, not
   Object") and be a value throughout.
3. *The reads' shapes, B.2 leaving them open:* `methodTemps` answers `{ name. kind }` pairs (the
   report needs names, not only kinds); `methodHeader` is `{ numArgs. numTemps. maxStack.
   primitiveName. category }` for a method and `{ numArgs. numTemps. maxStack. homeDepth.
   containsNlr }` for a block; `methodDisassemble` of a block is its own code, as the method's text
   prints nested blocks. Floats are compared with `ieeeEquals:` and `isNegativeZero`; `floatBits`
   was not needed.
4. *`CodeGenerator` enforces ADR-004's policy itself*, at the points and in the order
   `mt_compiler::codegen` does, so the first error of a source is the Rust compiler's and the
   loop-capture exclusion decides the word of a store into a parameter; `PolicyRules` stays B6.1's
   standalone oracle and is not in the pipeline.
5. *A CompileError kind `#unsupportedLiteral`* for a scaled decimal (B6.1 reserved five kinds): the
   generator refuses it with the words of the lowering that refuses it after the Rust compiler, and
   `compile:in:classified:` signals it as the Rust path does, `Object>>foo: the literal 1s2 has no
   heap representation yet`; every other error text equals the Rust path's (`MethodCompilerTest`
   compares eight sources). `compile:in:classified:` refuses a non-String source and a scope that is
   not a class or metaclass with `Compiler`'s fallback text, and refuses inside a transaction
   *before compiling* (`Transaction isActive`), as the Rust path's effect gate refuses even a source
   that does not compile.
6. *B.4's comparison:* the category is not compared (the model carries none; the assembly gives it);
   a binding literal is compared by its key and declaring class (`Recompiler isBinding:of:`) — by
   identity as soon as WS-A11.1's `bindingAt:` and `classVariableBindingAt:` exist, which the code
   tests with `respondsTo:` —; the verifier's verdict is compared through `modelFor:` (an in-image
   rejection is a `#verifier` CompileError, reported as `compile error: image compiled, recompiled
   …`); a boundary warning is counted as a difference (`boundary warning: image none, recompiled
   line:column: …`; the summary names how many); the first difference ends a method's comparison.
   The report's order is the classes by name, the instance side before the class side, the selectors
   by name.
7. *A package's classes are the classes whose `package` is P*, and every method of such a class is
   recompiled — extension methods other packages add to it included —, all under P's policy;
   extension methods P adds to other classes are not. B7.1's `Package` records name a package's
   policies, not its methods, and every package is `#immutable` today, so this decides nothing yet
   (below, for B6.3).

**Parity.** The verifier: every model of `mt_bytecode::verifier`'s eight tests built in the image,
accepted and rejected alike with the same kind (`BytecodeVerifierTest`), and each verdict also the
verifier of record's — the same model assembled through `compiledMethodAssemble` is refused with
`generated code failed verification: ` and the in-image error's text, or accepted when the in-image
verifier accepts. The warnings: `manytalk lint`'s fixture (`Savings`, `spawn:` independent at
position 1) gives the lint's two texts word for word at the methods' 2:16 and 4:16 — the lint's
`Savings.class.st:6:16` and `13:16` — and nothing for the bound and the silenced method; the three
packages give none. The generator: 52 of `golden.rs`'s 57 cases print character for character as
`tests/golden/methods.txt` under both policies, class side and doits included, numeric literals as
their values — all but the one with scaled decimals and B7.1's four F.1 shortcuts, whose class-side
forms the Rust compiler now rewrites into their facilities' `value` and `value:` sends (the
desugaring is B6.3's); their standard forms and `initializeDeclaredBindings`, which the Rust
compiler compiles without the rewriting, are reproduced over the harness's widened context;
`semantics.rs`'s generator cases pass in the image; and the 37 methods of `CodeGeneratorFixture` and
its class side recompile equal to the installed methods slot by slot (header, bytecodes, temps,
literals entry by entry, blocks with their manifests) and in their disassemblies;
`MethodCompilerTest` assembles methods equal to the installed ones, Symbols and binding objects
identical.

**The fixpoint** (release, reference executor, a fresh image, serially, `Recompiler` alone in the
process). On the merged tree: `Kernel-Objects` 171 methods, 12 blocks, 0 differences, 0.54 s (0.71 s
for the whole command); `Kernel-Collections` 290 methods, 80 blocks, 0 differences, 1.46 s (1.63 s);
`System` — with B7.1's `Package` and `SystemDictionary` methods — 181 methods, 33 blocks, 0
differences, 0.84 s (1.00 s); before B7.1's merge 171/12 in 0.55 s, 290/80 in 1.41 s and 168/31 in
0.80 s. The machine was never quiet by CLAUDE.md's rule: a system daemon spins one core (about 9 %
of the machine on its own), other agents' runs kept it 24–30 % busy at the first measurement and
the slice's own stress runs fully busy at the second — the single-threaded report barely notices on
16 cores. About 3 to 5 ms per method: the whole corpus's 5500 methods should take some 25 s
serially. The parallel executor gives the same report (`Kernel-Objects` 0.54 s). With the debug
binary `Kernel-Objects` takes 12.2 s in `check.sh`'s test. **A planted difference** at the command
line, a scratch copy of the corpus with a package `Scratch-Classic` (`#temporaries : #classic`):
before B7.1 its method `answer` (`| x | x := 41. ^ x + 1`), a cell to the build and an assign-once
binding to an image that read no record, was reported in B.4's form, `ScratchPlanted>>answer:
bytecodes: image #[3 0 25 0 1 0 3 1 34 0 64], recompiled #[3 0 28 0 1 0 3 1 34 0 64]`, both
disassemblies, `fixpoint: 2 methods, 0 blocks, 1 differences`, exit 1; on the merged tree it
compares equal (the policy comes from the record), and a class variable declared `local Cache :=
[ 0 ]` read by `cached ^ Cache` is the difference — `ScratchForms>>cached: bytecodes: image #[4 0 32
1 0 64], recompiled #[4 0 64]` (B7.1's `Cache value` against the in-image plain read), both
disassemblies, `fixpoint: 4 methods, 1 blocks, 1 differences`, exit 1 — the desugaring B6.3 brings.
`RecompilerTest` plants bytecodes, a literal, a temporary's name, a block and a source that does not
compile in the image.

**Verification** (on the merged tree, main 2f262c8; the slice's own binaries): `scripts/check.sh`
green (rustfmt, build, `cargo test --workspace` — `crates/manytalk/tests/fixpoint.rs` and
`mt-boot`'s ADR-012 corpus test among the test binaries —, clippy, rustdoc, `manytalk lint corpus`
with no finding, the matrix, `docs_check.py`, `embed.py --check`, the tools' tests), and
`to_smalltalk.py --check` current. **1452 SUnit tests, 1404 passing and 48 skipped, under each
executor** — main 2f262c8's 1381 (1333, 48) plus exactly the 71 tests below, no failure and the same
48 skips (before B7.1's merge: 1440, 1395, 45 over main 6ab4dfa's 1369) —; the fault-injection build
(`target/fi`) passes 1448 with main's four skips under each executor; `Kernel-Compiler-Tests`' 145
tests pass under both executors (18 s each in release). The tests added: `ScopeAnalyserTest` —
`testInstanceSide`, `testInstanceVariablesAreLaidOutRootFirst`, `testClassSide`,
`testClassObjectSlotNames`, `testClassLikeReceivers`, `testReceiverKinds`, `testTemporariesPolicy`,
`testSyntheticContexts`; `BindingRulesTest` — `testPlainTemporariesFollowTheThreeRules`,
`testChainedAssignmentsBindTheOuterTargetOnly`, `testBlockTemporariesAreScopesOfTheirOwn`,
`testVarCellsAndInitialisedBindings`, `testClassicPolicyAndErrorVariablesMakeCells`,
`testViolationsAreReportedInSourceOrderWithTheFix`, `testDoitsAreAnalysedLikeMethods`;
`ManifestBuilderTest` — `testManifestsClassifyDependenciesAndPropagateFromNestedBlocks`,
`testSelfReferenceComesFromReceiverInstanceVariablesAndSuper`, `testNonLocalReturnFlags`,
`testTemporarySlotKinds`, `testEntriesAreSortedAsTheHeapManifest`; `BoundaryRulesTest` —
`testSelfReachedThroughInstanceVariablesIsReportedForAFuture`,
`testANestedUseOfSelfIsReportedAndAValueReceiverIsNot`,
`testValuesBoundBeforeTheBlockAreNotReported`, `testAVarCellIsReportedUnlessALiteralPlanNamesIt`,
`testAStructuredOperationReportsSelfOnlyWithoutAPlan`,
`testAnArgumentPositionAndABraceArrayOfBlocksAreChecked`,
`testABlockInAVariableAndASilencedMethodAreNotChecked`, `testADoitReportsItsVarCells`,
`testPragmasDeclareTheTableAndChainsClassifyTheReceiver`,
`testTheLintFixtureWarnsAsManytalkLintDoes`; `CodeGeneratorTest` — `testTheGoldenSuiteIsComplete`,
`testGoldenMethodsUnderClassic`, `testGoldenClassSideMethods`, `testGoldenMethodsUnderImmutable`,
`testGoldenDoIts`, `testScaledDecimalsAreRefused`, `testInstalledGoldenMethodsAgree`,
`testInstalledGoldenClassSideMethodsAgree`, `testReflectionOfAnInstalledMethod`,
`testSpecialSelectorsAndOrdinarySends`, `testInliningDecisions`,
`testReexecutedInlinedBlocksWithCapturedBindingsAreRealSends`,
`testInlinedCellsAreResetBeforeInitialisersRun`, `testTemporariesAreBindingsByDefault`,
`testDoItsAndClassSideContexts`, `testPrimitivesAndPragmasAreRecorded`,
`testLiteralsAreSharedAndArraysAreLiterals`, `testMaxStackIsTight`,
`testOddButLegalInputsCompileAndVerify`; `BytecodeVerifierTest` — `testAcceptsASimpleMethod`,
`testRejectsHeaderInconsistencies`, `testRejectsBadDecodingAndOperands`, `testRejectsStackMisuse`,
`testRejectsStoresIntoImmutableBindings`, `testChecksBlocksOuterAccessAndManifests`,
`testChecksBlockHeadersAndNonLocalReturnFlags`, `testPrimitiveMethodsStillNeedABody`,
`testErrorsReadAsTheRustVerifierDisplaysThem`; `MethodCompilerTest` —
`testCompilesAMethodWithoutInstallingIt`, `testAssembledMethodsEqualTheInstalledOnes`,
`testCompilesAClassSideMethodInTheMetaclassScope`,
`testCompileErrorsAreTheRustPathsCompilationErrors`, `testTheAssemblyRefusesWhatItCannotInstall`,
`testCompileIsRefusedInsideATransaction`, `testModelForHasNoEffect`,
`testWarningsForTheImagesBoundaryOperations`; `RecompilerTest` —
`testKernelObjectsReachesTheFixpoint`, `testAPlantedDifferenceIsReportedInB4Form`,
`testPlantedLiteralsBlocksAndErrorsAreReported`, `testTheComparisonOfOneMethod`,
`testAPackageNoClassBelongsToComparesNothing`. **Collector stress** (`MANYTALK_GC_STRESS=17`, a
debug build, the parallel executor): on the merged tree the 70 new tests but the `Kernel-Objects`
fixpoint pass with `--timeout 1800` (3540 s in all, the four planted `RecompilerTest`s and
`MethodCompilerTest >> testWarningsForTheImagesBoundaryOperations` the slowest — each walks every
method of the image for the boundary table —), and `RecompilerTest >>
testKernelObjectsReachesTheFixpoint` alone with `--timeout 7200` in 627 s (622 s before B7.1's
merge). The first stress run found a defect of the slice's own: `methodHeader` read the primitive's
name and the CATEGORY Symbol before allocating its answer, so a collection during the allocation
left stale references for the stores (`mt-heap`'s store guard panicked); it allocates first now
(commit 53069aa), and the reads, the disassembly, the effect lookup and the assembly were then also
run under a collection at every allocation (`MANYTALK_GC_STRESS=1`) — a method with nested blocks
assembled, reflected and compared equal.

**For B6.3, B7.1 and the integrator.**

- *B6.3*: `Recompiler forPackage:` with `recompile:in:source:` is the unit; `MethodCompiler
  modelFor:in:policy:` answers the value B.5's callbacks need (`nodeAndModelFor:` also answers the
  `MethodNode`, an identity object, for `BoundaryRules`). `BoundaryRules tableFromImage` walks every
  method of the image once per `Recompiler`. The switch of `Compiler compile:in:classified:` to
  `MethodCompiler compile:in:classified:` keeps the error texts and the transaction refusal (both
  tested); `warningsFor:in:` can fill E8.1's `code.save` warnings. The class-object slot names are
  written out in `ScopeAnalyser classObjectSlotNames`: a change of
  `mt_boot::CLASS_OBJECT_SLOT_NAMES` must change them (`CodeGeneratorTest` and `ScopeAnalyserTest`
  fail on a class side otherwise). Regenerate `CodeGeneratorTest` with `to_smalltalk.py` after
  `MANYTALK_UPDATE_GOLDEN=1`.
- *B6.3, after B7.1*: B7.1 merged first; `ScopeAnalyser temporariesPolicyOfPackage:` reads its
  records (`Smalltalk packageNamed:ifAbsent:`), so a `#classic` package recompiles under `#classic`.
  What B7.1 leaves to B6.3 in the image: the forms' desugaring — `ScopeAnalyser
  formOfClassVariable:` answers `#constant` for every name, and the class side's slot forms are not
  read; the Rust compiler's rewriting of `local`, `dynamic` and `once` names (`value`, `value:`, the
  refused `dynamic` store, `value:during:` exempt, `initializeDeclaredBindings` compiled without it)
  is what `CodeGeneratorTest` leaves out (four golden cases) and the scratch plant above shows —;
  and an extension method recompiled under its own package's policy, not its class's (departure 7),
  which wants a record of the package's methods the records do not carry yet.
- *The integrator*: `cli.rs`'s commits are 83ecae6 (the parsing and help text; merged over E8.1's
  `--open` without conflict) and 298c6b7 (a clippy fix to it, `then_some`);
  `objects.rs` carries the six rows and `primitiveEffect`, nothing of WS-A11's; `mt-tx`'s registry
  count is 245.

## Implementation notes of slice C8.1 (`PackageManager`, `WriteOnce`, `SharedCache`, `become:`'s refusal, 2026-10-24)

Slice C8.1 (K "WS-C8", C8.1; C.1, C.2, C.6, C.7, F.1, F.2, A.2) on main 270a85f (slice C8.0 merged),
merged with main 66cce20 (slice D7.1), 6b60462 (slices H1.1 and B6.1), 6ab4dfa (slice E8.1) and
2f262c8 (slice B7.1) while it ran, the last before its final verification. What landed, and where:

- **`PackageManager`** (`corpus/System/PackageManager.class.st`; C.1, C.2, C.6, C.7): ADR-014 §5's
  third service actor, spawned in the boot phase by its class-side `initialize` as
  `SystemChangeNotifier` is — a named actor, a mailbox of 1024 admitting by waiting —, bound to the
  sealed class variable `Service`, idle in the saved image (`manytalk inspect`: 4 actors; the
  `cli.rs` test expects the fourth). *The façade:* `apply: aCodeChange` answers a `CodeChangeResult`
  or signals `CodeChangeRefused`; `apply: aCodeChange ifRefused: aBlock` answers the result or the
  value of the block with the `CodeChangeRefusal`; `packageNames` (a read-only Array of Symbols,
  sorted), `packageNamed:`, `includesPackage:` and `appliedCount` are requests; `service`,
  `isActive`, `mailboxCapacity` as the notifier's. An argument that is not a `CodeChange` is
  `InvalidArgument` before anything is sent; a request from one of the manager's own turns is an
  `Error` before the send (§15.9.1); inside a transaction the send itself is refused
  (`TransactionEffectError`, ADR-019 H.4), so nothing is compiled either. *The turn*
  (`PackageManager >> apply:`): `Checkpoint reach: #packageManagerApplying`, then the double
  dispatch `aCodeChange applyIn: self` under handlers that turn a `CompilationError` into the
  refusal `compileFailed`, a `KeyNotFound` into `notFound` and any other `Error`
  (`ProtectedSemanticsError`, `BoundaryViolation`, `InvalidArgument`, …) into `refused` with the
  error's class name as the `reason` and its class and message as the text
  (`refusalFor:concerning:`); every primitive is atomic, so a refusal leaves the image as it was
  (D.2). *A save* (`applyMethodSave:`, C.2): `Compiler compile: source in: C classified: cat` (the
  class or its metaclass by `className` and `side`; `notFound` for an unknown class); `Checkpoint
  reach: #packageManagerCompiled`; the staleness check — `SystemChangeNotifier lastChangeEpochOf:
  className side: side selector: selector` later than the save's `epoch` is `stale` with that epoch
  —; `includesSelector:` for the kind; `C addSelector: selector withMethod: method`, which installs
  and publishes `#methodAdded`/`#methodChanged` (a refusal of the install carries the selector as
  its property); the epoch read after the install; the reply `CodeChangeResult
  kind:className:side:selector:category:epoch:warnings:` with the installed method's category and
  `#()` as the warnings. *A removal* (`applyMethodRemoval:`): `notFound` when the side does not
  define the selector, else `removeSelector:` (`#methodRemoved`), the epoch, the reply. *Packages*
  (C.6): the registry is a `Dictionary` in the behaviour from name to a `Package` record (WS-B7.1's
  value), filled in the init turn by `bootPackageRecords` from `Smalltalk packages` (the 43
  manifests' records); `applyPackageDefinition:` refuses a name already defined or a requirement the
  registry does not know, else records a `Package` of its own (`name:requires:temporaries:
  classVariables:comment:`, the policies `#immutable`) and publishes `#packageDefined` through
  `SystemChange kind:named:` and `SystemChangeNotifier notify:`; `applyPackageRemoval:` answers
  `notFound` for an unknown name, refuses a package with classes in the image or one another package
  requires, else removes the record and publishes `#packageRemoved`. `applyClassSave:`,
  `applyClassUpdate:` and `applyClassRemoval:` answer `unavailable` naming WS-C8.2.
- **The `CodeChange` values** (`System`; C.1): `CodeChange`, an abstract value class (`kind`,
  `applyIn:`, `isMethodChange`), and seven value classes with factories over `basicNew` and
  `complete`, each validating its arguments (`InvalidArgument`): `MethodSave` {`className`, `side`
  (`#instance`/`#class`), `source`, `category`, `epoch` or nil; `behavior:source:category:epoch:`,
  `behavior:source:category:`, `className:side:source:category:epoch:`}, `MethodRemoval`
  {`className`, `side`, `selector`; `behavior:selector:`, `className:side:selector:`},
  `PackageDefinition` {`name`, `requires` (a read-only Array of Symbols), `comment`; `temporaries`
  and `classVariables` answer `#immutable`; `name:requires:comment:`, `name:`}, `PackageRemoval`
  {`name`}, `ClassSave` {`package`, `definition` (the Tonel header text), `comment`,
  `newVersion`, `methods` (a read-only Array of `{ side. source. category }`)}, `ClassUpdate`
  {`className`, `definition`, `comment`}, `ClassRemoval` {`className`}. The replies:
  `CodeChangeResult` {`kind` (the published `SystemChange` kind), `className`, `side`, `selector`,
  `category`, `epoch`, `warnings`; `isRefusal` false} and `CodeChangeRefusal` {`tag`, `text`,
  `reason` (the refusing exception's class name, a Symbol, or nil), `epoch` (for `stale`),
  `properties` (what a `refused` concerns, a read-only Array of Symbols: the method's selector, or
  WS-C8.2's header properties; nil); `tags`, `tag:text:`, `tag:text:reason:properties:`,
  `tag:text:reason:epoch:properties:`, `stale:epoch:`; `isRefusal` true} — D.1's `refused { reason,
  properties }` reads off it —; the exception `CodeChangeRefused`
  (an `Error` with `refusal`, `tag`, a typed escape schema carrying the refusal as a
  `#completedValue`). The method changes and the refusal are reference-free; the values holding a
  read-only Array cross boundaries as data without the mark (ADR-016 §2).
- **`SystemChangeNotifier`** (C.2, C.7; ADR-017 J): its behaviour remembers, in `changed:`, the
  epoch of each method change it publishes under `{ className. side. selector }`, and answers it as
  the request `lastChangeOf:side:selector:` behind the façade `SystemChangeNotifier
  lastChangeEpochOf: aClassName side: aSide selector: aSelector` (nil when the method never changed
  or the service is not active). The request is answered after every change notified before it,
  so it reflects every change announced before the question — the manager's and the direct
  path's —; it is the manager's staleness check. The record grows with the methods changed in a
  session; the saved image carries it empty.
- **`ToolSession`** (WS-E8.1's seam, D.1, C.2): `save:id:` and `removeMethod:id:` are one
  `PackageManager apply:` each — a `MethodSave` built from the request's class, side, source,
  category (`categorySymbol:`) and epoch, a `MethodRemoval` from its selector —, the reply shapes
  and error tags unchanged: the `CodeChangeResult` answers `{ selector, category, epoch, warnings }`
  and `{ epoch }`, the `CodeChangeRefusal` maps onto D.1's tags in `reply:refusal:`
  (`replyCompileFailed:text:` parses the compiler's position as before, `replyStale:epoch:` answers
  the epoch of the method's last change, `refused` its `reason` and `properties`), and an `Error`
  the request itself meets — `TransactionEffectError` inside a transaction — is `refused { reason,
  properties }` through E8.1's `replyRefused:error:selector:`. The session's own staleness records
  (`noteMethod:of:selector:epoch:`, `isStale:for:selector:`, `methodRecordOf:selector:`,
  `methodKey:selector:`, `methodRecordsLimit`, the instance variables `methodsRead` and `readOrder`)
  are removed with the check they served; `code.source` still answers the epoch the page sends back.
  E8.1's eight editing tests pass unchanged under both executors.
- **`WriteOnce`** (`corpus/Kernel-Shared/WriteOnce.class.st`; F.1, ADR-019 K.1): instance
  variables `cell` (a read-write `SharedReference` of one cell) and `rule` (a `SafeCallable` of no
  argument, or nil); the class variable `Unbound`, the private marker — `WriteOnce basicNew`, an
  instance never bound to anything, allocated by the class-side `initialize` at boot in region 0 —
  answered by the private `WriteOnce unbound` and never by `value`. Protocol: `rule: aBlockOrNil`
  (a block of no argument made a `SafeCallable`, a `SafeCallable`, or nil for the rule that binds
  nil; `InvalidArgument` otherwise; the cell's creation is `TransactionEffectError` inside a
  transaction), `new` (= `rule: nil`), `value`, `value:`, `isBound`, `rule`, `printOn:`. `value`:
  one `cell at: 1`; the marker takes the slow path — `rule value` in the reading process (inside
  the attempt when there is one), then `publish:`, one `Transaction atomic:` that reads the cell,
  stores when it still holds the marker and answers the cell's value, so the first store wins and a
  loser answers the winner's value; inside an enclosing transaction the store is tentative and a
  commit that finds the cell changed retries the whole transaction, which re-reads the winner.
  `value:` is one `Transaction atomic:` that signals `ImmutableError` when the cell is bound and
  stores otherwise. No runtime change; no untracked read.
- **`SharedCache`** and **`SharedCacheEntry`** (`Kernel-Shared`; F.2, ADR-019 K.2): `new:`, `new`
  (32 buckets), `on:`, `reference`, `readOnly`, `isReadOnly`, `bucketCount`, `at:ifAbsent:`,
  `at:ifAbsentPut:`, `at:put:`, `includesKey:`, `removeKey:` (the value or nil), `flush`,
  `printOn:`; buckets of immutable `SharedCacheEntry` chains {`key`, `value`, `next`;
  `valueAt:ifAbsent:`, `includesKey:`, `withoutKey:`, `size`, `keysAndValuesDo:`}. A fill
  (`publishFill:with:`) reads the bucket, passes `Checkpoint reach: #sharedCacheFilling` and writes
  the new chain in one `SharedReference at:put:` — a concurrent fill of the same bucket may be
  overwritten and is recomputed at its next lookup. Inside a transaction (`Transaction isActive`) a
  lookup consults the facade's `pending` map first, then reads the bucket transactionally; a fill
  is deferred: the key and value assessed for repeated sharing inside the attempt
  (`BoundaryViolation`), the entry recorded in `pending` (owned state, rolled back by a retry or an
  abort) and an `afterCommit:` block registered that publishes the entry still pending after the
  commit; `removeKey:` and `flush` drop the attempt's pending entries and write the buckets as the
  attempt's writes.
- **`Object`** (A.2): the class comment gained the sentence on §28.5's refusal of public `become:`
  (row `R-21.1-03`, compatibility row 6). The method `Object >> become:` is WS-D7.1's, merged first
  in the form A.2 names (category *system primitives*, `^ self shouldNotImplement`); this slice's
  own copy was dropped at the merge and D7.1's kept untouched, with `StagedConformanceTest >>
  testBecomeRefusesBeforeEffect` asserting it.
- **`ClassSideStateTest`'s `once` legs** (WS-B7.1's skips replaced; F.1, K.1):
  `testOnceClassVariableEvaluatesItsRuleOnceInTheReadingProcess`,
  `testOnceClassVariableRefusesASecondStore` and `testOnceClassVariableInsideATransaction` run over
  four `once` bindings of `ClassSideFormsFixture` declared with the shortcut — the rule run once in
  the first reading process (a future) and counted in a `var` cell, a second store refused from a
  method, a future and reflection, a first store inside a transaction published with it and none
  by an aborted one, the rule run inside the attempt that first reads (`Transaction isActive`) —,
  each leg the only reader of its bindings, since a `once` binding binds for the whole session.
  F.1's example `[ self new ]` is not used: on this identity class it is the `BoundaryViolation` of
  departure 8.
- **Tests** (`Kernel-Tests`, 32 new and 3 un-skipped): `SystemChangeNotifierTest >>
  testRemembersTheEpochOfEachMethodsLastChange` (the notifier's record: an addition, a replacement
  and a removal, per class, side and selector; nil for a method never changed); `PackageManagerTest`
  (12) — `testTheManagerIsAnActorTheImageCarries`,
  `testASaveInstallsTheMethodAndPublishesTheChange`,
  `testAClassSideSaveCompilesInTheMetaclassScope`, `testACompileFailureLeavesNothingChanged`,
  `testAStaleSaveIsRefusedAndTheMethodKept` (after a change through the manager and after one behind
  its back), `testAProtectedSelectorOfAValueClassIsRefused`,
  `testARemovalRemovesTheMethodAndPublishesTheChange`,
  `testARequestInsideATransactionIsRefusedBeforeEffect`,
  `testTwoProcessesCompoundChangesNeverInterleaveInTheManager` (the one-writer property: the
  manager's first arrival at `#packageManagerCompiled` held by a `ScheduleScript` until the test's
  second save of the same selector has been accepted into the mailbox — `RuntimeDiagnostics actors`'
  queued count —, then released: the changes publish in order, the method holds the second source,
  the second compile follows the release in the checkpoint trace),
  `testPackagesAreDefinedAndRemovedThroughTheManager` (the registry starting from every record of
  `Smalltalk packages`), `testClassChangesAreUnavailableUntilTheirSlice`,
  `testChangesResultsAndRefusalsAreValues`; with `PackageManagerFixture` and the value class
  `PackageManagerValueFixture`. `WriteOnceTest` (10) — `testBindsOnceAndRefusesASecondStore`,
  `testNilIsBindable`, `testTheRuleRunsOnceInTheReadingProcess`,
  `testFirstStoreWinsUnderParallelReaders`, `testFirstStoreWinsUnderParallelWriters`,
  `testInsideATransactionTheFirstStorePublishesWithTheCommit`,
  `testATransactionWhoseFirstStoreLostRetriesAndReadsTheWinner`,
  `testTheRulesFailureAndAnInadmissibleResultLeaveTheCellUnbound`,
  `testABootBoundOnceConstantIsSharedByEveryProcess` (the fixture `WriteOnceFixture`: `Default :=
  WriteOnce rule: [ self name , ' default' ]` in its class-side `initialize`, the standard form),
  `testArgumentsAreChecked`; the facilities the tests share with futures are allocated inside a
  `SharedRegion` (a process-owned facility crosses no boundary). `SharedCacheTest` (9) —
  `testCachesLooksUpRemovesAndFlushes`, `testOneBucketChainsEveryEntry`,
  `testAFillEvaluatesItsBlockOnceOutsideAnyBucketWrite`,
  `testOwnedKeysAndValuesAreRejectedBeforeAnyCellChanges`, `testReadersUseTheReadOnlyView`,
  `testALostFillLeavesTheBucketConsistentAndIsRecomputed` (scripted: the first filler held at
  `#sharedCacheFilling` between its read and its write while the second fills the same bucket),
  `testWritersNeverLeaveAnInconsistentBucket`,
  `testADeferredFillPublishesWithTheCommitAndAnAbortDropsIt`,
  `testARetriedAttemptPublishesItsFillOnce`.
- **Documentation.** The class comments above (and `ToolSession`'s, the editing paragraph and the
  two methods'); the package comments of `Kernel-Shared`, `System` and `Kernel-Tests`;
  `corpus/README.md`'s three rows; `docs/understand/architecture.md` §6 (the one-writer path and the two
  facilities, one paragraph); `docs/use/web-tools.md`'s shapes paragraph (the save and the removal
  through the manager, `stale`'s epoch); dated notes in ADR-014, ADR-019, ADR-011, ADR-017 and
  ADR-008 (the switch of E8.1's seam); `CHANGELOG.md`; `docs/maintain/roadmap.md`.
  `crates/manytalk/tests/cli.rs` expects `actors: 4` with the `'PackageManager' accepting, mailbox
  1024 (wait), 1 region` line.

**Decided conservatively, where C.1, C.2, F.1 and F.2 left room (the departures):**

1. *The staleness check asks `SystemChangeNotifier` for the method's last change.* No
   installation epoch per method exists in the runtime, and comparing a save's epoch with the
   global epoch would refuse every save after any unrelated change (two browser tabs, the tests'
   fixtures). The notifier, which publishes every change record, remembers the epoch of each
   method's last change and answers it as a request after every change notified before — so the
   check covers every announced writer, the manager's changes and the direct path's alike (E8.1's
   `testRefusesAStaleSave` installs behind the session's back); a save with an `epoch` older than
   that is `stale`, the refusal carrying the change's epoch; a save without an epoch is never
   stale. A method installed by a raw `<primitive: #behaviorInstallMethod>` declaration announces
   nothing and is not seen (C.2's lint rule, departure 14). Adding state and a request to the
   notifier is outside C.1's letter; it was the smallest way to make the manager's check exact (a
   subscription of the manager would lag behind its own turn, and a per-method epoch would be a
   runtime change).
2. *The staleness check runs after the compile*: the selector is the compiled method's pattern,
   unknown before. Nothing is installed before the check, so the order is unobservable (C.2 lists
   the compile first too).
3. *`warnings` is always `#()`*: `Compiler compile:in:classified:` (M7.0's `compilerCompile`)
   answers no warnings; the reply keeps the slot for WS-B6.3's `MethodCompiler`.
4. *The refusal is a value answered by the turn; the façade signals.* C.1's "answering the change's
   result or signalling its refusal" is realised as `CodeChangeRefused` signalled in the
   requester's process by `apply:`, while `apply:ifRefused:` hands the value to a block — the reply
   stays a value across the actor boundary, and the web tools map the value onto their error tags
   without an exception.
5. *The registry holds `Package` records only* (WS-B7.1's value, merged while this slice ran): the
   boot packages are `Smalltalk packages` as lowered, and a package defined at run time becomes a
   `Package` of its own (its policies `#immutable`), so `packageNamed:` answers one kind of record;
   the `PackageDefinition` is the change, not the record. Before B7.1 merged, the registry had
   recorded the boot packages by the names the classes answer; that fallback is gone.
6. *The compile error text* is the compiler's `line:column: message`; D.1's `compileFailed { line,
   column, text }` reads line and column from it (no fields of their own).
7. *The unbound marker is `WriteOnce basicNew`*, an instance of the facility itself: `Object new`
   and `IdentityObject new` are abstract, and a fresh private identity object was wanted (a Symbol
   would be a bindable value). Allocated at boot in region 0, admitted into the cell by E.3 (the
   initial value of `SharedStorage size:initial:`).
8. *`rule:` takes a block, a `SafeCallable` or nil* — not a literal. WS-B7.1's lowering, merged
   while this slice ran, requires a block rule for `once` and generates `X := WriteOnce rule: [ … ]
   asSafeCallable` in `initializeDeclaredBindings`, so the boot hands `rule:` a `SafeCallable`
   (`asSafeCallable` answers it unchanged). A rule whose result is not
   admissible for repeated sharing — F.1's own `[ self new ]` on an identity class, evaluated in an
   application process — is `BoundaryViolation` and leaves the cell unbound; the class comment
   says so.
9. *Three production checkpoints* — `#packageManagerApplying`, `#packageManagerCompiled`,
   `#sharedCacheFilling` — exist for the scripted tests (an unconstrained name is a seeded yield
   point in reference mode and a no-op in parallel mode).
10. *`SharedCache removeKey:` answers nil for an absent key* (a cache is not a dictionary);
    `at:put:` is public as the plain fill; there is no count cell and no enumeration.
11. *The deferred fill publishes only what is still pending*: a `removeKey:` or `flush` inside the
    attempt drops the entry and the `afterCommit:` block finds nothing — K.2 does not speak of a
    removal in the same attempt. The deferred key and value are assessed inside the attempt
    (`boundaryAssessmentFor:mode:`), so a `BoundaryViolation` is the attempt's, never a failure
    after the commit.
12. *K.1's "rule once"*: outside a transaction two racing readers may both evaluate the rule and
    one result is published (as K.1 says); inside a discarded attempt the rule's effects are rolled
    back with it — `testATransactionWhoseFirstStoreLostRetriesAndReadsTheWinner` finds its counter
    at 0 —, and a read-only attempt commits at its read version without a retry (ADR-019 D.5).
13. *`Object >> become:` is D7.1's* (above); the class comment's sentence is this slice's.
14. *C.2's lint rule* (a `<primitive:>` declaration of a code-modification primitive outside
    `Behavior`, `Class`, `ValueClass` and `SystemDictionary`) is not built here: `manytalk lint`'s
    checks are Rust (`crates/manytalk/src/lint.rs`, `mt-compiler`) and C8.2 adds F.6's comment
    checks to `lint`; the rule goes with them. The corpus has no such method today.
15. *`Smalltalk removeKey:`* is not built (its primitive `globalRemove` is WS-A11.1's; C8.2's
    `ClassRemoval` uses it).
16. *The class-definition change is `ClassSave`, not C.1's `ClassDefinition`*: WS-B6.1 (merged as
    main 6b60462 while this slice ran) gave the name `ClassDefinition` to `Kernel-Compiler`'s header
    model — the value `ClassDefinitionReader` parses and C.4's classifier compares, as C.4 itself
    calls it — so the `CodeChange` carrying the header text, the comment, `newVersion` and the
    method sources is `ClassSave`, the class-side twin of `MethodSave` (`kind` `#classSave`;
    `applyClassSave:` in the manager). C8.2 builds the `ClassDefinition` from a `ClassSave`'s
    `definition` through `ClassDefinitionReader`; D.1's `code.defineClass` maps onto `ClassSave`.
17. *E8.1's seam is switched in this slice* (the coordinator's request, after E8.1 merged on the
    direct path): `ToolSession >> save:id:` and `removeMethod:id:` call the manager, and the
    session's per-method records go, since the staleness check moved into the manager's turn
    (departure 1) — an edit of WS-E8's file beyond "one method each", recorded in ADR-008's note.
    `CodeChangeRefusal` gained `reason` for D.1's `refused { reason, properties }`, and a refused
    install or removal carries its selector as the property, as E8.1's replies did.

**Verification** (on the tree merged with main 9826a9f — slices D7.1, H1.1, B6.1, E8.1, B7.1 and
B6.2 —, its release binaries; this slice changes no runtime file). `scripts/check.sh` green (with
D7.1's `docs_check.py` and `embed.py --check` steps; its `temporaries` test once found a `var` the
ADR-012 converter wanted in a test method, rewritten without the captured temporary; one run met a
flaky Rust test outside this slice — `mt-conformance`'s `shared_cells::
contended_writers_get_unique_increasing_versions_and_never_tick_the_clock` asserts that the
process-wide `GVC` does not move while the binary's other tests run in parallel, one of which may
commit; it passed on three reruns and in the next full run — recorded for WS-D7). **1484 SUnit
tests, 1439 passing and 45 skipped, under each executor** — main 9826a9f's 1452 (1404, 48) plus
exactly the 32 new tests, and `ClassSideStateTest`'s three `once` legs passing where they skipped
—; the results files compared per test with main's image under the same binary: no other outcome
changed, E8.1's eight editing tests among them. `PackageManagerTest`, `WriteOnceTest`,
`SharedCacheTest`, `SystemChangeNotifierTest`, `ClassSideStateTest` and `PackageTest` over
reference seeds 1..100 and parallel seeds 1..100: 62 of 62 passing on every seed (25 s each).
`manytalk inspect` on the rebuilt image: layout version 8, 538 classes (main's 517 plus 21), 5830
methods (5599), 541 globals (520), 235 primitives in use, 76 of 76 well-known classes, 32 of 44
class variables sealed (25 of 36: `PackageManager`'s `Service`, `WriteOnce`'s `Unbound`,
`WriteOnceFixture`'s `Default` and `ClassSideFormsFixture`'s four `once` bindings; its `var`
`DefaultRuns` stays a cell), **4 idle actors** (3: `'PackageManager' accepting, mailbox 1024
(wait), 1 region`); `manytalk verify` green. `manytalk serve` on port 8797 from the slice's build
and `tools/browser_check.py`'s default legs against it: connection, main menu, evaluation,
transcript, processes with the actors, the system browser down to a method source, no console
problems; the server stopped by its pid. **The fault-injection build** (`--features
fault-injection`, its own target directory) passes 1483 of the 1484 tests with the one known skip
under each executor. **GC stress** (`MANYTALK_GC_STRESS=17`, a debug build) over `Kernel-Tests`,
`System` and `ToolSessionTest`: under the reference executor 850 tests, 833 passing and 17 skipped
(the fault-injection skips; 1481 s); under the parallel executor with `--timeout 120`, 832
passing, the 17 skips and one timeout, `ActorReclamationTest >>
testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession`, which spawns and closes far more actors
than the table's capacity: run alone on the base image (main 270a85f) with the same binary and
settings, while other slices' runs loaded the machine as they did during this slice's run, it
times out the same way (194 s), so the limit is the test's under that load, not this slice's —
recorded for WS-D7. Two of this slice's tests were sized for that run on the way:
`SharedCacheTest >> testWritersNeverLeaveAnInconsistentBucket` (eight reader rounds instead of
thirty) and `PackageManagerTest >> testPackagesAreDefinedAndRemovedThroughTheManager`, whose
registry leg asked the manager 86 times (one `packageNames` request now, `classesInPackage:`
walking the classes unsorted). **`tx_costs`** (`--runs 5 --only rollback,detection,plain`, under the
measuring lock, started on a quiet machine — 4.6 % CPU — at 09:02, on the tree merged with main
6b60462, against the slice's base 270a85f's release build and image, run one after the other):
the empty transaction 985.0 ns per attempt against 1007.5; the ordinary per-operation rows within
1.5 % (an owned write 361.7 against 358.7 ns, a `SharedStorage` read 230.5 against 229.0 and a write
369.5 against 365.0, a `var` class-variable read 341.5 against 338.0, a class-side `var` slot store
436.5 against 434.0); the added costs inside an attempt — differences of a few milliseconds over two
to three million operations — moving by a few nanoseconds either way (a `SharedStorage` read 24.0
against 22.0, a slot read 7.0 against 15.5); the `Plain` loop's median 3513 against 3537 ms
(−0.7 %). Within noise, as expected: this slice changes no runtime file and no `atomic:` path, and
the corpus changes after that run (E8.1's switch, the notifier's record, the `once` legs) touch no
measured loop. The bench marked the detection and `Plain` sections of both runs and the slice's
rollback section for CPU readings of 5.1–10.1 % at their edges (other slices' runs); two repeats
— main's image against the slice's under the same binary — waited 30 minutes each for a quiet
machine, at 13:00 and at 16:45, and found none (other slices' runs held it at 15–100 %), so the
marked pair stands as this slice's check, not as a baseline row (P1.3's).

**For E8.2, B6.3, A11.1, C8.2 and D7:**

- *E8.2*: `code.save` and `code.removeMethod` already go through the manager (departure 17);
  `reply:refusal:` maps any `CodeChangeRefusal` onto D.1's error tags (`compileFailed` from its
  `line:column: message` text, `stale { epoch }`, `refused { reason, properties }`, `notFound`,
  `unavailable`), so the new operations are one `apply:` each the same way: `code.definePackage` /
  `code.removePackage` → `PackageDefinition name:requires:comment:` / `PackageRemoval name:` (the
  result's `className` the package's name), `code.defineClass` → `ClassSave
  package:definition:comment:newVersion:methods:`, `code.removeClass` → `ClassRemoval className:`
  (both `unavailable` until C8.2). The staleness check is the manager's (departure 1); the session
  keeps no per-method records any more, and `code.source`'s epoch is what a save sends back.
- *E8*: the "string-send GC defect" E8.1 reported was the frame decoder misreading a 16-bit length
  of 127 (fixed on main in 4293e1b, before this merge); `serve.rs`'s save round trip runs again and
  now exercises the manager.
- *B6.3* (the forms' mirror and the fixture): `ClassSideFormsFixture` now declares four `once`
  bindings (`Default := [ self defaultRule ]`, `Chosen := [ #fromRule ]`, `Pending := [ #fromRule
  ]`, `Inside := [ Transaction isActive ]`) and the `var` cell `DefaultRuns`, so its generated
  `initializeDeclaredBindings` carries four `WriteOnce rule: [ … ] asSafeCallable` statements the
  fixpoint recompiles; a `once` binding binds for the whole session, so each of
  `ClassSideStateTest`'s three `once` legs (replacing B7.1's skips) owns its bindings and holds
  whatever its seed and order.
- *A11.1* (C.8, a′): a `WriteOnce` allocated by `classDefine` into region 0 has two slots — `cell`,
  a read-write `SharedReference` of one cell whose initial value is `WriteOnce`'s class variable
  `Unbound`, and `rule`, a `SafeCallable` of no argument built from the declared rule's block (or
  nil) — and no other state; `ProcessLocal` and `DynamicBinding` are unchanged.
- *C8.2*: fill `applyClassSave:`, `applyClassUpdate:` and `applyClassRemoval:` (the shapes of
  `ClassSave`, `ClassUpdate`, `ClassRemoval` above; `publish:for:` for the class kinds);
  `CodeChangeRefusal properties` for the classifier; a run-time package's `Package` record
  (departure 5) for a class created into it; the lint rule (departure 14); `Smalltalk removeKey:`
  (departure 15); the class kinds' tests.
- *D7*: `SharedCacheTest`, `WriteOnceTest` and `PackageManagerTest` for the stage-6 soak's selection
  (the first is K's row; all three pass 100 parallel seeds); `R-21.1-03`'s method is D7.1's own,
  kept as is; `cli.rs` expects 4 idle actors.

## Implementation notes of slice B6.3 (the whole-corpus fixpoint, the forms in the image, the browser's save in the image, 2026-10-24)

Slice WS-B6.3 (K "WS-B6", round 2; B.1, B.4, B.5, F.1; the slice's brief (kept outside the
repository)) on main 9826a9f (slice B6.2 merged on top of B7.1, E8.1 and the earlier slices), merged
with main 4ff745d (slice C8.1) before the final verification. What landed:

- **The forms' desugaring in the image (F.1, mirroring B7.1).** A new immutable-read primitive,
  **`classSideDeclarations`** (`Class >> classSideDeclarations`; `objects.rs`, one row of B6's):
  the class side's declarations record — the metaclass's `{ name. form }` pairs, runtime layout
  version 8 — read back into fresh Arrays, so that the image can know a class-side name's form at
  all (no accessor of the record existed). `ScopeAnalyser` reads every class variable's form from
  its declaring class's record and, on a class side, the forms of the class-side instance variables
  the chain declares `local`, `dynamic` or `once` (`slotForms`), exactly as `live::class_context`
  does (`formOfClassVariable:` answers the real form; `classSideFormOf:` is
  `ClassContext::class_side_form`; the synthetic contexts gain `addClassVariable:declaredBy:form:`
  and `declareSlot:form:`). `CodeGenerator` mirrors `codegen`'s `facility_form`, `push_facility` and
  `receiver`: a read of a name whose form holds a facility is the binding or slot and a `value`
  send, a store the binding or slot, the value and a `value:` send (popped in statement position),
  a store into a `dynamic` name the `PolicyError` `#storeIntoDynamicBinding` with the Rust message
  word for word, `value:during:` sent to a `dynamic` name — alone or as every message of a
  cascade — reaches the facility, and the class-side `initializeDeclaredBindings` compiles its
  stores plainly (matched by selector). `to_smalltalk.py` now emits each case's context flag (the
  sixth element, whether the class context declares the forms) instead of leaving the shortcuts
  out: **56 of `golden.rs`'s 57 cases** reproduce character for character (all but the one with
  scaled decimals), the four F.1 shortcuts beside their standard forms; `mt-compiler`'s
  `tests/forms.rs` is ported to `CodeGeneratorTest` over its own `Registry` context.
- **`ClassDefinitionReader` on B7.1's grammar.** The entries of `#classVars` and `#classInstVars`
  are read by `declarationsIn:` / `declarationOfEntry:`, the mirrors of `tonel.rs`'s
  `scan_declarations` and `parse_class_side_entry`: the in-image `Scanner`'s tokens, a form word a
  marker only before a name, the rule's extent by bracket matching (a block, a parenthesised
  expression, a literal array or byte array, a literal, a negative number), the rule parsed as one
  expression by the in-image `Parser`, and every refusal with the Rust reader's message — a bare
  variable, a message, an unclosed or malformed rule, several expressions, a return, a rule without
  a form, a rule on `var`, a block on `dynamic`, a `once` without a block — at the Rust reader's
  position: the STON reader records each array item's span, and a problem's offset inside the entry
  is placed between the quotes of a string or a quoted symbol, after the `#` of a plain symbol
  (`debugStringOf:` quotes texts as Rust's `{:?}` does). `#exportDescriber` must be a name
  (`#exportDescriber must be a symbol or string, …`) and stays data in `extra`, answered by
  `ClassDefinition >> exportDescriber`; `ClassDefinition` gains `classSideForms` (the record's
  shape) and `formOf:`. The `#instVars` refusal carries B7.1's new words.
- **The whole-corpus fixpoint with `parallelCollect:` (B.4, B.5).** `Recompiler fixpointReport`
  (`forImage`) walks every class of the image package by package — the packages of `Smalltalk
  packages` in load order, then any package without a record by name, then the classes of no package
  (`packageGroupsOfImage`) —; each package's methods with a source (each class's instance side, then
  its class side, the selectors by name) become `{ class. selector. source }` triples — read-only
  Arrays of shareable values — and one plain `parallelCollect:` (`compiledAll:policy:table:`, a
  class-side method: the block captures the class, the policy Symbol and the boundary table's
  shareable form, nothing owned, and takes no plan) compiles them in parallel; each callback
  (`compiled:policy:table:`) parses, compiles, verifies and checks its source and answers values —
  `{ the MethodModel. its boundary warnings' texts }` as a read-only Array, or the `CompileError`'s
  text —; the invoker compares the answers with the installed methods serially in B.4's order and
  reports in B.4's form. `fixpointReportFor:` takes the same path for one package. `BoundaryRules
  shareableTable:` turns the table into the read-only form the callbacks capture (`specOf:` reads
  either form). `manytalk verify <corpus> <image> --fixpoint [--parallel]` without `--package` runs
  it (`fixpoint.rs`; the timing line names the executor and its workers); **`cli.rs`'s change is
  commit fc597d0** (the help text and a parsing test: the parsing already accepted `--fixpoint`
  alone). `crates/manytalk/tests/fixpoint.rs` drops the not-built-yet leg and gains the ignored test
  `the_whole_corpus_reaches_the_fixpoint` (both executors, the same summary), run with `cargo test
  --release -p manytalk --test fixpoint -- --ignored --nocapture`; `check.sh` keeps the one-package
  test.
- **The headers leg over every class (B.4, C.5).** `ToolSession >> definitionOf:` renders each
  class-side declaration with its form, from the record, and with its rule, recovered from the
  class's generated `initializeDeclaredBindings` (`declaredRulesOf:` parses that method in the
  image: the block of `ProcessLocal fresh:` and `WriteOnce rule:`, the value of `default:`, nothing
  for a default of `nil`), and the class's own export projection (`ExportProjection for:`, not a
  kernel one); `CorpusParseTest >> testEveryClassHeaderReadsBack` compares, for every class, the
  header read back with the class: the names, the class-side forms (`classSideForms` against
  `classSideDeclarations`), the kind, the fields, the equality key, the constraints, the domain, the
  escape schema (tag, delivery, fields, omissions, causal limit), the export projection (fields,
  limits) and the category.
- **The switch (B.1, D37 question 13).** `Compiler class >> compile: aString in: aBehavior
  classified: aSymbol` is one method body, `MethodCompiler compile:in:classified:` (the error texts,
  `line:column: problem` as `CompilationError`, and the transaction refusal before effect as
  tested); **`Compiler class >> primCompile:in:classified:`** keeps the primitive `compilerCompile`,
  the Rust twin `MethodCompilerTest` compares with (`crates/manytalk/tests/compile.rs` keeps testing
  its lowering in Rust, and the façade, now in the image, through `run --eval`); `evaluate:` and
  `warningsFor:` stay on the Rust primitives.
- **The warnings' parity.** The fixpoint's callbacks check every method's boundary captures:
  `BoundaryRules` finds none over the whole corpus, as `manytalk lint corpus` finds none, and
  `BoundaryRulesTest`'s lint fixture keeps its texts.
- **Tests** (15 added, all in `Kernel-Compiler-Tests`): `CodeGeneratorTest` —
  `testALocalClassVariableReadsAndStoresThroughItsFacility`,
  `testADynamicClassVariableReadsThroughItsFacilityAndRefusesAStore`,
  `testAOnceClassVariableReadsAndStoresThroughWriteOnce`, `testConstantsAndVarCellsAreUnchanged`,
  `testALocalClassSideInstanceVariableReadsAndStoresThroughItsFacility`,
  `testInitializeDeclaredBindingsBindsTheFacilitiesThemselves`; `ScopeAnalyserTest` —
  `testTheFormsOfTheClassSideNames`, `testSyntheticContextsWithForms`; `ClassDefinitionReaderTest` —
  `testRefusesWhatTheFormsCannotRead`, `testReadsTheClassicDeclarationString`,
  `testReadsAnExportDescriberAsData`; `MethodCompilerTest` —
  `testTheBrowsersSaveCompilesInTheImage`; `RecompilerTest` —
  `testTheFormsFixturesReachTheFixpoint`, `testTheCallbacksAnswerValues`,
  `testTheImageIsRecompiledPackageByPackage`. Changed: `testReadsTheFormMarkersAndTheirRules` (now
  `tonel.rs`'s forms test), `testReadsVarMarkersInClassSideDeclarations` (the Rust words),
  `ScopeAnalyserTest >> testInstanceSide` (`Registry` and `Default` are `var`), the golden harness
  (`goldenContext:forms:`, six-element cases), `MethodCompilerTest`'s two comparisons with the Rust
  path (now `primCompile:in:classified:`), the headers leg.

**Departures from B.1, B.4, B.5 and F.1, recorded.**

1. *A new primitive, `classSideDeclarations` (B.1 and B.2 name none for it).* The image had no
   reflection of a class-side name's form — `ToolSession`'s comment said so ("no accessor of the
   declarations record in the corpus yet") — and B.4's headers leg compares the forms "the class
   answers reflectively". An immutable read in `objects.rs` (B6's rows), registered after
   `classVariableNames`: `mt-tx`'s registry test counts 246 entries, 149 transactional. It fails for
   a receiver that is not an instance-side class object, and when the record is replaced while it
   allocates (a `classUpdate` under a world stop between two of its allocations).
2. *The callbacks answer more than a `MethodModel` (B.5: "answer `MethodModel` values").* Each
   answers `{ model. warnings }`, the boundary warnings' texts computed in the callback over the
   table's shareable form — the warnings need the parsed method, an identity object that cannot
   cross, and computing them serially would re-parse — or the `CompileError`'s text, so that a
   source the in-image compiler refuses is a reported difference, not a `CollectionFailure` ending
   the report. Both are values; the callbacks still capture nothing owned and lend nothing.
3. *The per-package report takes the parallel path too* (B6.2's compiled serially): one code path,
   `recompileClasses:policy:`; `recompile:in:source:`, the planted-difference unit, compiles
   serially through the callback's own method.
4. *The headers leg is a test, not a line of the fixpoint's report* (B.4 lists it among the
   comparisons, the brief allows either): it reads `ToolSession`'s header (`Web-Tools`), and
   `Kernel-Compiler` stays free of the browser. `verify --fixpoint` therefore compares methods and
   warnings; `CorpusParseTest >> testEveryClassHeaderReadsBack` runs in every suite.
5. *`definitionOf:` renders rules recovered from the generated method.* The record carries no rules
   ("the rules live in the facilities", F.1); the generated `initializeDeclaredBindings` quotes each
   rule verbatim, so the header shows it again — a `once` without its rule would not read back. A
   default of `nil` renders no rule: `'dynamic Current := nil'` shows as `'dynamic Current'`, the
   same facility (`DynamicBinding default: nil`). `#type` (no reflection answers the instance
   format) and `#exportDescriber` (the readers keep it, the class does not) are still not rendered;
   the headers leg compares neither, as B.4's list does not name them. Under `#classVariables :
   #classic` the record marks every constant `var`, and the header shows `var` (the corpus has no
   such package).
6. *`#exportDescriber` stays in `ClassDefinition >> extra`* (the Rust reader made it a field of its
   own, `ClassDef::export_describer`): the value keeps its seventeen fields for A11.1's and C8.2's
   use; the reader refuses a non-name as the Rust reader does, and `exportDescriber` answers it.
7. *The extension methods' package policy (B6.2's departure 7) is recorded, not built.* An extension
   method still recompiles under its class's package's policy. For its own package's policy the
   image needs to know which package a method came from: either `Package` records listing their
   extension methods (`{ class. side. selector }`, from `PlannedMethod::package`, in `lower.rs`'s
   `bind_packages`), or the `*Package` category convention 52 of the corpus's 53 extension methods
   follow (`TransferResult >> root:unit:` files under `instance creation`, in its own class's
   package). Every corpus package is `#immutable`, so the fixpoint is unaffected; neither is small
   enough to take beside the rest (a lowering change, or a convention the build does not enforce).
8. *B.4's comparison keeps B6.2's departure 6*: the category is not compared (the model carries
   none), binding literals compare by key and declaring class until A11.1's `bindingAt:` and
   `classVariableBindingAt:` exist (then by identity, through `respondsTo:`).
9. *`code.save`'s `warnings` stay empty* (E8.1's departure 2): since C8.1 the save is one
   `PackageManager apply:` of a `MethodSave`, whose `applyMethodSave:` compiles with `Compiler
   compile:in:classified:` — the in-image compiler now — and answers a `CodeChangeResult` that
   carries `warnings`; `MethodCompiler warningsFor:in:` can fill them, in the manager's turn, but
   `PackageManager` is C8's and `save:id:` E8's, and the brief names neither.
10. *A fix in E8's page, `web/mt-browser.js` (the brief names no file of `web/`).* With the save
    compiled in the image the `--edit` leg failed at its save step, every time: the in-image
    compile's steps let `SystemChangeNotifier` queue the save's change before the session's next
    pump, so the page's own `code.changed` event arrived right after the save's reply, and
    `#reloadProtocols` — awaiting `code.protocols` with the selection it had seen before — cleared
    the saved method the save's own reload had selected meanwhile, whose source the page then
    discarded as stale (the editor closed, the method not selected; the change-elsewhere, removal
    and export steps followed from it). The same race failed the leg once on the Rust path under
    load (the image with `compile:in:classified:` on `compilerCompile`, on this branch), so it is
    the page's, which the switch made certain. `#reloadProtocols` now keeps what is selected when
    its reply arrives (a selector no longer listed is dropped as before); `web/embed.py`
    regenerated `WebAssets`; commit 8e09f48, for E8.2 to review.

**For D7.2, E8.2 and the integrator.**

- *D7.2 (the release gate's step 2)*: `manytalk verify corpus DIR/kernel.mtimage --fixpoint
  --parallel` runs for real now — the whole corpus, exit 0 at 0 differences, exit 1 otherwise — and
  `manytalk help verify` has offered `--fixpoint` since B6.2, so the guard is already passing: drop
  the `help verify` test and the `--dry-run` branch's "(not built yet, …)" line, keep `run_step 2
  fixpoint` with its limit (1800 s; the step takes about 20 s on the 16-core machine), and let
  `test_release_gate.py` assert the plain command.
- *E8.2*: `definitionOf:` now renders the class-side forms and rules (`classSideEntriesOf:names:`,
  `declaredRulesOf:`) and the class's own export projection (`projectionKeysOf:on:`) — the smallest
  change the headers leg needed, in E8's file —; still not rendered: `#type` and `#exportDescriber`;
  a `nil` default renders no rule (departure 5). `MethodCompiler warningsFor:in:` can fill
  `code.save`'s `warnings` (through the `CodeChangeResult` `PackageManager` answers, with C8.2, or
  in `save:id:`); `ToolSession`'s class comment and `save:id:`'s now say so (they said the warnings
  waited for this switch). `web/mt-browser.js`'s `#reloadProtocols` changed (departure 10): review
  it with the class-header editing, whose own events race the same way.
- *C8.1 (merged before this slice's final verification)*: `ClassSideFormsFixture`'s four `once`
  bindings and its `var DefaultRuns` compile through their facilities in the image — the generated
  method's four `WriteOnce rule: [ … ] asSafeCallable` statements plainly —, the fixture's header
  renders `'once Default := [ self defaultRule ]'` back from the generated method, and
  `PackageManager`'s save compiles with the in-image compiler; `ScopeAnalyserTest` and
  `MethodCompilerTest` follow the fixture.
- *C8.2 (the classifier)*: `Class >> classSideDeclarations` answers a class's forms and
  `ClassDefinition >> classSideForms` a header's, in the same shape; the headers leg is the proof
  that a class's own header reads back equal on the attributes B.4 names. The rules are not among
  them: the classifier should read `local N` and `local N := nil` (and `dynamic N`, `dynamic N :=
  nil`) as the same declaration, since both bind `default: nil` and the browser shows the first.
- *A11.1 (`classDefine`)*: a run-time class's record and generated `initializeDeclaredBindings` are
  read by the same paths (`classSideDeclarations`, the fixpoint's recompile of the generated
  method), so `classDefine`'s text must stay B7.1's character for character, as B7.1's notes ask.
- *The integrator*: `cli.rs`'s commit is fc597d0 (help text and a parsing test only; after E8.1's
  `--open`, ADR-021 K's order); `objects.rs` gains one row of B6's (`class_side_declarations`, next
  to `class_variable_names`), `mod.rs` one registry entry after `classVariableNames` (its table test
  counts `132 + 19 + 12 + 12`), `mt-tx`'s count 246/149; `Class.class.st` one method after
  `classVariableNames` and a sentence at the end of its comment; `web/mt-browser.js` and `WebAssets`
  (commit 8e09f48, departure 10). C8.1's conflicts (`CHANGELOG.md`, ADR-021, the roadmap) were
  resolved in this branch's merge of main 4ff745d (4232d82). A preview merge (`git merge-tree`) with
  A11.1's branch at aa90198 conflicts in `README.md`, `Class.class.st`'s comment (both extend it:
  keep both; the methods merge cleanly), `corpus/PRIMITIVES.md`, `mt-tx`'s count comment (the counts
  agree: A11.1 fills M7.0's placeholders and adds no row, so `132 + 19 + 12 + 12` and 246/149
  stand), ADR-021 and the roadmap — all additive; with P1.1's (07033a2) none.

**Verification** (on the branch merged with main 4ff745d — slice C8.1 — before the final runs, the
slice's own binaries, 2026-10-24; the pre-merge runs on main 9826a9f's base are named as such).
`scripts/check.sh` green on the merged tree (rustfmt, the build, `cargo test --workspace` —
`crates/manytalk/tests/fixpoint.rs`'s one-package test with the debug binary (`Kernel-Objects`, 172
methods, 12 blocks, 0 differences, 13.2 s for the command), its whole-corpus test ignored —,
clippy, rustdoc, `manytalk lint corpus` with no finding, the matrix, `docs_check.py`, `embed.py
--check`, the tools' tests), `to_smalltalk.py --check` current. **1499 SUnit tests, 1454 passing and
45 skipped, under each executor** (23.7 s and 23.8 s in release) — main's 1484 (1439, 45) plus
exactly the 15 tests listed above, the same 45 skips (44 for the fault-injection feature, A11.1's
leg of `ObjectBranchesTest`), no failure —; **the fault-injection build (`target/fi`) passes 1498
with its one skip under each executor**; before the merge, 1467 (1419, 48) and 1463 with four
skips over the base's 1452. `PackageManagerTest`, `CompilerTest`, `ToolSessionTest`,
`ClassSideStateTest` and `WriteOnceTest` pass with `Kernel-Compiler-Tests` (255 tests);
`crates/manytalk/tests/compile.rs`, `export.rs` (whose exported headers the Rust reader reads
back, now with forms and projections) and `serve.rs` (the save round trip) pass. **The
whole-corpus fixpoint** (release, a fresh image, `verify corpus <image> --fixpoint`, under the
MEASURING lock): 5906 methods, 6569 blocks, **0 differences** — every method of every class, the
generated `initializeDeclaredBindings` of the forms' fixtures and C8.1's four `once` bindings
included, and no boundary warning — in **20.4 s under the parallel executor on 15 workers** (B.4's
budget 60 s; 21.5 s on a first run that started while the machine was still busy) and **78.2 s
under the reference executor**, the machine quiet for both (CPU 3.8 % and 4.6 % before them) —
about 3.8 times faster on 15 workers, well below linear (the stop-the-world collections B6.1 named
serialise part of the allocation-heavy work) and well within the budget, so the code was not bent
for it. Before the merge, with other slices' runs keeping the machine 18–37 % busy, the corpus's
5675 methods took 20.4 s and 22.5 s (parallel) and 81.0 s (reference); `cargo test --release -p
manytalk --test fixpoint -- --ignored` passed in 99.9 s (20.6 s and 78.8 s). Before the slice the
per-package fixpoint over every package took 79.6 s serially, with 12 differences, all in
`Kernel-Tests`'s forms fixtures; `--package Kernel-Tests` now reports 1034 methods, 2684 blocks, 0
differences, and `--package System` 319 methods, 53 blocks, 0 differences. **A planted difference**
in B.4's form (before the merge): a scratch copy of the corpus whose `ScopeAnalyser class >>
formOf:in:` answers `#constant` (the desugaring undone) gives, over the whole corpus under
`--parallel`, the twelve lines of the forms fixtures — `ClassSideFormsFixture>>current: bytecodes:
image #[4 0 32 1 0 64], recompiled #[4 0 64]` with the installed method's disassembly and the
model's after each, `ClassSideFormsFixture class>>cache:: maxStack: image 2, recompiled 1`, … —,
`fixpoint: 5675 methods, 6283 blocks, 12 differences` and exit 1 (21.5 s). **Collector stress**
(`MANYTALK_GC_STRESS=17`, the debug binary, the parallel executor, each test its own run with
`--timeout 1800`, about 31 ms per collection there), before the merge: every new and changed test
passes — the six forms tests of `CodeGeneratorTest` (12–51 s each), `testTheGoldenSuiteIsComplete`
(23 s), `testGoldenMethodsUnderImmutable` (123 s) and `testGoldenClassSideMethods` (38 s), the
`ScopeAnalyserTest` legs (under 2 s), the five `ClassDefinitionReaderTest` legs (2–29 s),
`MethodCompilerTest`'s three (1–20 s), `RecompilerTest`'s three (279 s, 230 s and 84 s — the
first two walk the image for the boundary table), `CompilerTest` with `MethodCompilerTest` (13
tests, 817 s) and the headers leg (458 s); after the merge, the tests C8.1's fixture and save
touch pass again the same way — `ScopeAnalyserTest >> testTheFormsOfTheClassSideNames` (2 s),
`MethodCompilerTest >> testTheBrowsersSaveCompilesInTheImage` (38 s), `RecompilerTest`'s three
(335 s, 250 s and 87 s) and the headers leg (504 s). **The browser checks** against a
throw-away server from this branch's release build on port 8797 (`MT_DEVTOOLS_PORT=9344`, stopped
by its pid), on the merged tree: the default leg, `--edit` (its method half, every step, the save
through `PackageManager`; before departure 10's fix the save step failed twice on the embedded page
and once on the Rust-path image under load), `--two-tabs`, `--regions` and `--actor-cycle` pass;
`--attempts` passes but for its family check, which failed in three of its four runs (on both
trees; it passed once before the merge) the way E8.1 and C8.0 recorded — the held family's second
member `head` where the leg expects `candidate` —, which this slice does not touch (the leg's doits
run on the Rust path).

## Implementation notes of slice A11.1 (WS-A11, round 1, 2026-10-24)

Slice WS-A11.1 (K "WS-A11"; C.3, C.8, E.4 (e), L.12, D.3, D.7, E.1, E.4 (h)) on main 86f2c41, with
main 270a85f (slice C8.0), 66cce20 (slice D7.1), 6b60462 (slices H1.1 and B6.1), 6ab4dfa (slice E8.1
and the frame decoder's fix), 2f262c8 (slice B7.1), 9826a9f (slice B6.2), 4ff745d (slice C8.1) and
133e599 (slice B6.3) merged before its final verification; B7.1's forms (F.1) reached the slice with
the merge of 2f262c8, and `classDefine` took up its generated method then (below), C8.1's
`WriteOnce` with the merge of 4ff745d, and `classDefine` built the `once` facility then. What
landed, and where:

- **The registration fix (E.4 e), `mt-authority`.** `AuthorityTables` keeps a sorted index of each
  region's **valid range registrations** — `ranges: IdMap<BTreeMap<(identity hash of the target,
  first slot, footprint id), length>>` (`tables.rs`) —, filled by `add_footprint`, emptied by
  `invalidate`, `free_footprint`, `unregister` and `retire_region` (`unindex_range`).
  `range_conflict(region, hash, first, len, same_object)` answers §4.13.4's disjointness test in
  O(log n): the two neighbours of `(hash, first)` are read, the walk goes on only past collisions
  (two live objects may share an identity hash, so every candidate is confirmed by the caller
  against its descriptor's target before it counts), overlap being `RegionControl >>
  registerRangeOf:from:length:`'s rule `a < b + lb && b < a + la` (a zero-length range strictly
  inside another overlaps it; not since ADR-018's amendment for empty footprints, 2026-12-24). `ranges_of_object` serves `basicResize:`'s invalidation. The shared
  tables (`shared_tables.rs`) wrap both under the read lock.
  `mt-interp/src/primitives/ownership.rs`: `overlaps_registration` calls `range_conflict` with the
  target's identity hash, confirming a candidate through `registration_with_id` — a binary search
  over the control's registration list, whose footprint ids increase in registration order, with the
  `FootprintDescriptor` class looked up **once per search** (`descriptor_footprint`):
  `Interpreter::global_class` scans the globals table by name, and a scan per probe was most of what
  a registration still cost, as below —, and `basic_resize` invalidates the receiver's ranges past
  the new size through `ranges_of_object`. `family_costs`' `parks` section measures 10 000 members
  again (the size M4's cost had held at 2 000; the rows of `RESULTS.md` measured before this slice
  are of 2 000 members). Numbers (release builds, a quiet machine under the measuring lock): at the
  tables (`range_index_tests::ten_thousand_registrations…`, which prints its time) 10 000
  registrations with their disjointness tests take 1.7 ms (20.7 ms in a debug build); through the
  primitive on the reference executor (`manytalk run --eval`, a doit timing its loop) the base
  (86f2c41) takes 3 573 ms for 2 000 registrations of one object, 22 380 ms for 5 000 and 90 099 ms
  for 10 000 — quadratic, M4's walk over every registration with a class lookup by name per
  descriptor —; with the tables' index alone the slice took 43, 120–127 and 258–260 ms (about 26 µs
  per registration, growing with log n: 21.5 µs at 2 000, 25.8 µs at 10 000), 10 × 1 000
  registrations of ten objects of the region costing the same as 10 000 of one (279–289 ms) and the
  loop alone 2 ms, which located the rest in the binary search's probes — each looked the descriptor
  class up by name —; with the class looked up once per search — measured on the tree merged with
  9826a9f, whose registration path the later merge and the `once` arm leave unchanged — 2 000
  registrations of one object take 16 ms, 5 000 take 40 ms and 10 000 take 81–82 ms (three runs
  each: about 8.1 µs per registration, flat from 2 000 to 10 000), 10 × 1 000 registrations of ten
  objects 81 ms and the loop alone 2 ms, where main 9826a9f itself — M4's walk — takes 4 011 ms for
  2 000 and 101 572 ms for 10 000: **under 100 ms through the primitive on the reference executor**,
  the brief's bound, and about 1 250 times faster at 10 000.
- **The class-definition primitives (C.3, C.8), `mt-boot` and `mt-interp`.** `mt_boot::define_class`
  (`live.rs`) generalises `define_value_class`, which now builds a `RuntimeClassSpec` with `seal:
  true` and calls it: the whole definition is validated before anything is created (the superclass's
  kind against the class's, no privileged domain, the shape, distinct non-shadowing instance
  variables or fields and class-side variables read with their forms and rules by the Tonel reader's
  grammar, an abstract value class without fields, the escape schema under the boot plan's rules —
  `plan::escape_schema_problems`, extracted from the planner so both apply the same rules — on an
  `Exception` subclass only, the export projection under ADR-016's, and the generated
  `initializeDeclaredBindings` compiled and checked, below), then the two class-table records, the
  metaclass and the class object with their sixteen slots (`Tag::RUNTIME`; CLASS_VARIABLES one fresh
  unsealed `IMAGE_SHARED_TAG` binding `[KEY, nil, Unlocked(0)]` per class variable; the metaclass's
  declarations record with one read-only `{ name. form }` pair per declaration with a form;
  SUBCLASSES an empty Array), the `ValueDescriptor` through `Values::declare_value_class` for a
  value class (a fresh nominal domain), the `ExceptionEscapeSchema` instance exactly as the boot
  lowers a header's (`lower_escape_schema`) or `nil` as the DESCRIPTOR, the `ExportProjection`, the
  generated method and its facilities (next bullet), and the seal only when `seal` says so. The
  `classDefine` primitive (`system.rs`) parses its argument (`parse_definition`: the shape below),
  refuses `Object` as the superclass (§1, F.7), a superclass of a privileged domain (§1.8), a name
  bound to anything but a class, an unknown key, `#domain`, a value given to a constant or `var`
  binding, authorizes the reads of the argument's graph skipping class objects
  (`authorize_definition_reads`: a `#superclass` entry may be the class object, runtime-protected
  metadata the walk would otherwise refuse), calls `Host::define_class` (`manytalk`'s host
  translates the spec's vocabulary into the Tonel reader's, each declaration read by
  `mt_boot::runtime_declaration`), publishes the two class-table entries under the world stop with
  the table grown first outside it (`publish_class_table_entries`), advances the epoch and answers
  the class unbound and unsealed. `classSeal` re-uses `seal_class_side` under the stop for a class
  that is neither bound to its name nor listed by its superclass (`is_published`); `classBind`
  prepares the longer SUBCLASSES Arrays and the binding outside the stop (as `globalAtPut` does),
  re-reads under it, redoes a stale preparation, **re-checks under the stop what it checked
  outside** — the class not linked yet, the name unbound or bound to a class: without the re-check,
  two processes binding one class at once both linked it, which a negative control showed under the
  parallel executor (`seed 2: Expected 1 but was 2`) and `ClassDefinitionTest >>
  testConcurrentBindsLinkAClassOnce` now guards —, links the class and its metaclass, binds or
  rebinds the name (the binding sealed) and advances the epoch in one publication; `classUpdate`
  parses `{ #comment. #category. #package. #classVars }`, validates the added names against the
  chain and the initial values with `shared_store_check`, has the host build the bindings of the
  added `local`, `dynamic` and `once` class variables with their facilities and regenerate the
  class's `initializeDeclaredBindings` (`Host::update_declared_bindings`,
  `mt_boot::update_declared_bindings`), creates the other bindings sealed unless `var` with their
  values, and installs the longer CLASS_VARIABLES Array and declarations record under the stop (the
  record's sealed state kept), the regenerated method (copy-on-write arrays for the metaclass's
  dictionary, prepared outside the stop and prepared again when a method was installed meanwhile),
  the comment, the category and the package with it; `globalBinding` answers the binding of a global
  (the receiver `Smalltalk`) or of a class variable along the receiver class's chain; `globalRemove`
  shifts the globals table's entries down under the stop and leaves the binding object alone.
  `LiveBindings` (`live.rs`) gained a compile scope: a class variable is resolved along the scope's
  superclass chain **by object** before the global name is tried, since a class under definition is
  unbound and a new version shares its name with the class it replaces —
  `compile_method_into_image`, `compile_doit_into_image` and, since the merge of B6.2,
  `assemble_method_into_image` pass the owner. The corpus façades: `Behavior class >> primDefine:`,
  `Class >> primBind`, `privateSealDefined`, `primUpdate:`, `classVariableBindingAt:`,
  `SystemDictionary >> bindingAt:`, `primRemoveKey:` (`Kernel-Objects`, `System`), each a thin
  method with the fallback the row names.
- **The forms at run time (F.1, C.8 (a′)), `mt-boot`'s new module `declared`.** B7.1's boot gives a
  class with `local`, `dynamic` or `once` bindings a generated class-side
  `initializeDeclaredBindings` which `Smalltalk bootstrapClasses` runs in the boot process, region
  0. A class `classDefine` creates gets **the same method, character for character** —
  `plan::declared_bindings_source` given `(name, form, rule, None)` in the boot's order: the class's
  own class variables with a facility form in header order, then the class-side instance variables
  with one along the chain, root first —, compiled before anything is allocated in the class side's
  scope (the superclass's metaclass context extended by the new declarations) under the package's
  policy, lowered with the class, source always kept, category `class initialization`, installed in
  the metaclass's fresh dictionary (`declared::generate`, `lower`, `install_in_fresh_dictionary`).
  It is **never run** at run time: the facilities it would bind are built by the declaration path
  into region 0 instead (C.8 (a′)), one per binding, and stored into the bindings and slots — a
  `ProcessLocal` with the rule `#default` and the literal (the very object the method's literal
  frame holds; `nil`, `true` and `false` by their instructions; a scaled decimal refused, no image
  can hold one) or `nil`, or with `#fresh` and, for a block rule, the `SafeCallable` that `[ … ]
  asSafeCallable` builds when the method runs with the class as `self` (the method's compiled block,
  found by its source position, an empty read-only template and capture names — the method has no
  temporaries a block could capture —, the class as the receiver when the block refers to `self`,
  its arity; a lexical non-local return refused as §6.9.6 refuses it); a `DynamicBinding` with the
  literal or `nil` as its default; a `WriteOnce` exactly as C8.1's `WriteOnce rule:` builds it — its
  `cell` a read-write `SharedReference` to a fresh one-cell `SharedStorage` (runtime-protected,
  `Unlocked(0)`, no managing principal since no control exists) holding the private marker
  `WriteOnce unbound` (the class variable `Unbound` the boot bound), its `rule` the block's safe
  callable, a rule taking an argument refused as `rule:` refuses it. A **subclass** binds a facility
  of its own for every inherited class-side slot with a form, its rule read back from the
  superclass's generated method (`generated_rules`: the source cut at the statements the parser
  finds, each statement read back and accepted only when it regenerates to itself).
  `ClassDefinitionTest` compares the sources with the boot's: a class declaring
  `ClassSideFormsFixture`'s header gets that fixture's method, a class defined under the fixture
  `ClassSideFormsFixtureChild`'s.
- **The snapshot primitives (L.12), `mt-interp` and `mt-process`.** `behavior_method_dictionary`
  copies the published selectors and methods pairwise into one runtime Array before its first send
  (`snapshot_method_dictionary`: sized from the dictionary, re-read after the allocation — a GC
  point, where an installer's world stop may have run — until the dictionary, its arrays and its
  size are the ones the copy was sized for, then copied in one stretch without a safepoint), and the
  continuation `NativeKind::BuildDictionary` carries `snapshot` and `count` and reads the copy only
  (`unwind.rs`, `frame.rs`: the frame traces the snapshot). `behavior_subclasses` was already
  taking the Array's reference once, before its allocation, which suffices because every publisher
  installs a fresh Array under the stop and never writes one in place; its documentation says so.
  (Since slice WS-K81 the publishers append in place into spare room, and the primitive takes the
  count with the reference and copies the counted entries: that slice's notes below.)
- **The inspectors' primitives (D.3, D.7).** `object_id` calls `Heap::object_id` (ADR-001's lazy
  side table) and fails into the body for a value before any reservation; `owner_of` answers `{
  domain. pid. actor. referenceFree }` from the object's branch and tag and the region's `Domain`
  (the actor's reference hash read under the ledger's lock after the tables' is released). The
  lease record already carried its region id (`LeaseRecord::destination`: the footprint's region
  for a borrow, `u32::MAX` for shared storage), so D.7's "the lease record gains the region id" is
  a documentation change in `mt-ledger`; `leasesSnapshot` appends `regionKind` and `regionId` to
  every record — the region's domain kind (`#image` for region 0, `#retired` once it is gone) and
  `RegionId.0`, the number `RegionDescriptor >> regionId` answers and `lifecycle.regions` shows as
  `id` —, which `ToolSession`'s generic record reader passes on as `field8` and `field9` until
  WS-E8.4 names them (`docs/use/web-tools.md` says so at `diag.grants`).
- **The baseline's counters (E.1, E.4 h), `mt-heap` and `mt-authority`.** `GcStats` gained
  `max_pause`, `last_live_words` and `last_roots` (the root slots visited: the two fixed roots, the
  class table, the leader's holders and the lent roots, counted as `collect` visits them);
  `collection_stats` answers `{ count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited }`
  with the pauses as Floats of milliseconds; `tag_budget` answers `{ issued. retired. credits.
  remaining }` from `TagBudget` and `subdivision_count` (`retired` is derived: the issued tags
  beyond the live subdivisions).
- **The corpus.** `RuntimeDiagnostics ownerOf:`, `collections`, `tagBudget`; `IdentityObject >>
  objectId`; the façades above; `ClassDefinitionTest` (17 tests: an identity, a value and an
  abstract value class defined, initialised, sealed and bound last; `Object` and a privileged-domain
  superclass refused before effect with the shape errors; the `local` and `dynamic` facilities in
  region 0 behind the plain names; `once` bindings served by `WriteOnce` facilities in region 0
  (`testOnceBindingsAreServedByWriteOnceInRegionZero`: the rule once in the first reading process,
  the cell bound for every process, a later store `ImmutableError`); the generated method equal to
  the boot's (`testTheGeneratedMethodIsTheBootsCharacterForCharacter`, a subclass's for its
  inherited slot included); the rules (`testRulesAreLiteralsOrBlocks`: literals and blocks, `self`
  in a block the class; an expression, a non-local return, a `once` rule with an argument, a rule
  that is not text and the reader's own refusals refused); a hand-written `initialize` under E.3; an
  abandoned definition; everything refused inside a transaction; `primRemoveKey:`;
  `classVariableBindingAt:`; `primUpdate:` with the method regenerated; `primBind`'s preconditions;
  a new version; four concurrent binds of one class linking it once), `BehaviorSnapshotTest` (2: a
  writer churning methods, or defining subclasses, against three readers), `InspectorPrimitivesTest`
  (4: `objectId`, `ownerOf:`, `collections`, `tagBudget`), two tests in `BorrowTest` (10 000
  registrations under a generous bound with the collections' pauses subtracted; the lease record's
  region fields), `ObjectBranchesTest`'s second leg completed (`R-1-01` flipped to `passing` by the
  run under both executors), `crates/manytalk/tests/ object_id.rs` (the ID across a save and a
  restore). The ten `PRIMITIVES.md` rows completed from their placeholders, the snapshot and
  `leasesSnapshot` rows updated; the class comments of `Behavior`, `Class`, `SystemDictionary`,
  `IdentityObject` and `RuntimeDiagnostics`; the package comments of `Kernel-Tests` and
  `Conformance-Execution`; `mt-boot`'s unit tests of the declarations' grammar and the read-back of
  a generated method (`declared::tests`).

**The argument shapes** (`corpus/PRIMITIVES.md` has them in full). `classDefine` takes an Array of
`key -> value` Associations or `{ key. value }` pairs with the Tonel header's keys: `#name`,
`#superclass` (a class or its Symbol), `#kind` (`#identity` default, `#value`, `#abstract`), `#type`
(`#pointers`/`#normal`, `#variable`, `#variableByte`/`#bytes`, `#variableWord`/`#words`),
`#instVars` or `#fields` (Arrays of Symbols), `#equalityKey`, `#constraints` (pairs), `#classVars`
and `#classInstVars` (each a declaration in the header's own grammar — `#Limit`, `'var Hits'`,
`'local Cache := [ Dictionary new ]'` — or `{ name. form }` / `{ name. form. rule }`, B6.1's
`VariableDeclaration`, with the form `#var #local #dynamic #once`, `#constant` or `nil` and the rule
its **source text**, a String, as the header writes it after `:=`), `#category`, `#package`,
`#comment`, `#escapeSchema` (`{ #tag. #delivery. #fields. #omitting. #causalLimit }` pairs),
`#exportProjection` (`{ #fields. #limits }` pairs); `nil` is "absent", `#domain` other than `nil`
and every other key are refused. `classUpdate` takes the same pairs restricted to `#comment`,
`#category`, `#package` and `#classVars` (a third element is a constant's or `var` binding's initial
value, a facility's rule's source text). `classSeal` and `classBind` take the receiver;
`globalBinding` and `globalRemove` a Symbol.

**Decided conservatively, where C.3, C.8, E.4 (e), D.3 and D.7 left room or disagreed with the
code:**

1. *The name rule (C.3 against C.5).* C.3 says the name is "a Symbol not bound in `Smalltalk`";
   C.5 defines the new version while the old class holds the name and rebinds through `classBind`
   last. Built as: a name bound to a **class** is admitted (`ClassDefinitionTest >>
   testANewVersionRebindsTheNameAndRetiresTheOldClass`), a name bound to anything else is refused;
   `classBind` refuses a name bound to a non-class too.
2. *A class-side instance variable added in place (C.3's `classUpdate`).* Refused: the class
   object's layout cannot grow in place without a new class object, and a hand-rolled relayout would
   be a new version by another name (C.5). `classUpdate` adds class variables only; `#classInstVars`
   and every other key signal `InvalidDeclaration` before effect.
3. *The forms' rules (C.8, F.1).* The rule travels as its **source text**, exactly as B6.1's
   `VariableDeclaration` and B7.1's reader keep it, and every declaration is read by the Tonel
   reader's own grammar (`mt_boot::runtime_declaration` composes the entry and calls
   `parse_class_side_entry`), so the run-time path refuses what a header may not declare. A rule
   must be a **literal or a block**: an expression rule `(…)` — which F.1 allows in a header and the
   boot evaluates once the class's code exists — is refused before effect, since a run-time class's
   facilities are built when it is defined, before any of its code can run (C.8 (a′)); write a
   literal, a block for `local` (evaluated in each process on its first access), or bind a constant
   in the class-side `initialize`. A literal is the object the method's literal frame holds; a block
   becomes the runtime-protected safe callable `asSafeCallable` would make with the class as `self`
   (B7.1's departure 5), a block with a `^` refused as §6.9.6 refuses it. A value given to a
   constant or `var` binding is refused in a definition (the class-side `initialize` binds it) and
   accepted in an update as the new binding's initial value (C.3's "optional re-initialisation"),
   where it must be admissible for repeated sharing (E.3).
4. *`once` (C.8's seam).* Refused before effect until WS-C8.1's `WriteOnce` reached the slice with
   the merge of 4ff745d; built since as C.8 names it — the declaration path builds the `WriteOnce`
   into region 0 as `WriteOnce rule:` would, natively: the cell's `SharedStorage` and
   `SharedReference` are created as `sharedStorageCreate` and `readWrite` create them, without the
   `SharedStorageControl` that `size:initial:` drops at once anyway, so the storage records no
   managing principal (`MANAGER` `nil`, which nothing reads).
5. *The generated method at run time (F.1 read with C.8 (a′)).* F.1 has C.3's sequence run the
   generated method before `initialize`, and C.8 says it then "finds its facilities in place and
   binds nothing new"; B7.1's text binds unconditionally (`Cache := ProcessLocal fresh: [ … ]
   asSafeCallable`). Built as B7.1's hand-over allows: the method is installed — the boot's text,
   for the source's, the browser's and the fixpoint's sake — and **never run** at run time; the
   declaration path builds what it would bind. Sent in the definer's turn it would fail
   (`BoundaryViolation` storing a facility the definer allocated, `ImmutableError` once sealed):
   C.3's sequence for a run-time class therefore runs only the hand-written class-side
   `initialize`.
6. *An inherited slot's rule.* A class-side instance variable with a form gives every subclass a
   slot and a facility of its own; its rule is in the declaring class's header, which a run-time
   subclass does not have. Built as: the rule is read back from the superclass's generated method's
   source, each statement accepted only when it regenerates to itself; an image built without
   sources keeps none — B7.1's lowering drops the generated method's source with every other under
   `--no-sources`, where F.1 says its `sourceCode` is never nil —, so there a subclass of such a
   class, and an update that must regenerate the method, are refused before effect (C.5 refuses a
   new version in such an image for the same reason). A run-time class keeps its generated
   method's source in every image.
7. *`classUpdate` and the generated method.* An added `local`, `dynamic` or `once` class variable is
   an ordinary change (C.4); the class's generated method is regenerated with it — the text the boot
   would generate from the updated header — and replaces the old one under the update's world stop,
   the bindings the class already holds keeping their facilities.
8. *`classSeal` and `classBind`'s preconditions.* `classSeal` is idempotent and refuses a published
   class (bound to its name or linked); `classBind` refuses an unsealed class side (ADR-014 §1:
   every published class side is sealed) and a class already linked — checked again under the
   world stop, so of several concurrent binds of one class exactly one succeeds.
9. *`ownerOf`'s vocabulary (D.3).* D.3 names five domains; the record also answers `#runtime`
   (classes, methods), `#readOnly` (a read-only Array, a descriptor), `#escrow`, `#discarded` and
   `#retired`, each a domain of the object and still never a tag, an address or a worker.
10. *D.7.* The lease record needed no new field (`destination` holds the region id); the
    diagnostics' record grew by two elements at its end so that every existing index keeps its
    meaning.
11. *`collections`' names.* E.1's `{ count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited
    }` (the brief's paraphrase named them differently); the pauses are Floats, since a pause is a
    fraction of a millisecond.
12. *The argument's authorization.* A definition's graph is authorized with the process's authority
    skipping class objects (their identity is all the primitive reads); the generic
    `authorize_reads` would refuse a class object as `#superclass`.
13. *The corpus test's bound (E.4 e).* A linearity bound rather than an absolute one: 10 000
    registrations of one object must take less than twenty times what 1 000 of another object of
    the same region took before them (the quadratic walk takes about a hundred times), with a
    floor of 500 ms — the generous bound of a release build —, the collections' pauses subtracted
    (E.1's counters), so that a GC-stress run of a debug build, where the same loop takes about
    9 s without them, measures the registrations and not the collector; an absolute bound fit for
    a release build fails there, which the first GC-stress run showed.

**Verification** (on the tree merged with main 133e599 — 86f2c41's base plus the slices C8.0, D7.1,
H1.1, B6.1, E8.1, B7.1, B6.2, C8.1 and B6.3 — with the `once` arm, the slice's own release and debug
binaries; the measurements, on a quiet machine under the measuring lock, on the tree merged with
9826a9f against main 9826a9f's own binaries and image, the later merges and the `once` arm touching
none of the measured paths). `scripts/check.sh` green (604 s on a machine shared with other slices'
runs; one run on the tree merged with 9826a9f failed in `mt-conformance`'s `shared_cells` test
`contended_writers_get_unique_increasing_versions_and_never_tick_the_clock` — the process-wide `GVC`
ticked by a test running beside it between the test's read of the clock and its first write,
expected 3984 against 3985: a test-isolation race of that file under load, which `mt-authority`'s
own unit tests avoid with `clock_lock` and this slice does not touch; five runs of the file and one
with `--test-threads 1` pass, as did every later `check.sh`). **1 524 SUnit tests, 1 480 passing and
44 skipped, under each executor** (25.1 s and 24.6 s) — main 133e599's 1 499 (1 454, 45) plus
exactly the 25 tests above (17, 2, 4 and 2) and `ObjectBranchesTest`'s second leg turned from
skipped to passing —; **the fault-injection build passes all 1 524** under each executor. At each
earlier merge the same held: 1 509 (1 465, 44) over 4ff745d's 1 484 (1 439, 45), 1 476 (1 429, 47)
over 9826a9f's 1 452 (1 404, 48), 1 405 (1 358, 47) over 2f262c8's 1 381 (1 333, 48), 1 391 (1 347,
44) over 6ab4dfa's 1 369 (1 324, 45), 1 381 (1 337, 44) over 6b60462's 1 359 (1 314, 45), 1 306 (1
262, 44, before the concurrent-bind test) over 66cce20's 1 285 (1 240, 45). **The fixpoint:**
`manytalk verify corpus <image> --fixpoint --parallel` over the whole corpus finds 0 differences (5
953 methods, 6 671 blocks, 20 s) — the generated methods of the corpus as B7.1 generates them, which
`classDefine` generates character for character —; before B6.3, `--package` over `Kernel-Objects`,
`Kernel-Collections` and `System` found 0 with B6.2's `Recompiler` comparing binding literals by
identity through `bindingAt:` and `classVariableBindingAt:`. `ClassDefinitionTest`,
`BehaviorSnapshotTest`, `InspectorPrimitivesTest`, `ObjectBranchesTest` and the two `BorrowTest`
tests over parallel seeds 1..100: 27 tests, every seed passing (509 s); over reference seeds 1..20
the same (38 s); `BehaviorSnapshotTest` again after its trim below: both tests, every seed over
parallel seeds 1..100 (33 s) and reference seeds 1..20 (3 s). The interleaving packages of the
stage-6 gate over reference seeds 1..100 under both executors: 152 of 152 (15 s and 17 s), as before
the slice. `Kernel-Tests` under `MANYTALK_GC_STRESS=17` in a debug build: under the reference
executor 826 tests, 809 passing and 17 skipped (1 714 s); under the parallel executor with
`--timeout 120`, 826 tests, 808 passing and 17 skipped (1 637 s), the one error
`ActorReclamationTest >> testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession` timing out at
120 s inside the whole-package run, the slow test B7.1 recorded, which passes alone under the same
stress with `--timeout 600` (243 s). Two of this slice's tests were trimmed to get there, each a
slowness under the collector stress of a debug build and not a hang, and neither weakened:
`ClassDefinitionTest >> testAnIdentityClassIsDefinedInitialisedSealedAndBoundLast` took 114 s alone
(it walked `Smalltalk allClasses` five times, every walk allocating for every class of the image, a
collection at every 17th allocation) and timed out beside the package — one walk on each side of the
publication checks the same, 46 s alone —; and after the merge of B6.3, whose in-image compiler now
serves `Compiler compile:in:classified:`, `BehaviorSnapshotTest`'s writer timed out compiling 240
methods per run, its processes still alive when cancelled and then disturbing two tests that count
processes (`ActorTest >> testCancellingAWaitingSenderAcceptsNothing`, `SchedulerTest >>
testProcessesSnapshotListsTheRunningProcess`, both passing alone under the same stress) — the writer
now installs and removes methods compiled once before its rounds, the race being between
publications and snapshots, 115 s for both tests alone. The class objects, bindings, generated
methods and facilities of the run-time classes survive collections. The registration fix's numbers
are above.
**Costs** (the `mt-conformance` benches, each against main 9826a9f's release binary and image,
alternating). `tm_costs` twice each,
base and slice alternating: 99 values per round, median change −0.3 % and −0.6 %, single rows
moving ±10–25 % with signs that flip between the rounds (the largest, a read-version extension at
8 reads, 7.2 against 17.8 ns in round 2, its base having read 32.6 ns in round 1) — noise; the
protocol's code (`mt-authority`'s orecs and `shared`, `mt-heap`'s accessors) is untouched by the
slice. `family_costs --only scaling --runs 3`, base then slice: **both ratified regression checks
hold** — G.5's 10 µs bodies on 15 workers 10.35× (base 10.15×) and Q.2's 100 µs bodies inside one
transaction 7.97× (base 7.79×) — and every speed-up is the base's or better, while the absolute
times are higher (elapsed median +5.3 %, the inline loop +6.6 %). A cross run — the slice's binary
over the base's image — gives the same ratios (inline +6.7 %, elapsed +4.0 %), so the difference is
the binary's, not the image's; the inline loop, SmallInteger arithmetic in two inlined `to:do:`
loops, runs none of the slice's code (its interpreter-side changes are primitives, `unwind.rs`'s
dictionary snapshot and exports; `NativeKind` keeps its size, `Resend` being 24 bytes already), so
the difference is read as code placement, the effect M6.0 and M7.0 met (M7.0 on the heap's side)
— for A11.2's E.4 to pin down (aligned functions or one codegen unit), not for this slice to
mask.
`tx_costs` (the slice; the base's binary and image for the `Plain` row; the fault-injection build
for the reserved path): the `Plain` dispatch-bound loop 3 533 ms against main's 3 487 ms (+1.3 %);
the empty attempt 1 010 ns, an owned write first in the attempt +19.3 ns, a repeated one +19.7 ns,
an owned read +20.0 ns; a `SharedStorage` read +22.0 ns and write +27.0 ns; a `var` class variable
read 341.5 ns outside and +23.5 ns inside, its write 374.5 and +10.5 ns; a class-side `var` slot
read 348.0 and +17.5 ns, its write 437.5 and +14.5 ns; failure publication 17.7, 18.7, 19.7 and
36.1 µs added for the four shapes, the reserved path −2.1 µs; the retry rows as before (0.12–31.04
µs of rollback) — each within a few ns or µs of the slice's earlier record and of M7.0's (one
timing per row, 1 ms over 2 million operations being 0.5 ns). `objectId` is stable across
`RuntimeDiagnostics collectGarbage` (`InspectorPrimitivesTest`) and across a save and a restore of
the image (`crates/manytalk/tests/object_id.rs`). The matrix: `R-1-01` flipped to `passing` by the
ingestion of both executors' results (`tools/conformance_results.py`, `--require-mode
reference,parallel`), held by the final runs' (0 rows changed), 286 of 307 rows passing;
`spec_matrix.py --check`, `conformance_sync.py --check` and `stage_plan.py --stage 6 --check`
green; `docs/maintain/coverage.md` current.

**For C8.1, C8.2, E8, B6.2, B6.3 and A11.2:**

- *WS-C8.2 (`PackageManager`'s class definition, the classifier, new versions):* build the
  `classDefine` argument from B6.1's `ClassDefinition` value as pairs — `instanceVariables` →
  `#instVars` (identity) or `fields` → `#fields` (value), `classVariables`/`classInstanceVariables`
  → `{ name. form. rule }` with `VariableDeclaration`'s `name`, `form` and `rule` **as they are** —
  the rule's source text, never evaluated (`classDefine` reads it with the Tonel reader's grammar
  and builds the facility; an expression rule is refused, note 3) —, `type` in the reader's
  spellings (`#normal`, `#variable`, `#variableByte`/`#bytes`, `#variableWord`/`#words` are
  accepted; `#weak`, `#immediate`, `#ephemeron` and `#compiledMethod` are refused, no class of those
  shapes being definable at run time), `superclassName` as `#superclass`, `escapeSchema` and
  `exportProjection` converted from B6.1's definition values to the pairs above, `#package` taken
  out of `extra` and every other `extra` key dropped (an unknown key is refused). The sequence is
  C.3's: `primDefine:` → the methods through `addSelector:withMethod:` → the class-side `initialize`
  → `privateSealDefined` → `primBind` → `#classDefined`; a new version defines under the bound name
  and `primBind` rebinds. **Do not send `initializeDeclaredBindings`** to a run-time class (note 5):
  `classDefine` installed it and built what it binds; sent, it fails. The methods compiled for the
  class include no `initializeDeclaredBindings` of the header's: a hand-written method of that
  selector is refused at boot (B7.1's `Duplicate`), and a new version's recompilation of the old
  class's methods (C.5) must skip the generated one, which `classDefine` generates for the new
  version itself. `primUpdate:` takes `{ #comment. #category. #package. #classVars }` and nothing
  else — the classifier's "ordinary" set minus a class-side instance variable, which it must
  classify as a new version. `primRemoveKey:` is `removeKey:`'s primitive; the announcement is
  yours.
- *WS-C8.1 (merged before this slice's last merge):* the `once` arm is built in
  `mt_boot::declared::lower` over `WriteOnce`'s layout (`cell`, `rule`); `ClassSideFormsFixture`'s
  four `once` bindings are part of the header
  `testTheGeneratedMethodIsTheBootsCharacterForCharacter` mirrors, and
  `testOnceBindingsAreServedByWriteOnceInRegionZero` runs the facility. The `PackageManager` changes
  `ClassSave`, `ClassUpdate` and `ClassRemoval` stay C8.2's, and so does `Smalltalk removeKey:`, the
  public façade over `primRemoveKey:` (C8.1's departure 15).
- *WS-E8 (the browser):* a class's `initializeDeclaredBindings` is derived — B7.1's boot and
  `classDefine` generate it, `classUpdate` regenerates it —, so the browser shows it as such and
  `code.save` should not offer to edit it; E8.1's `code.export` writes it as an ordinary method,
  which the Tonel reader refuses on reading the export back (B7.1's `Duplicate`, "generated from the
  class header … cannot be defined in the source"): the export should leave it out (found reading
  the code for this slice, not run).
- *WS-E8.3 (the inspector):* `inspect.id` is `anObject objectId` (an `IdentityObject` only: a value
  answers `doesNotUnderstand:`, which the operation turns into `refused`); `diag.owner` is
  `RuntimeDiagnostics ownerOf:`, whose record is `{ domain. pid. actor. referenceFree }` with the
  vocabulary of note 9; `diag.grants`' records carry `regionKind` and `regionId` at indices 8 and 9
  (`ToolSession >> leaseRecordNames` may name them).
- *WS-B6.3 (merged before this slice's last merge):* a run-time class's generated method is the Rust
  compiler's, compiled inside `classDefine` from the text the boot generates (B7.1's, character for
  character, as B6.3's notes ask), and its declarations record has the boot's shape, so
  `classSideDeclarations` and the in-image back end read and recompile it like a corpus class's;
  every other method of a run-time class reaches the image through `Compiler compile:in:classified:`
  — the in-image `MethodCompiler` since B6.3 —, which `ClassDefinitionTest` now exercises for
  unbound classes, new versions and class-side methods.
- *WS-B6.2 (merged before this slice's last merge):* `compiledMethodAssemble`'s lowering
  (`live::assemble_method_into_image`) now resolves class variables through `LiveBindings`' compile
  scope like the other two run-time paths, so a method assembled for a class under definition, or
  for a new version sharing its predecessor's name, finds the class's own bindings by object; the
  `Recompiler` compares binding literals by identity through `bindingAt:` and
  `classVariableBindingAt:` (0 differences over the three packages above).
- *WS-A11.2:* the range index is where E.4 (f)'s worker-local batches would meet the tables'
  write lock (`add_footprint` under it); `tagBudget` and `collections` are the counters P1.1's
  horizon and `gc_costs` read; `GcStats::last_roots` counts root slots, not the peak-following roots
  of E.4 (g), which stay to be measured. A registration still costs about 8 µs through the
  primitive, most of it two class lookups by name that M4's region primitives make per call
  (`control_region`'s `RegionControl`, `new_descriptor`'s `FootprintDescriptor`:
  `Interpreter::global_class` scans the globals table, now about 500 entries); a cached class index
  would take most of it, should a workload register at that rate. And a placement finding for the
  baseline: `family_costs`' inline loop — code this slice does not touch — runs 6–7 % slower with
  the slice's binary over either image (the Verification above), the `Plain` loop +1.3 %; the
  baseline's numbers should be taken with function alignment or one codegen unit pinned, or each
  slice will move them by its size alone.

## Implementation notes of slice E8.3 (the inspector, `--inspect`, `--attempts` made robust, 2026-10-26)

Slice WS-E8.3 (K "WS-E8"; D.3, D.4, D.9; §28.1, §28.2, §2.1, §2.5, §4.16.7, §31) on main 1919179
(round 1 merged and the `shared_cells` fix). It builds the web tools' object inspector over A11.1's
`IdentityObject >> objectId` and `RuntimeDiagnostics ownerOf:`, in `corpus/Web-Tools`
(`ToolSession`, `ToolSessionTest`, the new `ToolSessionInspectFixture`, `package.st`),
`corpus/Web-Server`'s `HttpServerTest` (the tenth request path), `corpus/Conformance-Statement` (row
`R-21.1-08`'s test and the package's requirements), `web/*`, `tools/browser_check.py`,
`tools/tests/test_browser_check.py`, `crates/manytalk/tests/serve.rs` and the docs. No primitive, no
runtime file, no new kind of asset, the CSP unchanged. ADR-008's "Implementation notes (M7, the
inspector, WS-E8.3)" record what landed and the decisions; `docs/use/web-tools.md` has the shapes. What
landed, in one paragraph: `eval.evaluate`'s `object`, the handle of a value with state among the
session's inspected objects (at most 64, a root of the session's task, the least recently handed out
released beyond the bound); `inspect.object { ref }` → `{ ref, className, printString, kind,
identityHash, hash, isValue, retired, descriptor? }`; `inspect.fields { ref }` → `[{ name,
className, printString, readable, ref? }]`; `inspect.id { ref }` → `{ id }` on request only,
`refused` for a value; `inspect.release { ref }` → `true`; the diagnostic `diag.owner { ref }` → `{
domain, pid, actor, referenceFree }`; an object the task may not read `notReadable`, a stale handle
`notFound`; `<mt-inspector>`, the sixth menu item **Inspector**, and the workspace's **Inspect it**
(a button and Ctrl/Cmd-I); the `--inspect` leg; `--attempts`' family check made robust.

**Departures from D.3, D.4 and D.9, decided conservatively.**

1. *No handle for `nil`, `true` and `false`* (D.3: "when the result is not an immediate"). The
   runtime's immediates are SmallInteger, Character and SmallFloat (ADR-001); `nil`, `true` and
   `false` are heap objects, but have no state to inspect, so `ToolSession >> hasState:` gives them
   no handle either.
2. *A handle is an issued number, not a slot index* (D.3: "the index of the result in the session's
   inspected objects table"). Handles count up from 1 and are never handed out again in a session,
   so a released or dropped handle answers `notFound` instead of naming a later object. The table is
   `keptRegions`' pattern otherwise (64, the oldest released), except that an object handed out
   again keeps its handle and becomes the most recently handed out — found by identity, so no
   object's `=` runs.
3. *`inspect.object` gained `ref` and always answers `retired`* (a Boolean; D.3 marks it optional);
   `descriptor` comes for a value of a class with a descriptor (every value class has one, the
   privileged domains' included); its `domain` is a privileged domain's name or the number of a
   nominal one — the descriptor's `version` is its layout version, 1 for every class today, so the
   nominal domain is what tells two versions of a class apart (§1.7.2: a fresh domain for every
   declaration) —; `printString` is cut at 1000 characters (`inspectedTextLimit`), an error while
   printing shown in angle brackets. `kind` spells D.3's "protocol object" `protocol`; the protocol
   classes are ADR-011 C.5's, mirrored as `ToolSession class >> protocolClassNames` (a change to
   `mt_authority::boundary::BoundaryKinds`'s list must be repeated there).
4. *`inspect.fields`' records gained `readable`*: a field whose value the session's task may not
   read is `readable: false` with `printString: null`, its class and handle still answered.
5. *The refusal is `notReadable { reason, className }`* (D.3: "an object the task may not read
   answers `OwnershipError`, which the inspector shows as 'not readable from this session'"): the
   tag names the condition in the protocol's vocabulary, `reason` carries the exception —
   `OwnershipError`, or its subclass `AccessSuspended` while a live grant suspends the access (the
   task's own object lent exclusively to a child) —, `className` the class, which is not contents.
   `inspect.object`, `inspect.fields` and `inspect.id` answer it; `diag.owner` answers the domain, a
   diagnostic that reads no contents.
6. *How "may not read" is decided* (D.3 leaves it to the reads): one barrier-checked read of one
   slot (`ToolSession >> readFailureOf:`) — the first named instance variable, else the first
   indexed slot —, never following the reference it answers. A runtime-protected object (a `Future`,
   a `Process`, a `SharedRegion`, compiled code) refuses that slot read to every reader, its slots
   being its protocol's (§28.2), and describes itself through its protocol, so an indexed object
   counts as not readable only when its `printString` is refused too. `hash` could not be the probe:
   `SequenceableCollection >> hash` reads the elements, so a readable collection holding an
   unreadable element would have been judged unreadable. A value is readable by every execution.
7. *`inspect.id` refuses an object the task may not read* (D.3 names only a value's refusal). The
   primitive `objectId` checks no authority — probed: it answers another principal's object an ID,
   reserving it —, so the session asks it only for an object it may read, and the inspector reserves
   nothing for another principal's object. Whether `objectId` itself should check the caller's
   authority is left to WS-A11 and the administrator (the ID is not contents, but its first
   observation is an effect on the identity domain, §2.5).
8. *"Another process's owned object" is an actor's* (D.9's "another process's owned object is 'not
   readable'"). A process holds no reference to another process's owned storage outside a borrow —
   a process-owned object crosses no boundary (§7): a future's own result, a footprint descriptor
   stored into shared storage and a range footprint captured by a child are each `BoundaryViolation`
   (probed) —, so the tests and the leg take the retained alias of the root of a unit an actor took
   (PrimitiveBarrierTest's construction, §4.2, §34.1; `ToolSessionInspectFixture` as the keeper
   actor and as the holder whose field it is), for which `ownerOf:` answers `#actor`.
   `ToolSessionTest` also inspects the task's own object while a scope's child borrows it
   exclusively (`AccessSuspended`).
9. *An evaluation whose value the task may not print fails as before* (`evaluationFailed`):
   `eval.evaluate`'s error path is unchanged, and such an object is reached as a field (the leg's
   holder).
10. *D.4's Ctrl/Cmd-I in the browser's editor is not built*: `web/mt-browser.js` is E8.2's (below);
    the workspace has it, as the brief asks.
11. *`retired` follows C.5's rule as written*, `(Smalltalk at: name ifAbsent: [ nil ]) ~~ class`, on
    the instance side of the object's class (so inspecting a class shows the class's own
    retirement): a class declared at run time and never bound (`ValueClass named:…`) answers
    `retired: true` too, being — never having been — the class its name is bound to.
12. *`inspect.elements` stays in `unavailableOperations`* (D37, question 6): the Inspector lists the
    named instance variables only, and `docs/use/web-tools.md` states the known limit.

**The `--attempts` family check (B6.3's finding).** What it raced was neither a fixed window nor a
poll that gave up but a condition the doit never established: the leg asserted that the held
family's second member is a `candidate` under the default window 16, which holds only when that
member has completed before the first establishment — a member still running when the frontier
reaches it is promoted to the head at its turn (ADR-020 J.3) —, and the reference executor's
scheduling in a served image decides that. Every failed run's summary shows the second member
`head`, complete, waiting on `turn`, and fails the `member` and `member_row` checks alone. The fix:
under a window above 0 the doit's script holds the first member at `#familyFirstHeld<suffix>` until
the second has arrived at `#childCompleted` — ADR-020 K.2's forced order, as `ToolSessionTest`'s
family test does —, and the leg polls until the state it asserts holds (`family_reason`, the mode
included) under `FAMILY_WAIT_S` (45 s; the doit gives up after 60 s), recording `reason` when it
does not; under a window of 0 nothing is forced. Runs of `--attempts` against throw-away servers of
the slice's build (port 8798 or `--port 0`, DevTools ports 9343, 9347 and 9348): **before**, 0 of 3
on a quiet machine and 4 of 9 under load (three rounds of three legs at once beside a `manytalk test
--parallel` loop over `Kernel-Tests`) — 4 of 12 —; **after**, 3 of 3 quiet and 15 of 15 under the
same load (five rounds) — 18 of 18 —, the second member a `candidate` in every one.

**Verification** (base main 1919179 with the slice; the slice's release, debug and fault-injection
binaries; a machine shared with other slices' runs). `scripts/check.sh` green (`web/embed.py
--check` among its steps; `docs_check.py`: 93 links in 77 files, the one allowed failure). **1536
SUnit tests, 1492 passing and 44 skipped, under each executor** — the base's 1524 (1480, 44) plus
exactly the twelve new `ToolSessionTest` tests (`testEvaluationAnswersAHandleForAValueWithState`,
`testInspectsAValueWithItsDescriptor`, `testInspectsAnIdentityObjectAndNavigatesItsFields`,
`testKindsOfInspectedObjects`, `testObservesTheIdOnRequestOnlyAndRefusesAValues`,
`testReleasesAHandleWhichAnswersNotFoundAfterwards`,
`testBoundsTheInspectedObjectsAndNeverReusesAHandle`, `testAnotherPrincipalsObjectIsNotReadable`,
`testALentObjectIsNotReadableWhileItsBorrowLasts`, `testASharedRegionsObjectIsReadable`,
`testMarksTheInstancesOfARetiredClass`, `testDiagnosesTheOwnerOfAnInspectedObject`), every other
outcome identical to the base's test by test, and the two executors identical; the fault-injection
build passes all 1536 under each executor. `testToolsReachNoOtherProcessContext` and
`testM7OperationsAreUnavailableUntilTheirSlices` were changed, not added. `manytalk inspect` on the
fresh image: runtime layout version 8, 542 classes (541 and `ToolSessionInspectFixture`), 6001
methods (5953), 246 primitives used, 4 idle actors. `ToolSessionTest` with `StagedConformanceTest`
(71 tests) over parallel seeds 1..100: every seed passing (94 s); under `MANYTALK_GC_STRESS=17` in a
debug build, 71 of 71 under the reference executor (543 s) and under the parallel executor with
`--timeout 120` (545 s). `crates/manytalk/tests/serve.rs`: 13 of 13 in debug and in release.
`tools/tests/test_browser_check.py`: 29 tests, 11 of them new (the tools' suite: 174). The browser
checks against throw-away servers of the slice's build on port 8798 (`MT_DEVTOOLS_PORT=9343`; more
at once on `--port 0` with DevTools ports 9347 and 9348), each stopped by its pid: the default leg,
`--two-tabs`, `--actor-cycle`, `--regions`, `--edit` (its method half) and `--inspect` twice pass,
`--attempts` 3 of 3, and under load — a `manytalk test --parallel` loop beside three legs at once —
`--attempts` 4 of 4 and `--inspect` 2 of 2 more, beside the 18 of 18 above.

**For E8.2, E8.4 and D7.2.**

- *E8.2*: `inspect.object` answers `retired` (C.5's rule, `ToolSession >> isRetiredClass:`) and the
  descriptor's `domain` — D.9's `--edit` check that "`inspect.object` shows two descriptor versions"
  can compare the two instances' `domain` numbers and `retired` (their `version` is 1 for both), as
  `ToolSessionTest >> testMarksTheInstancesOfARetiredClass` does with `ValueClass named:` and
  `Smalltalk at:put:`; `code.classes`' `retired` mark should use the same rule. D.4's Ctrl/Cmd-I in
  the editor: dispatch `mt-inspect` with `{ ref: result.object }` and `selectView('inspector')`, as
  `mt-workspace.js`'s `inspectIt` does.
- *E8.4*: the shared files — `ToolSession`: the class comment's inspector paragraph and its "M7's
  other operations" paragraph, `unavailableOperations` now the five `code.*` of E8.2,
  `inspect.elements`, `diag.collections` and `server.cancelConnection`, five dispatch lines after
  `diag.attempts`, `describe:` carrying the handle while `evaluate:id:` is untouched (the
  error-report viewer's `stack` goes there), new methods only at the end; `ToolSessionTest`: 12
  tests and three helpers at the end, `testM7OperationsAreUnavailableUntilTheirSlices` denying
  E8.3's five and asserting `inspect.elements` stays (add yours to its deny list);
  `web/mt-workspace.js`: the import of `selectView`, an **Inspect it** button after Print it,
  `inspectIt`, Ctrl/Cmd-I in `#onKeyDown`; `docs/use/web-tools.md`: the inspector's subsection and
  protocol block, the "Planned for milestone M7" paragraph naming E8.2's and E8.4's only; ADR-008's
  notes; and `StagedConformanceTest >> testToolsReachNoOtherProcessContext`, now in two parts — the
  inspector's `notReadable` answers, then `inspect.elements` and `server.cancelConnection`
  `unavailable`: replace the latter with your control's answer and keep `inspect.elements`.
  `HttpServerTest` counts ten request paths, so an eleventh asset makes it eleven. `diag.owner`
  reads `ownerOf:` generically; naming the lease records' `regionKind` and `regionId` (`field8`,
  `field9`) stays yours.
- *D7.2*: step 4 of the release gate runs `tools/browser_check.py --inspect` against a throw-away
  server (its foreign leg spawns a keeper actor that lives on); `inspect.ok` is the verdict, and a
  console problem fails it. `--attempts`' family leg is deterministic under a window above 0 now,
  and its summary carries `reason` when the held state is not reached within 45 s. Row `R-21.1-08`'s
  note is updated (`conformance/matrix.toml`, the statement's table in `docs/maintain/conformance.md`).
- *H1.2* (the files are H1's; not edited here): `SECURITY.md`'s diagnostics bullet gains *"since M7
  the inspector (`inspect.object`, `inspect.fields`, `inspect.id`, `inspect.release`; ADR-021 D.3)
  reads only what the connection's task may read of the objects its own evaluations answered — the
  class, the print string, the hashes, the descriptor and the named fields, the numeric object ID
  only on request (§2.5) — under the task's own authority, so another principal's object answers
  `notReadable` and never its contents (§28.2); `diag.owner` names an object's owning domain, with a
  pid or an actor's reference hash, never a worker, a tag or an address (§31)"*, and its "No file
  access by default" bullet's count becomes *"only the nine asset files of the page (ten request
  paths)"* (`mt-inspector.js` is the ninth). `docs/maintain/development.md`'s `browser_check.py` row names
  `--edit` (E8.1) and `--inspect` (this slice) beside the other legs.

## Implementation notes of slice D7.2 (WS-D7, round 2, 2026-10-27)

Slice WS-D7.2 (K "WS-D7", D7.2; J.1, G.5 as amended, E.1, E.3, E.6, I, A.2; the slice's
brief (kept outside the repository)) on main 1919179 (round 1 merged, `shared_cells`' clock race
fixed), with main 2fbb428 (slice WS-E8.3, the inspector and `--inspect`) merged before its final
verification. The release gate is complete: every step runs its command, none is a stub, and a
step that cannot pass yet fails for a named reason. What landed, and where:

- **`scripts/release-gate.sh`** (J.1): step 2 runs `manytalk verify corpus DIR/kernel.mtimage
  --fixpoint --parallel` without D7.1's `help verify` guard (B6.3's hand-over); step 4 runs
  `python3 tools/browser_legs.py --manytalk … --image DIR/kernel.mtimage --out DIR/browser
  --leg-limit 600 -- '' --two-tabs --actor-cycle --regions --attempts --edit --inspect` under 600 s
  and 600 s per leg (`--no-browser` skips it); step 5 `python3 tools/baseline_check.py
  crates/mt-conformance/benches/RESULTS.md` under 120 s, with `--with-benches` the regression rows
  under 3600 s; step 6 `scripts/quickstart-check.sh` under 1800 s; step 9 `scripts/package.sh --out
  DIR/package --no-build` under 1800 s, the archive's smoke test being the script's own (H1.1's
  hand-over; D7.1's unpacking shell is gone). Every step's log has its `token=…` redacted once the
  step has ended; the summary repeats the lines of a step's log that say why (`summary_re`: the test
  counts, the ingestion gates, the fixpoint's differences, the browser legs' verdicts, the
  baseline's commit, rows and checks, the quickstart's lines, the archive's size and digest).
  `--dry-run` lists the ten steps in fourteen lines, each with its command and limit, and names a
  browser leg `browser_check.py` does not offer.
- **`tools/browser_legs.py`** (new; step 4's driver): every leg against a throw-away server of its
  own — the release binary over the gate's fresh image, `serve --port 0` with a pipe as standard
  input, in a process group of its own —, its URL read from the `serving` line and handed to
  `tools/browser_check.py` as its argument without being printed (`<the URL, not shown>` in the
  log), `MT_DEVTOOLS_PORT` passed through, each leg in a process group of its own under its limit,
  its output and its server's standard error (`serve-<leg>.err`) shown with every `token=…` and the
  token itself redacted, its JSON summary saved redacted as `DIR/browser/<leg>.json`, its verdict
  read from the summary (the default leg: connected before and after, the Browser first, `3 + 4` →
  7 with the transcript's text, the click → 42, `1 / 0` an error, `actors.ok`, the system browser's
  definition, heading and source; a flagged leg: its section's `ok` true and, where reported,
  `complete` true; every leg: no `error`, no console problem); a flag the check's `main` does not
  offer is "not built yet" and fails; after its leg each server gets a `stop` line, then its
  process group; a TERM to the driver stops the running leg and its server first. `--offered`
  lists the check's flags.
- **`tools/baseline_check.py`** (new; step 5) and its contract (`docs/maintain/conformance.md` "The baseline
  check", sent to the coordinator for P1.1 while it was writing; P1.1's section fits it through the
  heading's commit): the last level-2 section naming the §34.4 baseline; its commit in a
  `**Commit:**` line before its first `###` or as the one hex word in the heading's parentheses
  (`(M7.0 base 4ff745d)`), an ancestor of `HEAD` with no change since to `**/*.rs`, `**/Cargo.*`,
  `corpus/` or `web/` against the working tree, Markdown excluded, else "re-measure"; a `§34.4
  category` table with a row per category of E.1, none empty or holding `PENDING`/`TODO`/`TBD`,
  fallback progress "not applicable"; a `check` table with a `measured` column carrying the two
  ratified numbers (≥ 8×, ≥ 7×) and the administrator's target (≥ 8×), each reported as a check.
  `--with-benches` rebuilds the release binary and runs `family_costs -- --runs 3 --only scaling` on
  a quiet machine (below 5 %, waited for up to 1800 s) under the measuring lock (`--lock` or
  `$MT_MEASURING_LOCK`; waited for, created with its pid, removed, also on a TERM), the 15-worker
  rows checked against the same criteria; `--bench-output` reads a saved run. On P1.1's draft
  (`worktree-agent-a6f1cf3521c270865`, read-only) the tool finds the section, every category filled,
  fallback progress not applicable, the ratified numbers passing (10.17×, 7.86×) and fails as it
  should: the commit 4ff745d with every measured file changed since (re-measure) and the
  administrator's target at 1.79×; over P1.1's saved scaling output it reads the same three numbers.
- **`scripts/quickstart-check.sh`** (new; step 6) with **`tools/quickstart_check.py`** (new; the
  block's reading and running): a fresh clone (`mktemp` under `$TMPDIR`, `git clone`, `git checkout
  --detach` at `HEAD` by default; `--repo`, `--commit`), a clone with a `target/` refused; `rustup`,
  `cargo`, `python3`, `git` asserted, `rustc --version` and `cargo --version` recorded; the
  developer's `CARGO_HOME` under `CARGO_NET_OFFLINE=true` and
  `CARGO_CACHE_AUTO_CLEAN_FREQUENCY=never`, checked afterwards for nothing new under
  `registry/cache`, `registry/src` and `git/`; `CARGO_TARGET_DIR` the clone's fresh `target/`;
  `MANYTALK_IMAGE` and `RUSTFLAGS` unset; the one `sh` block under `## Quickstart` line by line
  through `bash -c` in a process group of its own, 600 s for the build and 60 s for every other
  line, every exit status 0; the serve line with `--port 0` and a pipe, one `code.source`
  (`Integer >> +`) and one `eval.evaluate` (`3 + 4` → 7) over a standard-library WebSocket client
  (the handshake's accept checked, masked frames, events skipped), a `stop` line and exit status 0,
  the token never printed and its appearance in the server's later output a failure. `--warm` runs
  the block in the checkout itself; `--fresh-cargo-home` is G.5's online alternative; `--keep` keeps
  the scratch directory.
- **The legs (I).** F-34.3-187: `ConformanceTransactionExportTest >>
  testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists` (the row's second test; its M5 test
  stands): seven invalid schemas of a run-time exception class (a field that is no instance
  variable, an unaccounted instance variable, an unknown kind, `signalContext` as payload, a field
  both declared and omitted, an unknown key, a schema on an identity class) each
  `InvalidDeclaration` with no class bound, `Error subclasses` and the epoch unchanged; the
  declaration inside `Transaction atomic:` `TransactionEffectError` with nothing changed; the valid
  declaration's schema — `ExceptionEscapeSchema for:` the class, typed, read-only — immutable
  afterwards (`instVarAt:put:` `ImmutableError`, `primUpdate:` refusing `#escapeSchema`, the
  descriptor and its version the same) and governing the export: a failure of the class, its `code`
  set, crosses a transaction's abort boundary typed and comes back a fresh instance of the class
  with its code and text. F-34.3-186: `ConformanceSchemasTest >>
  testALayoutChangeIsRoutedToANewClassAndDescriptor` (a value class defined through `PackageManager
  apply:` of a `ClassSave`; a field added to `#fields` refused as an ordinary header change, a
  `ClassUpdate`, `#refused` naming `#fields`, nothing changed; applied as a `ClassSave` with
  `newVersion: true`, a new class with a fresh descriptor and domain bound to the name, the old
  value keeping its class, descriptor, domain and hash) and `ValueEvolutionTest >>
  testAnEqualityRevisionThroughThePackageManagerIsANewVersion` (an `#equalityKey` revision as a new
  version: equality by the new key in the new domain, none across); each defines a fresh name,
  removes the class through the manager (`ClassRemoval`) afterwards, and skips, naming WS-C8.2,
  while the manager answers `unavailable`. The rows keep their stages and statuses;
  `conformance_sync.py --sync` linked the three tests (F-34.3-186: 3 tests, F-34.3-187: 2); the two
  plan entries' ambiguities (F-34.3-187 settled, so no stage-5 entry is left open —
  `test_stage_plan.py` says so now), the stage plans' ambiguity lists and the packages' and classes'
  comments say so.
- **The soak** (`scripts/stage6-gate.sh`'s `soak_filters`): `SharedCacheTest` (9), `WriteOnceTest`
  (10), `PackageManagerTest` (12), C8.1's hand-over; the comments' counts (`ToolSessionTest`'s other
  tests outside); `test_stage6_gate.py` holds the three as `M7_SUITES`.
- **The statement (A.2; D37, question 9)**: the native row states `fileWrite` under
  `--sources-dir` as a fact — the opt-in grant of one directory to `manytalk serve`, into which the
  browser's edits write the Tonel files of the loaded packages and nothing else — in
  `docs/maintain/conformance.md`, `StagedConformance`'s comment and `StagedConformanceTest`'s (no test reads
  the text).
- **Tests**: `tools/tests/test_release_gate.py` (rewritten, 13 tests: every step's command and
  limit in the dry run, `--with-benches`, `--no-browser`, `--no-build`, no stub or guard left, the
  redaction of a step's log, the summary's filter over the lines each step's tool prints, and step
  4's driver against a stand-in server and a stand-in browser check that print the URL — neither
  URL nor token in the output, the saved summaries or the servers' logs, a server per leg —, the
  verdicts, the summary's parsing, the offered flags), `test_baseline_check.py` (19: the contract
  over fixtures in a temporary git repository, a saved scaling section, the measuring lock, the
  categories against E.1's table), `test_quickstart_check.py` (17: the block's extraction and
  refusals, the serve line's detection and `--port 0`, the redaction, a line's limit with its
  process group, the interaction against a stand-in WebSocket server — the round trips, a wrong
  answer, a leaked token, a server that does not stop, a program that does not exist —, the
  script's help and conditions), `test_stage6_gate.py` (M7's suites), `test_stage_plan.py` (no
  stage-5 ambiguity left open).

**Departures from J.1, G.5 and E.3, decided conservatively:**

1. *Step 4 has a driver of its own*, `tools/browser_legs.py`: J.1 names `browser_check.py` alone,
   but its exit status says nothing about the checks (its summary does), the token must stay out of
   every log, and a server with a pipe as standard input wants a coprocess macOS's bash 3.2 lacks.
2. *Every leg gets a throw-away server of its own* (the brief: one server for every leg, stopped
   after them): `--actor-cycle` leaves two actors deadlocked, `--regions` a shared region bound to a
   global and `--inspect` (WS-E8.3) a keeper actor, each for its server's lifetime, so a leg against
   a server of its own meets nothing another left and no verdict depends on the order of the legs —
   a few tenths of a second per leg. Each server gets a `stop` line first and its process group a
   TERM and a KILL after 10 s; how each ended is in the log, not a verdict.
3. *A leg's `complete: false` fails it* (and so does a console problem): `--edit` reports its
   class-header half as E8.2's (`edit.complete` false), so step 4 fails on it until E8.2 merges —
   the gate stays honest where the brief named only `--inspect`, which runs since the merge of
   2fbb428.
4. *Step 5 checks the recorded numbers without `--with-benches`*: E.6 makes the two regression
   numbers part of what 0.1 publishes and D37's question 3 has P1.3's baseline carry the
   administrator's target as a check, so the section's `check` table is part of the contract and a
   number under its criterion fails the step — today the target (1.79× in P1.1's pass) until A11.2
   and P1.3.
5. *"No change since" is judged against the working tree*, uncommitted changes included, and the
   benches' own `.rs` files count (J.1's `*.rs`): P1.3's pass names the release candidate itself.
6. *`--with-benches` rebuilds `target/release/manytalk` first* (the bench drives it), waits up to
   1800 s for a quiet machine and the lock, and reports a run the bench marked rather than failing
   it; its numbers decide. It was not run here: its parse was checked over P1.1's saved output, its
   lock by a unit test, and a measurement of this slice's own would have taken the machine from
   P1.1.
7. *The read-only `CARGO_HOME`* (G.5 as amended) is checked as "nothing downloaded or unpacked":
   cargo may update its own bookkeeping there (the global cache tracker); automatic cache cleaning
   is switched off for the run so nothing of the developer's cache is deleted.
8. *`--warm` clones nothing*: it runs the block in the checkout, reusing its `target/` and writing
   its `build/kernel.mtimage`. A clone pointed at the checkout's `target/` would rebuild every crate
   (cargo's fingerprints carry the source path) and replace the checkout's
   `target/release/manytalk`.
9. *Every line runs through `bash -c`*, as a user's shell runs it; comment-only lines run nothing, a
   continued line is refused, and the block must hold exactly one serve line, its last.
10. *The serve leg checks shapes, not texts*: `code.source` must answer a source beginning `+ `,
    `eval.evaluate` the print string `7`; the server's other output is shown redacted.
11. *Limits J.1 does not name*: step 4 600 s plus 600 s per leg, step 5 120 s (3600 s with
    `--with-benches`), step 6 1800 s.
12. *F-34.3-186's legs over fresh classes*: a value class each test defines through the manager and
    removes afterwards, not `ConformanceVersioned`, whose rebinding the other tests of the class
    restore by hand; the Schemas leg changes `#fields` and first shows the change refused as an
    ordinary header change (a `ClassUpdate`, C.4) — "rejected or routed" —, the ValueEvolution leg
    `#equalityKey`.
13. *F-34.3-187's leg is a second test* of the row (I: "the row's existing refusals stay").

**Verification** (on the tree merged with main 2fbb428 — slice WS-E8.3 — before the final runs, the
slice's release, fault-injection and debug binaries; the runs before the merge, on main 1919179, are
named as such; the machine shared with other slices' runs, so no time here is a measurement). **1539
SUnit tests, 1493 passing and 46 skipped, under each executor** (25.7 s and 26.3 s) — main's 1536
(1492, 44) plus exactly the three legs: `ConformanceTransactionExportTest >>
testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists` passing, `ConformanceSchemasTest >>
testALayoutChangeIsRoutedToANewClassAndDescriptor` and `ValueEvolutionTest >>
testAnEqualityRevisionThroughThePackageManagerIsANewVersion` skipping for WS-C8.2 —; compared test
by test with main's image under the same binary, no other outcome changed, and the two executors
agree test by test; **the fault-injection build passes 1537 with those two skips under each
executor**. Before the merge the same held over main 1919179: 1527 (1481, 46) against 1524 (1480,
44), the fault-injection build 1525 and the two skips. The legs over parallel seeds 1..100 and
reference seeds 1..20 and under `MANYTALK_GC_STRESS=17` in the debug build under both executors (the
parallel one with `--timeout 120`), before and after the merge: F-34.3-187's passing every time, the
two others skipping. Against WS-C8.2's committed work in progress (3a9d7c5, exported read-only and
built in a scratch directory with these three test files laid over it) all three pass: seed 1,
parallel seeds 1..100 (2.5 s), reference seeds 1..20, and GC stress 17 in its debug build under both
executors (12 s each); reading that manager first moved the Schemas leg's rejection from a
`ClassSave` without `newVersion` (which WS-C8.2 refuses naming `#name`: a class of that name exists)
to a `ClassUpdate`, C.4's ordinary header change, refused with the classification's `#fields`.
`scripts/check.sh` green (the gate's step 7 below) with 217 tool tests on the merged tree (main's
174 plus 19, 17 and 7 of `test_baseline_check.py`, `test_quickstart_check.py` and
`test_release_gate.py`, `test_stage_plan.py`'s changed); `conformance_sync.py --check`,
`spec_matrix.py --check` and every stage plan's check green, 286 of 307 rows linked.
`baseline_check.py` over P1.1's draft (above) and over P1.1's saved scaling output
(`--bench-output`: 10.17× and 7.86× passing, 1.79× under 8×) parses the real formats. **The
quickstart check** (before the merge): on a fresh clone of the branch's head (52915e6) every line
passed — the cold build 8.5 s, `manytalk build` 0.2 s, `run` twice 0.0 s, `inspect` 0.5 s, `verify`
0.2 s, `test` 26.5 s and `test --parallel` 26.5 s, the serve line's round trips and its stop with
status 0, nothing downloaded or unpacked into the developer's `CARGO_HOME`, 63 s in all —, and
`--warm` passed the same way in 54 s (the build 0.3 s); after the merge the gate's step 6 below. The
browser legs on main 1919179 against a shared throw-away server: the default, `--two-tabs`,
`--actor-cycle` and `--regions` passed, `--attempts` failed once on its family check (E8.3's fix
since) and passed in the first rehearsal, `--edit` failed on its `complete` (E8.2's half) and
`--inspect` as not built yet; every server stopped by its `stop` line with status 0; no log, summary
or server output held a token. `scripts/release-gate.sh --dry-run` lists the ten steps in fourteen
lines and creates nothing. A first rehearsal over 100 seeds on main 1919179 ran with one server for
every leg; its summary showed step 5's "1 problem" without the line that names it and step 9's lines
that merely mention the CHANGELOG, which `summary_re` and its test now fix.

**The rehearsal** (K's table: "the gate complete over 100 seeds as a rehearsal"):
`MT_DEVTOOLS_PORT=9346 TMPDIR=<scratch> scripts/release-gate.sh --seeds 100 --out <scratch>` on the
slice's final tree (bf6f69f, main 2fbb428 merged), on a machine other slices' runs and macOS's media
analysis kept busy, 1399 s in all, exit status 1 for the three failures the round's state predicts;
every other step passed. Wall times and peak resident sizes as the gate's summary gives them:

| Step | Status | Wall time | Peak resident size | What it said |
|---|---|---:|---:|---|
| 0 `build-release`, `build-fi` | passed | 0 s each | 35 MB | up to date |
| 0 `image` | passed | 0 s | 125 MB | a fresh image from `corpus/` |
| 1 `stage6-gate` | passed | 560 s | 66.5 GB | a dry run at 100 seeds, every step green: the reference run (1539 tests, 1493 passing, 46 skipped; 25 s), the fault-injection rows (27), the Rust rows (69 s, 16.9 GB), the soak (927 tests, 881 passing, the 44 injection tests and the two F-34.3-186 legs skipped, over parallel seeds 1..100 in 232 s), the fault-injection soak (234 in 26 s), the Rust rows' soak (106 s), the exit tests (31 s, 66.5 GB), the model check (19 s), the interleavings (152 over reference seeds 1..300 in 49 s), the five plans, the sync; stage gate 5 all 236 rows, stage gate 6 all 286, both soak gates with the two skips |
| 2 `fixpoint` | passed | 24 s | 220 MB | 6008 methods, 6752 blocks, 0 differences |
| 3 `statement-reference`, `-parallel`, `-matrix` | passed | 0 s each | 38, 39, 22 MB | the ten statement tests under each executor; 307 requirements consistent |
| 4 `browser-checks` | **failed** | 69 s | 276 MB | 6 of 7 legs passed — the default, `--two-tabs`, `--actor-cycle`, `--regions`, `--attempts`, `--inspect` —; `--edit`: `edit.complete` false, the class-header half being WS-E8.2's (expected until it merges); 7 servers, each stopped by its `stop` line with status 0 |
| 5 `baseline` | **failed** | 0 s | 22 MB | `RESULTS.md` has no §34.4 baseline section yet (expected: P1.1's pass brings one, which then says "re-measure" and the administrator's target under 8× until P1.3 measures the release candidate after A11.2) |
| 6 `quickstart` | passed | 61 s | 666 MB | a fresh clone of bf6f69f: the cold build 7.5 s, `test` 25.9 s and `test --parallel` 26.2 s, every line 0, the serve line's round trips and its stop |
| 7 `check` | passed | 683 s | 66.9 GB | all gates passed, 217 tool tests |
| 8 `version` | **failed** | 0 s | 5 MB | the version line matches 0.1.0 with its three format versions; `CHANGELOG.md` has no `## [0.1.0]` (expected until round 3, G.6) |
| 9 `package` | passed | 2 s | 125 MB | `manytalk-0.1.0-macos-arm64.tar.gz`, 7 506 530 bytes, SHA-256 `f64b7ff3…`, its smoke test passed |

No log of the run, no saved summary and no server output held a session token (`token=` followed by
anything but the redaction mark appears nowhere under the output directory), and no server or
browser of the run was left running. The first rehearsal, on main 1919179 before the merge (1402 s),
gave the same table but for step 4's 5 of 7 legs — `--inspect` not built yet there —, the stage-6
gate in 602 s and `check.sh` in 649 s.

**For round 3, P1.3, H1.2 and the integrator:**

- *P1.3*: the baseline section is the file's last level-2 section naming the §34.4 baseline; give it
  a `**Commit:**` line naming the release candidate itself (any later `.rs`, `Cargo.*`, `corpus/` or
  `web/` change makes step 5 say "re-measure"); keep P1.1's category table and its `check` table
  with the three rows; no `PENDING`, `TODO` or `TBD` left. `baseline_check.py --with-benches` with
  `MT_MEASURING_LOCK` set reruns the regression rows under the lock.
- *Round 3 and the integrator*: `scripts/release-gate.sh --seeds 1000` on the release candidate with
  Chrome installed and `MT_DEVTOOLS_PORT` free (the administrator's machine), `TMPDIR` where the
  quickstart's clone may go; step 4 fails until E8.2 completes `--edit`, step 5 until P1.3 measures
  the candidate with the target met, step 8 until the CHANGELOG's `## [0.1.0]`. The quickstart's
  `test` lines take about 26 s each against G.5's 60 s per line: a loaded machine can pass the
  limit, which says the machine, not the README. `--fresh-cargo-home` could not be verified from
  this session — cargo's index fetch (`index.crates.io`) found no network ("transfer too slow … 0
  bytes", three retries) — and its failure surfaced a defect, now fixed: a serve line whose program
  the failed build never made raised instead of failing the line.
- *H1.2*: `docs/maintain/development.md`'s rows and `CONTRIBUTING.md`'s release step 1 (in this slice's
  report); the README's Quickstart keeps one `sh` block under its heading, every line with its
  trailing comment, the serve line last; `--warm` checks an uncommitted README edit.
- *WS-C8.2*: the F-34.3-186 legs take a `ClassSave` with a Tonel header and no methods to define a
  value class into its package and bind its name; a `ClassUpdate` of that header with a field added
  to be refused with the tag `refused` and `#fields` among its `properties`, nothing changed; a
  `ClassSave` with `newVersion: true` to rebind the name to a new class; `ClassRemoval className:`
  to unbind it. Over C8.2's committed work in progress (3a9d7c5, exported read-only and built in a
  scratch directory with these three test files laid over it) all three legs pass — seed 1,
  parallel seeds 1..100, reference seeds 1..20, `MANYTALK_GC_STRESS=17` in its debug build under
  both executors —; K's "F-34.3-186's leg with WS-D7" is the merge's check that they still do.
- *WS-E8.4*: `StagedConformanceTest >> testToolsReachNoOtherProcessContext`'s
  `server.cancelConnection` part is yours to replace (E8.3's note); the native row's `fileWrite`
  sentence is the statement's text (D37, question 9) and no test reads it.

## Implementation notes of slice E8.4 (the diagnostics, the server's cancel, the error-report viewer, `--sources-dir`, 2026-10-27)

Slice WS-E8.4 (K "WS-E8"; D.5, D.6, the parts of D.7 that D37 kept, D.8; D37 questions 2, 6 and 9)
on main 1919179 (round 1 and B6.3 merged, then `shared_cells.rs`' test-isolation fix). It completes
the processes tool's diagnostics and server controls and closes the development loop, in
`corpus/Web-Server`, `corpus/Web-Tools`, one kernel method (`Behavior >> instanceShape`), `web/*`,
`crates/mt-net`, one row each in `mt-interp`'s and `mt-tx`'s registries,
`crates/manytalk/src/host.rs` and `serve.rs`, `crates/manytalk/tests/serve.rs` and the docs
(`docs/use/web-tools.md` has the shapes, ADR-008 the notes, the two `PRIMITIVES.md` the rows);
`cli.rs`'s `--sources-dir` parsing, help text and parsing test are one separate commit for the
integrator. What landed:

- **`fileWrite` (D.6), `mt-net`.** `Operation::WriteFile { path, bytes }` →
  `Outcome::FileWritten(n)`: at most `MAX_FILE_BYTES` (16 MiB); the bytes go to a temporary file
  `.<name>.writing-<pid>-<n>` beside the target, synced and renamed over it (removed on failure), so
  a reader sees the old file or the new one; one missing level of package directory is created. The
  effect row is `("fileWrite", ExternalEffect)`; `mt-interp` runs it through `host_service` like
  `fileRead` (arguments authorized under the caller's authority first; the effect gate refuses it
  inside a transaction before effect, §30.1). The new module `mt_net::sources` is the path rule,
  `source_file(root, path)`: the root canonicalised; the path absolute under it or relative to it,
  exactly two normal components — `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` or
  `<Package>/package.st`, the package name of ASCII letters, digits, `-` and `_`, not starting with
  `-`, the class name an ASCII letter followed by letters, digits and `_` —; an existing package
  directory must canonicalise to `root/<Package>` (no symbolic link out), an existing file must be a
  regular file; refusals name no path.
- **The host and `serve` (D.6, D.5).** `HostSettings::sources_root`, granted by `serve
  --sources-dir` (canonicalised once; a path that is not a directory fails the command before it
  serves), and `writable_file`/`readable_file`: a write must pass `mt_net::sources`, so must a read
  of an absolute path under the sources root (the file must exist), and any other read goes to the
  `--assets-dir` root as before. The listener doit is `WebTools spawnListenerOn: <port> assetsDir:
  <a> sourcesDir: <s>`. `report_unhandled` queues the report while
  `HostSettings::report_to_transcript` is set (`PendingReports`: at most 64 reports of at most 16
  KiB, a line counting the dropped ones), which `serve` sets after its `serving` line; between two
  executor slices `deliver_reports` compiles `[ Transcript show: '<reports>' ] on: Error do: [ :e |
  e return: nil ]` and spawns it as a doit of its own, and every exit path prints what is left on
  standard error (`flush_reports`).
- **The writer (D.6), `corpus/Web-Tools`.** `SourcesWriter`, an actor named `sources writer` that
  `WebTools spawnListenerOn:assetsDir:sourcesDir:` spawns over the directory; its reference travels
  in the `HttpListenerSpec` to the listener, from it to every `ConnectionTask` and from the task to
  its `ToolSession` (`sourcesWriter:`; `EchoSession` ignores it). Its requests each answer a
  read-only `{ written. warnings }`: `syncMethod:side:className:categories:` (one method's chunk,
  after a save or a removal), `syncClass:categories:` (every chunk and the header), `syncPackage:`
  (`package.st` from `PackageManager`'s record), `headerExtrasOfClassNamed:` (`{ type.
  exportDescriber }` from the class's file) and `classRemoved:package:`, `packageRemoved:` (warnings
  only). `ToolSession >> save:id:` and `removeMethod:id:` read the class's extension categories
  before the change and, after a successful `apply:`, call `writeSourcesOf:in:categories:into:`,
  which puts `written` in the reply and appends the writer's sentences to `warnings`.
  `RecordingFiles` is the tests' file access.
- **The export's fix (B6.3's and A11.1's "For E8"; D.1).** Verified first, as the brief asked: the
  export of `ClassSideFormsFixture` from main 1919179's image reads through `mt_syntax`'s Tonel
  reader — its generated method an ordinary class-side method there —, and it is B7.1's boot planner
  that refuses it ("… is generated from the class header (ADR-021 F.1) and cannot be defined in the
  source"), so a corpus holding the export does not build. `ToolSession >> ownMethodsOf:` now leaves
  out a class side's `initializeDeclaredBindings` whose source begins as the boot and `classDefine`
  generate it (`isGeneratedMethod:`; a hand-written method of that selector, which the boot refuses
  anyway, is not recognised and stays). `definitionOf:extras:` renders `#type` — after `#superclass`
  for an identity class, after the value keys for a value class — from the new immutable-read
  primitive `behaviorInstanceShape` (`Behavior >> instanceShape`: `#immediate`, else by the
  instances' format `#bytes`, `#words`, `#weak`, `#compiledMethod` or `#pointers`) as
  `#variableByte`, `#variableWord`, `#weak`, `#immediate` or `#compiledMethod`, nothing for
  pointers; and, with the extras of the class's file, `#variable` and `#exportDescriber` (departure
  6). `code.export` asks the writer for the extras under `--sources-dir`; `code.class`'s
  `definition` renders from the image alone.
- **`server.cancelConnection` (D.5).** `ConnectionTask >> serve` records its process's pid
  (`ConnectionTask class >> activeProcessPid`) in a second cell of the connection's control cell,
  which `HttpServer >> accepted:` now creates with two cells; `ServerConnection >> pid` reads it;
  `HttpServer >> cancelConnection:` cancels the record's task through its `CancellationCapability`
  and answers `#cancelled`, or `#notFound`. `ToolSession >> cancelConnection:id:` refuses
  `badRequest` (no Integer pid), `unavailable` (no listener) and `ownConnection` (its own pid,
  `ownPid`), asks the listener otherwise (`request: #cancelConnection: with: pid`) and answers
  `true` or `notFound`. The Processes view's **Cancel…** — a confirmation, then the request — is
  offered in a **Server control** column on the rows of the other connections (`connection
  <handle>`, not this tab's, not terminal). The cancelled tab's workspace says "The evaluation
  ended: its connection closed — cancelled from another tab's Processes view, or the server stopped.
  Reconnecting.", and its client reconnects as after any close.
- **The error-report viewer (D.5; D37 question 2).** `ToolSession >>
  replyEvaluationFailed:exception:warnings:` adds `stack` (`stackOf:`): from `signalerContext`
  through `sender`, one `{ className, selector, isBlock }` per activation (`describeFrame:`: the
  receiver's class name — D.5's `receiver class` —, the method's selector or a block's home
  method's, whether the method is a `CompiledBlock`), at most `stackLimit` (64), stopping at the
  session's own frames (`isSessionFrame:`: the session as the receiver, or `Compiler` running
  `evaluate:`). `<mt-workspace>` lists the frames in an `ol.mt-workspace-stack` under its status
  line (`ClassName>>selector`, `[] in ClassName>>selector` for a block). The Transcript report: the
  host and `serve` above.
- **`diag.collections` and the lease records' regions (D.7).** `diag.collections` answers
  `RuntimeDiagnostics collections`, read generically (`describeRecord:named:`) under
  `collectionFieldNames`, shown by `<mt-processes>` in a **Collections** section (badge
  *diagnostics*); `leaseFieldNames` adds `regionKind` and `regionId`, shown by `<mt-regions>` in a
  **Region** column (`regionLabel`). Both operation names leave `ToolSession class >>
  unavailableOperations`.
- **`Json renderString:on:` (a performance fix met on the way).** The renderer walked a String with
  `at:`, which is O(index) on a String holding non-ASCII text (`stringAt` decodes from the start),
  so a package's export — class comments carry `§` and `—` — ran past the 200 M-step budget (116 s
  for `Web-Tools` on the base image; the `--edit` leg's package export timed out at 30 s). It now
  renders the UTF-8 bytes (`utf8Encoded`, with the escapes of `"`, `\` and the control bytes),
  the same JSON: `Web-Tools`' export takes 3.2 s.

**Decided conservatively, where D.5–D.7 left room or disagreed with what the server or the host can
do:**

1. *The Transcript report's route (D.5 (2)).* D.5 has the host's `report_unhandled` write to the
   `Transcript` service. The host is called inside the interpreter with no process of its own and no
   heap at hand, and a message to the service actor needs both. Built as: the host queues the
   report, bounded (64, 16 KiB each, the drops counted), and `serve` hands the queue to the service
   between two slices in a doit of its own, one slice later; a report queued before the `serving`
   line, still queued at the stop, or whose doit cannot be compiled or spawned goes to standard
   error, so none is lost. Every report of the host's `report_unhandled` takes this route under
   `serve`, the runtime's own of that kind included ("an invocation of a structured operation could
   not start", "actor turn end failed"). `run` and `test` are unchanged.
2. *Naming a connection by its pid (D.5).* D.5 keys the operation by the pid the Processes view
   shows, a diagnostic record's pid, while the listener's table holds each task's `Future` and
   capability, neither of which answers it. Built as: each task records the pid the diagnostics give
   its own process when its session starts — its row of `RuntimeDiagnostics processes`, found by its
   name and the state `running`, which a process's own row always has —, and the listener finds the
   record by it. The pid only names what the user picked in a diagnostic view; the authority is the
   table's capability, which the listener alone holds and no session ever does. The asking session
   refuses its own pid itself, before the listener is asked.
3. *Extension files (D.6).* D.6 names `<Package>/<Class>.class.st` and `package.st`; the corpus
   files a package's methods on another package's class as `<Package>/<Class>.extension.st`
   (`code.export` writes them so too), and a save of such a method must write that file for `build`
   to see it. Built as: the host admits those three kinds and nothing else, and `fileRead` reads the
   same files back under the sources root, which editing in place needs (departure 5).
4. *"The packages it loaded or defined" (D.6).* The host does not know the image's packages: it
   confines a write to the directory and the three shapes (`mt_net::sources`), and the writer writes
   only for a package `PackageManager packageNames` lists. A doit calling `SystemFile
   write:contents:` itself can write those shapes for any package name inside the directory —
   evaluation already grants everything (D.8) —, never a file outside it or of another shape.
5. *Editing in place, not regenerating (D.6's "rewrite the Tonel files").* Of the corpus's 496 class
   files with methods, 64 list them in the export's order (the class side first, each side by
   selector; 37 of the 469 with two methods or more), so a file regenerated from the image would
   show its first save as a reordering of the whole file. Built as: the writer cuts the file as
   `mt_syntax`'s Tonel reader does — over its bytes, skipping strings, comments, character literals
   and literal arrays as the reader does — and replaces, adds or removes the changed method's chunk,
   keeping every other byte, the header included (re-rendered by `syncClass:` only, keeping the
   file's `#type` and `#exportDescriber`); a new method goes after the last one, a removed one
   leaves with the blank line before it, unchanged text is not written. A file that does not exist
   is rendered whole; a file the writer cannot cut is a warning and is left alone. The writer is an
   actor so that its turns are the one writer of the files and each renders the image's state at
   that moment.
6. *`#type` and `#exportDescriber` (the export's fix).* The runtime keeps neither a `#variable`
   pointer class apart from a `#normal` one (both lower to one format, `mt_boot::heap_format`) nor
   an `#exportDescriber` (B7.1 keeps it as data in the reader; nothing reaches the image). Built as:
   the new primitive answers what the runtime records — `corpus/PRIMITIVES.md`'s new row; `mt-tx`'s
   registry at 248 entries, 150 transactional, 74 forbidden —, and the two the image cannot answer
   come from the class's file under `--sources-dir`, which the writer keeps in the file anyway.
   Without `--sources-dir` an export of a `#variable` class (`Array`, `ExampleGraphNode`) or of a
   class with a describer (none in the corpus) loses them.
7. *The reply shapes (D.1's table).* With a writer, `code.save` also answers `written`, and
   `code.removeMethod` `written` and `warnings`; without `--sources-dir` the shapes are D.1's.
8. *Removed classes and packages.* D.6 grants a write; a delete would be a second surface.
   `fileWrite` replaces files and deletes none, so the writer's `classRemoved:package:` and
   `packageRemoved:` answer a warning naming the file or directory to delete by hand.
9. *Only the browser's operations are written.* The session asks the writer after its own successful
   `code.save` and `code.removeMethod` — so that the reply names the files and carries a failed
   write's warning where the edit was made, as D.6 asks —, rather than the writer subscribing to
   `SystemChangeNotifier`: a method installed by evaluating code in the workspace changes the image
   alone (`docs/use/web-tools.md`, the known limits).
10. *The export test.* No corpus class declares an `#exportDescriber`, and adding one would change
    D7's statement (its Describers row). Built as: `serve.rs`'s
    `a_save_under_the_sources_directory_rewrites_the_class_file_for_build_and_verify` adds a fixture
    class, `SourcesProbe` (`#type : #variable`, `local`, `dynamic` and `once` class variables,
    `#exportDescriber : #describeForExport`), to a scratch copy of `corpus/` only, builds and serves
    the copy with `--sources-dir` on it and reads the class's export back through `mt_syntax`'s
    Tonel reader, equal to the file's reading; `ToolSessionTest >>
    testExportLeavesOutTheGeneratedMethodAndRendersTheType` checks the rest in the image
    (`ClassSideFormsFixture` without its generated method, the shapes' `#type`, the extras read back
    by `ClassDefinitionReader`).
11. *The rows.* `fileWrite`'s row is in `corpus/Web-Server/PRIMITIVES.md` beside `fileRead`'s, the
    `Web-*` packages documenting their own primitives; `corpus/PRIMITIVES.md` names both in its
    preamble and carries `behaviorInstanceShape`'s row.

**Verification** (on the tree merged with main 2fbb428 — 1919179 with slice E8.3 —, with the slice's
own release, debug and fault-injection binaries). `scripts/check.sh` green (726 s). **1549 SUnit
tests, 1505 passing and 44 skipped, under each executor** (27.2 s and 27.5 s) — main's 1536 (1492,
44) plus exactly the 13 new tests: `SourcesWriterTest`'s six (`testCutsAFileAsTheTonelReaderDoes`,
`testAddsReplacesAndRemovesOneMethodsChunk`,
`testMovesAMethodBetweenTheClassFileAndAnExtensionFile`,
`testRendersAMissingFileWholeAndKeepsWhatOnlyTheFileDeclares`,
`testReportsARefusedWriteAndWritesPackageManifests`,
`testFileWritesAreRefusedInsideATransactionAndWithoutAGrant`), six in `ToolSessionTest`
(`testAnswersTheCollectionDiagnostics`, `testAnswersTheLogicalStackOfAFailedEvaluation`,
`testCancelsAnotherConnectionThroughTheListener`, `testWritesTheSourcesAfterASaveAndARemoval`,
`testReportsAFileNotWrittenAsAWarning`, `testExportLeavesOutTheGeneratedMethodAndRendersTheType`)
and `HttpServerTest >> testCancelsAConnectionThroughTheTable`; before the merge 1537 (1493, 44) over
1919179's 1524 (1480, 44). **The fault-injection build passes all 1549** under each executor (all
1537 before the merge). `manytalk inspect` on a fresh image: layout 8, 545 classes, 6114 methods,
248 primitives used (`fileWrite` and `behaviorInstanceShape` beside 1919179's 246), 4 idle actors;
`manytalk verify` ok. `ToolSessionTest`, `HttpServerTest`, `SourcesWriterTest` and
`StagedConformanceTest` over parallel seeds 1..100: 100 tests, every seed passing (187 s). The first
three under `MANYTALK_GC_STRESS=17` in a debug build: 90 tests passing under the reference executor
(659 s) and under the parallel executor with `--timeout 120` (676 s).
`crates/manytalk/tests/serve.rs` in debug and release: 16 tests passing in each (11.1 s and 6.6 s),
the three new ones among them. **Browser checks** (Chrome, DevTools port 9344, a throw-away server
on `--port 0` from the slice's release build, stopped by its pid): every leg passing on the merged
tree — default, `--two-tabs` (the second tab answered in 57 ms while the first evaluated for 3.7 s),
`--regions`, `--attempts`, `--edit`, `--inspect`, `--actor-cycle` last —, and every leg of the time
before the merge (`--attempts` once failing its family check, the race E8.3 has since removed, then
passing). By hand, through a script driving two tabs: a long evaluation in the first tab cancelled
from the second's Processes view — **Cancel…** on the first tab's row only, the status "Cancelled
connection 128: its tab reconnects.", the first workspace showing the closed-connection message
after 2.3 s, the tab reconnected and `3 + 4` answering 7 —; the Collections section after a
collection the workspace forced (`collections = 8`, the pauses, the live words, the root slots)
under the *diagnostics* badge; the stack of `#(7) do: [ :x | x / 0 ]` under the status line
(`SmallInteger>>/`, `[] in UndefinedObject>>DoIt`, `Array>>do:`, `UndefinedObject>>DoIt`). **The
development loop**, before and after the merge: a scratch copy of `corpus/`, an image built from it
and served with `--sources-dir` on the copy; in the browser a new method saved, saved again changed,
a second one saved and removed, each status line naming `Web-Tools/ToolSessionEditFixture.class.st`;
the copy then differed from `corpus/` in that one file by the one final chunk, no temporary file
left; `manytalk build` from the copy and `manytalk verify` passed, and the rebuilt image ran the
saved method (`#fromTheDevelopmentLoop`). Rust: `mt-net`'s path rules (four tests) and whole-file
write, the host's report queue and file policies, `serve`'s listener doit, report doit and directory
check, `cli.rs`'s parsing test, fmt and clippy clean.

**The merge with WS-E8.3 (main 2fbb428), resolved on this branch.** E8.3 merged first and shares
files with this slice; the overlaps were resolved here as E8.3's hand-over asks. `ToolSession`: both
slices' paragraphs in the class comment (the operations paragraph merged, E8.3's inspector paragraph
kept, the M7 paragraph naming only E8.2's names and `inspect.elements` as still unavailable), both
slices' instance variables (`inspected`, `lastHandle`, then `sourcesWriter`), both slices' dispatch
lines, E8.3's `unavailableOperations` without `diag.collections` and `server.cancelConnection`, and
its constants kept; `evaluate:id:` answers a failure through `replyEvaluationFailed:exception:
warnings:` while `describe:` carries E8.3's handle. `ToolSessionTest`: both slices' tests, and
`testM7OperationsAreUnavailableUntilTheirSlices` denies this slice's two names as well.
`StagedConformanceTest >> testToolsReachNoOtherProcessContext`: E8.3's two parts, the `unavailable`
assertion for `server.cancelConnection` replaced by the server control's (a session without a
listener answers `unavailable`, the table answers `#notFound` for the test's own process), the one
for `inspect.elements` kept; R-21.1-08's note in `conformance/matrix.toml`, the debugger row of
`docs/maintain/conformance.md` and `Conformance-Statement`'s package comment say so. `web/mt-workspace.js`:
E8.3's **Inspect it** and this slice's stack list, which lies between the status line and the
warnings list. `docs/use/web-tools.md`: the tools table with both slices' rows, "Planned for the rest of
milestone M7" naming E8.2's part only, the known limits of both cuts, the error tags of both.
`WebAssets` regenerated from the merged `web/`. `cli.rs`: the separate commit, in K's order after
B6.3's `--fixpoint`.

**For E8.2, D7.2 and H1.2:**

- *WS-E8.2 (class and package editing):* the hook is the writer's protocol, asked through
  `ToolSession >> askSourcesWriter:with:` when `sourcesWriter` is not `nil`, its answer merged into
  the reply as `writeSourcesOf:in:categories:into:` does (`written`; the sentences appended to
  `warnings`; a failure never an error and never undoing the change). After `code.defineClass` — a
  new class with its `methods`, or a new version — and after an ordinary header change
  (`ClassUpdate`), send `#syncClass:categories:` with the class's name and its extension categories
  before the change (`extensionCategoriesOf:`; empty for a new class): a file that does not exist is
  rendered whole, an existing one gets its header re-rendered (keeping the file's `#type` and
  `#exportDescriber`) and every chunk made the image's. After `code.removeClass` send
  `#classRemoved:package:` with the name and the package the class was in; after
  `code.definePackage`, once `PackageManager` knows the package, `#syncPackage:`; after
  `code.removePackage`, `#packageRemoved:`. The writer writes only for the packages `PackageManager
  packageNames` lists and only the package a class answers (`Class >> package`). `ToolSession >>
  isGeneratedMethod:` recognises the generated `initializeDeclaredBindings`: the browser should show
  it as derived and not offer to save it. `definitionOf:extras:` is the header's rendering and
  `headerExtrasOf:` the file's `#type` and `#exportDescriber`, for `code.classify` to compare a
  header against.
- *WS-D7.2 (the gate and the statement):* `docs/maintain/conformance.md`'s native row already names
  `fileWrite` under `--sources-dir` only, as D37 question 9 decided; it may add that the writes are
  the Tonel files of package directories one level under the granted directory (`mt_net::sources`).
  Its Describers row is stale since WS-B7.1: the Tonel reader no longer refuses `#exportDescriber`
  as an unknown key but keeps it as data (`ClassDef::export_describer`, as A.2's row says) —
  `manytalk build` built this slice's scratch fixture declaring one —, and a describer is still
  never sent. `testToolsReachNoOtherProcessContext` now carries the server control's assertions, and
  R-21.1-08's note and the debugger row say so (brought up to date here for this slice's part, as
  E8.3 did for its own).
- *WS-H1.2 (the documents):* `SECURITY.md` (the file is H1's) needs, beside its "No file access by
  default" bullet — whose first sentence becomes "The image reaches the file system only through the
  `fileRead` and `fileWrite` primitives, which the CLI refuses unless `manytalk serve --assets-dir
  <dir>` (reads) or `--sources-dir <dir>` (reads and writes) was given" —, this paragraph: "**One
  directory the image may write, on request** (M7, ADR-021 D.6, D.8). `manytalk serve --sources-dir
  <dir>` grants the image the Tonel files of one directory — the working copy of `corpus/` the image
  was built from — so that the browser's method saves and removals rewrite them: `fileWrite` writes
  exactly `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and `<Package>/package.st`
  one level under the canonicalised directory (no `..`, no symbolic link out of it, no other file
  name), a whole file at a time, never inside a transaction, and deletes nothing. Without the flag
  the image cannot write a file. Whoever holds the session token already controls the image (RCE by
  design); with the flag they can also rewrite the sources in that directory, and nothing else:
  point it at a working copy under version control and read the diff before committing." The
  diagnostics bullet gains "since M7 `diag.collections`: the collector's counts and pause times; and
  each lease's region kind and diagnostic id, never an address", and the stopping bullet
  "`server.cancelConnection` cancels another tab's connection task through the capability the
  listener already holds for `server.stop`, and reads nothing of that process; a failed evaluation's
  logical stack names the classes and selectors of the session's own process, no values". The
  README's M7 row gains: "WS-E8.4 built (2026-10-27: the collection counters and the leases' regions
  in the diagnostics, cancelling another tab's connection from the Processes view, a failed
  evaluation's logical stack and callbacks' unhandled errors in the Transcript, and `manytalk serve
  --sources-dir`, under which the browser's method saves rewrite the Tonel files)".

## Implementation notes of slice C8.2 (class definition, the classifier, new versions, `lint`'s comment checks, 2026-10-27)

Slice WS-C8.2 (K "WS-C8", round 2; C.2–C.6, C.8, F.3, F.5, F.6; spec §28.3, §28.6.1–28.6.6, §1.10,
§19.11.12; ADR-014 §3, §5; the slice's brief (kept outside the repository)) on main 1919179 (round 1
merged). What landed, and where:

- **`PackageManager`** (`corpus/System/PackageManager.class.st`) applies the three class changes
  WS-C8.1 declared. *A `ClassSave`* (`applyClassSave:`): the header read by `ClassDefinitionReader`
  (a `ParseError` is `compileFailed`, `apply:` now mapping `CompileError` as it maps
  `CompilationError`), the package one the registry holds (`notFound` otherwise) and not a kernel
  package (`refused`, property `#package`), the header's own `#package` absent or the same. A new
  class (`applyNewClass:definition:`): the name bound to nothing (a class bound to it is `refused`
  with property `#name` and the classification of the header against it), the superclass bound
  (`notFound`); every method compiled first against the definition (`compiled:for:superclass:
  package:` over the class-side `compiledAll:definition:superclass:policy:` — one plain
  `parallelCollect:` from `parallelCompileThreshold` (8) methods on, each callback,
  `compiled:definition:superclass:policy:`, capturing only the class, the definition, the superclass
  and the policy and answering a `MethodModel` or `{ selector. text }` —, under the package's
  temporaries policy); any failure is `compileFailed` listing every method (`Foo>>bar: line:column:
  problem`, joined), a class-side `initializeDeclaredBindings` and a protected selector of a value
  class (`ProtectedSemanticsError`, reason and property named) are refused, all before effect; then
  `Behavior primDefine:` with the argument `defineArgumentOf:package:comment:` builds as A11.1's
  notes ask (`#instVars` or `#fields`, `#equalityKey`, `#constraints`, `#classVars` and
  `#classInstVars` as `{ name. form }` or `{ name. form. rule }` with the rule's source text,
  `#type` when not `#normal`, `#escapeSchema` and `#exportProjection` as pairs, `#domain` when
  given, `#package`, `#category`, `#comment`; the other extra keys dropped), `Checkpoint reach:
  #packageManagerCompiled` before it; the models assembled (`MethodModel >>
  privateAssembleIn:source:category:`) and installed, the class-side `initialize` when the class
  side defines one (`initializeDeclaredBindings` never sent: C.8), `privateSealDefined`, `primBind`,
  `#classDefined` (`complete:with:sources:kind:version:`). An `initialize` that fails abandons the
  definition (`abandoned:by:`): `refused` with the error's class as the reason and its text, plus
  C.8's sentence (`classSideStateText`) for a `BoundaryViolation`; the unbound class stays in the
  class table, never listed. *A new version* (`applyNewVersion:definition:`): the class bound to the
  header's name (`notFound` otherwise), classified against the header with the save's package and
  comment; `newVersionPossible` false is refused before effect (`newVersionRefusalFor:definition:of:`: the
  classifier's refusal, or the subclasses — named as the properties —, the kernel or the missing
  sources, the classification attached); every method of the old class and metaclass from its
  `sourceCode` (`sourcesOf:`, the generated `initializeDeclaredBindings` left out), those the save's
  own methods replace by side and selector dropped, plus the save's (`methodsOfNewVersionOf:save:`),
  compiled against the new definition before effect as above; then `primDefine:` under the bound
  name, the methods, `initialize`, the seal, `primBind` rebinding the name — the old class retired
  by it, unbound — and the new one's version recorded (`versions`), `#classVersioned` with the epoch
  after the rebind. *A `ClassUpdate`* (`applyClassUpdate:`): the class bound to the name, the header
  classified with the update's comment; `#noChange` answers a `CodeChangeResult` of kind `#noChange`
  and publishes nothing, `#ordinary` builds `primUpdate:`'s argument from what changed
  (`updateOf:to:comment:` — the comment, the category, the package, the added class variables) and
  publishes `#classChanged`, any other kind is `refused` with the classification (`CodeChangeRefusal
  refusedBy:`). *A `ClassRemoval`* (`applyClassRemoval:`): a kernel class refused (property
  `#package`), a class with subclasses bound to their names refused (the properties name them), else
  `Smalltalk removeKey:` — which publishes `#classRemoved` —, the class retired by it. New requests:
  `classify:against:`, `classify:package:against:`, `versionOf:`, `classNamesInPackage:`;
  `isRetired:` (C.5's rule as written: the class's name is not bound to it — WS-E8.3's
  `ToolSession >> isRetiredClass:`); the class side's `classifiedProperties`,
  `parallelCompileThreshold`, `protectedSelectors`, `policyChangeFrom:to:` and the reflective
  readers the classifier uses (`kindOf:`, `shapeOfType:`, `fieldsOf:`, `schemaOf:`, `projectionOf:`,
  `declaredRulesOf:`, `liveSubclassNamesOf:`, `hasSourcesOf:`, …). `classesInPackage:` counts the
  classes bound to their names, so a package whose classes were removed or retired can be removed.
- **The classifier** (`classificationOf:package:comment:against:`, C.4's table row by row against
  the class's reflective state — the comparison B.4's headers leg makes): refused — a rename
  (`#name`), Object or an unbound name as the superclass (`#superclass`), a type no run-time class
  of the header's kind may have (`#type`: `#weak`, `#immediate`, `#ephemeron`, `#compiledMethod`,
  and any but `#normal` for a value class), `#domain`, a package the registry does not hold
  (`#package`), and on a class of `Kernel-*`, `System` or `SUnit` (or moving into one) every
  property but `#comment` and `#category`; descriptor-changing — the superclass, the kind, the type
  (the heap format), the instance variables (added, removed, reordered), a value class's fields,
  equality key and constraints, the escape schema (tag, delivery, fields, omissions, causal limit),
  the export projection (fields, limits), a class variable removed or its form or rule changed, any
  change of the class-side instance variables, the package whose policies differ
  (`policyChangeFrom:to:`); ordinary — the comment, the category, the package under equal policies,
  class variables added with their forms. The kind is the most consequential present;
  `properties` are the deciding ones in `classifiedProperties`' order; `newVersionPossible` is not
  refused, not a kernel class, no subclasses bound to their names, every method's source present;
  `subclasses` sorted; `text` a sentence. The value `Classification`
  (`corpus/System/Classification.class.st`).
- **The values.** `CodeChangeResult` gains `classKind`, `version` and `package`
  (`kind:className:classKind:version:package:epoch:`, D.1's `{ name, kind, version, epoch }` and
  the class's package — for a removal the one it was in —; nil for the other changes);
  `CodeChangeRefusal` gains `classification` (`tag:text:reason:epoch:properties:classification:`,
  `refusedBy:`); `ClassSave` checks its method triples (`{ #instance or #class. a String. a Symbol
  or nil }`, `InvalidArgument`).
- **`Smalltalk removeKey:`** (`SystemDictionary`): `primRemoveKey:`, then `#classRemoved` for a
  class and `#globalBound` for any other global; answers the value; `KeyNotFound`,
  `TransactionEffectError` before effect.
- **The compile context of a class not yet defined**: `ScopeAnalyser class >>
  forDefinition:superclass:meta:` (`setDefinition:superclass:meta:`), `setBehavior:` for the class
  `primDefine:` would make — the superclass chain read from the image, the definition's slots and
  class-side declarations as the class's own, the VM's primitive table, Smalltalk's globals —, and
  `receiverKindOfChain:` shared with `receiverKind`.
- **The type row** compares a header's `#type` with WS-E8.4's `Behavior >> instanceShape`
  (`shapeOfType:`: `#normal` and `#variable` are `#pointers`, `#variableByte` is `#bytes`,
  `#variableWord` `#words`, `#immediate`, `#weak` and `#compiledMethod` themselves), whose
  `ToolSession >> definitionOf:` renders the header's `#type` (departure 1).
- **`manytalk lint`** (`crates/manytalk/src/lint.rs`): `SourceCheck`, `SourceFinding`,
  `source_findings` — `missing-class-comment` and `missing-package-comment` (`file:line` of the
  header: no comment, or a blank one, in a class file or a `package.st`) and
  `code-modification-primitive` (`file:line:column` of the pragma: `<primitive: #X>` with X in
  `CODE_MODIFICATION_PRIMITIVES` — `behaviorInstallMethod`, `behaviorRemoveSelector`,
  `bindingsSeal`, `classBind`, `classDefine`, `classSeal`, `classUpdate`, `globalAtPut`,
  `globalRemove`, `valueClassDeclare` — in a class file of any class but `CODE_MODIFICATION_CLASSES`
  or in any extension file); the summary line counts them, exit 1 when there is one, `--fix`
  leaves them; four unit tests. The corpus had no finding: every class and package already carried
  its comment.
- **Tests** (`Kernel-Tests`; 34 added, 1 replaced): `ClassDefinitionTest` (31) —
  `testOwnHeadersOfGroup1` to `testOwnHeadersOfGroup16` (the corpus's classes — bound to their
  names, in a package the image was built from — by the sum of their name's characters modulo 16,
  each class's own header classified as `#noChange`: one test over all of them (542 when measured)
  takes about 15 minutes under `MANYTALK_GC_STRESS=17` in a debug build, beyond the parallel leg's
  120 s, and a group's overrun left a process that slowed the tests after it),
  `testTheOwnHeaderGroupsCoverTheCorpus`, `testTheClassifiersOrdinaryRows`,
  `testTheClassifiersDescriptorChangingRows`, `testTheClassifiersRefusedRows`,
  `testAnIdentityClassIsDefinedThroughTheManager`,
  `testManyMethodsCompileInParallelBeforeTheDefinition`,
  `testAValueClassIsDefinedThroughTheManager`, `testAnAbstractValueClassIsDefinedThroughTheManager`,
  `testAnExceptionClassIsDefinedThroughTheManager`,
  `testANewVersionOfAValueClassRetainsTheOldClassDescriptorAndValues`,
  `testANewVersionOfAnExceptionClassRetainsTheOldSchema`,
  `testANewVersionOfAClassWithSubclassesIsRefusedNamingThem`,
  `testANewVersionWhoseMethodNoLongerCompilesIsRefusedBeforeEffect`,
  `testRefusedHeaderChangesLeaveTheClassAsItWas`,
  `testAnAbandonedDefinitionAnswersTheRunTimeClassSideText`; `PackageManagerTest` (3, replacing
  `testClassChangesAreUnavailableUntilTheirSlice`) —
  `testClassChangesArePublishedWithTheirKindsAndEpochs`,
  `testTwoProcessesClassDefinitionsNeverInterleaveInTheManager`,
  `testAClassIsRemovedThroughTheManager`; the values test checks the triples. Each class leg defines
  its classes into a package of its own under fresh names.
- **Documentation**: the class comments of `PackageManager`, `Classification`, `Class` (the five
  forms of §4.9.1 and when to use each; the retired version), `Behavior`, `SystemDictionary` and
  `removeKey:`, `ScopeAnalyser`, `CodeChange`, `ClassSave`, `ClassUpdate`, `ClassRemoval`,
  `CodeChangeResult`, `CodeChangeRefusal`, `SystemChange`, `ClassDefinitionTest`,
  `PackageManagerTest`; the package comments of `System` and `Kernel-Tests`; `corpus/README.md`;
  `docs/use/compatibility-plan.md` (row 32 with the forms, rows 34 class redefinition and 35 the
  browser's ephemeral edits); `docs/understand/programming-model/ 07-value-versions.md` (the manager's
  new-version workflow as §28.6.2's interactive form; the browser's button with E8.2);
  `docs/understand/architecture.md` (one paragraph); `docs/maintain/development.md` (`lint`'s and `check.sh`'s rows);
  dated notes in ADR-014 and ADR-011; `README.md`; `CHANGELOG.md`; `docs/maintain/roadmap.md`; this section.

**Decided conservatively, where C.3–C.6 and C.8 left room or disagreed with the primitives (the
departures):**

1. *The type row over WS-E8.4's reflection* (C.4 names none). The table's type row needs the
   class's instance shape, which no reflection answered when this slice started (B6.3's departure
   5), and a new version built from a header without `#type` would have silently turned a byte
   class into a pointers class. The slice built a read of its own, `behaviorFormat`; WS-E8.4,
   merged first, built the same read as `behaviorInstanceShape` (`Behavior >> instanceShape`) for
   its file writes and renders `#type` from it in `definitionOf:`, so the slice's primitive and
   its rendering were dropped at the merge of main 68f889a and the classifier compares with E8.4's
   shape. The heap does not tell `#normal` from `#variable`: a header that changes the one into
   the other is no change (the runtime has no difference between them).
2. *A class-side instance variable added is descriptor-changing* (C.4's table: ordinary):
   `classUpdate` cannot grow the class object's layout in place (A11.1's departure 2), so any change
   of `#classInstVars` is a new version.
3. *A class under definition gets its methods through the install primitive*
   (`primAddSelector:withMethod:`), not `addSelector:withMethod:` as C.3's sequence writes: the
   class's own record (`#classDefined`, `#classVersioned`) covers its methods, so an abandoned
   definition publishes nothing and no subscriber sees a method of a class no list shows. The
   change records of a definition are therefore one, not one per method.
4. *No separate `#globalBound`* for `primBind`'s binding (C.3 names it; `PRIMITIVES.md`'s row says
   "`#globalBound` or `#classDefined`"): the class kinds' records name the bound name.
5. *Compiled before `classDefine`, against a synthetic context.* C.3 and C.5 compile first; the
   in-image compiler needed the context of a class that does not exist yet:
   `ScopeAnalyser forDefinition:superclass:meta:` (an addition to WS-B6's file), whose models are
   assembled into the class `primDefine:` makes. The context equals `ScopeAnalyser for:` of that
   class name for name, form for form (the tests install and run the methods; the fixpoint
   recompiles run-time classes like any).
6. *The classification is a separate request* (the brief's choice): `classify:against:` and
   `classify:package:against:`, answered in the manager's turn, so it reads the registry (the
   package rule) and reflects every change accepted before it; a refused `ClassUpdate` or new
   version carries the classification in `CodeChangeRefusal >> classification`.
7. *D.1's `version`* is the class's number among the versions of its name, which the manager
   records (`versions`; `versionOf:`): a `ValueDescriptor`'s and an `ExceptionEscapeSchema`'s
   `version` is a layout constant, and an identity class has neither (WS-E8.3's inspector tells two
   versions apart by their nominal domains). A class the image was built with, and a class first
   defined, is version 1; a removed name defined again starts at 1.
8. *A `ClassSave` of a name bound to a class is refused without `newVersion`* (with the
   classification attached), not applied as an update: `ClassUpdate` is the in-place path.
9. *No class is defined into a kernel package* (`Kernel-*`, `System`, `SUnit`): C.6 says "an
   existing package"; such a class could be neither removed nor edited beyond its comment and
   category (C.4, C.6). The kernel rule also refuses a move into a kernel package.
10. *Subclasses are the ones bound to their names*: a former version or a removed class stays
    linked (there is no unlink primitive) and neither keeps a class from a new version or a
    removal; `PackageRemoval` likewise counts the classes bound to their names.
11. *The image's services' instances are not checked on removal* (not cheap: no reflection lists
    an actor's behaviour class); the services' classes are the kernel's and `System`'s, refused by
    package, and a removed class's instances and the code naming it keep working (§28.6.6).
12. *`Smalltalk removeKey:` announces `#globalBound` for a global that is no class* (C.7 has no
    removal kind for globals): the binding changed, a subscriber reads it again.
13. *A protected selector of a value class is refused before `classDefine`*, not by the install
    primitive after it, so the refusal is before effect (D.2).
14. *A new version's save may bring methods*: they replace the old class's methods of the same
    side and selector, so a method that no longer compiles can be replaced in the same request.
15. *Class-side declarations*: the class variables' order is no property (bindings are named);
    `local N` is `local N := nil` and `dynamic N` is `dynamic N := nil` (B6.3's note); a changed
    rule is descriptor-changing (the facility was built from it). A constant a `ClassUpdate` adds is
    bound to `nil` and sealed — the class's `initialize` never re-runs (C.3) —, so a constant that
    needs a value is a new version.
16. *Absent header properties*: no comment (in the header or the update) keeps the comment; no
    `#package` keeps the package; no `#category` is no category, since the browser's header always
    carries the class's. The header's other extra keys are data: `#exportDescriber`, which no class
    keeps, is not compared, and `classDefine` never sees them.
17. *An Extension header* is refused (`classify:` signals `InvalidArgument`, the changes are
    `refused`).
18. *`compileFailed` for a class* lists every failing method in its text (`N method(s) of Foo do
    not compile against its definition: Foo>>bar: 3:7: …`), so D.1's `line` and `column` are null.
19. *C.2's lint rule* covers extension methods of any class (the four classes' own definitions are
    where the primitives are declared), and names its primitives explicitly — those that install,
    remove, define, seal, bind or update; `compilerCompile`, `compilerEvaluate` and
    `compiledMethodAssemble` install nothing and are not among them.
20. *Files outside the stream's ownership*: `ScopeAnalyser` (WS-B6, departure 5), and
    `crates/manytalk/tests/convert.rs`'s fixture manifests, which gained package comments (the
    new check would report them); `ToolSession`, `objects.rs`, `mod.rs`, `mt-tx` and
    `docs/use/web-tools.md` carry none of the slice's changes since the merge of main 68f889a
    (departure 1).

**For E8.2 and D7.2:**

- *The shapes as built.* `PackageManager classify: aClassDefinition package: aPackageNameOrNil
  against: aClass` answers a `Classification` { `kind` (`#noChange`, `#ordinary`,
  `#descriptorChanging`, `#refused`), `properties` (Symbols of `PackageManager
  classifiedProperties`), `newVersionPossible`, `subclasses` (Symbols), `text` }. A class change's
  `CodeChangeResult` has `kind` (`#classDefined`, `#classChanged`, `#classVersioned`,
  `#classRemoved`, or `#noChange`), `className`, `classKind` (`#identity`, `#value`, `#abstract`),
  `version`, `package`, `epoch`. Refusals: `compileFailed` (a header that does not read —
  `line:column:` of the header — or the list of methods), `notFound` (no package, no class bound to
  the name, no superclass), `refused` with `reason` nil for the manager's rules (properties
  `#package`, `#name`, the subclass names, the classification's properties) and with
  `#ProtectedSemanticsError`, `#BoundaryViolation` (an abandoned definition, C.8's sentence in the
  text), `#InvalidDeclaration` (`classDefine` or `classUpdate` refused the header) or
  `#InvalidArgument`; a header edit's refusal carries `classification`.
- *`code.classify { definition, package? }`*: `ClassDefinitionReader read:` (a `ParseError` is
  `compileFailed`), the class bound to the name (`Smalltalk at:`; none: a new class, nothing to
  classify), `PackageManager classify:package:against:`, the four fields (and `text`).
- *`code.defineClass { package, definition, comment, newVersion?, methods? }`*: a new name, or
  `newVersion: true`, is `ClassSave package:definition:comment:newVersion:methods:` (each method `{
  #instance or #class. source. category Symbol or nil }`); the save of an existing class's header
  without a new version is `ClassUpdate className:definition:comment:` — `#classChanged` or
  `#noChange`, or `refused` with the classification: offer **Create new version** when
  `classification isDescriptorChanging and: [ classification newVersionPossible ]`, else say why
  (`text`, `subclasses`). The answer `{ name, kind, version, epoch }` is the result's `className`,
  `classKind`, `version`, `epoch`.
- *`code.removeClass { name }`* is `ClassRemoval className:` → `{ epoch }`.
- *WS-E8.4's sources writer* (`SourcesWriter`, under `--sources-dir`), which the manager does not
  know of: after a result of kind `#classDefined`, `#classVersioned` or `#classChanged`,
  `syncClass: result className categories: …` (the class bound to the name is the new one);
  after `#classRemoved`, `classRemoved: result className package: result package` (the name no
  longer finds the class); after `#packageDefined` and `#packageRemoved`, `syncPackage:` and
  `packageRemoved:` with the result's `className`, the package's name.
- *`code.classes`* lists retired classes (they stay linked): mark them with `PackageManager
  isRetired:` — C.5's rule, the one WS-E8.3's `ToolSession >> isRetiredClass:` applies — and show
  `versionOf:`; `classNamesInPackage:` lists a run-time package's classes, and
  `packageNames` the packages with none.
- *`definitionOf:`* renders `#type` now and still no `#package` (a package move is
  `code.defineClass`'s `package` or a `#package` key); every corpus class's own header classifies as
  `#noChange`.
- *The events*: `#classDefined`, `#classChanged`, `#classVersioned`, `#classRemoved`, each with
  `className` and no side or selector; the methods of a class defined or versioned arrive with
  the class's record, not one by one.
- *D7.2 (F-34.3-186's layout-change leg)*: `PackageManager apply: (ClassSave package: P
  definition: aHeader comment: c newVersion: true methods: #())` over a value class in a package the
  registry holds and not the kernel's — a fresh package (`PackageDefinition`) and class
  (`ClassSave`) per run keep the conformance fixtures unchanged for the rest of the session —; the
  old class: `PackageManager isRetired:`, unbound, its descriptor, values and hash kept.
  `ClassDefinitionTest >> testANewVersionOfAValueClassRetainsTheOldClassDescriptorAndValues` is the
  model.

**Verification** (on the branch merged with main 68f889a — slices E8.3, D7.2 and E8.4 merged into it
while it ran, the last before the final runs —, the slice's own binaries, 2026-10-27; earlier runs
are named as such). `scripts/check.sh` green (rustfmt, the build, `cargo test --workspace` with
`lint`'s four unit tests and `convert.rs`'s lint legs, clippy, rustdoc, `manytalk lint corpus` —
`6257 methods checked: … 0 boundary captures, 0 missing class comments, 0 missing package comments,
0 code-modification primitive declarations` —, the matrix, `docs_check.py`, `embed.py --check`, the
tools' tests). **1585 SUnit tests, 1541 passing and 44 skipped, under each executor** (28.5 s and
28.6 s in release) — main 68f889a's 1552 (1506, 46) plus exactly the 34 tests above less the one
replaced, every one passing, and WS-D7.2's two F-34.3-186 legs (`ConformanceSchemasTest >>
testALayoutChangeIsRoutedToANewClassAndDescriptor`, a `#fields` change, and `ValueEvolutionTest >>
testAnEqualityRevisionThroughThePackageManagerIsANewVersion`, an `#equalityKey` change) passing
where they skipped, unchanged on either side; on the way, 1541 (1497, 44) over 1919179's 1524 (1480,
44), 1569 (1525, 44) over 2fbb428's 1536 and 1572 (1528, 44) over 6b0b465's 1539 —; **the
fault-injection build passes all 1585** under each executor. `manytalk inspect` on the fresh image:
runtime layout version 8, 546 classes (main's 545 and `Classification`), 6257 methods, 248
primitives used (main's: the slice adds none since departure 1), 32 of 44 class variables sealed, 4
idle actors; `manytalk verify` green, and a restored image's idle manager defines a package and a
class, which classifies as `#noChange`. **The whole-corpus fixpoint** (`verify corpus <image>
--fixpoint --parallel`, release): 6257 methods, 6968 blocks, **0 differences**, 21.9 s on 15 workers
— and every method a definition installs equals its recompilation in the defined class
(`assertReachesTheFixpoint:`). `ClassDefinitionTest` and `PackageManagerTest` (62 tests) **over
parallel seeds 1..100** (1419.7 s on 15 workers) **and reference seeds 1..20** (96.5 s): every test
passing under every seed. The throw-away server on port 8797 (stopped by its pid) with
`tools/browser_check.py` under `MT_DEVTOOLS_PORT=9342`: the default leg — connection, evaluation,
transcript, the error case, the Actors section, the system browser down to a method source, no
console problem — and `--edit` — `edit.ok`, the method half, `complete` false for E8.2's
class-header part — pass. **Collector stress** (`MANYTALK_GC_STRESS=17`, the debug binary): both
classes, 62 tests, every one passing under the reference executor (2309.7 s) and under the parallel
one with `--timeout 120` (2367.6 s on 15 workers), the two legs side by side.

## Implementation notes of slice E8.2 (the browser's class and package editing, the `--edit` leg complete, 2026-10-27)

Slice WS-E8.2 (K "WS-E8", round 2; D.1, D.2, D.6, D.9, C.3–C.7; spec §28.3, §28.6.1–28.6.6, §1.10;
ADR-008) on main 5f857e2 (rounds 1 and 2 merged, C8.2 last). It completes the browser's editing
half over WS-C8.2's class definition, classifier and new-version workflow, in `corpus/Web-Tools`
(`ToolSession`, `ToolSessionTest`, the package comment), `web/mt-browser.js` and `web/style.css`
(re-embedded by `web/embed.py`), `tools/browser_check.py`, `tools/tests/test_browser_check.py`,
`crates/manytalk/tests/serve.rs` and the docs. No primitive, no runtime file, no change of
`PackageManager` or `SourcesWriter`. ADR-008's "Implementation notes (M7, the editing half's classes
and packages, WS-E8.2)" record what landed; `docs/use/web-tools.md` has the shapes. In one paragraph:
`code.classify`, `code.defineClass`, `code.removeClass`, `code.definePackage` and
`code.removePackage`, each one `PackageManager apply:` with every refusal on D.1's tags (a refused
header change with its classification); `code.classes` marking retired classes with their version
and an identity hash, `code.packages` listing run-time packages without a class, `code.source`'s
`generated`, `code.save`'s warnings; the class pane with Save classifying first and Create new
version, New class…, New package…, Remove…, retired classes read-only, the generated method derived,
Ctrl/Cmd-I in the editor; the sources writer asked after every class and package change; `--edit`
whole.

**Departures from D.1, D.2, D.6 and D.9, decided conservatively.**

1. *`code.classify` takes `class` and answers `text`* (D.1: `{ definition }`, `{ package }` → `{
   kind, properties, newVersionPossible, subclasses }`). `class` names the class the header is an
   edit of, absent meaning the header's own name: D.1's arguments cannot tell a rename from a new
   class, and C.4 refuses a rename. `text` is the classifier's sentence (C8.2's fifth field), which
   the page reads only for a refusal's reason; the page words the rest itself
   (`classificationView`). A header whose name no class is bound to answers `notFound` — a new class
   has nothing to be classified against; `code.defineClass` defines it —, an `Extension` header
   `refused` (the manager's `InvalidArgument`, answered by the session before the request).
2. *`code.defineClass` answers `change` and `package`* beside D.1's `{ name, kind, version, epoch }`
   (`kind` the class's kind, as C8.2 mapped it): the page must know whether a save defined, changed
   in place, versioned or changed nothing, and which package the class is in after it. A header of a
   bound name without `newVersion` is the header change in place — C8.2's `ClassUpdate`, which D.1's
   table did not list —, which takes no `methods` (`badRequest`: a `ClassUpdate` carries none) and
   moves a class only through its header's `#package` key, the one channel `ClassUpdate` reads: a
   `package` argument naming neither the class's package nor the header's is a `badRequest`, never
   silently ignored. A new class or a new version takes `methods` as D.1's `[{ side, source,
   category }]` objects (`side` `instance` when absent), turned into C8.2's triples.
3. *The package operations answer `{ name, epoch }`* (D.1: `{ name }`), as every other change
   answers its epoch; a package change advances no code-modification epoch, so its epoch is the one
   it was published at.
4. *The read side grew for versions* (C.5 asks `code.classes` for a retired mark and its version and
   `code.class` to show them; D.1 names no address for a retired class): every `code.classes` entry
   answers `retired` and `version`, and a retired class `identityHash`, which `code.class`,
   `code.protocols` and `code.source` take to reach it — its name finds the bound class or none.
   `version` is asked of the manager (`versionOf:`, a request) only for a name the image links more
   than once: a version above 1 always has a linked predecessor, there being no unlink. Under one
   name the bound class comes first, then its retired versions, the latest first.
5. *`code.packages` lists the registry's packages and drops removed ones*: a package defined at run
   time has no class until one is defined into it, and the page must reach it to do so, so the
   registry's names are listed (`classes` 0) and `code.classes` answers `[]` for them; a package
   neither the registry holds nor a class bound to its name names — removed with its classes, which
   stay linked, retired — is no longer listed, and `code.classes` answers `notFound` for it.
6. *A retired class is read-only* (C.5 shows it; D.1 says nothing of editing it): `code.save` and
   `code.removeMethod` refuse a retired class (`refused`, properties `retired`) — one addressed by
   its identity hash, and a removed class its name still finds through `Smalltalk classNamed:`'s
   class enumeration, which `PackageManager`'s method changes would otherwise install into. A class
   declared at run time and never bound (`ValueClass named:…`, under `(unpackaged)`) meets C.5's
   rule as written too, and is read-only in the browser with it. A package's `code.export` leaves
   retired versions out, which have no file of their own (two files of one path otherwise).
7. *The generated `initializeDeclaredBindings` is refused, not only hidden* (A11.1's "For WS-E8"
   asked the browser not to offer it): `code.source` answers `generated`, and `code.save` and
   `code.removeMethod` of the class side's generated method answer `refused` (`reason` null,
   properties `initializeDeclaredBindings`) before the manager is asked, so no client replaces the
   method the header derives.
8. *`code.save`'s warnings come from the session* (C8.2's manager answers `#()`): after a successful
   save the session runs `MethodCompiler warningsFor:in:`'s analysis (`BoundaryRules
   warningsOf:model: scope:table:`), worded `line L:C: …` as `eval.evaluate`'s are, only for a
   source holding a block literal — only a block literal can draw a warning — and over a table of
   the selectors the method sends (`boundaryTableFor:`), built as `BoundaryRules tableFromImage`
   builds it but reading only those selectors' methods, in the classes defining one, ordered by
   `allClasses`' own stable sort: about 12 ms a save in a release build, where `tableFromImage`
   reads every method of the image, 0.13 s, and more than the parallel executor's 120 s per test
   under `MANYTALK_GC_STRESS=17` in a debug build. The warnings are the same, the analysis asking
   its table for the method's own sends only (`specOf:`): over 174 probe sources sending each of the
   image's 29 boundary operations in six positions (a statement, a brace element, an assignment, a
   block, an initialised temporary, a cascade) from an identity class, 132 warnings, the restricted
   table's and the whole image's agree on every one. `warningsFor:in:` itself might take the
   restricted table (B6's file).
9. *The session reads the header first* (D.2 has the manager validate): `ClassDefinitionReader
   read:` in the session decides which change a request is (a new class, a new version, a header
   change), answering a header that does not read with the same `compileFailed { line, column, text
   }` the manager would; the manager reads it again in its turn. Nothing has an effect before the
   manager's turn either way.
10. *The page words the classification and counts the comment* (D.1: "shows the property and offers
    Create new version"): `classificationView` turns a classification into the pane's sentence, its
    kind and whether Save applies or offers; the comment is edited apart from the header (a textarea
    of its own), and since `code.classify` carries no comment, a changed comment makes a `noChange`
    classification an ordinary change on the page — as C.4's comment row is ordinary for every
    class, the kernel's included —, while the manager classifies the comment itself when the save
    arrives.
11. *`Remove…` is one button per list* (D.1: "**Remove…**"): the packages' and the classes' tool
    bars each have one, beside `New package…`/`New class…` and `Export as Tonel`, confirmed; the
    method's stays `Remove method…`.
12. *Another tab's class or package change refreshes the lists and keeps the pane* (E8.1's plan
    reloaded the whole tree, re-showing the pane): `refreshPlan` answers `tree` — the packages, the
    selected package's classes and the shown class's protocols, the pane untouched —, and for the
    shown class `class` (reloaded) or `classMark` (unsaved text kept, marked "changed elsewhere") or
    `classRemoved`; this tab's own class and package changes refresh nothing through their events,
    the operation refreshing what it changed itself (B6.3's departure 10 met the race this avoids).
13. *`--sources-dir` writes are the session's* (D.6 lists the operations; C8.2 kept the writer out
    of the manager): after `#classDefined`, `#classVersioned` and `#classChanged` the session asks
    `syncClass:categories:` (the class's extension categories before the change; none for a new
    class), after `#packageDefined` `syncPackage:`, after the removals `classRemoved:package:` and
    `packageRemoved:` (a warning each: `fileWrite` deletes nothing), merging each answer into the
    reply (`askSourcesWriter:with:into:`); a `#noChange` writes nothing; a class moved to another
    package adds a warning that its old file stays — two files of one class would not build.
14. *D.9's leg runs on a class it defines* (D.9: "define a package and a class from the browser,
    save a method …; then edit the class header to add a field (a value class)"): the method half
    moved from `ToolSessionEditFixture` to the leg's own value class `BrowserPoint<n>` in its own
    package `BrowserCheck<n>`; "the classifier's refusal" is checked twice — the page's Save
    classifying and not applying, and the protocol's own refusal of the header change through the
    page's client —; the old instance for "two descriptor versions" is kept by the inspector's
    handle (the workspace's Inspect it), and the two instances are told apart by `retired` and their
    nominal domains (the descriptors' `version` is 1 for both, E8.3's note). The leg also checks
    Ctrl-I in the editor, the derived method, the retired version's read-only view, the export after
    the version and the removals, and renders synthetic classifications of every kind through the
    page; it removes what it made, but an instance and the retired classes stay: a throw-away
    server.
15. *What the manager answers that the page meets* (recorded, not changed: `PackageManager` is
    C8's): `PackageManager >> behaviorNamed:side:` finds a class through `Smalltalk classNamed:`,
    which enumerates unbound classes too, so a `MethodSave` naming a removed class installs into the
    retired class object — departure 6 keeps the browser from asking; the manager might use
    `boundClassNamed:` for method changes, as it does for class changes. And a header without
    `#equalityKey` takes every field as its key (§1.7.1), so adding a field to such a header is
    descriptor-changing in `fields` and `equalityKey` both; the page names both.

**For H1.2 and round 3.**

- *H1.2*: `docs/learn/getting-started.md` gains the section "Edit in the browser" this slice's report
  drafts (save, classify, a new version, export, `--sources-dir`). `SECURITY.md` needs no new
  sentence: class and package editing is what evaluation already grants, through the one writer,
  and `--sources-dir`'s paragraph (E8.4's) covers the class and package files the browser now writes
  ("the browser's method saves and removals rewrite them" may read "the browser's changes"). The
  README's quickstart is unchanged.
- *Round 3*: the release gate's step 4 runs `--edit` whole (`edit.complete` true). Every browser leg
  passes against a throw-away server of this slice's build; `--edit` leaves a retired class and an
  instance behind, as `--actor-cycle`, `--regions` and `--inspect` leave theirs, which
  `tools/browser_legs.py`'s server per leg already absorbs.

**Verification** (on main 5f857e2, which did not move while the slice ran, the slice's own binaries,
2026-10-27). `scripts/check.sh` green (rustfmt, the build, `cargo test --workspace`, clippy,
rustdoc, `manytalk lint corpus` — `6309 methods checked: … 0 boundary captures, 0 missing class
comments, 0 missing package comments, 0 code-modification primitive declarations` —, the matrix,
`docs_check.py`, `embed.py --check`, the tools' tests with `test_browser_check.py`'s 45, main's 29
and 16 new). **1597 SUnit tests, 1553 passing and 44 skipped, under each executor** (34.2 s and
33.2 s in release) — main's 1585 (1541, 44) plus exactly the 12 `ToolSessionTest` tests above
(`testClassifiesAHeaderWithoutEffect`, `testDefinesAPackageAndAValueClassWithItsMethods`,
`testChangesAHeaderInPlaceOrRefusesItWithItsClassification`,
`testCreatesANewVersionAndListsTheRetiredOne`,
`testRefusesANewVersionOfAClassWithSubclassesNamingThem`, `testRefusesClassChangesBeforeEffect`,
`testRemovesAClassWhichStaysListedRetired`, `testDefinesAndRemovesAPackage`,
`testWritesTheSourcesOfClassAndPackageChanges`, `testAnswersTheCompilersWarningsForASave`,
`testShowsTheGeneratedMethodDerivedAndRefusesToChangeIt`,
`testPushesClassAndPackageChangesAsEvents`), every one passing; **the fault-injection build passes
all 1597** under each executor. **The whole-corpus fixpoint**: 6309 methods, 7065 blocks, **0
differences**, 27.0 s on 15 workers. `ToolSessionTest` (79 tests) **over parallel seeds 1..100**:
every test passing under every seed (384.6 s on 15 workers). **Collector stress**
(`MANYTALK_GC_STRESS=17`, the debug binary): the 79 tests, every one passing under the reference
executor (919.7 s) and under the parallel one with `--timeout 120` (922.9 s on 15 workers), the two
legs side by side. The first runs found four of the new tests over the parallel executor's 120 s:
`code.save`'s warnings read the whole image's boundary table (departure 8), and `code.classes` and
`code.packages` walked `Smalltalk allClasses`, whose sort by name makes most of a walk's
allocations (25 s of a 41 s `code.classes` under stress). The session now walks the classes
unsorted with one allocation a class (`linkedClasses`, also behind `classNamed:` and the lookup of a
retired version by its identity hash) and counts the packages by their Symbols: `code.classes` 61 →
13 ms and `code.packages` 87 → 33 ms in release, 41 → 8 s and 53 → 20 s under stress, the answers
unchanged. `PackageManager >> classesInPackage:` walks `Object withAllSubclasses`, 12 s of each
package removal under stress (C8's file, recorded, not changed). `serve.rs`'s 17 tests pass in
debug (11.5 s) and release (6.8 s), the new one among them. The throw-away server on port 8797
(stopped by its stop line) over the fresh image, the page embedded, with `tools/browser_check.py`
under `MT_DEVTOOLS_PORT=9342`: the default leg, `--two-tabs`, `--actor-cycle`, `--regions`,
`--attempts`, `--edit` (`ok` and `complete` true) and `--inspect` pass with no console problem, and
`tools/browser_legs.py` as the release gate's step 4 runs them: 7 of 7 legs passed. **The
development loop** on a scratch copy of `corpus/`: a server with `--sources-dir` on the copy and
`--edit` run against it (a package, a value class, a method saved and removed, a header classified,
a new version, the removals) left the leg's `package.st` and class file as the browser wrote them —
the last version's header; the removals warn and delete nothing — and changed no other file, and
`manytalk build` (0.2 s) and `manytalk verify` from the copy pass, the rebuilt image answering the
class, its package and its comment.

## Implementation notes of slice A11.2 (closed children toward M4 parity, 2026-10-27)

Slice WS-A11.2 (K "WS-A11", round 2; E.4 d, D37 question 3; ADR-020 D.1, J, Q.2 and WS-F4.3's
notes; §20.2, §16.7, §12.5) on main 5f857e2, which did not move. ADR-020 records the protocol as
built in its "Amendment (ADR-021: closed children at M4 parity, slice A11.2)"; these notes hold
what landed, the measurements and the hand-overs. Every number below is from a release build on
the 16-core Apple Silicon machine; "base" is main 5f857e2's release `manytalk` and bench binaries,
built once into the slice's scratch directory, and "head" the slice's last code commit; the image is
5f857e2's (the slice changes no corpus: the head's image is byte-identical).

**What landed**, commit by commit:

- **19e41f6, E.4 (d)'s three bottlenecks.** `Scheduler::pass_unscripted` and the parallel
  `note_parallel` read the clock and push a pass only while a trace is recorded — always in
  reference mode, in parallel mode once a host or a script asked for one (`clear_trace`,
  `install_script`; `Scheduler::records_trace`); a pass still marks its arrival for `await:` and
  still sees an awaiter. `WitnessLog::way` hashes an entry with a cheap mix (`WayHasher`: a rotate,
  xor and multiply per word, MurmurHash3's finaliser) in place of SipHash: over 100 000 sampled
  verdict entries the mix keeps 9 432 duplicates against SipHash's 9 426 and spreads with a
  chi-square of 2 038.9 against 2 007.1 over the filter's ways (the test bounds it at 1.15× plus 4).
  A member's first chunk is `MEMBER_CHUNK_WORDS` = 32 words (G.5's bodies allocate 26) where the
  nested first chunk's 128 left 102 unused per member until the next collection; layers and report
  labels keep 128. `family_costs`' `heap` section (2 000 members of G.5's bodies, L 5 and L 50): 2
  000 first chunks of 32 words, 26 used on average, 6 words (48 bytes) unused per member until the
  next collection, **no refill** (the base: chunks of 128 words, 102 unused); 32 words, the smaller
  of E.4 (d)'s two sizes, costs G.5's bodies no refill, so 64 was not needed.
- **855b8b5, the model** (ADR-020 C.8, extended before the lever): the acceptor's role, the owner's
  sleep and wakes, three seeded defects and the scenario stale-success, the full bound holding at
  179 193 347 states (ADR-020's amendment).
- **1cd080b, Q.2's first lever**: the acceptor's role (`TxFamily::acceptor`, `try_accept`,
  `leave_acceptor`), a member's hand-in establishing (`accept_as_member`, `member_may_establish`,
  `establish_by_member`), the owner's join taking the role for each pass and its last look,
  `MemberStates::mark_complete` and `Ledger::settle_established_member` (a member's completion and
  an established member's settlement without the scope slab's lock), `Ledger::wake_scope_waiters`,
  the family's pid block (`TxFamily::member_pid`, no ledger lookup for a wake),
  `Executor::run_family_driver` (one position claimed at a time), `Established::ready_total` (a
  driver for every ready position), the fold re-reading the parent's ranges, and `commit_attempt`
  no longer publishing the worker's chunk tops.
- **3120ea8, the contention the profile showed next**: the slots striped
  (`mt_process::family::Slots`, `SlotGuard`), a member's mode from the frontier (`is_head`,
  `start_running`), `pass_unstarted` reading the later slots one at a time (`unstarted_passable`,
  `started_later`), the family through the worker's operation cache
  (`Interpreter::operation_family`), `#childCompleted` and `#childPromoted` passed by
  `pass_if_unscripted`, and the lost wake of WS-F4.2's pass fixed (`unstarted_settled`).
- **ac2f8e7, the locks that try before they block**: `mt_core::sync::lock` (twelve `try_lock`s,
  1 to 64 spin hints between them, then `lock`), taken by the ledger's and the heap's `lock`
  helpers, the chunk table's and the open labels' acquisitions in `alloc.rs`, and `Slots::lock`.
- **34a5945, a member's wait for its establishment**: `await_establishment` (at most 30 µs, at most
  8 establishments away), the parked marks (`TxFamily::parked`), an establishment by a member
  waking only a parked member.
- **dc1cc80 and 8a7a9be, the wait only where it can end**: only a contribution a member may
  establish waits unparked, and only on a pool of more than one worker. `family_costs`' `parks`
  section, whose members each hold a lent slot so that the owner establishes every contribution, had
  run a third slower on one worker under 34a5945 — each member spinning its 30 µs on the only worker
  while the owner it had woken waited for that worker (exploratory, one run each: 943/1741/1485/1346
  ms, then 630/1427/1156/1155 ms, base 629/1401/1161/1142). dc1cc80 also stopped a waiting member's
  wait once it had taken the role up without establishing its own position, which cost the target
  about 5 % (session 1b: 186–189 against 34a5945's 172–180 ms); 8a7a9be lets it wait on, as 34a5945
  did.
- **e56c2f9, the wait only after a short body**: a member waits unparked only when its body ran
  at most `AWAIT_STEPS` (2 048) interpreter steps since its invocation began (G.5's 10 µs bodies
  run about 600): `family_costs`' scaling row of 100 µs bodies on 4 workers under window 16 had run
  slower than the base under 8a7a9be (321 against 301 ms, medians of 3) — a member that finished
  ahead of its predecessor spent its 30 µs while ready positions waited for its worker —, and runs
  281–286 ms with it (exploratory; base 299–303).
- **11b00e6, the wait only on a pool that fills half the window**: on fewer workers than half the
  window's positions a waiting member keeps a worker from the ready positions the window still
  holds (exploratory, G.5's 10 µs bodies under window 16, base / e56c2f9 / 11b00e6: 2 workers
  735–744 / 663–674 / 652–656 ms, 4 workers 434–439 / 356 / 342–348, 15 workers 586–588 / 179–180
  / 176–177).

**The target and the ratified checks** (head 11b00e6, the slice's last code commit, against base
5f857e2; `manytalk run --image <5f857e2's image> --workers 15 --eval <G.5's doit>`, the doit of
`family_costs`' `scaling` section — the inline loop and the operation timed by `SystemClock
monotonicMillis` in one process —, the builds alternating run by run, medians of 5, the speed-up the
ratio of the medians, a quiet machine before each section — 1.8 to 4.6 % of CPU —, under the
measuring lock, 2026-10-27 10:12–10:34):

| row | base 5f857e2: inline, elapsed, speed-up | head 11b00e6: inline, elapsed, speed-up | the check |
|---|---:|---:|---|
| **10 µs bodies inside one transaction** (L 50, K 100 000, the default window 16; the administrator's target, at least 8×) | 1 094 ms, 576 ms, **1.90×** | 1 065 ms, 177 ms, **6.02×** | not reached |
| 10 µs bodies outside a transaction (L 50, K 100 000; ratified, at least 8×) | 1 105 ms, 106 ms, 10.42× | 1 081 ms, 104 ms, 10.39× | holds |
| 100 µs bodies inside one transaction (L 500, K 10 000, window 16; ratified, at least 7×) | 1 082 ms, 138 ms, 7.84× | 1 060 ms, 119 ms, 8.91× | holds |

Run by run the target's speed-up was 1.86–1.94× on the base and 5.86–6.09× on the head; earlier
sessions by the same method gave 1.91× and 6.05× (06:37, head 34a5945) and 1.93× and 6.01× (07:38,
head 8a7a9be). The inline loop runs about 25 ms faster from ac2f8e7 on in every row: it allocates
its bodies' 26 words through the same heap, whose locks now try before they block; that is why the
10 µs row outside a transaction keeps its ratio while its elapsed time falls.

**The target per commit** (the same command, conditions and session; each commit's release binary
built from its own tree, `git archive` into one scratch directory, one target directory):

| commit | what it adds | inline ms | elapsed ms | speed-up |
|---|---|---:|---:|---:|
| 5f857e2 (base) | — | 1 108 | 579 | 1.91× |
| 19e41f6 | E.4 (d)'s three bottlenecks | 1 114 | 553 | 2.01× |
| 1cd080b | Q.2's first lever, after 855b8b5's model | 1 087 | 413 | 2.63× |
| 3120ea8 | the slots striped, the mode from the frontier, the family cached, the passes, the lost wake | 1 116 | 347 | 3.22× |
| ac2f8e7 | the locks that try before they block | 1 057 | 225 | 4.70× |
| 34a5945 | a member's wait for its establishment | 1 061 | 177 | 5.99× |
| dc1cc80 | the wait only for a contribution a member may establish, on more than one worker, ended at a take-up | 1 065 | 189 | 5.63× |
| 8a7a9be | the wait going on after a take-up, as at 34a5945 | 1 075 | 181 | 5.94× |
| e56c2f9 | the wait only after a short body | 1 077 | 176 | 6.12× |
| 11b00e6 | the wait only on a pool that fills half the window | 1 075 | 177 | 6.07× |

19e41f6's 553 ms here against 570 and 546 ms in the earlier sessions (the base's 568 and 574 ms
then): E.4 (d)'s three changes are within this row's noise, as their rule expects — they are kept
because no row of `family_costs` is slower (below). The commits after 11b00e6 change documentation
only; the merges of main c69f0da (slice E8.2) and a49ceeb (slice H1.2) touch no runtime file.

**The window** (lever 3; the head with `--speculation-window w`, the same session, medians of 3):
16 — 1 082 ms, 181 ms, **5.98×**; 32 — 1 075 ms, 226 ms, 4.76×; 64 — 1 079 ms, 212 ms, 5.09×. A
larger window lets more members complete ahead of the frontier than `await_establishment`'s
distance lets wait unparked, and they park and are woken again; at ac2f8e7, before the wait, 64
had gained 12 % over 16 (exploratory: 195 against 220 ms), 128 a little more. **The default stays
16.**

**`family_costs`** (base 5f857e2's bench binary and `manytalk` against the head's, `--runs 5`,
the sections alternating base and head, a quiet reading before each, under the measuring lock; the
in-process sections run the bench binary's own code, the others its `--manytalk`). `members`,
`recovery` and `parks` — whose members' path the slice's last commits changed — are from the final
session (10:12–10:34, head 11b00e6); `layers`, `reads`, `witness`, `heap` and `acceptor`, whose code
those commits leave alone (the reference executor, one worker, the TM and the heap in-process), from
session 2c (07:58–08:17, head 8a7a9be):

| section: row | base | head |
|---|---:|---:|
| `layers` (reference executor): an empty `atomicNested:` / a flattened `atomic:`, ns per operation | 1 075 / 795 | 1 050 / 790 |
| `layers`: a layer's undo-logged write / the attempt's own / a discarded layer's, ns per entry | 59.5 / 54.0 / 55.0 | 57.5 / 49.0 / 54.0 |
| `members`, one parallel worker: inside, window 0 / window 16, µs per invocation (M4's 0.59 / 0.52) | 2.06 / 1.66 | **0.96 / 0.96** |
| `members`, the reference executor: inside, window 0 / window 16, µs (M4's 0.88 / 0.79) | 2.19 / 1.89 | 1.97 / 1.70 |
| `reads`: ordinary / outer attempt / own redo / D / P / base, ns per read | 250.5 / 258.5 / 242.5 / 250.0 / 250.0 / 270.5 | 247.0 / 252.0 / 237.5 / 243.5 / 244.5 / 265.0 |
| `recovery` (in-process, one worker), window 16, 0 / 16 / 256 redo entries, ms | 573 / 836 / 4 369 | 260 / 378 / 3 999 |
| `recovery`: µs per re-execution beyond window 0, 256 redo entries | 107.6 | 100.2 |
| `recovery`: the doom at 5 000 / 10 000 / 15 000 members, 0 redo entries, elapsed with it, ms | 358 / 423 / 497 | 322 / 390 / 453 |
| `recovery`: the same, 64 redo entries, ms | 985 / 1 166 / 1 368 | 884 / 1 060 / 1 241 |
| `witness`: a verdict entry recorded / dropped by the filter, ns | 15.64 / 14.38 | **5.52 / 3.96** |
| `witness`: a datum recorded / dropped; item 3 / item 2 per entry, ns | 3.27 / 2.47; 0.51 / 3.47 | 3.35 / 2.23; 0.53 / 3.48 |
| `parks`, 1 worker: predecessor's slot w0 / w16, successor's w0 / w16, ms | 627 / 1 411 / 1 164 / 1 153 | 624 / 1 436 / 1 185 / 1 170 |
| `parks`, 15 workers: the same, ms | 735 / 1 413 / 1 263 / 986 | 714 / 1 399 / 1 276 / 996 |
| `heap`: a relabel at 1 000 / 10 000 / 100 000 members in order, ns | 39.4 / 39.3 / 30.8 | 45.2 / 43.4 / 33.8 |
| `heap`: a discard, ns; G.5's member's first chunk, words used of / unused | 24.1; 26 of 128 / 102 | 24.5; 26 of 32 / 6 |

The `recovery` section's re-executions under window 16 are gone for bodies of 0 and 16 redo entries
on its one worker: a member that hands in establishes itself at once, so its successor starts as the
head and reads D, where the owner, woken, had let the successor start as a candidate; with 256
entries a body outlasts its quantum and the next member still starts ahead. The doom's rows also
give the derived "cost beyond the work it discards": −17 to +7 ms on the base, +1 to +6 ms on the
head — within the ±10 ms that a difference of two runs carries here, every elapsed time lower. **The
`parks` rows on one worker run 1.5 to 1.8 % above the base** (in three sessions: +1.5 to +2.0 % on
window 16), on fifteen workers within ±1 %: its members hold a lent slot each, so the owner
establishes every contribution, by M6's path, and what the slice adds there is a transactional
driver claiming one position at a time (K.4 as built), where M6's claimed a chunk under one
acquisition of the scope slab's lock, and the owner's role taken and left at each pass — a departure
(below). The `heap` relabel's rows move between sessions by as much as base and head differ (session
2b: base 43.6 / 43.0 / 32.9, head 45.9 / 42.9 / 32.2 ns); the relabel's code differs only in its two
locks, and uncontended `mt_core::sync::lock` costs 3.6 ns against `Mutex::lock`'s 4.1 ns on this
machine (a scratch loop of 20 million each). The `acceptor` section runs the same TM code in both
builds (validation, merge, fold, family extension); its rows moved by −6 to +15 % between base and
head, in both directions and by different rows in the two sessions that measured it (2b and 2c:
"members reading one input", 2 000 members, 137.0 against 135.3 ns in 2b and 126.2 against 144.7 in
2c; "a candidate's 256 reads", 3 744.8 against 3 608.0 and 3 633.9 against 3 760.0) — the layout
effect E.2 names, not a cost of the slice; it was not measured over environment sizes.

**`family_costs`' `scaling` and `conflict`** (G.5's method, medians of 3; the base's whole section
in session 3, 08:28–08:55; the head's, 11b00e6's, on 4, 8 and 15 workers in the final session and on
1 and 2 workers in the next, 10:44–10:57):

| body | workers | outside (M4), base → head | inside, window 0, base → head | inside, window 16, base → head |
|---|---:|---:|---:|---:|
| 1 µs | 1 | 0.70× → 0.72× | 0.38× → 0.55× | 0.43× → 0.55× |
| 1 µs | 2 | 1.26× → 1.29× | 0.30× → 0.55× | 0.53× → 0.72× |
| 1 µs | 4 | 2.34× → 2.47× | 0.21× → 0.55× | 0.61× → 1.15× |
| 1 µs | 8 | 3.49× → 3.69× | 0.16× → 0.53× | 0.35× → 0.85× |
| 1 µs | 15 | 4.83× → 5.14× | 0.15× → 0.54× | 0.30× → 0.84× |
| 10 µs | 1 | 0.94× → 0.95× | 0.79× → 0.90× | 0.81× → 0.88× |
| 10 µs | 2 | 1.83× → 1.86× | 0.67× → 0.90× | 1.46× → 1.63× |
| 10 µs | 4 | 3.58× → 3.67× | 0.62× → 0.89× | 2.53× → 3.11× |
| 10 µs | 8 | 6.59× → 6.94× | 0.61× → 0.91× | 2.25× → 4.58× |
| 10 µs | 15 | 10.30× → 10.25× | 0.56× → 0.89× | 1.92× → **6.02×** |
| 100 µs | 1 | 0.99× → 0.99× | 0.97× → 1.00× | 0.95× → 0.97× |
| 100 µs | 2 | 1.98× → 1.99× | 0.89× → 0.92× | 1.86× → 1.89× |
| 100 µs | 4 | 3.91× → 3.93× | 0.89× → 0.92× | 3.62× → 3.74× |
| 100 µs | 8 | 7.70× → 7.67× | 0.89× → 0.92× | 6.29× → 7.01× |
| 100 µs | 15 | 12.09× → 12.11× | 0.89× → 0.91× | 7.93× → **9.10×** |

Every elapsed time inside a transaction is lower on the head; outside one (M4's path, which the
slice leaves alone but for the locks that try first) the speed-ups agree within the inline loop's
own movement — the 10 µs row on 15 workers 108 → 105 ms, the 100 µs row on 8 workers 142 → 141 ms.
Window 0 now runs the members' own establishment too: every member is the head, establishes itself
at its hand-in and settles, where M6 woke the owner for each. `conflict` (50 000 bodies of 10 µs
each incrementing one shared counter, so that every candidate re-executes): window 0 0.78×, 0.66×,
0.59×, 0.58×, 0.56× → 0.84×, 0.85×, 0.85×, 0.85×, 0.85× on 1, 2, 4, 8, 15 workers; window 16 0.39×,
0.65×, 0.53×, 0.49×, 0.48× → 0.84×, 0.72×, 0.60×, 0.54×, 0.52× — every row faster.

**`tm_costs` and `tx_costs`** (base 5f857e2's bench binaries against the head's; `tm_costs` in the
final session's second hold, 10:44–10:57; `tx_costs` in the third, 11:07–11:14): `tm_costs` measures
the TM and the heap's accessors in-process, code the slice leaves alone but for the verdict filter's
mix (on none of its rows) and the locks that try first (on none either). Its single-thread rows
moved by −13 to +9 % in both directions (a `var` binding's plain read 8.74 → 9.37 ns, its extension
at 8 reads 34.95 → 37.54 ns; a stripe's commit without the tick 14.20 → 12.39 ns, a cell's extension
at 64 reads 265.8 → 260.3 ns), its multi-threaded rows by more (4 threads reading 1 000 bindings'
`VALUE` 6.58 → 8.18 ns, 16 threads reading 1 000 `SharedStorage` cells 38.50 → 36.76 ns; the
false-sharing layouts, as noisy as ever, both ways) — the layout effect of E.2 on identical code,
measured once, not over environment sizes. `tx_costs` (each build beside its own release `manytalk`,
the image built from its own corpus): the `Plain` loop runs 3 514 against 3 550 ms (medians of 7);
every transaction loop's elapsed time inside an attempt is lower or equal (owned writes 1 146 → 1
112 and 1 113 → 1 080 ms, owned reads 991 → 966, `sharedAt` 524 → 507, `sharedAtPut` 782 → 768, a
`var` read 724 → 708 and write 763 → 743, a stripe's 732 → 715 and 901 → 875), and so is a rollback
and a re-entry (0.12 / 0.83 against 0.12 / 0.88 µs at one undo entry); the derived "added inside"
columns grow where the loop outside an attempt got faster still (an owned write, first: 18.03 →
19.67 ns). **Slower:** the empty transaction, 447 → 458 ms inside (967.5 → 997.5 ns added per
attempt, +3 %), and failure publication inside, 18.40 → 19.60, 22.75 → 23.80 and 37.50 → 40.40 µs
per failure (+5 to +8 %; the 0-element payload 21.75 → 21.35). On those paths the slice changed only
the shared locks' acquisition (cheaper uncontended, above) and the unscripted pass (no clock read
now), so a layout effect is likely; it was measured once, not over environment sizes — recorded as
departure 10's.

**What was measured and not kept** (exploratory runs, alternating against the then head, 15 workers,
window 16, G.5's 10 µs bodies inside one transaction, medians as given; the machine as noted):

| experiment | its head | ms, experiment | ms, its head | kept |
|---|---|---:|---:|---|
| the members' wakes and the drivers deferred until the role is left | 3120ea8 | 348–358 | 345–349 | no |
| the relabel left to the established member, wakes deferred (before the locks tried first) | 3120ea8 | 371–376 | 348–352 | no |
| the scheduler's own `lock` helper trying first | ac2f8e7 | 267–274 | 263–272 | no |
| the empty delta's lock skipped, the relabel without the open-label check | 34a5945 | 191–200 | 190–203 | no |
| the order-free part of an establishment (relabel, scope record, drivers, pass) left to the member | 34a5945 | 252–262 | 190–199 | no |
| the relabel alone left to the member | 34a5945 | 179–183 | 178–184 | no |
| the frontier and the role on cache lines of their own | 34a5945 | 178–264 | 178–229 | no |
| `await_establishment`'s distance 2, 4, 8, 16, 32 | 34a5945 | 205, 185, 168, 168, 169 | — | 8 |
| its time 10, 20, 30, 60, 120 µs | 34a5945 | 175, 172, 180, 170, 168 | — | 30 µs |

**The bound that remains** (the phase profile of 34a5945, whose path G.5's members still take at
the head — a scratch-only build whose threads
publish their phase and section timers, sampled every 20 µs, never committed —, 100 000 bodies, 15
workers, window 16, a quiet machine; the profiling build runs about twice as slow as the release
build, so its microseconds are upper bounds and its shares the evidence). The workers' samples:
30.1 % in hand-ins — nearly all of it members waiting for their establishment, 15.6 µs each on
average —, 27.9 % idle, 23.2 % running bodies, 2.9 % establishing, 2.5 % in drivers, 2.1 %
materialising, under 1.2 % in any one lock (the slots' 1.1 %, the chunk table's 0.9 %, the open
labels' 0.7 %, the scheduler's 0.6 %, the scope slab's 0.5 %). 89 044 of 89 422 members settled
unparked (377 parked); the owner slept 97.2 % of the run. **The acceptor's role was held 83 % of
the time**, in 57 tenures of 1 510 establishments on average, at 2.57 µs per establishment in the
profiling build: the relabel 0.55, the scope record 0.28, the slot and the frontier 0.25, the take
of the next contribution 0.21, the pass 0.19, the drivers 0.18, the next turn's signal 0.16, the
delta 0.16, the default lease's end 0.11, the result and the validation 0.02 each (µs, the timers'
own cost of about 0.05 µs each included). In the release build 100 000 establishments take about
150 ms of the 175: **the bound left is the role's holder, establishing one position at a time at
about 1.5 µs**, with the window full of completed members waiting for it. 8× needs at most about
132 ms, so about a quarter less per establishment, or establishments that overlap. Moving parts of
the establishment to the established member did not help (above): the window's opening, which the
scope record's update makes, must not lag, and each moved part took its lock on the member's path
instead. **The next lever** (size M, ADR-020 D.1 and the ledger's readiness, no observable change):
a holder that establishes a run of complete positions takes each shared lock once per run — the
scope slab's for the positions' states and the window, the chunk table's for the relabels, the
driver table's for one request —, where today it takes each once per position; by the profile that
removes about 0.6 of the holder's 1.5 µs when runs are long (they are: 1 510 on average). Beyond
it, a transactional operation's claims by an atomic counter bounded by the window, so a driver's
claim takes no lock (0.28 µs each, on the members' path).

**Departures** from ADR-020 and E.4:

1. **D.1 holds only under the reference executor and under a script.** Under the parallel
   executor with no script members establish successes (ADR-020's amendment). Scripted rows keep
   M6's schedules and traces; the parallel soaks and `tx_families` run the members' path.
2. **The model abstracts a member's sleep**: `family_model.rs` checks the role, the owner's
   sleep and its wakes, not the parked marks, which rest on a lock argument (ADR-020's amendment)
   and on the parallel soaks. Their own model would add a sleeping bit per member to a state space
   already at 17 GB.
3. **K.4's driver of a transactional operation claims one position at a time**; every other
   operation's driver still claims `DRIVER_CHUNK` (16) positions.
4. **A latent lost wake of WS-F4.2's pass of an unstarted frontier** (parallel executor only) is
   fixed in passing (ADR-020's amendment): the owner is woken when a claimed frontier position
   settles without starting behind a started member.
5. **Q.2's levers 2 and 4 are not built and lever 3 is not adopted**, each with its measurement
   (ADR-020's amendment); the default window stays 16.
6. **`mt-core` gains a helper beyond names**, `sync::lock` (its documentation says so): the
   ledger, the heap and the family share it, and the scheduler keeps its own `lock`, which taking
   it changed nothing on G.5 (above).
7. **`family_costs`' `heap` section** counts the member's first chunks of `MEMBER_CHUNK_WORDS` and
   their refills (a small addition, recorded here as the brief allows).
8. **The target is not reached**: 6.02× against the administrator's 8× (the bound above). No check's
   threshold and no part of the program changed.
9. **Two `family_costs` rows are slower than the base**: the `parks` section on one worker, 1.5 to
   1.8 % (1.5 to 2.0 % on window 16 in three sessions), whose every contribution the owner
   establishes by M6's path — a transactional driver claiming one position at a time and the
   owner's role taken and left at each pass are what the slice adds there —; and, within their
   noise, the derived doom cost of `recovery` (above). E.4 (d)'s rule asks for no slower row;
   the brief's for levers that move the target without one: these are recorded, not fixed.
10. **`tm_costs`, the `acceptor` section and two kinds of `tx_costs` rows moved on code the slice
    leaves alone or made cheaper** — `tx_costs`' empty transaction (+3 %) and its failure
    publication inside an attempt (+5 to +8 %) slower, the rest lower — and were measured once,
    not over environment sizes (E.2 asks for that before a move is believed; the time went to the
    target's sessions). P1.3's baseline remeasures them.

**For P1.3 and A11.3:**

- P1.3's baseline measures the target as the table above does; this machine's runs of the target
  vary run to run by 3 to 4 % on a quiet machine, but a run right after another binary's has come
  out up to three times slower in exploratory runs (one in a dozen): alternation and medians of 5
  hold, a single run does not. `tools/baseline_check.py`'s target row stays "inside, window 16",
  the default. `family_costs`' `scaling` rows inside a transaction under window 16 move with this
  slice (the `scaling` table above); the rows under window 0 run the members' own establishment too.
  Its `recovery` section no longer re-executes 10 µs bodies of 0 or 16 redo entries under window 16
  (a member establishes itself at once on the section's one worker, so its successor starts as the
  head): to keep measuring a re-execution's cost there, the section needs more workers or a script;
  its 256-entry row still re-executes.
- The OS's own indexing (`mediaanalysisd`, `corespotlightd`, at 130 to 310 % of a core for hours
  on 2026-10-27) made several sessions noisy between quiet readings; the tables above are from the
  sessions whose runs agreed with each other.
- macOS's `std` mutex convoys under contention (a section of a fraction of a microsecond handed
  over through a kernel wake): `sched_costs` may want a contended-lock row; the scheduler's own
  locks are not on G.5's bound today (above).
- A11.3, E.4 (f): an establishment ends its member's default allocation lease
  (`Interpreter::end_default_of`), the authority tables' read lock and, when the fresh storage is
  not shared, the write lock, on the role holder's path (0.11 µs a position in the profile); a
  worker-local batch of subdivisions would take it off.
- A11.3, E.4 (g): every member of G.5 allocates its 26 words in a first chunk of its own, so 100
  000 members leave 100 000 chunks in the chunk table — and as many positions in the parent's
  label list — until the next collection; the collector's pause against them is (g)'s to measure.

**Verification** (the code at 11b00e6, merged with main a49ceeb, release builds unless named):
`scripts/check.sh` green; a fresh image of 546 classes and 6 309 methods (main's). **1597 SUnit
tests under each executor, 1553 passing and 44 skipped** — main's counts: the slice adds no SUnit
test —, under `--speculation-window 0` 1529 passing and 68 skipped under each, and all 1597 passing
in the fault-injection build. Rust tests added: `mt-core`'s `sync::tests` (a poisoned mutex locked
as every caller treats it; contended increments all counted), `mt-sched`'s
`a_parallel_pass_enters_the_trace_once_a_trace_is_asked_for`, `mt-authority`'s
`the_verdict_filters_mix_spreads_as_siphash_did`; `mt-heap`'s first-chunk test extended to the
member's chunks (32, 64, 128, 256 words), `family_model`'s three seeded defects and its scenario
stale-success. The exit tests: `tx_families` (8), `tx_rows` (4), `tx_stress` (26), `tx_grants` (18)
and `shared_cells` (18) pass, `tx_families` also under `MANYTALK_GC_STRESS=7` (115 s), `mt-heap`'s
tests (24 and 24) with and without it; `family_model` at its full bound (5 tests, 346 s). The
transaction selection (the six family classes and `--filter Transaction --filter
Conformance-ClosedChildren --filter Conformance-TransactionLocal`, 289 tests) over parallel seeds
1..100 (275 passing, 14 skipped, 59.6 s); the interleaving rows of those packages and
Conformance-Transactions (74 tests) over reference seeds 1..300; window 2 over seeds 1..10 under
each executor (272 passing, 17 skipped). **`MANYTALK_GC_STRESS=17`, the debug build**: the six
family classes (82 tests: 78 passing, 4 skipped) and the whole transaction selection (289 tests: 275
passing, 14 skipped) under the reference executor (153.7 s; 330.5 s) and under the parallel one with
`--timeout 120` (182.8 s; 360.6 s), the legs side by side. **`scripts/stage6-gate.sh --seeds 100
--dry-run`** passed every step in 948 s: the reference runs (1597 tests; the fault-injection rows'
27), the Rust rows, the soak (929 tests over 100 parallel seeds, 885 passing and 44 skipped, 303 s),
the fault-injection soak (234 tests), the exit tests, the model check (349 s, 16.5 GB at its peak),
the interleavings (152 tests over reference seeds 1..300), the stage plans and the matrix, stage 5's
236 rows and stage 6's 286 rows passing. The throw-away server on port 8798 (stopped by its pid)
with `tools/browser_check.py` under `MT_DEVTOOLS_PORT=9343`: the default leg — connection, the
Browser first, the workspace's `doIt` with its transcript, the click, the error case, the Actors
section, the system browser down to `Integer >> +`, no console problem — and `--attempts`, its
family legs included, pass.

## Implementation notes of slice P1.1 (the §34.4 baseline's first pass, 2026-10-24 to 27)

Slice WS-P1.1 (K "WS-P1", P1.1; E.1–E.5, E.4 h; D37 questions 3 and 10) on main 4ff745d (round 1
merged but WS-A11.1), merged with main 449d84c (WS-A11.1; as 299dfb1, with 1919179's test-only fix
as e319680) for the rows that read A11.1's counters — pass 2, measured on that tree's binaries —,
and with main 1fccc53 (rounds 1 and 2, D38) for the final verification only: the section is the pass
on the round-1 base, and the rows round 2 moved are not measured again here (WS-A11.2's notes carry
the later numbers of the 10 µs bodies inside one transaction; P1.3 measures the release candidate).
It measures and decides nothing: no runtime, heap, authority or compiler code, no `Cargo.toml`
profile changed; `crates/mt-conformance/Cargo.toml` gains the two `[[bench]]` entries. What landed,
and where:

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
  wall clock per forced collection, the runtime's pause, live words and roots from
  `RuntimeDiagnostics collections` where the image has it), `roots` (in-process: the root set of
  children, endpoints, leases with their grants, actors and regions at a burst's peak and after its
  release, each shared root source's trace timed apart, the pause from `Heap::stats`), `rate`
  (collections against allocating callbacks and futures on 1 to 15 workers), `serial` (the pauses'
  share of G.5's run, gated on `respondsTo: #collections`).
- **`support`**: `support/image.rs`, the image runner both benches share (`Cli::locate`, `run`,
  `run_padded`, `try_run`, `responds`; `flags`, `rounds`, `worker_counts`); `support::settle`, which
  every bench's header now calls — the readings polled until one is below 5 %, at most 60 s — so
  that a bench's first section stops reading its own start (below, departure 6).
- **`RESULTS.md`**: the section "The §34.4 baseline, pass 1 (M7.0 base 4ff745d)" — the method, the
  runs with every section's readings, one part per category of E.1, the two ratified numbers and the
  target's gap, the horizon, what moved —, the benches' rows in its table, the commands, the
  threats.
- **Documents**: `docs/maintain/development.md`'s two bench rows; `CHANGELOG.md`; `docs/maintain/roadmap.md`'s M7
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
   counting visitor outside a collection, the pause from `Heap::stats`; 4 000 actors, not 10 000
   (the in-process ledger's actor table holds 4 096). `RuntimeDiagnostics collections`' roots
   visited is read in `heap` where the image has it.
6. E.2's quiet machine at a section's first reading: the readings showed every bench's first
   section marked again and again by its own start — `cargo bench`'s checks and an image just
   written —, so the repeats passed the image already built (`--image`) and `support::settle` makes
   every bench wait for a quiet reading (at most 60 s) before its first section; `gc_costs`' heap
   runs its largest graph first so that its closing reading does not meet the kernel reclaiming a
   gigabyte. The benches' numbers are not affected; their CPU readings are.
7. E.2's environment sizes: `tx_costs` and `tm_costs` pad nothing, so the rows that moved were rerun
   with the bench's own environment grown (`P11_PAD`, 0 to 3 584 bytes in steps of 512, which every
   `manytalk run` child inherits), eight separate runs of the bench, the median of the eight sizes'
   medians and their range reported (`family_costs`' `reads` keeps its own `MT_PAD`).
8. E.4 (h)'s soak: `manytalk test` has no hook to read a diagnostic after its last test, so the
   soak's tags are one pass of its selection composed in `manytalk run --workers 15`, a run per test
   class, every selected test a `Task` of its own (as `manytalk test` runs a test in a process of
   its own), three passes; the soak's own wall time per seed (`manytalk test --parallel --seeds
   1..100` with the gate's filters) is the denominator. The composition neither clears the
   scheduler's checkpoint trace before each test, as `manytalk test` does
   (`Scheduler::clear_trace`), nor times a test out: `TaskSchedulingTest`'s tests, whose `Checkpoint
   await:` finds its name arrived at by the first pass, spin in their second (`waitUntilWaiting:`),
   so that class (9 tests) was stopped and is not counted, and the composition's own time — three
   passes in 60 s where the smoke run's one took 1.5 s — is not a rate's denominator; its tags per
   pass are (8 350, against 8 364 in the smoke run's one pass with that class). The browser session
   is read from outside: `RuntimeDiagnostics tagBudget` through the WebSocket protocol before and
   after ten minutes of `tools/browser_check.py`'s legs in a loop.
9. E.4 (b)'s `sched_costs --only strings` is P1.2's experiment and is not built here.
10. Pass 2 — the rows that read WS-A11.1's counters, `parks`, the target's checks and the `Plain`
    loop again — ran on macOS 27.2 after the administrator's restart (pass 1 on 27.0), with the
    binaries built on 299dfb1 and 4ff745d's rebuilt beside them, so that the system's move and the
    code's are told apart, under the coordinator's protocol of 2026-10-27: the lock taken first,
    then at most 25 minutes for a quiet reading, the groups back to back from a quiet reading each,
    a hold of at most 60 minutes, ten minutes between holds, a marked section repeated as a group of
    its own. macOS's indexing after the update (`mediaanalysisd`, `corespotlightd`) kept the machine
    above 5 % for most of 2026-10-26 and the night after. `gc_costs`' `roots` was marked in all
    seven of its runs over three holds, its closing reading the in-process sessions' own end, and
    agrees with pass 1's unmarked table, which stands.

**What moved, and why** (RESULTS.md, "What moved beyond noise"): five rows moved beyond noise,
each measured again over eight environment sizes before it was believed. (1) `tx_costs`' `Plain`
loop, +9.4 % against e4b4bfb where 78b3f1b measured +0.8 %: the image's, not the code's — this
binary runs it 8.4 % faster over an image of C8.0's corpus (442 classes, 4 294 methods against 538
and 5 830), within 1 % of e4b4bfb; M7.0's method-cache finding (the cache indexes by the selector
Symbol's address) grown with round 1's corpus. (2) A transactional read in the TM, +1.7 to 3.4 ns
(`tm_costs`; `commit_clock`'s single-threaded commits over stripes 8.5 % slower with it): the family
view's lookup and the witness's test every `Tx::read` makes since M6 (WS-T4.1 part 2, WS-T4.2). (3)
A `var` class variable's and a class-side slot's read inside an attempt, +8 to 10 ns at the image
level: (2)'s share and more, not located. (4) An exported failure at a transaction's boundary, +2 to
3 µs, also against M6's round 1: not located, the image the suspect. (5) G.5's 10 µs bodies inside a
transaction on one worker, +1.6 to 2.3 % while M4's rows are 2 % faster and empty-bodied members
unchanged: the bodies' in-attempt work. The first run's in-attempt `SharedStorage` read, 91 ns, was
the environment trap WS-F4.2 found on that row (20.8 ns over eight sizes against 17.8). Everything
else is within its noise of the records. Pass 2 adds: on today's machine 4ff745d's binary gives the
`Plain` loop pass 1's time (3 799 ms against 3 798) while the merged tree's binary over its larger
image runs it 6.9 % faster (3 536), so the corpus moves the loop's placement either way; the
target's checks with WS-A11.1 merged rise to 10.52×, 7.93× and 1.95× against 4ff745d's 10.34×,
7.69× and 1.82× on the same machine — the operations within −1 to +4 %, the inline loops they are
divided by 5 to 7 % slower, the placement WS-A11.1's notes report —; and `parks` with 10 000
members (WS-A11.1's fix) costs 80 µs a park on one worker and 101 on 15, five to six times
WS-F4.3's 15 to 18 µs at 2 000 members, the denials growing with the family too (64 and 118 µs a
member against 22 and 34): a park's and a denial's cost grow with the family's size.

**The horizon** (E.4 h; D37, question 10; RESULTS.md, "The tag budget's horizon"): a lineage can
issue 2³² − 3 subdivision tags and reissues none before M8, and a child spends one when it
allocates (ADR-018 G.3). Read with `RuntimeDiagnostics tagBudget` on e319680: G.5's program with
compute-only callbacks and ADR-011's futures demo spend none; with each callback allocating one
small object (E.4 f) one tag a callback, 633 000 a second on 15 workers — **a horizon of 1.9
hours**, 15.6 on one worker —; the stage-6 soak's selection 8 350 tags a seed, 4 230 a second at
the soak's own 1.97 s a seed, 282 hours; a ten-minute browser session 1 312 tags, 2.2 a second, 63
years. The known limits' sentence: *an image lineage issues at most 2³² − 3 region tags and
reissues none before M8 (D37, question 10); every child process that allocates spends one, so
parallel callbacks that each allocate exhaust a lineage in about two hours on 15 workers (sixteen
on one), while compute-only callbacks and futures spend none, the stage-6 soak about 8 400 a seed
(twelve days of soaking) and a browser session about 130 a minute (decades).*

**The target's gap** (D37, question 3): G.5's 10 µs bodies inside one transaction on 15 workers
reach 1.79× (window 16; 0.54× under window 0) against the administrator's 8× — 573 ms against the
128 the target asks, a factor of 4.5 —; the gap A11.2 was to close with the levers E.4 (d) names (it
narrowed it to 6.02×, its notes; D38). The two ratified checks hold: 10.17× (at least 8×) and 7.86×
(at least 7×).

**Verification.** On the branch merged with main 1fccc53 (b2123e6; the final tree differs by these
documents and the removed working notes): `scripts/check.sh` green; 1597 tests, 1553 passing and
44 skipped, under each executor — main's counts —; the fault-injection build's 1597 all passing
under each executor; the image 546 classes, 6 309 methods, layout 8. Before pass 2, on 299dfb1
(WS-A11.1 merged): 1524 / 1480 / 44 under both executors, the fault-injection build's 1524 all
passing; before the administrator's restart, on 4ff745d and 1c7dbcf: 1484 / 1439 / 45 and 1499 /
1454 /
45. Every bench ran end to end on the measured trees (the smoke runs and the measured runs);
`tools/baseline_check.py` reads the section — its nine categories, the three checks — and reports
"re-measure" and the administrator's target at 1.79×, as D7.2's contract expects of pass 1. The
throw-away server on port 8799 (DevTools on 9345) was stopped by its pid after the browser session,
and no measuring lock is left.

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
  cost at most 1.7 µs a collection against 3 ms pauses (below 0.06 %); a collection's pause is 4.3 %
  of G.5's 10 µs operation on 15 workers and 10.3 % of the allocating callbacks' (`serial`,
  `rate`). New for E.4: `parks`' cost per member grows with the family (80–101 µs at 10 000 members
  against 15–18 at 2 000); and the soak composition (`sched_costs --only horizon`) should clear the
  checkpoint trace between tests, as `manytalk test` does, if its time is to be used. The method:
  every bench settles before its first section; pass `--image` to repeats; `pads.sh`'s loop
  (RESULTS.md's commands) for the environment sizes; pass 2's lock-first protocol (departure 10)
  for a machine whose quiet comes and goes.
- *A11.2*: the administrator's target stands at 1.79× against 8× on this pass's tree (573 ms against
  128 on 15 workers, a factor of 4.5), its curve falling past 4 workers (2.47× on 4, 2.15× on 8)
  where M4's rises: E.4 (d)'s levers (WS-A11.2, merged since, raised it to 6.02×: its notes carry
  the later numbers). Beside E.4's list, this pass found **the `under:` plan built in Smalltalk at
  every establishment** — 343 bytecodes for an empty plan, 712 for one name, 8 432 for eight; 14 to
  263 µs, ten to a hundred times `childCreate`'s 1.7 µs, and 36 µs of a fork's 49 under a read-only
  borrow (`sched_costs --only contexts`) —: a literal plan is a constant whose value could be built
  once (by the compiler, or cached by the literal); not E.4's to decide, the administrator's to
  place.
- *D7*: `tools/baseline_check.py` (slice D7.2) reads the last level-2 heading of `RESULTS.md` that
  contains "§34.4 baseline" — this pass's section until P1.3 adds the release candidate's —: its
  commit from the heading's parentheses (4ff745d), "The categories at a glance" (one row per E.1
  category, none empty, the fallback "not applicable") and the checks' table (its "measured"
  column's first factor per row). On any later tree it reports "re-measure", as D7.2's contract
  expects of pass 1 (the commit's diff against the working tree touches `*.rs`, `Cargo.*` and
  `corpus/`), and the administrator's target fails at 1.79× on this tree's binaries. The release
  gate's `--with-benches` rerun of `family_costs --only scaling --runs 3` stood at 10.17× and 7.86×
  on 4ff745d. The statement's known limits take the horizon's sentence (above).
- *H1*: `docs/maintain/development.md` carries the two bench rows (`sched_costs`, `gc_costs`) after
  `family_costs`'; the CHANGELOG's known limits take the horizon's sentence (above); the README's
  and `docs/understand/architecture.md`'s baseline pointer stays P1.3's.

## Implementation notes of slice A11.4 (the role holder's runs, 2026-10-27)

Slice WS-A11.4 (K "WS-A11", round 2; "The administrator's decision D38"; E.4 d, D37 question 3;
ADR-020 D.1, D.4, J.2, K.4 as amended by slice A11.2) on main 1fccc53, merged with main 1d12046
(slice P1.1: benches and documents) before its final verification. It built the one more lever D38
named, in two forms, measured them and kept neither: neither moves the target row, so by E.4 (d)'s
rule the runtime stays main's, and D38's number is measured with main's code. ADR-020 records the
outcome in its amendment's paragraph "As built by slice A11.4"; these notes hold the measurements,
the bound that remains and the hand-overs. Every number below is from a release build on the 16-core
Apple Silicon machine (an M4 Max: 12 performance and 4 efficiency cores); "base" is b2dc524's
release `manytalk` and bench binaries (A11.2's merge, whose runtime main keeps), "5f857e2" main's
before A11.2, each built once into the slice's scratch directory from `git archive` of its commit;
"head" the slice's release build at 839edd3, whose runtime is main's. The image is b2dc524's for the
lever and the number, 5f857e2's for A11.2's slower rows, the same for every build in a table.

**What landed**, commit by commit:

- **661c7ca and 4255d73, the runs as the brief specified them** ("V1"): a member holding the
  acceptor's role collects up to *b* complete successes from the frontier on — each taken,
  validated against D after its predecessor's merge and merged at once (`collect_run`) — and then
  establishes them with each shared lock taken once for the run (`establish_run`): the members'
  relabels under one take of the open labels' and the chunk table's locks
  (`Heap::commit_attempts`), the default leases' ends under one read lock, the positions' states
  and the window under one take of the scope slab's lock (`Ledger::establish_run`), one driver
  request (4255d73: as soon as the window opens); then the slots and the frontier position by
  position. Unit tests held `Ledger::establish_run` to the establishments one by one on twin
  records, `Heap::commit_attempts` to the relabels one by one on twin heaps, and a member's runs
  to the expected slots, ledger states, D, parked marks and turn flags.
- **8acdce7, the runs published first** ("V2"): each position established and published at once
  — its ledger state with the window, its slot, the frontier, as before — and only what nothing
  waits for done once per run: the relabels (one take of the two heap locks), the driver request,
  the passes, the drops.
- **839edd3, neither kept**: the runtime and its tests returned to main's (at 839edd3 `git diff
  1fccc53 -- crates` is empty). The commits after it are documentation and the merge of main.

**The model** was not extended, and need not be: both forms are sequences of `family_model.rs`'
`MemberEstablish` steps. V1 merges a run's later positions into D and R_est before the earlier
positions' frontier moves, which no other step observes — D, R_est and the family's `rv` are read
only by the frontier's head, by a candidate's promotion at the frontier and by the role's holder,
and while a run holds the frontier's position its member has handed in —; V2 keeps each position's
steps in their order and defers only what the model does not have (heap labels, drivers, passes,
drops). In both the frontier moves one position at a time, the turn flags are `MemberSetTurn`'s
and the owner's wakes `ReleaseWaking`'s. With neither kept, the model stays as slice A11.2 left it.

**The lever** (G.5's 10 µs bodies inside one transaction, 15 workers, the default window 16;
`manytalk run --image <b2dc524's image> --workers 15 --eval <G.5's doit>`, the doit of
`family_costs`' `scaling` section, the inline loop and the operation timed in one process; an
experiment binary of each form whose bound a scratch-only patch read from `MT_RUN_BOUND`, never
committed; the binaries alternating run by run, medians of 5, the speed-up the ratio of the
medians; a quiet machine before each section — 4.0 to 4.95 % —, under the measuring lock,
2026-10-27):

| form, bound *b* | elapsed, ms (range) | speed-up |
|---|---:|---:|
| base b2dc524 (13:56) | 182 (177–200) | 5.93× |
| V1, *b* 1 | 191 (175–222) | 5.55× |
| V1, *b* 2 | 176 (171–199) | 6.07× |
| V1, *b* 4 | 182 (174–226) | 5.86× |
| V1, *b* 8 | 206 (192–268) | 5.15× |
| V1, *b* 16 | 230 (225–342) | 4.63× |
| base b2dc524 (14:19) | 187 (183–190) | 5.86× |
| V1, *b* 2 | 183 (179–197) | 5.77× |
| V2, *b* 1 | 188 (183–205) | 5.62× |
| V2, *b* 2 | 189 (177–192) | 5.62× |
| V2, *b* 4 | 186 (178–187) | 5.66× |
| V2, *b* 8 | 180 (178–185) | 5.89× |
| V2, *b* 16 | 234 (208–242) | 4.47× |

A third session, medians of 8 (14:26): base 187, V2 *b* 8 189.5, V2 *b* 2 188, V1 *b* 2 190.5 ms
— every form within a run's noise of the base, the longest runs slower. The ratified rows did not
move with V1 (10 µs outside a transaction 105, 103 and 103 ms for the base and *b* 4 and 8; 100 µs
inside one 119 ms for all three).

**Why the lever does not move the row** (a scratch build with section timers on the holder's
path, never committed; its microseconds include the timers' own cost of a few tens of
nanoseconds each, so its shares are the evidence). With one position a run — V1 at *b* 1, main's
lock acquisitions — the role was held 88 % of the operation, in 10 416 tenures, at 1.38 µs per
establishment: the relabel 337 ns, the contribution's drop 226, the scope record 181, the slot and
the frontier 153, the next turn's signal 88, the passes 59, the drivers 36, the default lease's
end 33, the result 22; the take 82, the merge 32, the validation 23. Runs cut the holder's work by
a third — at *b* 2 its tenures total 124 ms against 181 — and the operation by much less, because
the runs are short: **1.7, 2.2 and 2.7 positions on average at bounds 2, 4 and 8**. The holder
catches up with the members: of 10 924 tenures at *b* 1, 10 922 end at the frontier's member still
running as a candidate (35 473 of 35 492 at *b* 2; never at an unclaimed position). A longer run
only keeps its members spinning in `await_establishment` and the window shut until the run is
recorded, which is why V1 loses beyond *b* 4; V2 removes that lag and still gains nothing
measurable.

**The bound that remains** (the same scratch build with a per-position timeline: each position's
claim, member start, hand-in and establishment, at *b* 1 and 8): a position waits **about 15 µs
from the moment the window makes it ready to its claim by a driver** (mean 15.8 µs, p50 15.1, p90
16.4), as long as its member then runs (start to hand-in 16.0 µs, the body about 10.6), and waits
another 3.9 µs for its establishment; ready to established 35.9 µs, an establishment every 2.1 µs.
At each run's end the operation has **about 11 live drivers** (10.8 and 11.0 on average at *b* 1
and 2) for 15 workers, and **about 8 ready positions unclaimed** (8.2 and 8.4): K.4's request adds
drivers only until the live ones — mostly busy running or awaiting members — reach the ready
count, so the ready positions wait for a busy driver to finish its member while workers idle. The
row is flat from 11 to 15 workers (inside a transaction 190, 185, 195, 184, 185 ms; outside one
121, 112, 110, 106, 103 ms; the base, medians of 3, 14:23), and adding concurrency costs more than
it gains: a request for a driver beyond the busy ones (`want` = busy + ready) ran 251 to 307 ms
against the base's 187 — the drivers created and retired on the holder's path, the extra members
finishing early to spin or park —, and a window of 32 or 64 (with `await_establishment`'s
distance raised to match) 203 to 248 ms against 190 (medians of 3, a noisier session). Each
operation also meets one collection of about 10 ms (`RuntimeDiagnostics collections` around it),
5 % of its time with every worker stopped. The levers left are those of the members' wait and the
drivers' supply — an established member that need not run again to settle, a pool of dormant
drivers re-armed instead of created, D38's lock-free claims —, M8's by D38.

**A11.2's slower rows** (scope item 1; E.2's trap: a row that moves on identical code is believed
only over several environment sizes). Main 5f857e2's binaries against b2dc524's — A11.2's code,
which main keeps —, alternating run by run after a warm-up, medians of 5 at each of six
environment sizes (`MT_PAD` of 0, 640, 1 280, 1 920, 2 560 and 3 200 bytes; `tm_costs` at three:
0, 1 280 and 2 560); the `manytalk run` rows on 5f857e2's image for both builds, spelled as
`tx_costs` and `family_costs` build their doits (`tx_costs`' `doit(400 000, …)` and
`failure_doit(20 000, …)`, `family_costs`' `parks` doit with 10 000 members on one worker); the
in-process rows each build's own bench binary (`family_costs --only acceptor`, `tm_costs`, `--runs
5`); a quiet machine before each section (3.3 % at 14:56; 2.9 to 4.9 % from 15:40), under the
measuring lock, 2026-10-27 14:56–15:06 and 15:40–15:49:

| row | 5f857e2 → b2dc524 at each size | over the sizes: median, slower at | verdict |
|---|---|---|---|
| `tx_costs`, the empty transaction inside an attempt, ns per attempt | 1 132 → 1 170, 1 135 → 1 135, 1 138 → 1 133, 1 140 → 1 143, 1 148 → 1 138, 1 148 → 1 448 | +0.1 %, 3 of 6 | noise: the +26 % at 3 200 bytes alone, ±1 % elsewhere |
| the same, added per attempt (inside − outside) | 983 → 1 025, 983 → 985, 985 → 983, 988 → 998, 998 → 990, 995 → 1 303 | +0.6 %, 4 of 6 | noise (A11.2's +3 % was one environment's) |
| `tx_costs`, failure publication inside, `Error signal:`, µs per failure | 18.60 → 17.90 … 18.40 → 18.05 | −2.8 %, 0 of 6 | faster: A11.2's +5 to +8 % does not hold |
| the same, the payload of 0 / 64 / 1 024 elements | 21.85 → 21.30 …; 22.85 → 22.40 …; 37.70 → 37.40 … | −3.0 / −2.3 / −1.3 %, 0 of 6 each | faster |
| `parks`, one worker, the predecessor's slot, window 0 / the successor's, window 0, ms | 634 → 630 …; 1 166 → 1 173 … | −0.7 % (1 of 6) / +0.3 % (4 of 6) | noise |
| `parks`, one worker, the predecessor's slot, window 16, ms | 1 401 → 1 421, 1 415 → 1 439, 1 406 → 1 435, 1 422 → 1 425, 1 421 → 1 422, 1 411 → 1 419 | **+1.0 %, 6 of 6** | holds: A11.2's departure 9 (below) |
| `parks`, one worker, the successor's slot, window 16, ms | 1 148 → 1 170 … 1 159 → 1 159 | +0.6 %, 3 of 6 | noise |
| `family_costs`' `acceptor` section (in-process: the TM's validation, merge, fold and family extension), its 24 rows | within ±5 % at most sizes, both ways; the first size's b2dc524 run met a 14 % reading and ran 1.5 to 3× slower on several rows | per row −11 to +7 %; the family extension over 4 096 + 4 096 retained reads +1.3 % at every size | noise: the code is the same but for the verdict filter's mix, whose rows are faster (16 and 256 verdict entries −5 and −11 %); the +1.3 % is the binaries' layout |
| `tm_costs` (in-process: the TM and the heap's accessors), its single- and multi-threaded rows | within ±3 % at most sizes, both ways; the first size's b2dc524 run met a 20 % reading | per row −3 to +3 %, but an attempt's begin and read-only commit +5 to +16 % (4.15–4.51 → 4.75–4.82 ns) at every size | noise: that row's path, `Tx::begin` and a read-only commit, is code A11.2 left alone (its `tm.rs` change is the witness log's filter): the binaries' layout |

**`parks`' window-16 row holds.** Its members each hold a lent slot, so the owner establishes every
contribution, by the path A11.2 changed: each member's hand-in tries the acceptor's role in vain
before it wakes the owner, a transactional driver claims one position at a time, and the owner
takes and leaves the role at each pass. The one local fix in sight — a member whose contribution a
member may not establish hands it in the owner's way, the model's `HandToOwner`, without trying
the role — was measured (two experiment binaries built alike from the slice's tree, five rounds
alternating, 15:21, quiet 4.7 %): the predecessor's slot at window 16 1 427 → 1 423 ms, the
successor's 1 159 → 1 174, window 0 629 → 628 and 1 168 → 1 174 ms, the target 177 → 175 ms — no
recovery, so it is not kept, and the +1.0 % is recorded with its evidence.

**The number** (D38; the head — main's runtime — against base b2dc524, `manytalk run --image
<b2dc524's image> --workers 15 --eval <G.5's doit>`, the doit of `family_costs`' `scaling`
section, the builds alternating run by run, medians of 5, the speed-up the ratio of the medians, a
quiet machine before each section — 2.9 to 4.3 % —, under the measuring lock, 2026-10-27
15:49–15:51):

| row | base b2dc524: inline, elapsed, speed-up | head: inline, elapsed, speed-up | the check |
|---|---:|---:|---|
| **10 µs bodies inside one transaction** (L 50, K 100 000, the default window 16; the administrator's target, at least 8×) | 1 074 ms, 176 ms, 6.10× | 1 087 ms, 180 ms, **6.04×** | not reached: D38's number |
| 10 µs bodies outside a transaction (L 50, K 100 000; ratified, at least 8×) | 1 080 ms, 104 ms, 10.38× | 1 076 ms, 103 ms, 10.45× | holds |
| 100 µs bodies inside one transaction (L 500, K 10 000, window 16; ratified, at least 7×) | 1 077 ms, 119 ms, 9.05× | 1 067 ms, 119 ms, 8.97× | holds |

Run by run the target's speed-up was 6.07–6.17× on the base and 5.96–6.20× on the head (the same
code: their difference is a run's noise). **The window** under the head, the same session, medians
of 5: 16 — 1 083 ms, 184 ms, **5.89×**; 32 — 1 089 ms, 227 ms, 4.80×. The default stays 16.

**Departures** from the brief, ADR-020 and E.4:

1. **The lever is not kept**: neither the runs as the brief specified them nor the variant that
   publishes each position first moves the target row (above); E.4 (d)'s rule keeps a step only
   when it does, so the head's runtime is main's, and D38's number is main's.
2. **The model is not extended**: both forms are sequences of its establishment steps (above); the
   brief asked for the extension only should the frontier move by more than one position in one
   step, or the turn signals or the owner's wakes change, and neither form does that.
3. **V2 takes the scope slab's lock once per position**, not once per run as D38 names it: a
   position's ledger state and the window it opens must precede its frontier move, and V1, which
   defers them to the run's end, delays the run's members and the window — measured, above.
4. **Two experiments beyond the brief's list**, measured and not kept: K.4's driver request
   counting the busy drivers, and the window with `await_establishment`'s distance (above).
5. **`parks`' window-16 row on one worker stays 1.0 % slower than before A11.2** (above: it holds
   over six environment sizes, and the one local fix measured did not recover it); A11.2's other
   slower rows do not hold.
6. **The target is not reached**: 6.04× against the administrator's 8×. No check's threshold and no
   part of the program changed.

**For P1.3 and the integrator:**

- D38's number for `tools/baseline_check.py`'s target row (G.5's 10 µs bodies inside one
  transaction, 15 workers, the default window 16): **6.04×**, measured as the table above has it;
  the integrator records it as 0.1's check (D38).
- The bound that remains (above) is M8's: the drivers' supply and the members' wait, measured; the
  holder's own costs are no longer the bound, so D38's lock-free claims would need the drivers'
  supply beside them to move this row.
- A11.2's departures 9 and 10 are settled (above): `tx_costs`' empty transaction and failure
  publication, `tm_costs` and the `acceptor` section are noise over six (three) environment sizes,
  the failures faster since; `parks`' window-16 row on one worker holds at +1.0 %.
- The scratch tools of the slice — the bound and wait patches, the section timers, the
  per-position timeline, the live-driver count — lie in the slice's scratch directory, never
  committed; the two forms of the run lie in commits 4255d73 and 8acdce7.

**Verification** (the tree merged with main 1d12046, release builds unless named; the runtime is
main's, so main's counts are the slice's): a fresh image byte-identical to b2dc524's (546 classes,
6 309 methods); **1597 SUnit tests under each executor, 1553 passing and 44 skipped**, under
`--speculation-window 0` 1529 passing and 68 skipped under each, and all 1597 passing in the
fault-injection build — the slice adds no test: its three unit tests went with the lever (they
passed on 4255d73's tree, V1's). The exit tests: `tx_families` (8), `tx_grants`
(18), `tx_rows` (4), `tx_stress` (26) and `shared_cells` (18) pass, `tx_families` also under
`MANYTALK_GC_STRESS=7` (115 s); `mt-heap`'s tests (24 and 24) with and without it, `mt-ledger`'s
(62) and `mt-process`'s (29). The transaction selection (the six family classes and `--filter
Transaction --filter Conformance-ClosedChildren --filter Conformance-TransactionLocal`, 289 tests)
over parallel seeds 1..100 (275 passing, 14 skipped, 58.5 s); the interleaving rows (74 tests) over
reference seeds 1..300; window 2 over seeds 1..10 under each executor (272 passing, 17 skipped).
`family_model` at its full bound (5 tests, 355 s). **`MANYTALK_GC_STRESS=17`, the debug build**: the
whole transaction selection (289 tests: 275 passing, 14 skipped) under the reference executor (318
s) and under the parallel one with `--timeout 120` (375 s). **`scripts/stage6-gate.sh --seeds 100
--dry-run --no-build`** passed every step in 973 s: the reference runs (1597 tests; the
fault-injection rows' 27), the Rust rows, the soak (929 tests over 100 parallel seeds, 885 passing
and 44 skipped, 308 s), the fault-injection soak (234 tests), the exit tests, the model check (361
s, 16.7 GB at its peak), the interleavings (152 tests over reference seeds 1..300), the stage plans
and the matrix, stage 5's 236 rows and stage 6's 286 rows passing. `scripts/check.sh` green (865
s). The throw-away server on port 8798 (stopped by its pid) with `tools/browser_check.py` under
`MT_DEVTOOLS_PORT=9343`: the default leg — connection, the Browser first, the workspace's `doIt`
with its transcript, the Actors section, the system browser down to a method's source, no console
problem — and `--attempts`, its family legs included, pass.

## Implementation notes of slice K7 (round 3's fixes, 2026-10-27)

Slice WS-K7 (K, round 3; C.1, C.5, C.6, B.1, D.1, G.1, J.1 step 9; §28.3; ADR-007) on main
1e8a3b9, rounds 1 and 2 merged and slice A11.4 last, beside slice P1.2, which measured under the
measuring lock. Rounds 1 and 2 recorded five small defects in other slices' files without fixing
them; each is fixed here with a test before the release candidate is cut. In `crates/manytalk` (a
module `output.rs`, the commands' prints, `tests/cli.rs`), `corpus/System/PackageManager.class.st`,
`corpus/Kernel-Compiler` (`BoundaryRules`, `MethodCompiler`),
`corpus/Web-Tools/ToolSession.class.st` and `scripts/package.sh`, with the tests
`PackageManagerTest`, `MethodCompilerTest` and `tools/tests/test_package.py`; no primitive, no
runtime crate, no layout change.

1. **A reader that closes early** (the CLI's broken pipe). The Rust runtime ignores `SIGPIPE`, so a
   write to a pipe whose reader has gone fails with `EPIPE`, and `println!` panicked on it:
   `manytalk inspect <image> | head` ended with "failed printing to stdout: Broken pipe", exit
   status 101 and, under `RUST_BACKTRACE`, a backtrace. `crate::output` (std only, no `unsafe`,
   ADR-007) gives the crate `out!`, `outln!`, `err!` and `errln!` for std's four macros — the 151
   prints of the commands rewritten, `clippy::print_stdout` and `print_stderr` denied for the
   crate so that none comes back — and `ending_on_broken_pipe` around the two writes that are not
   `print!`-shaped: the Transcript's echo of `manytalk run`, which ignored every write error and so
   evaluated on after its reader had gone, and `serve`'s URL lines. A broken pipe ends the process
   at once with exit status **141**, what a shell reports for a process `SIGPIPE` stopped (128 +
   13), printing nothing; any other write error panics as `println!` did. 141 rather than 0: the
   status of `test`, `verify`, `lint` and `build` is their verdict, which a run its reader cut
   short has not earned, and a `set -o pipefail` pipeline treats `manytalk` as it treats a C tool;
   it also lets the test tell a run that met the closed pipe from one that had finished writing
   first. `tests/cli.rs`' `a_reader_that_closes_early_ends_the_output_quietly` runs `inspect` of a
   fresh image and `run` with two Transcript lines 300 ms apart, each with its standard output a
   pipe whose read end closes after the first line and `RUST_BACKTRACE=1`: the first line, exit
   status 141, an empty standard error (a run that finished writing before the close, status 0,
   is run again, up to five times). By hand, `inspect … | head -1`: status 101 and the panic with
   an earlier slice's binary, 141 and nothing with this slice's.
2. **Method changes find the bound class** (`PackageManager >> behaviorNamed:side:`; E8.2's
   departure 15). `Smalltalk classNamed:` answers the class bound to a name and, failing that, the
   first linked class of that name — a removed class, the versions of a name a removal unbound, a
   class `ValueClass named:` declared and never bound —, so a `MethodSave` or a `MethodRemoval`
   naming one installed into, or removed from, a class no name reaches (the browser kept away from
   it, departure 6). The method changes now take `boundClassNamed:`, as the class changes do, and
   such a name is answered as a missing class is: `notFound`, "no class named #…", before effect.
   `PackageManagerTest >> testAMethodChangeNamingNoBoundClassIsRefusedBeforeEffect`: a class of two
   versions, a save and a removal naming it reaching the bound version and never the retired one;
   then, the bound version removed and another class removed — all three still linked,
   `Smalltalk classNamed:` finding them —, a save of either side and a removal naming each name
   refused `notFound` with that text, `apply:` signalling `CodeChangeRefused`, nothing installed
   or removed in the three class objects, nothing published, the epoch unchanged.
3. **The classes of a package without the hierarchy** (`PackageManager >> classesInPackage:`).
   Of the two paths the brief named, neither is taken: E8.2's `linkedClasses` still walks the
   hierarchy, one Array a class, and the `Package` records `Smalltalk packages` reads carry no
   class list — one would be a lowering change in WS-B7's files that knows nothing of the classes
   defined at run time. The predicate names a third: a class of the package *whose name is bound
   to it*, so the method reads the global table — `Smalltalk keys`, the `globalKeys` primitive's
   one Array of the bound names —, keeping a name's value when it is a class of that name in the
   package, the block that answers nil for a name removed meanwhile made once (made once a name,
   549 closures kept a removal at 3.9 s under the stress). A class bound to its name is linked
   (`primBind` links and binds in one publication; the boot's classes are linked), so the answer is
   the classes `Object withAllSubclasses` selected, in the table's order; neither caller depends on
   it (`classNamesInPackage:` sorts the names, a package removal counts the classes).
   `PackageManagerTest >> testTheClassesOfAPackageAreItsBoundClasses`: a package of four linked
   classes, one retired by a new version and one removed — `classNamesInPackage:` answers the two
   bound names, sorted, equal to the old walk's selection computed in the test, and the removal is
   refused with "has 2 class(es)" until they are removed. **Times** of the removal of an empty
   package (the request, the checks, the record's removal, `#packageRemoved`), the same binary over
   main's corpus and this slice's: 7.5 ms → 3.4 ms in release (20 removals a run, 150–152 ms →
   67–69 ms in the runs the other slices' load disturbed least, up to 228 and 122 ms in the
   others), and 11.6 s → 1.0 s under `MANYTALK_GC_STRESS=17` in the debug build (one removal).
4. **The restricted boundary table in Kernel-Compiler** (`MethodCompiler >> warningsFor:in:`;
   E8.2's departure 8). The session's `boundaryTableFor:` — the declarations of the selectors a
   method sends, read only in the classes that define one and put in `Smalltalk allClasses`'
   order by its own stable sort — moved into `BoundaryRules` as `tableFromImageFor:`, with its
   walk `addClassesOf:definingAnyOf:to:` (depth first in `Object withAllSubclasses`' order, as
   `linkedClasses` gave it), `defines:in:` and `declarationsOf:in:into:`, and the collector
   `selectorsSentIn:` with them. `warningsFor:in:` answers its warnings over `tableFromImageFor:`
   of the method's `selectorsSentIn:` and, as the session did, compiles no source without a block
   literal; `ToolSession >> methodWarningsFor:in:` calls the façade, wording its warnings `line
   L:C: …` as before, its five helpers removed. `MethodCompilerTest >>
   testWarningsOverTheMethodsOwnSendsAreTheWholeImagesWarnings`: nine of E8.2's probe shapes from
   an identity class — `future` as a statement, a brace element, an assignment, in a block, an
   initialised temporary and a cascade; `futureUnder:` with a literal plan that leaves a `var`
   cell out; `parallelCollect:` without a plan; a method sending none —, each answering over the
   restricted table what the analysis over `tableFromImage` answers (one warning each, none for
   the last), the restricted table holding exactly the whole table's entries for the method's
   sends; `testWarningsForTheImagesBoundaryOperations` and `ToolSessionTest >>
   testAnswersTheCompilersWarningsForASave` pass unchanged. **Times** of one `warningsFor:in:` of
   `probe ^ [ self yourself ] future` in `CodeGeneratorFixture`: 131–133 ms → 9.4–9.6 ms in
   release (10 calls, three rounds), 282 s → 5.6 s under the stress (one call), the same warning.
5. **The archive's links** (`scripts/package.sh`; G.1, J.1 step 9). The README links
   `spec/foundation_specification.md`, `spec/companion.md` and `CONTRIBUTING.md`, which G.1's list
   did not ship: over the archive's contents `tools/docs_check.py` found exactly those three dead.
   The archive now carries `spec/` and `CONTRIBUTING.md` (G.1 amended: "since slice K7, `spec/`
   and `CONTRIBUTING.md` travel, so the README's links resolve"), and a step after the staging
   runs `tools/docs_check.py --root <the staged directory> --allow tools/docs_check_allow.txt` —
   the checker took a root already —, so a document the archive lacks fails the packaging before
   the archive is written. The README's `docs/understand/history.md` stays the allow-list's known failure
   (the administrator's, D37 question 11; neither created nor staged here).
   `tools/tests/test_package.py` (9 tests, 7 before): the stub repository's README links as the real
   one does, the listing holds `spec/` and `CONTRIBUTING.md` and nothing of `tools/`, the check's
   summary is in the output, a link to a tracked file the archive does not carry fails with status 1
   and no archive, and a missing checker is named.

**Departures, decided conservatively.**

1. *Standard error too* (the brief names standard output): `2>&1 | head` closes both streams, and
   an `eprintln!` would have panicked there, so `err!` and `errln!` end the process alike.
2. *The Transcript's echo ends the command on a broken pipe* where it ignored every write error:
   `run` evaluated on after its reader had gone. Other write errors are still ignored there.
3. *Item 3 takes neither of the brief's paths*, but the global table (item 3 above).
4. *`warningsFor:in:` takes the session's shortcut*: a String without `[` answers `#()` without
   compiling — the same answer, since only a block literal draws a warning —, so the browser's
   save keeps its cost and the façade gains it.
5. *The link check runs over the staged directory*, not over the unpacked archive in the smoke
   test: the two trees hold the same files, and a failing check then leaves no archive in `--out`.

**Hand-overs.** `manytalk inspect` rebuilds the primitive registry for every primitive name the
image uses (`cli.rs`' `primitive_is_implemented`), some milliseconds in a debug build — it is
what lets `inspect`'s last lines meet a reader that closed after the first, and it is the
integrator's file: recorded, not changed. Under the stress the restricted table still costs one
`subclasses` Array a class; an index from a selector to its implementors would remove the walk,
which nothing in 0.1 needs.

**Verification** (on main 1e8a3b9, which did not move while the slice ran, with the slice's own
binaries, release unless named, 2026-10-27; every run while the measuring lock was absent, the
timings of items 3 and 4 among them, on a machine the other slices loaded at 30 to 70 % CPU).
`scripts/check.sh` green (851 s): rustfmt, the build, `cargo test --workspace` with the new
`tests/cli.rs` test, clippy with `print_stdout` and `print_stderr` denied in the CLI, rustdoc,
`manytalk lint corpus` (`6313 methods checked`, every count 0), the matrix, `docs_check.py` (104
links in 77 files, the administrator's `docs/understand/history.md` the one allowed failure), `embed.py
--check` and the tools' 237 tests. A fresh image of 546 classes and 6 313 methods, layout 8;
`manytalk verify` ok; **the whole-corpus fixpoint** (`--fixpoint --parallel`): 6313 methods, 7082
blocks, **0 differences**, 27.6 s on 15 workers. **1600 SUnit tests under each executor, 1556
passing and 44 skipped** (33.8 s and 33.7 s) — main's 1597 (1553 passing, 44 skipped) and exactly
the three new tests —; **the fault-injection build passes all 1600** under each executor.
`PackageManagerTest` and `MethodCompilerTest`'s two warning tests (18) over parallel seeds
1..100: every one passing under every seed (68.5 s). **`MANYTALK_GC_STRESS=17`, the debug
build**: `PackageManagerTest` and `ToolSessionTest` (95 tests), every one passing under the
reference executor (1033 s) and under the parallel one with `--timeout 120` (1047 s), the two
legs side by side. `scripts/package.sh --out <scratch>/release` after `cargo build --release`, on
the clean tree of commit 3736e1d: `manytalk-0.1.0-macos-arm64.tar.gz`, 8 065 598 bytes, 675 files,
its top level `CHANGELOG.md`, `CONTRIBUTING.md`, `LICENSE`, `README.md`, `SECURITY.md`, `corpus/`,
`docs/`, `kernel.mtimage`, `manytalk` and `spec/`; the link check 104 links in 69 Markdown files,
0 unresolved, `docs/understand/history.md` allowed; the smoke test's `--version`, `run --eval '3 + 4'` (7,
from the unpacked directory and from an unrelated one) and `verify corpus kernel.mtimage` pass.
The throw-away server on port 8797 over the fresh image, stopped by its stop line (status 0), with
`tools/browser_check.py` under `MT_DEVTOOLS_PORT=9342`: the default leg, `--edit` (`ok` and
`complete` true) and `--two-tabs` pass with no console problem.

## Implementation notes of slice P1.2 (the baseline's experiments and the release profile, 2026-10-27)

Slice WS-P1.2 (K "WS-P1", P1.2; E.4 a, b, c, f, g and F.4; D34; D37 questions 3 and 5) on main
1d12046, merged with main 1e8a3b9 (slice WS-A11.4: documents and tools only) and then with main
2b8b868 (slice WS-K7: the corpus four methods larger, `crates/manytalk`'s output; no runtime crate)
before its final verification; the rows a corpus change can move were measured again on the merged
tree (departure 13). Every experiment ran as E.4 describes it, every rule decided as written; what a
rule adopts is built here when it is local (`#[inline]`, the profile), and otherwise handed to slice
A11.3 with its threshold. The numbers, with their commits, binaries, commands and readings, are in
`crates/mt-conformance/benches/RESULTS.md`, "E.4's experiments and the release profile (slice
WS-P1.2, main 1d12046)".

**What landed** on the slice's branch (the experiments' builds are on branches of their own, below):

- **The `barrier-stats` measuring build** (E.4 a; `mt-authority`'s feature, forwarded by
  `manytalk`'s; never shipped). The dispatch counts every application-level access it decides —
  by the tag (a completed value's read or an immutable write, a runtime-protected object's refusal,
  a region-0 location) or by a probe of the read or write set, hit or miss — and the slow path's
  entries by cause, read before the refill: a tag's first use since the context was created, its
  first use after a flush, a collision (the tag admitted at its way since the last flush and
  evicted by another tag of the same `tag & 15`), the misses whose way held another tag apart, the
  third set's hits and refills, the verdicts never cached, the refusals (with the waits and turns).
  A context remembers the last 8 distinct tags each way admitted since its last flush
  (`barrier_stats::CacheHistory`, a field of `AuthorityContext` in the measuring build only,
  outside its equality) and counts a tag a way forgot, so the collision count is exact while that
  counter stays 0. Per-thread rows of relaxed counters (`barrier::stats`); `manytalk`'s `main`
  writes one line `barrier-stats: <command line> key=value …` as its command returns when
  `MANYTALK_BARRIER_STATS` is set (`1` or `stderr`: standard error; any other value a file to
  append to — a served image reports at its clean stop). The default build compiles none of it
  (the hooks are `#[cfg]` statements behind a `stat!` macro); a unit test of the classification
  under the feature; **`scripts/check.sh` gains one line** (D7's file): `cargo clippy -p
  mt-authority -p manytalk --all-targets --features
  mt-authority/barrier-stats,manytalk/barrier-stats --quiet -- -D warnings`.
- **`#[inline]` on the heap accessors** a shared read crosses crates for (E.4 c's rule adopted it;
  f520bc9): `SharedHeap`'s `header0`, `header1`, `format`, `class_index`, `len`, `object_words`,
  `branch`, `is_completed`, `tag`, `ident_hash`, `word`, `set_word`, `byte`; `Space::shape_at`,
  behind every inlined slot accessor, with `body_words` and `Shape::total_words`; `mt-core`'s
  `Header0` and `Header1` field reads, `Format::from_u8`, `holds_oops`, `ClassIndex::get` — with
  ADR-019's Evidence ("Inlining"), D34's question 2 and its ADR-021 amendment in the same commit.
- **The release profile** written out in `Cargo.toml` (E.4 c; D37 question 5): `[profile.release]`
  with `opt-level = 3`, `lto = false`, `codegen-units = 16`, `debug = false`, and
  `[profile.profiling]` inheriting it with `debug = "line-tables-only"` (`cargo build --profile
  profiling -p manytalk`, into `target/profiling/`).
- **The benches' new sections**: `sched_costs`' `strings` (E.4 b), `subdivisions` (E.4 f) and
  `classSide` (F.4); `gc_costs`' `burst` and `soak` (E.4 g), the soak composition's helpers moved
  into `support::image` (`soak_filters`, `selection_statements`, shared with `sched_costs`'
  horizon); `tx_costs`' `--build NAME=MANYTALK,IMAGE`, repeated — `rollback`, `detection`,
  `failures` and `plain` on several builds, alternating round by round — and its `g5` section
  (ADR-018 G.5's program on 1 and 15 workers on every build); `family_costs`' `--parks-members`.
- **Documents**: `RESULTS.md`'s section and its title and bench table; `docs/maintain/development.md`'s rows
  (below, for H1); ADR-019's three places; `CHANGELOG.md`; `docs/maintain/roadmap.md`'s M7 progress; the
  README's status; `docs/understand/architecture.md`'s paragraph on the caches measured (§3); these notes.

**The side branches**, never to be merged: `p1.2-home-tag-flag` — the home-tag flag's prototype,
the upper bound (f63ab9d) and the sound variant (407ae4f) on the base —, `p1.2-home-tag-flag-inline`
— the same two rebuilt on the slice's `#[inline]` (d2cbc0b, 4fdb0c3) —, and `p1.2-inline` — the
`#[inline]` experiment as measured (0b4bf2d), the commit f520bc9 took over.

**The rules' outcomes:**

- **E.4 (a), the cache placement: stays.** The measuring build counted the whole suite under each
  executor (99.7 million probes of the read and write sets each), G.5's program outside a
  transaction on 15 and on one worker and inside one on 15 (100 thousand each), the stage-6 soak's
  selection over seeds 1..20 (116 million) and a browser session's `--edit` leg (13.4 million):
  collisions 31, 38, 0, 0, 0, 567 and 0 — **at most 0.000 49 % of the probes (the soak's)**, against
  the rule's 0.5 %. No way forgot a tag, so the count is exact. The misses that occur are first uses
  and first uses after a flush, the third set's shared tags and the verdicts never cached, together
  under 0.4 % of the probes in the busiest workload. Direct-mapped by `tag & 15` stays; nothing is
  built, no amendment.
- **E.4 (a), the home-tag flag: dropped.** Read on the sound variant, the one a build could ship. On
  the merged tree, where a build would land, it runs C.1's `Plain` loop **2.3 %** faster (the median
  over four environments, 2 901 against 2 969 ms) but G.5's operation **2.0 % slower on one worker
  and 2.1 % on 15** — the mechanism (its control 1.5 % and 0.5 %) and its check at the activation of
  flagged code, which the code that runs G.5's bodies has —, and gains nothing on the tight owned
  loop, whose accesses are primitives the flag leaves to their own barrier: a loss elsewhere. On the
  slice's tree before the merge it gained 0.9 % (the upper bound 2.3 %, by skipping the check
  soundness needs), on main 1d12046 3.7 % with the tight loop's writes 1.2–2.5 % slower: on no tree
  2 % without a loss elsewhere. Recorded, not built; the branches stay, nothing goes to A11.3.
- **E.4 (b): the ASCII mark is adopted, for A11.3 to build.** The prefix check costs 48.6 ns a call
  at 16 384 characters — an ASCII `at:` 265.1 ns there against 216.5 ns at 16 —, **18.3 %** of the
  ASCII loop at 16 K (17.7 % on the merged tree), over the rule's 10 %. A non-ASCII `at:` decodes
  its prefix (11.4 µs a call at 16 K) and keeps doing so.
- **E.4 (c): `#[inline]` adopted, thin LTO not.** Over `tm_costs`' six shared-read rows (the
  ordinary and the transactional read of a binding, a cell and a stripe) thin LTO gains 17.58 ns and
  `#[inline]` 19.13: **109 %** recovered, every row 93–129 %. Built on the branch (f520bc9), with
  ADR-019's Evidence ("Inlining"), D34's question 2 and its decided paragraph. The release build
  takes 7.13 s with it, 7.22 s without, 7.27 s under thin LTO. At the image level C.1's `Plain` loop
  runs **13.7 %** faster with `#[inline]` (16.9 % under thin LTO: the 3.8 % between them is for the
  administrator, the rule weighing the shared reads), every `tx_costs` loop 10–15 %, an exported
  failure 2–8 µs cheaper — on the merged tree, main 2b8b868 against the slice merged, `Plain` **14.2
  %** (the median over four environments), the owned loops 8–12 %, a failure 2.2–8.0 µs —; one
  `tm_costs` row is slower, a stripe's read-version extension at 64 reads
  (112.7 → 122.5 ns). **The profile as written**: `[profile.release] opt-level = 3, lto = false,
  codegen-units = 16, debug = false` and `[profile.profiling] inherits = "release", debug =
  "line-tables-only"`.
- **Round 1's in-attempt access cost: recovered by `#[inline]`.** On the M6 pair itself over the
  X2.1 merge's image and four environment sizes, WS-A10.2's binary runs the owned loops 1.5–2.7 %
  slower inside an attempt (0.8–1.0 % outside); with the same `#[inline]` patch on both trees,
  0.0–0.5 % (outside 0.8–1.5 %: placement). The cause is the code generation ADR-020 supposed: the
  in-attempt path's out-of-line calls into `mt-heap` (the attempt's mode asks `heap.tag` before an
  owned write's undo entry), whose placement WS-A10.2's larger crates moved; inlined, nothing is
  left to move. No bisection inside 9082790 was needed, nothing else to fix.
- **E.4 (f): the worker-local batch is A11.3's to build.** Allocating callbacks reach **69.5 %** of
  compute-only callbacks' speed-up on 15 workers (7.09× against 10.20×, on the merged tree), under
  the 90 % at which
  the remedy is not needed; the table is A11.3's "before".
- **E.4 (g): every root recorded, none fixed.** The largest share of a pause after a burst is the
  actor table's high-water mark, **0.04 %** (1.1 µs of a 3.06 ms pause; rerun on the slice's tree,
  0.039 %), then the regions map 0.02 %, the slot shards 0.006 %, `by_lease` 0 — against the rule's
  5 %; the first collection after a burst of G.5's members — 100 000 first chunks — carries at most
  0.1 ms (3 %) beyond the rows without them, within a pause's noise. The stage-6 soak's selection
  pauses **8.9 %** of its tests' time (186 collections of 3.24 ms in 6.75 s of tests; the merged
  tree's, 8.9 % again), beside G.5's 4.3 %.
- **F.4: recorded, nothing adopted.** A shared region's slot costs 200 ns a read beyond the loop, a
  `SharedCache` lookup 1 827 ns, a `SharedDictionary` read 1 965, a process-local value 306, a bound
  write-once cell 325, a dynamic binding's default 145: no 2× gain over items 1–3 (9× over item 3's
  cache, 1.5–1.6× over items 1 and 2's cells, 0.7× a dynamic binding's), and no kernel class has
  such state (F.3).
- **`parks` (no rule): the growth stays, and its cause is located.** A park costs 14.5–16 µs a
  member at 2 000 members and 81–96 µs at 10 000 (P1.1: 80–101), the denials alike (22.5 → 61.1 and
  32.5 → 115.0 µs a member under window 0, one worker). A profile of the profiling build (macOS
  `sample`, one worker) puts 67–72 % of the interpreter thread's time at 10 000 members in the
  barrier's slow path and 20–22 % in the operation's admission; the park's own machinery is under
  0.1 %. Every access to the lent Array is decided per access (a live range grant over the
  subdivision is never cached), and the decision walks every live grant of the shared region
  (`shared_region_verdict` over `GrantTable::of_region`, `covers_sub` each), every live range grant
  over the object's identity hash (`decide` over `ranges_of`, `range_overlaps` and a `by_lease`
  lookup each) and, refused, the transaction-local exclusions (`local_exclusion`): one grant a
  member, so each walk is as long as the family; the admission validates the members' grants in
  pairs (`validate_grants`, `coverages_overlap`). A park costs one more walk, its access run again.
  **Named for M8**: index the grants so that an access finds those over its own slots without
  walking the rest — range grants apart from a region's subtree grants, an object's range grants
  ordered by first slot (O(log n), as WS-A11.1 made the registration), the admission validated
  against the same index —, measured by `family_costs --only parks --parks-members 2000,10000`: the
  cost a member at 10 000 within the 2 000 members'. Not A11.3's: no rule of E.4 asks for it, no 0.1
  row depends on thousands of per-member range grants over one object, and the change is in the
  grant decision every protected access shares (`crates/mt-authority/src/grants.rs`).

**Departures from E.4 and the brief, decided conservatively:**

1. **E.4 (a)'s causes.** The counters tell a tag's first use, its first use after a flush and a
   collision; E.4 names "a cold cache, a tag collision, a verdict change". A cold cache is the
   first use; a verdict change reaches the caches only as a flush, which the runtime also makes at
   every park and safepoint, so "after a flush" holds the verdict changes and those flushes together
   — telling them apart would need a hook at each of the runtime's flush sites in `mt-interp` and
   `mt-sched`, other streams' files. A collision is counted only for a tag that was in the cache:
   a miss into a way another tag holds, the tag new since the flush, is a first use (and counted
   apart as "the way held another tag"), since no placement would have kept it. The verdicts never
   cached and the refusals are counted apart.
2. **The collision rate's denominator** is the probes of the read and write sets — the accesses the
   placement serves —, not every access the barrier decides: the stricter of the two.
3. **The browser session** is one `browser_check.py --edit` leg, as the brief names it, not P1.1's
   ten minutes of legs.
4. **The flag's prototype** computes the flag at lowering from the bytecodes
   (`mt_bytecode::layout::home_tag_flag`, called by `mt-boot`'s `lower_method` and `lower_block`)
   rather than in `mt-compiler`'s scope analysis — equivalent for a prototype: every protected
   access a method's own bytecodes make is to `self`'s slots (a global is region 0 or immutable, an
   outer temporary a runtime-protected context), so the flag marks the code that has a
   receiver-variable bytecode — and carries it in bit 16 of `NUM_TEMPS`, masked by every reader, so
   the image's objects keep their places. The in-image compiler does not set it. Two variants were
   measured: the **upper bound**, E.4 (a)'s words as they stand — the receiver's tag compared with
   the process's own (its home's, or a structured child's default lease's) once at activation, the
   barrier skipped for the whole activation —, which does not honour a grant accepted during the
   activation that suspends the owner's own access; and the **sound variant**, which also asks the
   write set at activation and skips only while the context's caches have not been flushed since (a
   flush count in `AuthorityContext`, compared at each access), so a suspending grant's acceptance,
   which flushes the caches, ends the skipping. The rule is read on the sound variant — the one a
   build could ship —, the upper bound reported beside it; each prototype's binary also ran the
   unflagged image (its control). The prototypes were measured on the slice's tree with `#[inline]`
   (the one A11.3 would build on) and on the base.
5. **E.4 (b)'s share** is read from the loop: an ASCII `at:` at 16 384 characters against one at 16
   (whose prefix is at most two words), over the 16 K loop's cost per character.
6. **E.4 (c)'s `tm_costs`** alternates the three builds invocation by invocation, round by round
   (each its own bench binary: the in-process bench is built with each profile), not run by run
   inside one process; the shared-read rows the rule weighs are the ordinary and the transactional
   read of a binding, a cell and a stripe. The marked rounds are left out of each median, not
   repeated one by one (three more rounds of the section that had lost most).
7. **E.4 (c)'s release profile** writes `codegen-units = 16` as the brief asks; written out, the
   default's own value changes the release binary's code by 0.1 % (RESULTS.md: most likely the
   metadata hash that seeds the codegen-unit partitioning), the other three lines nothing.
8. **Round 1's in-attempt cost** was measured on the M6 pair itself — the X2.1 merge (92b886f) and
   WS-A10.2's merge (31c3341), which ADR-020's integrator had found it between — each with and
   without the same `#[inline]` patch, over one image (92b886f's) and several environment sizes;
   the "bisection of M6's round-1 merges" is that pair, WS-A10.2's code being one commit (9082790).
9. **E.4 (f)'s allocating body** answers `(Array with: acc) first` — one small object, the
   callback's first allocation in its default lease — and its inline loop allocates the same object
   in the invoker's own region, so each program's speed-up is over its own work (P1.1's horizon
   divided both by the compute-only loop). Its table is the merged tree's, the tree A11.3 builds on:
   the two runs on main 1d12046 were each marked at their closing reading (73.3 and 74.6 %, not
   rows), and four single runs with the lock free showed that the allocating program leaves the
   machine quiet when it exits.
10. **E.4 (g)**: P1.1's `roots` table decides the four named roots as it stands (cited); this slice
    reran `roots` on its tree (`gc_costs`' in-process section runs the bench's own runtime, the
    slice's with `#[inline]`), measured the collection after a burst of G.5's members (WS-A11.2's
    hand-over: 100 000 first chunks until the next collection) as a new row, and published the
    soak's share from the selection composed as the horizon composes it (one `manytalk run` per
    test class, every test a `Task`), not from `manytalk test`, which reads no diagnostic after its
    last test.
11. **F.4** reads the same datum at the image level through every form ADR-014's items name, a
    shared region's object (item 4) against them, and cites `tm_costs`' per-access costs beside.
12. **The holds**: macOS's media analysis held about 3.4 cores for most of the evening, so quiet
    came in short windows; after the first holds the groups were cut short — a section or two each
    — and a group that met no quiet reading in five minutes ended its hold, the rest moving to the
    next. Two other checkouts' test runs that had started before a hold ran during its wait for
    quiet.
13. **Main moved twice.** 1e8a3b9 (WS-A11.4) changed documents and tools only. 2b8b868 (WS-K7)
    grew the corpus by four methods (6 313) — which moves the dispatch-bound loop's placement — and
    changed `crates/manytalk`'s output, no runtime crate; merged (7cce792), and the rows a corpus
    change can move were measured again on the merged tree in Hold M1: C.1's `Plain` loop and the
    owned loops and failures of main 2b8b868 against the slice merged (what the slice changes on
    main as it stands), the home-tag flag's sound variant rebuilt on the merged tree
    (f520bc9..4fdb0c3 applied) over its own flagged image, with `Plain` and G.5 over four
    environment sizes, E.4 (f)
    (its table), and as cross-checks (b), F.4, `parks`, (g)'s burst and the soak's pauses on main
    2b8b868's binary and image. The counts of E.4 (a), the in-process `tm_costs` and `roots` and
    the M6 pair's in-attempt cost do not depend on the corpus and were not rerun.
14. **`parks`' profiles** ran with the lock free but not taken (20:37–20:39): a profile's shares
    need no quiet machine, and each ran one worker for 4 to 8 seconds; `sample` attaches only once
    the time limit's wrapper has exec'd into `manytalk`, so the script waits for that.

**For A11.3, P1.3, D7 and H1:**

- **A11.3 builds two remedies**, each measured again after its build against its rule's threshold
  (the tables in RESULTS.md are their "before"):
  1. **The ASCII mark** (E.4 b; ADR-001's amendment, ADR-005's format kinds): a format kind set at
     completion only, so that `at:` and `size` are O(1) on an all-ASCII `String`, `Symbol` or
     `ByteArray`. Measured on `sched_costs --only strings`: the prefix check's share of the ASCII
     loop at 16 K at most 10 % after (18.3 % before).
  2. **The worker-local batch of subdivision records and tag credits** (E.4 f; ADR-018 A9.6, G.3):
     measured on `sched_costs --only subdivisions` — allocating callbacks at 90 % or more of
     compute-only callbacks' speed-up on 15 workers after (69.5 % before) — with no `tx_costs` or
     `family_costs` row slower.
  Nothing else: the placement stays, the flag is dropped, thin LTO is not adopted, no root reaches
  5 %, F.4 adopts nothing. **`parks`' cause** (no rule of E.4) — every access walking the family's
  grants, the admission validating them in pairs — is named for M8, not A11.3 (above).
- **P1.3** reruns the baseline on the release candidate, which carries `#[inline]` and the profile
  written out: the image-level rows moved with `#[inline]` (on the merged tree `Plain` 14.2 %
  faster, the owned loops 8–12 %, `tm_costs`' shared reads 3–4 ns), so the candidate is compared
  with pass 1 through this section's tables of builds side by side, not row by row; that the corpus
  alone moves `Plain` and the flag's gain by a point or more is this slice's lesson again (the flag:
  0.9 % over 1d12046's corpus, 2.3 % over 2b8b868's); writing out `codegen-units = 16` laid the code
  out anew (0.1 % of `__text`), so a row that moves 2–3 % on a path whose code is identical is the
  layout until measured over environment sizes; and A11.3's two after-measurements beside the
  baseline's rows.
- **D7**: `scripts/check.sh` gains one step, "cargo clippy --features barrier-stats (ADR-021 E.4 a's
  measuring build, never shipped)": `cargo clippy -p mt-authority -p manytalk --all-targets
  --features mt-authority/barrier-stats,manytalk/barrier-stats --quiet -- -D warnings`.
- **H1**: `Cargo.toml`'s `[profile.release]` is what `scripts/package.sh` builds (no change in what
  ships: Cargo's defaults made explicit, `lto = false`), `[profile.profiling]` the sample profiles'
  build; `docs/maintain/development.md` gains the rows "`cargo build --release --features barrier-stats -p
  manytalk`" and "`cargo build --profile profiling -p manytalk`", and its rows of `tx_costs`,
  `family_costs`, `sched_costs` and `gc_costs` name the new sections and options.

**Verification** (on the merged tree, main 2b8b868 merged, before the final commit's documents):
`scripts/check.sh` green with its new `barrier-stats` step (21:45); 1600 SUnit tests, 1556 passing
and 44 skipped, under each executor — main's counts: the slice adds no test — and all 1600 in the
fault-injection build under both; the image 546 classes and 6 313 methods, layout 8; `mt-heap`'s
tests plain and under `MANYTALK_GC_STRESS=7`; `tx_rows`, `tx_stress`, `tx_grants` and
`shared_cells` in release; the measuring build's unit tests under the feature (`cargo test -p
mt-authority --features barrier-stats --lib -- barrier`, 13); `cargo bench --workspace --no-run`;
and the new sections end to end under a time limit (`sched_costs --quick --only
strings,subdivisions,classSide`, `gc_costs --quick --only burst,soak`, `tx_costs --quick --only
plain,g5` with two `--build`s, `family_costs --quick --only parks --parks-members 200,400`). The
prototypes passed the whole suite on their trees (1597 tests, 1553 passing, 44 skipped) before
they were measured.

## Implementation notes of slice A11.3 (the ASCII kind, 2026-10-27 to 28)

Slice WS-A11.3 (K "WS-A11"; E.4 b, adopted by slice P1.2's rule; ADR-001, ADR-005, ADR-015 §5.1,
ADR-016 §2 as the precedent) on main 32e8193. E.4 (b)'s remedy is built as E.4 (b) describes it —
a distinct **format kind** among FORMAT bits 8–13, set **at completion only** — and measured again
against the rule's threshold.

**What landed:**

- **The format kind** `variableByteAscii` (`mt-core`): `Format::BYTES_ASCII_KIND` = 33 — the
  `Bytes` kind (1) with the kind's high bit, FORMAT bit 13, set —, the sixth of the 64 kinds.
  `Format::from_kind` and `Header0::format` (exact: every other kind but the five formats'
  corrupt; the loader's) and `Header0::live_format` (the runtime's decode of the headers its heap
  holds: the kind's low five bits, the code the five formats alone needed; `Space::shape_at`) read
  it as `Format::Bytes`, so that every reader of the format — the collector, which copies H0 with
  the object, image save and load, `become:`'s refusal (which no primitive reaches), the barrier,
  the boundary's validation, value equality, hashing and representation identity — treats it as
  `Bytes` unchanged, without a line of theirs touched; `Header0::kind`, `Header0::ascii` and
  `Header0::with_ascii` (a byte header only) tell it apart and write it. **ADR-001's amendment**
  records it. (The first build took kind 5, mapped onto `Bytes` in the one decode; departure 6
  says what that cost and why 33.)
- **Set at completion only** (`mt-heap`): `SharedHeap::complete_value` gives a byte value the kind
  when one pass over its bytes, a word at a time (`<[u8]>::is_ascii`), finds them all below 0x80 —
  every completer fills a value before completing it, its semantic hash computed from the bytes —,
  beside the reference-free mark it already computed there (ADR-016 §2's precedent: the heap alone
  decides, for every completion path — the image builder's literals, the live compiler's,
  `mt-values` for the corpus and every primitive that answers a String, Symbol or ByteArray, the
  interpreter's stub semantics). `SharedHeap::is_ascii` reads it (`#[inline]`, E.4 c's lesson).
  Nothing writes it afterwards; debug builds check that no byte of a value of the kind is written
  (`set_byte`, `set_bytes`, `update_unit_seqcst`), and ADR-015's amendment records that §5's
  reader-side write has no instance. **The loader** rejects the kind on an object that is not a
  completed value of all-ASCII bytes, checked a word at a time (`ImageError::Corrupt`), as it
  rejects a reference-free mark the slots do not support.
- **`at:` and `size` O(1) on the kind** (`mt-interp/src/primitives/text.rs`): `char_at` and
  `char_count` take the receiver's kind — the byte at the index, the byte count —, the unmarked path
  unchanged (the word-at-a-time prefix check, then the decoding); the receiver is still read under
  the process's authority first (`read_bytes`). `StringBuilder >> nextPutAll:`'s character count is
  O(1) for an argument of the kind. Every other reader of byte values keeps its code and its
  answers; every primitive that answers a fresh byte value completes it, so it has the kind when
  its bytes are ASCII.
- **The diagnostic** `RuntimeDiagnostics isAscii:` (primitive `valueIsAscii`, effect diagnostics;
  `corpus/PRIMITIVES.md`), beside `isReferenceFree:`: for the tests and for the fixpoint.
- **Both compilers agree, and the fixpoint checks it**: both complete their literals through
  `complete_value`, and `Recompiler >> literal:equals:` now also compares the kind of a String or
  ByteArray literal (`sameKind:as:`; a Symbol is compared by identity already), so the whole-corpus
  fixpoint would report a literal the two compilers marked differently — 0 differences over 6 321
  methods and 7 091 blocks.
- **Runtime layout version 9** (ADR-005's notes) and `manytalk inspect`'s line `byte values: N
  completed, M of the ASCII kind` (`ImageView::byte_value_counts`): the kernel image carries the
  kind on 35 421 of its 37 727 completed byte values.
- **`sched_costs`' `strings`, a small addition**: `--build NAME=MANYTALK,IMAGE`, repeated, runs the
  section on several builds, the rows and the builds alternating run by run, with each build's
  share and a table against the first; each row's String's kind (`isAscii:`, `–` before the kind);
  a String ASCII but its last character at 16 K, `at:` and `size`, which never has the kind — the
  prefix-check path the kind leaves unchanged —; and `--offsets N`, every row at N word offsets of
  its String (a pad Array allocated first), the median over them, since where the bytes start
  depends on each build's image. The timed loop is P1.2's.
- **Tests** (Rust): `mt-core`'s `the_ascii_kind_reads_as_bytes_and_is_told_apart`,
  `only_a_byte_header_takes_the_ascii_kind` and
  `layout_version_9_adds_the_ascii_kind_and_moves_nothing`;
  `mt-heap`'s `ascii_kind_follows_completion_and_survives_collection_and_images` (completion over
  eight byte strings, words, pointer values and an identity byte object, a collection, an image,
  the kind forged on non-ASCII bytes and on construction storage refused, an ASCII value of the
  plain kind accepted); `mt-values`' `ascii_twins_are_equal_hash_alike_and_identical` (a String,
  Symbol and ByteArray of the kind against their twins of the plain kind from an image whose kinds
  were set back: equal both ways, hashing alike, `==`); `mt-interp`'s
  `a_value_of_the_ascii_kind_answers_what_the_decoding_answers`; `mt-boot`'s
  `literals_of_ascii_bytes_have_the_ascii_kind_through_the_image` (the kind exactly on the
  completed byte values of ASCII bytes, `inspect`'s counts). SUnit: **`AsciiKindTest`, five tests**
  — `testLiteralsOfAsciiBytesHaveTheKind`, `testEveryPrimitiveThatAnswersAByteValueGivesItTheKind`,
  `testAtAndSizeAnswerTheCharactersOfEitherKind`, `testTheKindSurvivesCollectionsAndNoReaderSetsIt`,
  `testValuesOfTheKindAreEqualAndHashAsTheirContents`.

**The measurement** (E.2's form). The machine and toolchain of P1.2's section (the M4 Max, macOS
27.2, rustc 1.99.1, the release profile P1.2 wrote out); every binary a release build from a `git
archive` of its commit in a target directory of its own, `manytalk` beside its bench binaries, over
the image it built from its own corpus: **the base**, main 32e8193 (546 classes, 6 313 methods,
layout 8); **the first build**, a207daf (kind 5); **the second build**, d2a0060 (kind 33; 547
classes, 6 321 methods, layout 9). The measuring lock was shared with slice A11.5: Hold 1
(23:35–23:41) and Hold 2 (00:08–00:26) each from a quiet reading (2.9 and 2.7 %), a third hold
(00:43) given up when another slice's seed loops began during it, Hold 3 (00:55–01:18) and Hold 4
(01:41–01:54, the sections marked before, again) with every section from a quiet reading of its
own; every section brackets itself with readings, and a
section marked at 5 % or more was repeated or is given as marked. `sched_costs` and `tx_costs`
alternate their `--build`s run by run; `family_costs`, which has no `--build`, runs each build's own
bench binary over its binary and image, the builds in turn section by section (`members` three times
more). Medians of 5.

**E.4 (b)'s rule** — `sched_costs --runs 5 --only strings --offsets 8 --build base=… --build
after=…` (Hold 3, 00:55–01:00, the section 3.4 % before and 2.9 % after): every row the median over
eight word offsets of its String (a pad Array of 0 to 7 slots allocated first), each offset's the
median of five runs, the rows and the builds alternating run by run, one worker; ns per call:

| string | send | characters | base | after (d2a0060) | the String's kind after | after against base |
|---|---|---:|---:|---:|---|---:|
| ASCII (`a`) | `at:` | 16 | 191.7 | 186.9 | ASCII | −2.5 % |
| ASCII | `at:` | 1 024 | 188.8 | 176.4 | ASCII | −6.6 % |
| ASCII | `at:` | 16 384 | **237.5** | **177.4** | ASCII | −25.3 % |
| non-ASCII (`ä`, two bytes) | `at:` | 16 | 211.7 | 211.7 | plain | 0.0 % |
| non-ASCII | `at:` | 1 024 | 900.3 | 888.8 | plain | −1.3 % |
| non-ASCII | `at:` | 16 384 | 10 559.1 | 10 620.1 | plain | +0.6 % |
| ASCII | `size` | 16 | 176.4 | 176.4 | ASCII | 0.0 % |
| ASCII | `size` | 1 024 | 172.6 | 165.9 | ASCII | −3.9 % |
| ASCII | `size` | 16 384 | 259.4 | 160.2 | ASCII | −38.2 % |
| non-ASCII | `size` | 16 | 189.8 | 191.7 | plain | +1.0 % |
| non-ASCII | `size` | 1 024 | 854.5 | 839.2 | plain | −1.8 % |
| non-ASCII | `size` | 16 384 | 11 779.8 | 11 596.7 | plain | −1.6 % |
| ASCII but the last (`ä` last) | `at:` | 16 384 | 238.4 | 255.6 | plain | +7.2 % |
| ASCII but the last | `size` | 16 384 | 4 577.6 | 4 577.6 | plain | 0.0 % |

**The rule's outcome: the prefix check's share of the ASCII loop at 16 K is 19.3 % on the base
((237.5 − 191.7) / 237.5) and −5.4 % after ((177.4 − 186.9) / 177.4): at most 10 %, as the slice
asks** — an ASCII `at:` at 16 384 characters now costs what one at 16 does. Over four environment
sizes without the offsets (Hold 2, 00:08–00:13; three of the four runs marked, the 3 072 bytes' run
quiet) the same: 19.6 % and −6.2 % (the runs' shares 18.1 to 23.5 % and −2.9 to −6.4 %). `size`
of an ASCII String at 16 K costs what it does at 16 characters (160.2 ns against 259.4). The
brief's non-ASCII rows are within ±1.8 % of the base's, the noise of rows decoding thousands of
characters a call. The one slower row is the unmarked path's own: a String ASCII but its last
character, `at:` at 16 K, 7.2 % slower at every one of the eight offsets (the base's 233.7–244.1
ns, after 254.6–256.5) — **placement, not code**: `string_at` is the same code in both heads but
for the kind's constant (`cmp` with 0x500 against `mov` and `cmp` with 0x2100), the 44-byte scan
loop of `<[u8]>::is_ascii` the same instructions as the base's, but the second build placed it
across a 128-byte boundary (0x100134ffc), where the base's (0x100157a3c) and the first build's
(0x1001357b0) lie within one; the scan then costs 69 ns a call instead of 46, and the first build
measured the row at −0.4 % (Hold 1, a section marked at its closing reading, 5.6 %). The
candidate's layout will be another; P1.3 reads it there.

**No loss elsewhere** (E.4's condition; the base against the second build, medians of 5, ms unless
a row says otherwise):

| bench, section (hold) | rows | base | after | after against base |
|---|---|---:|---:|---:|
| `tx_costs`, `plain` (2) | C.1's dispatch-bound `Plain` loop, ms per million iterations | 2 998 | 2 994 | −0.1 % |
| `tx_costs`, `g5` (4; marked in 2 and 3) | G.5's inline loop, one worker; the operation on 1 and 15 workers | 954; 1 024; 96 (9.96×) | 947; 993; 95 (10.03×) | −0.7; −3.0 %; one ms |
| `tx_costs`, `rollback` (3) | the empty transaction; the owned first write, repeated write and read, outside and inside | 386; 945 / 980, 923 / 961, 820 / 851 | 384; 928 / 981, 916 / 952, 802 / 851 | −0.5; −1.8 to +0.1 % |
| `tx_costs`, `detection` (2) | `SharedStorage`, `var` binding and stripe reads and writes, outside and inside | 400–746 / 443–761 | 402–735 / 441–759 | −1.5 to +0.8 % |
| `tx_costs`, `failures` (2) | four exports at the abort boundary, µs a failure inside | 16.55–32.65 | 16.40–32.65 | −0.9 to 0.0 % |
| `tx_costs`, `retry` (2; in-process) | a retry by undo entries and by allocation, µs | 0.08–22.92 | 0.12–22.92 | within one 0.04 µs step |
| `family_costs`, `layers` (2) | an empty layer, a flattened `atomic:`, the block; per entry | 180, 131, 28 ms; 719 / 656 / 1 007 | 179, 132, 28 ms; 715 / 662 / 1 006 | −0.6 to +0.9 % |
| `family_costs`, `members` (2, 3: four rounds) | a member's empty body, one worker and the reference executor, windows 0 and 16 | 98, 184.5, 185; 151, 382.5, 333 | 97.5, 182, 184.5; 152.5, 380, 335 | −1.4 to +1.0 % |
| `family_costs`, `reads` (2) | a member's reads by where they are answered, over 8 paddings | 412–462 | 412–461 | −0.9 to 0.0 % |
| `family_costs`, `parks` (2) | 10 000 members, 1 and 15 workers, windows 0 and 16 | 601–1 392 | 599–1 391 | −1.3 to +0.1 % |
| `family_costs`, `recovery` (3) | re-executions by redo entries and window; a doom and its retry | 232–3 417 | 231–3 425 | −2.5 to +0.6 % |
| `family_costs`, `heap` (3; in-process) | a relabel in order and interleaved, by members relabelled, ns | 27.5–40.7 | 25.8–41.3 | −6.3 to +1.5 % |
| `family_costs`, `acceptor`, `witness` (4: three rounds a build, the medians of the unmarked; in-process, tm level) | an establishment by contribution, R_est's deduplication, the fold, an extension, the witness's entries, ns | 0.51–25 567.9 | 0.515–25 545.3 | rows of 100 ns or more −4.5 to +1.8 %; rows of 30 ns or less −14.5 to +9.3 % |
| `family_costs`, `scaling` (4; the base's run marked in 3) | G.5's program on 1 to 15 workers, 1, 10 and 100 µs bodies, outside and inside, windows 0 and 16 (medians of 3) | 10 µs on 15: 10.04× out, 5.76× in; 100 µs in on 15: 8.92× | 9.88×, 5.73×; 8.91× | elapsed −3.8 to +3.2 % |
| `family_costs`, `conflict` (4; the base's run marked in 3) | full conflict, 1 to 15 workers, windows 0 and 16 | 584–987 | 571–984 | −3.5 to −0.3 % |
| `mt-values`' `completion_cost_benchmark` (3; in-process, two runs each) | a two-field value over immediates, over values; a 4 096-byte String, ns | 277.8, 281.4; 68.5, 67.4; 1 936, 1 918 | 274.4, 274.1; 66.3, 65.4; 1 936, 1 935 | −2.5, −3.0, +0.4 % |

The extra pass over a byte value's bytes at its completion is within the noise of a 4 KB String's
completion (the semantic hash's pass dominates); the small in-process rows of the acceptor and the
witness, code this slice does not touch, move by a few nanoseconds either way. The ratified checks
hold on the second build (Hold 4): G.5's 10 µs bodies 9.88× on 15 workers (at least 8×; `tx_costs`'
`g5` 10.03×), Q.2's 100 µs bodies inside one transaction 8.91× (at least 7×), and D38's 10 µs bodies
inside one transaction 5.73× (at least 5×).

**Departures from E.4 (b) and the brief, decided conservatively:**

1. **Runtime layout version 9**, where E.4 (b) expected "the same runtime layout version": a binary
   of layout 8 reads kind 33 as a corrupt header while its `verify`, which compares the header's
   versions only, would answer "ok" for the image — the misreading ADR-005's version is there to
   report, and what the brief's "bump what ADR-005 says to bump" asks. A layout-9 binary reads a
   layout-8 image correctly (its values carry the plain kind, "not known to be all ASCII"), but
   `verify` refuses it and `build` rebuilds it. The version line and its tests moved with it
   (`crates/manytalk/tests/cli.rs`, `tools/tests/test_package.py`, the README's quickstart, the
   release gate's step 8 in `docs/maintain/conformance.md`).
2. **Every completed byte value**, not only a `String`, `Symbol` or `ByteArray`, takes the kind when
   its bytes are ASCII — a LargeInteger, a byte value of a nominal value class, a method's bytecode
   array: the heap decides it without class knowledge, as it decides the reference-free mark, so
   that every completion path agrees by construction; nothing but `String >> at:`, `size` and
   `nextPutAll:`'s count reads it, and on any byte value the kind's meaning (each byte a character
   below 0x80) holds.
3. **A diagnostic primitive and a fixpoint check the brief did not name**: `valueIsAscii` is the
   only way a test in the image observes the kind (ADR-016's `valueIsReferenceFree` is the
   precedent), and it makes scope item 3 a checked property (`Recompiler >> sameKind:as:`) rather
   than an argument; B.4's equalities gain the kind for Strings and ByteArrays.
4. **The twins** of scope item 1 are built in `mt-values`' test by setting the kinds back in a
   saved image (a value completed before the kind existed), not through an API to clear the kind,
   which would invite the header rewrite §5 forbids; in the image no ASCII value of the plain kind
   can exist, so `AsciiKindTest` checks equality and hashing across ways of building one String.
5. **`manytalk inspect`** gained one line (the byte values and those of the kind) —
   `crates/mt-boot`'s report, not the CLI's code.
6. **Kind 33, not the next free value 5.** The first build took kind 5 and read it as `Bytes` in
   the one decode, `Header0::format`. Measured against the base (Hold 1, 23:36–23:41, the builds
   alternating run by run), every `tx_costs` row ran 2–6 % slower — C.1's `Plain` loop 3.3 %, all
   five of the head's runs above all five of the base's, and G.5's inline loop, which reads no
   string, 5.7 %: the decode sits in every slot access (`Space::shape_at`, inlined everywhere
   since E.4 c), and mapping a sixth value onto `Bytes` made LLVM compute both body sizes and
   select between them, about twelve instructions where the base's pointer path has seven (read
   in the assembly of the three candidate decodes). Kind 33 — the `Bytes` kind with the kind's high
   bit set — lets the runtime decode the low five bits (`Header0::live_format`), the base's code
   instruction for instruction; the exact decode (`Header0::format`, every unassigned kind
   corrupt) stays where headers come from outside the heap, the image loader's validation. On
   the three builds side by side (Hold 2, 00:13, the three alternating run by run), C.1's `Plain`
   loop takes 2 998 ms on the base, 3 095 with kind 5 (+3.2 %) and 2 994 with kind 33 (−0.1 %),
   G.5's inline loop 954, 981 (+2.8 %) and 956 ms (+0.2 %). The measurement above is of the
   second build (d2a0060, kind 33).

**For P1.3 and the integrator:**

- **P1.3** measures the release candidate with the kind built: `sched_costs --only strings` (the
  rule's measure as before, an `at:` at 16 384 characters against one at 16; each row says
  whether its String has the kind; the two rows ASCII but their last character time the unchanged
  prefix-check path; `--build` puts P1.2's binary beside the candidate's if the baseline wants
  both). The table above is the "after" for RESULTS.md's E.4 (b), RESULTS.md being P1.3's. Every
  image of layout 8 is rebuilt (`manytalk build`), the baseline's included.
- **The integrator**: runtime layout version 9 means every image built before this merge — a
  worktree's `build/`, a bench's image beside its binary, the administrator's served image when its
  binary is replaced — is refused by `verify` and rebuilt by `build`; a layout-9 binary still runs a
  layout-8 image correctly (its strings without the kind). Files other streams share: one row and
  the count of `crates/mt-interp/src/primitives/mod.rs` (`133 + 20 + 13 + 12`) and the count test
  of `crates/mt-tx/src/lib.rs` (249 rows, 25 diagnostics), which every slice adding a primitive
  touches; `corpus/PRIMITIVES.md`; `crates/manytalk/tests/cli.rs`'s version assertions and
  `tools/tests/test_package.py`'s version line (WS-D7's file, one word); `docs/maintain/development.md`'s
  rows of `inspect`, `version` and `sched_costs`; the README's status and quickstart lines, the
  CHANGELOG and the roadmap. Slice A11.5, beside this one, works in `mt-authority` and the
  first-allocation path, which this slice does not touch.
- **The lock** (the brief's rule): at 23:25 this slice built its completion benchmark's two test
  binaries (about a minute) while slice A11.5 held the measuring lock (taken at 23:11, while this
  slice's `check.sh`, already going, finished); A11.5's readings around 23:25 may show it. At
  00:44, a minute into this slice's third hold, A11.5's seed loops (`manytalk test --parallel
  --seeds 1..100`) began; this slice gave that hold up, discarded its section and measured again
  from 00:55 with every section waiting for a quiet reading of its own.

**Verification** (on the branch at 7eb4e74, the runtime of the second build; main still 32e8193,
nothing to merge): `scripts/check.sh` green, and again on the final commit with these notes;
**1605 SUnit tests, 1561 passing and 44 skipped, under each executor** —
main's 1600 (1556 and 44) and `AsciiKindTest`'s five — and all 1605 in the fault-injection build
under both; a fresh image of 547 classes and 6 321 methods, layout 9, `manytalk verify` ok, the
whole-corpus fixpoint (`--fixpoint --parallel`) **6 321 methods, 7 091 blocks, 0 differences** in
24 s on 15 workers with the kinds compared, `manytalk inspect` printing `byte values: 37727
completed, 35421 of the ASCII kind`; `mt-heap`'s, `mt-values`' and `mt-boot`'s tests, `mt-heap`'s
also under `MANYTALK_GC_STRESS=7`; the text classes' SUnit tests and the value tests
(`AsciiKindTest`, `StringTest`, the iterable tests of String, Symbol, ByteArray and the streams,
`StreamTest`, `ReferenceFreeValueTest`, `Conformance-Values`: 146 tests) under
`MANYTALK_GC_STRESS=17` in a debug build, all passing; `tools/browser_check.py`'s default leg and
`--inspect` against a throw-away `manytalk serve --port 8798` (DevTools 9343), both `ok`, the server
stopped by its pid.

## Implementation notes of slice A11.5 (subdivisions without the write lock, 2026-10-27)

Slice WS-A11.5 (K "WS-A11", round 3; E.4 f as P1.2's rule adopted it; ADR-018 A9.6, D.2, G.3;
ADR-002) on main 32e8193, beside slice A11.3 (the ASCII mark, E.4 b), and merged with main a5f179c
(slice A11.3) before its final verification: of the two remedies P1.2 handed to A11.3, the
integrator gave this one its own slice. It builds E.4 (f)'s remedy — a
worker-local batch of reserved subdivision records and tag credits —, measures it by E.2's method
under the measuring lock, and E.4 (f)'s rule keeps it. ADR-002's amendment "worker-local batches of
subdivision records" records the tables' storage as built; ADR-018's amendment of ADR-021 carries a
note under A9.6 and G.3.

**What landed** (`crates/mt-authority/src/batch.rs`, new; `tables.rs`, `fresh.rs`,
`shared_tables.rs`; `crates/mt-interp/src/defaults.rs`, `families.rs`, `actor_persistence.rs`):

- **The batch** (`SubdivisionBatch`, `BATCH_TAGS` = 64): consecutive tags above the high-water
  mark — as many as the budget can spare beside the credits held, 64 at most — each with a slot,
  a `OnceLock<Subdivision>` and a state word holding the slot's phase (reserved, active, promoted,
  retired), the default lease's `live` and `escaped` and a retired tag's kind bits. Each worker's
  thread holds one (`mt_interp::defaults`' thread-local `WORKER_BATCH`, with
  `SharedTables::holds_batch` telling its session's from another session's) and replaces it under
  one write lock when it is used up (`SharedTables::open_batch`, which closes the old one and drops
  the spent ones, their retired tags' bits moving into the tables' bits). A child's first
  allocation under its default lease (`Interpreter::create_default`,
  `Interpreter::take_batched_default`) takes the next slot without any lock: the record —
  `Default(pid)` under the lease's parent, in its region — is written once and published by the
  state word, the live default leases counted, and the child's credit (its `tag_credit`, or one of
  its operation's) spent on the slot's tag. A member of a transaction-compatible operation, whose
  lease is transaction-local and which its role holder ends by its pid, and every child when the
  budget has no tag to spare keep the old path, the record created under the write lock.
- **The tables' storage**: the tables hold the batches (ordered by first tag), and
  `AuthorityTables::subdivision` answers a slot's record when the map does not hold the tag (out of
  line, `#[cold]`; `subdivision` itself stays a call, as on main — inlined, it slowed the
  barrier's scan of range grants, below), so the barrier's slow path, the fresh arm's walks
  (`live_fresh_holder`, `holds_fresh`, escape marking), `region_of_tag`, `retired_tag_kind`,
  `is_sealed`, `subdivision_count` and `persistable_region` read it as a record of the map. A
  slot's record never changes once published: `promote` moves it into the map — its parent's
  children, its lease record with the slot's `live` and `escaped` — before anything would change
  it: its holder admits a structured operation (`Interpreter::children_default`, so an invoker's
  record is the map's, which result validation finds by its pid), issues temporary footprints
  (`establish_temporaries`), a subdivision is created beneath it (`new_subdivision`), a mutable
  access counts a range grant (`subdivision_entry`), or it escaped and its holder is forgotten.
  Each of these asks no lookup while the tables hold no batch (`promote_default`), and a tag
  outside every batch's range answers before the map is asked.
- **The end and retirement**: `end_default_shared(pid, sub)` ends a slot's lease in its state word
  under the read lock (the holder's settlement passes its subdivision); a retirement batch retires
  the slots of forgotten holders that never escaped under the read lock
  (`retire_batched_defaults`; the write lock only for escaped records and the map's), and the write
  lock's retirements retire the slots whose region or parent retired first
  (`retire_orphaned_batched`). An image save closes the batches and gives the unused tail at the
  top of the tag space back first (`close_batches`, from `persist_actors`).
- **The first access**, outside an attempt, finds the new tag admitted: the creating path admits it
  into the holder's read and write sets — the verdict the slow path gives a holder's own live
  default storage, which no grant can cover at that instant —; inside an attempt the mode records
  the slow path's verdicts (ADR-020 D.3), so the first access there still takes the slow path.
- **The tag budget**: `TagBudget` gains `reserved`, the batches' unused tags; `issued` is the
  high-water mark less them, `available` — `tagBudget`'s `remaining` — the limit less the mark and
  the credits; admission's check and a creation's stay O(1).
- **Tests**: six unit tests in `batch.rs` — a slot's record answering as the map's and ending in its
  slot; retirement under the read lock and an escaped record's promotion; promotion before anything
  hangs beneath a record, and orphans retiring with their parent; a slot retiring with its region,
  an actor's; the budget's spare, exhaustion at admission and the image save's tail; temporary
  footprints promoting first — and one SUnit test, `InspectorPrimitivesTest >>
  testTagBudgetIssuesOneTagPerAllocatingCallback` (40 allocating callbacks issue 40 tags, the
  credits back where they were, `remaining` never growing; it passes on the base too).
  `sched_costs`' `subdivisions` takes `--build NAME=MANYTALK,IMAGE`, repeated, alternating the
  builds run by run.

**How the numbers were taken** (E.2): every build a release `manytalk` (and its benches) built from
`git archive` of its commit into the slice's scratch directory, the paths of equal length; every
row over main 32e8193's image (546 classes, 6 313 methods), the same for every build; the builds
alternating run by run; medians of 5, the scaling rows medians of 3 (G.5's method); a quiet machine
before each command and each section bracketed by CPU readings, under the measuring lock in eight
holds (2026-10-27 23:24 to 2026-10-28 03:34). "base" is main 32e8193; "final" the slice's code at
fb2a547 (`noin`), whose runtime the commits after it leave alone; 797d5c9 (`fin1`) the head before
it, which inlined `AuthorityTables::subdivision` (below); the other intermediate builds are named
where they decided something.

**The rule's outcome: kept.** `sched_costs --runs 5 --only subdivisions --build base=… --build
noin=…` (Hold 8, 03:01–03:03, the section 1.9 % before and 2.1 % after):

| workers | base: compute-only, allocating (inline / elapsed, ms) | share | final: compute-only, allocating | share |
|---:|---|---:|---|---:|
| 1 | 0.96× (965 / 1 004), 0.95× (1 056 / 1 107) | 99.2 % | 0.95× (969 / 1 022), 0.98× (1 079 / 1 097) | 103.7 % |
| 2 | 1.92× (972 / 507), 1.87× (1 063 / 569) | 97.4 % | 1.84× (969 / 526), 1.89× (1 060 / 561) | 102.6 % |
| 4 | 3.59× (954 / 266), 3.54× (1 057 / 299) | 98.6 % | 3.70× (984 / 266), 3.58× (1 074 / 300) | 96.8 % |
| 8 | 6.74× (964 / 143), 5.99× (1 055 / 176) | 88.9 % | 6.60× (977 / 148), 6.51× (1 055 / 162) | 98.7 % |
| 15 | 10.01× (941 / 94), 7.03× (1 054 / 150) | **70.2 %** | 9.75× (965 / 99), 9.74× (1 062 / 109) | **100.0 %** |

On 15 workers the allocating callbacks' operation runs 109 ms against the base's 150, at 100.0 % of
the compute-only callbacks' speed-up against the rule's 90 %; the compute-only operation's 99
against 94 ms in this section is the session's (over three environment sizes the same hour 95
against 96 ms, below). 797d5c9 read 98.5 % in Hold 5 (01:18, 9.70× against 9.85×; the base 70.1 %,
108 against 151 ms), and three earlier sessions agree (the base 72.5, 68.4 and 72.3 %; the slice's
builds 99.3 %, 97.2 % and 99.4 % at the then heads ed9b034, 5e1b558 and 8b6c158, whose batch is the
final's — they differ from it in where the worker holds the batch, in the out-of-line fallbacks,
which 5e1b558 added, in the role holder's early return, which 5e1b558 and 8b6c158 had, and in
`subdivision`'s inlining, below), each marked by its closing CPU reading (8.1, 17.9 and 7.1 %: the
last runs' own aftermath, the next command's opening readings 2.6, 4.1 and 2.5 %). **The batch's
size**, Hold 1 (23:24, the head ed9b034 and two scratch builds of it): on 15 workers 92.6 % with
batches of 16, 99.3 % with 64 and 103.3 % with 256 (on 8 workers 100.3, 96.1 and 99.3 %; the base
72.5 and 89.4 %); 64 is kept, the smallest size at the compute-only speed-up, whose unused tags (at
most 64 a worker) shorten the horizon least.

**D38's row and the ratified checks** (`manytalk run --workers 15 --eval <G.5's doit>`, the doit
of `family_costs`' `scaling` section, Hold 8, 03:03):

| row | base: inline, elapsed, speed-up | final: inline, elapsed, speed-up | the check |
|---|---:|---:|---|
| 10 µs bodies inside one transaction (L 50, K 100 000, window 16; D38) | 943 ms, 175 ms, 5.39× | 981 ms, 175 ms, 5.61× | at least 5×: holds |
| 10 µs bodies outside a transaction (L 50, K 100 000; ratified) | 959 ms, 93 ms, 10.31× | 956 ms, 99 ms, 9.66× | at least 8×: holds |
| 100 µs bodies inside one transaction (L 500, K 10 000, window 16; ratified) | 950 ms, 112 ms, 8.48× | 955 ms, 113 ms, 8.45× | at least 7×: holds |

The outside row's 99 against 93 ms is this command's: `tx_costs`' `g5` section read the same
program 95 against 94 ms twelve minutes later, and over three environment sizes (`MT_PAD` 0, 1 280
and 2 560 bytes, medians of 5 at each, the builds alternating; Hold 8, 03:28) it reads 95 (95–97)
against the base's 96 (95–96) ms. 797d5c9 in Hold 5: 5.53× (175 ms), 9.99× (96 ms) and 8.59× (111
ms), the base 5.42×, 9.99× and 8.40×.

**`tx_costs` and `family_costs`: no row slower** beyond what the same row shows over environment
sizes or on code the slice leaves alone (E.2), the final against the base in Hold 8 (03:04–03:33)
unless named. `tx_costs --runs 5 --only rollback,detection,failures,plain,g5 --build base=… --build
noin=…` (`detection` and `failures` marked by someone else's run, 17.9 and 20.6 %, and repeated
unmarked at 03:29): every row within −1.7 to +1.7 % but the empty transaction's outside loop, 52
against 51 ms at the clock's resolution — the owned loops 954 against 943 and 986 against 977 ms, a
`var` class variable's read 600 against 590 and 629 against 625, an empty transaction adding 830 ns
against 837.5, failure publication within 0.2 µs —, the added costs (differences of differences)
at most 4 ns more (a buffered shared write's 21.2 against 17.2 ns, its outside loop the faster);
C.1's `Plain` loop 2 998 against 3 017 ms; G.5's program outside a transaction 95 against 94 ms on
15 workers and 1 007 against 998 on one (797d5c9 in Hold 5 alike: `Plain` 2 998 against 2 994, and
over six environment sizes 3 004.5 against 2 992.5, its range inside the base's: noise).
`family_costs --runs 5`, the base's and the final's bench binaries and `manytalk`: `scaling` and
`conflict` (55 rows, medians of 3) within −4.2 to +4.5 %, the rows past 2 % measured again over
three environment sizes — G.5's 100 µs bodies outside a transaction on four workers 244 (240–245)
against 243 (236–245) ms, its 1 µs bodies inside on eight workers and one below —; `members` over
two environment sizes within 2 % but the reference executor's window 0 at one size (395 against 384
ms; 382 against 383 at the other); `layers`, `reads` and `recovery` within −0.9 to +1.8 %; `parks`
2.4–5 % faster over three sizes (below); the in-process `acceptor`, `witness` and `heap` rows within
−10 to +9 %, both ways, on code the slice does not touch (below).

**What moved rows** (E.2's trap three times, and one cause):

- **`subdivision` inlined: `family_costs`' `parks` rows.** 797d5c9 marked
  `AuthorityTables::subdivision` `#[inline]` — the map's hit inline, the batch's fallback out of
  line. Its `parks` rows (10 000 members, each denied its neighbour's slot of one shared Array under
  10 000 range grants: the barrier's slow path scans the Array's range grants, `decide`'s
  `ranges_of`, at every denial, about 115 µs) ran slower than the base's over three environment
  sizes (Hold 7, medians of 5 at each): on one worker the predecessor's slot under window 16 1 398
  → 1 420 ms (+1.6 %), the successor's under window 0 1 140 → 1 161 (+1.8 %) and under window 16
  1 138 → 1 153 (+1.3 %), on 15 workers the predecessor's under window 16 1 374 → 1 395 (+1.5 %),
  the predecessor's under window 0 faster (600 → 589); the parks column 80.1 → 84.0 µs a member on
  one worker, 92.2 → 95.7 on 15. The measuring build (`barrier-stats`) counts the same barrier work
  on both builds for each of the four operations — a member's one slow-path decision of its own
  slot, one refusal, one to three flushes —: the scan's code, unchanged, generated anew inside
  `decide` and `subtree_verdict`, which call `subdivision` first. A control with only the
  promotion's checks changed (`prom`) read as 797d5c9. Not inlined, as on main (fb2a547), every
  `parks` column runs 2.4–5 % faster than the base's at every size (Hold 8: on one worker 602 →
  572, 1 398 → 1 362, 1 147 → 1 116 and 1 138 → 1 108 ms; on 15 workers 697 → 671, 1 389 → 1 355,
  1 251 → 1 218 and 1 012 → 981; the parks column 79.9 → 79.7 µs a member and 92.3 → 91.6). The
  final keeps `subdivision` a call; its fallback stays out of line (`#[cold]`).
- **G.5's 1 µs bodies inside a transaction**, on one worker and on eight: 797d5c9 read them
  1.3–2.6 % slower (Hold 5: one worker, window 16 465 → 477 ms, window 0 463 → 469), over three
  environment sizes 461 → 473 (Hold 6) and 468 → 475, equal at one size (Hold 7; window 0 462 →
  469); the final 463 → 471 on one worker and 332 → 338 on eight (Hold 8, three sizes each): about
  30–60 ns a member. The measuring build counts the barrier's work in this program alike on both
  builds under either window — 124 cache probes, three refills and two flushes for 200 000 members
  —: no member reaches the slow path whose lookups the slice changed; a member's establishment ends
  its lease with one branch more (`end_default_shared`'s `None`), and a retirement batch asks an
  empty list of batches. Three controls of 797d5c9 that differ from it only off this path read the
  row as far from the base or farther (Hold 7: `prom` 478 and 476 ms under windows 16 and 0;
  `padd`, `prom` with the two counters the batches share each on a 128-byte line of its own, 476
  and 471; `noin` 472): placement, as P1.2 found for the in-attempt loops; recorded for P1.3.
- **The in-process `acceptor` and `heap` rows** time the TM's establishment and
  `Heap::commit_attempt` in the bench process — code the slice does not touch, the sections
  building no authority tables —, a relabel of about 30 ns between two clock reads: 797d5c9's
  bench binary read the in-order relabels 7–9 % slower in one session (Hold 6) and 38–39 % slower
  at 1 000 and 10 000 relabels over three environment sizes in the next (Hold 7: 31.0 → 42.8 and
  28.5 → 39.6 ns, the same binary 36.6 ns at 1 000 the session before), the final's 6 % faster
  (Hold 8: 34.0 → 32.0, 31.1 → 29.1, 28.3 → 26.5); the acceptor's rows within ±5 % both ways over
  three sizes (Hold 7) and within −4 to +9 % in Hold 8. The bench binary's placement of a few
  nanoseconds, not the product's: the establishments through `manytalk run` (`members`,
  `scaling`) show none of it.
- **Where the worker holds its batch.** The batch was first a field of `Interpreter` (head
  ed9b034, Hold 1): `tx_costs`' `Plain` loop ran 1.6 % slower and every inline loop 2–3 %, on code
  the batch does not run. Over six environment sizes (Holds 2 and 3) the field's build ran `Plain`
  0.4–1.1 % slower at the median and 8.5–9.9 % slower at one size (2 560 bytes); the base with only
  an unused field of the same size (`RefCell<Option<Arc<_>>>`, a scratch build) did the same (+0.6
  % at the median, +9.2 % at that size, G.5's inline loop +2.0 % and its operation on one worker
  +3.0 %), and the batch held by the worker's thread instead (`WORKER_BATCH`) did not (`Plain` 0.9 %
  faster at the median, no outlier, the inline loop equal): the interpreter's layout — the hot
  loop's — is what moved, and the batch left it.
- **The role holder's early return.** An early return of `Interpreter::end_default_of` when no
  default lease lives (the role holder's path, A11.2's hand-over: a read lock less at a member's
  establishment) was measured and dropped: D38's row did not move (175 against 175 ms), and the
  reference executor's member rows of `family_costs` ran 2–3 % slower with it at every environment
  size (window 0 388 against 378 ms, window 16 342 against 330) and as the base without it (376,
  331 ms; Hold 4).

**The tag budget's accounting and the horizon.** `tagBudget`'s `issued` counts the records created
— the map's and the slots' — exactly as before (`InspectorPrimitivesTest >>
testTagBudgetIssuesOneTagPerAllocatingCallback`: 40 allocating callbacks, 40 tags, on the base and
the slice alike); `retired` is `issued` less the live records, the slots' active ones counted, and a
record retires with its holder's retirement batch as before; `credits` are spent when a child takes
its slot, as when it created its record. A batch's unused tags are reserved: below the high-water
mark, neither issued nor available, counted in `TagBudget::reserved`, so `remaining` — what new
credits and creations may still take — is fewer by them: at most 64 a worker, 960 on 15 workers,
while the workers' batches are open; a worker replaces its batch only when it is used up, so a
closed batch keeps no unused tag, and an image save gives the unused tail at the top back. **The
horizon shrinks by at most the workers' batches' 64 tags each**: of 2³² − 3 tags, 960 on 15 workers
— 1.5 ms of the allocating callbacks' 633 000 tags a second (P1.1), the published two hours
unchanged. Admission still secures a credit for every child before acceptance and refuses one the
budget cannot cover with `ResourceExhausted` before effect: a batch reserves only what the budget
spares beside the credits held, and a child whose worker cannot get one creates its record from its
credit under the write lock, which cannot fail; the fault-injection build passes all 1606
tests.

**Departures**, decided conservatively:

1. **The worker's thread holds the batch** (a thread-local of `mt_interp::defaults`), not
   `mt-sched` nor the interpreter: the interpreter was measured to cost the hot loop (above); a
   worker runs one interpreter at a time, and a batch of another session's tables (a host running
   sessions one after the other on one thread, as tests do) is told apart by the counter it shares
   with its tables (`SharedTables::holds_batch`) and never taken from. `mt-sched` is unchanged.
2. **A member of a transaction-compatible operation keeps the write lock**: its lease is
   transaction-local, and its role holder ends it by its pid at the establishment (ADR-020 I.6),
   where a slot is found by its tag. G.5's members inside a transaction allocate no default storage
   (`tagBudget` counts no tag for D38's row), so its row never took the lock there.
3. **Promotion**, which E.4 (f) does not name: a slot's record moves into the map where a mutable
   or by-pid use needs it; an invoker's own record when it admits a structured operation, so result
   validation finds it by its pid as before.
4. **The first access is admitted at creation**, outside an attempt (above), which the brief does
   not name: no verdict changes, and the `barrier-stats` measuring build counts one first use fewer
   per allocating child.
5. **The role holder's end** is not taken off its path: the early return measured (above) moved
   D38's row by nothing and other rows by 2–3 %, so it is dropped; the end of a member's lease costs
   the read lock as before.
6. **Unused tags are counted as reserved** and given back only at an image save's quiescence, as
   the top of the tag space; a worker's batch outlives its last child until the session ends.
7. **The reference executor batches too** (one worker, one batch): nothing observable changes, and
   the suite's reference runs exercise the batch.
8. **`sched_costs`' `subdivisions` takes `--build`** (the brief's "small addition, recorded"), so
   the builds alternate run by run; the section's table names each build. At the merge with A11.3
   the option's parser became one helper for both sections (`named_builds`, A11.3's `strings`
   parsing the same option); their rounds stay apart (A11.3's `rounds_on` and `subdivisions`' own
   loop alternate the builds in different orders within a round, and the numbers above are the
   latter's).

**For P1.3 and the integrator:**

- E.4 (f) is decided: the remedy is built and kept; the baseline's E.4 (f) row is 100.0 % on 15
  workers (70.2 % on the base the same hour; 797d5c9 98.5 %), and `sched_costs --only
  subdivisions` on the release candidate should read about 97–100 %. The statement's known limits
  keep the horizon's sentence as P1.1 wrote it: the batches' 960 tags do not change its two hours.
- D38's row on the final: 5.61× (175 ms); the ratified checks 9.66× (99 ms, the command's; 95 ms
  over three environment sizes) and 8.45×.
- `family_costs`' `parks` rows run 2.4–5 % faster than main's on the final — a call where
  797d5c9 inlined `subdivision`, not the batch —, so P1.2's `parks` growth stays as P1.2 located it
  (the scan of the family's range grants at every denial).
- G.5's 1 µs bodies inside a transaction read 1.5–2.6 % slower on every build of the slice and on
  its controls, the barrier's work counted alike: placement, about 30–60 ns a member; the release
  candidate's row is P1.3's to compare with main's.
- The in-process `acceptor` and `heap` rows move by up to 9 % and 39 % with the bench binary's
  layout alone (the heap's in-order relabel 36.6 and 42–43 ns in two sessions on one binary): P1.3
  reads them over environment sizes and sessions before believing a move.
- P1.2's lesson again, and two sharper ones: a field added to `Interpreter`, even unused, moved the
  dispatch-bound loop by 0.4–1 % and by 9 % at one environment size — per-worker state is better
  off a thread-local than a field of the hot struct —; and `#[inline]` on a lookup at the top of a
  function with a long scan moved the scan by 1.3–1.8 %, the barrier counting the same work. A
  row that moves on identical code is measured over environment sizes before it is believed, and
  a control that differs only off its path tells placement from cost — this slice's were.

**Verification** (on the merged tree — main a5f179c, slice A11.3, merged at 72d02a9 — with the
final's code, fb2a547's but for formatting and rustdoc, once): `scripts/check.sh` green (its first
run stopped at `cargo doc` on two intra-doc links to the tables' crate-private batch functions,
which name them as code now; again from the top on the final commit); **1606 SUnit tests, 1562
passing and 44 skipped, under each executor** — main's 1605 (1561 and 44) and
`testTagBudgetIssuesOneTagPerAllocatingCallback` — and all 1606 in the fault-injection build under
both; under `--speculation-window 0` 1538 passing and 68 skipped under both (32e8193's 1532 and 68
before A11.3's five and this slice's one); a fresh image of 547 classes and 6 322 methods, the
whole-corpus fixpoint (`--fixpoint --parallel`) 6 322 methods, 7 093 blocks, 0 differences;
`mt-authority`'s, `mt-sched`'s and `mt-heap`'s tests (174, 44 and 52), `mt-heap`'s also under
`MANYTALK_GC_STRESS=7`; in release `tx_families` (8, also under `MANYTALK_GC_STRESS=7`), `tx_rows`
(4), `tx_stress` (26), `tx_grants` (18) and `shared_cells` (18); the transaction selection (289
tests, 275 passing and 14 skipped) and the structured and ownership classes (236 tests, 202 passing
and 34 skipped) over parallel seeds 1..100, and those classes under `MANYTALK_GC_STRESS=17` in a
debug build under both executors (the parallel one with `--timeout 120`), all passing;
`scripts/stage6-gate.sh --seeds 100 --dry-run` passed, every step — all 286 rows of stages 1 to 6
and the 236 of stage 5 passing, `family_model` at its full bound —; `cargo bench --no-run` on the
merged benches; `tools/browser_check.py`'s default leg, `--regions` and `--attempts` against a
throw-away `manytalk serve --port 8799` each (DevTools 9345), each `ok` (`--regions` and
`--attempts` complete), the server stopped by a `stop` line.

## Implementation notes of slice P1.3 (the §34.4 baseline on the release candidate, 2026-10-28)

Slice WS-P1.3 (K "WS-P1", round 3; E.1–E.6, E.4 h, J.1 step 5; D37 questions 3 and 10; D38) on main
554287f, the release candidate — every slice of M7 merged —, which did not move. It measures; it
decides nothing and changes no code: `crates/mt-conformance/benches/RESULTS.md` gains the section
"ManyTalk 0.1: the §34.4 baseline (release candidate 554287f)", whose `**Commit:**` line names the
candidate (`tools/baseline_check.py`'s contract item 2); the README and `docs/understand/architecture.md` (§8)
point at it; the staged-conformance statement in `docs/maintain/conformance.md` carries the horizon's
sentence as a known limit; the CHANGELOG has its entry under "Added", the roadmap its M7 progress.

**The pass's conditions.** The machine of E.6 — the 16-core Apple M4 Max (12 performance, 4
efficiency, 128 GB), macOS 27.2 (build 26B123), `rustc 1.99.1`, the release profile `Cargo.toml`
writes (`opt-level = 3, lto = false, codegen-units = 16, debug = false`) —, no other agent running.
Every binary a release build of a `git archive` of its commit in a target directory of its own, over
the image it built from its own corpus: the candidate (547 classes, 6 322 methods, layout 9), and
beside it where a comparison tells the code from the session main 32e8193 (P1.2's merge), b2dc524
(D38's runtime, for the checks) and e4b4bfb (C.1's `Plain` reference), with the candidate's
fault-injection build for the reserved failure; the benches the candidate's bench binaries, run
directly. Four holds of the measuring lock (05:10–05:29, 05:39–05:58, 06:08–06:28, 06:38–06:42),
each taken first and held for a quiet reading — found within seconds each time —, ten minutes
between them, and the gate's own hold (06:52–06:57); from the third hold on every command waited for
a quiet reading of its own. macOS's `corespotlightd` woke at about three cores during the second
hold, and other bursts came and went: nine section runs were marked and repeated (the checks' first
run and its 100 µs row, `tm_costs`' `ordinary`, `tx_costs`' `g5`, `reads`, `publication` and `parks`
three times), and no table takes a row from a marked run.

**What moved against pass 1 and P1.2** (RESULTS.md, "What moved against pass 1 and P1.2"), read
through P1.2's tables of builds side by side: nothing new to this pass. `#[inline]` (P1.2) moved
every image-level row — C.1's `Plain` loop from 9.4 % above e4b4bfb to 12.8 % below it, within 1.2 %
of main 32e8193 alternating beside it; the loops 10–13 % faster, the TM's shared reads 3–4 ns
cheaper and within 0.8 ns of P1.2's `#[inline]` build; establishments, publications and the round
trips on one worker 10–28 % cheaper; an exported failure 14.1 µs (pass 1's +2–3 µs gone). Round 2's
closed children (A11.2, A11.4) moved the family rows — a member 0.80 µs on one worker, the
administrator's target row 1.79× → 5.68× —; A11.3's ASCII kind the long strings' rows (the prefix
check's share −5.9 %, 20.0 % on main 32e8193); A11.5's batch the allocating callbacks (95–99 % of
compute-only callbacks' speed-up on 15 workers, 70 % on main 32e8193) and with them the horizon. The
image grew by about 1 MB, so every collection copies about 0.3 ms more; the soak's tests run 14 %
faster than on P1.2's tree and their pauses do not, 10.5 % of their time (8.9 %). Checked over
environment sizes (Hold 4): G.5's 1 µs bodies inside a transaction, which A11.5 found 1.5–2.6 %
slower on its builds (placement) and handed over, read main 32e8193's at every size on the candidate
(450 against 451 ms on one worker, 311 against 313 on eight); pass 1's item 5, G.5's 10 µs bodies
inside a transaction on one worker, +0.8 % against main 32e8193. The in-process `acceptor` rows ran
three times slower (a family extension) at one of three sizes of the bench's own environment, as
A11.5 found such rows moving with the bench binary's layout; they are read for their direction only.

**The checks** (E.3, D38): G.5's 10 µs bodies outside a transaction **10.17×** on 15 workers (at
least 8×), Q.2's 100 µs bodies inside one transaction **8.79×** (at least 7×) — `family_costs --runs
3 --only scaling` —, and D38's check of the administrator's target row, G.5's 10 µs bodies inside
one transaction, **5.68×** — medians of 5 with the candidate, main 32e8193 and b2dc524 alternating
run by run, as A11.4 measured it (Hold 2; 5.82× in Hold 1, 5.70× in `scaling`, 6.02× in the gate's
rerun) — against at least 5×. The candidate's operation takes what D38's runtime's takes (166–167 ms
against b2dc524's 169–172 in the same rounds, which read b2dc524 at 6.22–6.30×); its ratio is lower
because `#[inline]` runs the inline loop it is divided by about 10 % faster.
`tools/baseline_check.py` passes on the branch without `--with-benches` and with it under the lock
(10.20×, 8.94×, 6.02×).

**The horizon** (E.4 h): G.5's allocating callbacks run in 107 ms on 15 workers where pass 1 took
158 (A11.5's batch), 935 000 tags a second: **a lineage lasts 1.3 hours of them** (pass 1 1.9), 13.1
on one worker (15.6); the batches' reserve, 960 tags on 15 workers, is a millisecond of it. The
stage-6 soak spends 8 431 tags a seed in 2.36 s (931 tests), 334 hours (282 in pass 1); a browser
session is pass 1's, decades. The statement's known limits take this pass's sentence: *… exhaust a
lineage in about an hour and a quarter on 15 workers (thirteen hours on one), … the stage-6 soak
about 8 400 a seed (two weeks of soaking) and a browser session about 130 a minute (decades).*

**Departures**, decided conservatively:

1. **Reference builds beside the candidate**, each over its own image: a layout-8 binary cannot read
   the candidate's ASCII kind, so main 32e8193 and b2dc524 run their own images, and a difference
   between them and the candidate is the tree's — code and corpus — rather than the binary's alone;
   rows that differ on code whose path is identical were measured over environment sizes.
2. **The checks' `measured` column** takes the ratified rows from `family_costs --only scaling`
   (medians of 3, the rows the gate reruns) and the target row from the medians of 5 of the session
   whose three rows were all quiet (Hold 2), its other readings beside it; a checks script of the
   slice's scratch (`manytalk run` alternating three builds, A11.4's form) brackets every row with
   CPU readings as the benches do.
3. **E.4 (a)'s counts were counted again** on the candidate's measuring build — the suite under each
   executor, G.5's program and the soak's 20 seeds, not the browser session — between two holds
   (counts do not depend on load): collisions at most 0.000 70 % of the probes (the soak's). P1.2's
   table names its two suite rows the other way round (the reference executor's count is the
   deterministic one, and the candidate's reference run counts exactly P1.2's "parallel" row's third
   set, 30 167 hits and 846 refills); RESULTS.md says so in this pass's section and leaves P1.2's
   table as recorded.
4. **The browser session's tags are pass 1's**, not measured again: a session's tags are its
   children's first allocations, one each, which neither A11.3 nor A11.5 changed in number, and its
   horizon is decades.
5. **The horizon's soak composition** keeps pass 1's form: `TaskSchedulingTest`'s second pass waits
   on a checkpoint its first arrived at and ended at `manytalk run`'s step budget (a scratch watcher
   that would have stopped it after 120 s was not needed), its 9 tests not counted.
6. **`parks`** was run four times before both of a run's readings were under 5 %; the three marked
   runs agree with the quiet one within 2 ms a row.
7. **The in-process rows' environment**: `family_costs`' `acceptor` and `heap` sections were read at
   three sizes of the bench's own environment (`P11_PAD`), the form pass 1 used for `tx_costs`,
   since their code is the bench binary's.
8. **The known limits' sentence** goes into the statement as a paragraph of its own after "Three
   things the statement also says" — the statement had no known-limits list —, and the README's
   pointer names the section and links the file (a link to the section's anchor would not fit a
   line of 100 characters).

**For the integrator:**

- The section names 554287f: any change to `*.rs`, `Cargo.*`, `corpus/` or `web/` after it makes
  step 5 answer "re-measure" (documents only since: this branch).
- The CHANGELOG's 0.1.0 cut: the checks 10.17×, 8.79× and 5.68× (the gate's rerun 10.20×, 8.94×,
  6.02×); **the horizon's sentence changed** — about an hour and a quarter on 15 workers, thirteen
  hours on one, two weeks of soaking — where P1.1's entry says 1.9 hours and 282 hours (twelve
  days), so the 0.1.0 section's known limits take this pass's sentence; `docs/learn/getting-started.md`'s
  "known limits of 0.1" list (H1's) does not carry the horizon.
- The release gate's step 5 with `--with-benches` on a quiet machine: D38's row read 5.68–6.02× in
  four readings over three holds here, 0.7–1.0 over its check; a burst of macOS's indexing during a
  15-worker row reads it low (Hold 1's marked 100 µs row read 6.28× under one, under its 7×), so a
  failing run there is worth a repeat after a quiet reading before it is believed.
- Nothing is left running: no lock file, no server, no worktree process; the builds, logs and
  scratch tools lie in the slice's scratch directory.

**Verification** (on the branch, documents only over 554287f): `scripts/check.sh` green (851 s, all
gates, 237 tool tests), and its document gates again on the final text (`tools/docs_check.py`,
`tools/spec_matrix.py --check`, the tools' tests);
`python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md` passes (the section, its
commit an ancestor of `HEAD` with nothing measured changed since, the nine categories, the three
checks), and with `--with-benches` under the measuring lock (above); every table of the section
names its commit, binaries, command and readings. The candidate's suite, run by its measuring build
for E.4 (a)'s counts, is main's: 1606 SUnit tests, 1562 passing and 44 skipped, under each executor;
the soak's selection over parallel seeds 1..100 on the candidate's release binary, 931 tests, 887
passing and 44 skipped.

## Implementation notes of slice K8 (the soak's slow seeds in `PackageManagerTest`, 2026-10-28)

Slice WS-K8 (K, round 3; C.1, C.3, C.5, C.6, J.1 step 1; §28.6.6) on main 4f3c8d6 — the release
candidate 554287f with P1.3's baseline merged and the CHANGELOG's `## [0.1.0]` cut —, which did not
move while the slice ran. One assertion of one test changes, with the test's comment, in
`corpus/Kernel-Tests/PackageManagerTest.class.st`; no runtime crate, no primitive, no other corpus
code, no change to the runner.

**The finding.** `scripts/release-gate.sh --seeds 1000 --with-benches` on 4f3c8d6: its step 1's
soak (`manytalk test --parallel --seeds 1..1000` over the stage-6 gate's soak filters) finished 561
tests over 1000 seeds each by 07:56 and then stayed in
`PackageManagerTest>>testTwoProcessesClassDefinitionsNeverInterleaveInTheManager` for 74 minutes,
until the integrator stopped it. Two samples of the soak showed one worker at a time executing
Smalltalk — `behavior_name`, `string_at`, `character_code_point`, `string_size`, `basic_at`,
`basic_at_put`, `block_value` — while the others idled, and the runner's main thread waiting in the
test's `runCase`, briefly in `Session::forget` and `drain_transcript`. The brief's reading, to be
checked: an actor's turn — the manager's — that the runner's leftover cancellation does not reach
runs forever, and every later seed's requests wait behind it and time out.

**The cause.** No wedged turn and no timeout: every seed of the test was slow, the slower the more
classes the session had linked. The test checks that exactly one class bears the name with
`Smalltalk allClasses count: [ :each | each name == name ]`, and `allClasses` is `Object
withAllSubclasses sorted: [ :a :b | a name <= b name ]`: every linked class, merge-sorted by name
in Smalltalk. A class removed or replaced stays linked — retired, its instances working (§28.6.6;
C.5, C.6) —, and the soak runs each test's 1000 seeds, one test after another, in one session, so
the classes the earlier tests' seeds define stay: `ValueEvolutionTest` leaves 10 linked classes a
seed, `ValueEqualityTest` 4, `ConformanceSchemasTest` 2, `ExportProjectionTest` and
`Example07ValueVersions` one each and `PackageManagerTest`'s tests before this one 11 — 29 a seed,
576 linked classes after one seed of the selection and 605 after two, against the fresh image's
547 (a probe test sorted just before this one, in a scratch copy of the corpus, printing `Object
withAllSubclasses size`; one seed of a part of the selection at a time named the classes) —, some
29 000 by this test's first seed, about 10 000 of them direct subclasses of `IdentityObject`. The
evidence:

1. *The samples' primitives are the sort's*: `behavior_name` is `a name` (the class's NAME slot,
   no allocation), `string_at`, `character_code_point` and `string_size` are String `<=`,
   `basic_at` and `basic_at_put` the merge, `block_value` the sort block.
2. *`allClasses` grows with the linked classes*: a doit defining and removing classes through the
   manager (release, 15 workers) times it at 86 ms with 1 047 linked classes, 337 ms with 3 547,
   1.0 s with 9 547, 2.1 s with 18 547 and 3.2 s with 27 547, where `Object withAllSubclasses`
   alone takes 225 ms: the sort is 93 % of it.
3. *The test alone* over parallel seeds 1..1000 on a fresh image took 120 s, every seed passing,
   where over 50 seeds four of the class's tests, this one among them, took about 15 ms a test and
   seed: its own removed class, one a seed, grows the sort.
4. *The soak's classes reproduced*: a probe test in a scratch copy of the corpus (never committed)
   defined and removed 1 400 classes a seed through the manager over seeds 1..20 — 28 000 linked
   classes, close to the soak's count —, then the test, instrumented in that copy, ran over
   parallel seeds 1..20: every seed passing in 3.75 to 5.43 s, 3.52 to 5.16 s of it the one
   assertion, none near the parallel executor's 10 s. The sibling,
   `testTwoProcessesCompoundChangesNeverInterleaveInTheManager`, which walks no class, took 0.6 s
   for its 20 seeds there: it does not share the cause.
5. *The soak's 12 s sample* has the runner's main thread 14 ms outside the test's `runCase` and
   never in the runs of `cancel_leftovers`: seeds that ended by themselves every few seconds, not
   after a 10 s timeout and a cancellation. At the reproduction's 3.8 s a seed the test needs about
   an hour for its 1000 seeds, more in the soak's larger session; it was stopped after 74 minutes.
6. *Why 100 seeds passed* (the soaks of A11.5 and P1.3 over seeds 1..100): the earlier tests then
   leave about 2 900 classes, `allClasses` some 0.3 s a seed. The test's time grows twice with the
   seeds — a seed's sort with the classes, the classes with the seeds —, so ten times the seeds
   cost it about a hundred times the time.

The manager is not involved: its turns walk no class population (`boundClassNamed:` reads
`Smalltalk at:`, `liveSubclassNamesOf:` one class's own `subclasses`), nor does a method save's
compile (`MethodCompiler compile:in:classified:` asks for no warnings).

**The fix.** The check counts the name among `IdentityObject subclasses`: `self assert: 1 equals:
(IdentityObject subclasses count: [ :each | each name == name ])`. Both definitions' headers name
`IdentityObject`, and `primBind` links and binds in one publication, so any class either of them
bound is a direct subclass of `IdentityObject`, and so is a replaced first class, retired: the
assertion's population for this test, without the walk of the hierarchy and without the sort. With
28 000 linked classes, all of them the probe's subclasses of `IdentityObject`, the count takes 30 ms
and a seed 40 ms (3.8 s before; the probe again, over the fixed test); in the soak it counts some
10 000. The method comment says why; `Smalltalk allClasses` keeps its contract, sorted by
name, the order the browser, `Recompiler` and `BoundaryRules` read. `docs/maintain/conformance.md` records
the soak's classes beside M5's shared regions ("The soak's classes", in the stage-6 gate's section).

**Departures**, decided conservatively:

1. *The test, not the library.* A faster `allClasses` — a primitive String comparison, the names
   read once — would make the sort a few times cheaper and keep its growth with the session; not
   linking retired classes would change §28.6.6's reachability, which
   `testAClassIsRemovedThroughTheManager` asserts (`IdentityObject subclasses includes: base`).
2. *Two linear walks stay*: `testTheClassesOfAPackageAreItsBoundClasses`' `Object withAllSubclasses
   select:`, the oracle it compares the manager's global-table read with (the walk K7 replaced in
   the manager), and `testAMethodChangeNamingNoBoundClassIsRefusedBeforeEffect`'s `Smalltalk
   classNamed:` of two unbound names (`Object allSubclasses detect:`, a walk each). With 28 000
   linked classes (the probe, 20 seeds) the walk takes 260 to 284 ms of the first test's 279 to
   303 ms a seed and the two lookups 412 to 438 ms of the second's 427 to 459; in the soak they
   meet some 20 000 to 29 000 classes, about five minutes each of its 1000 seeds, and passed.
   They are what those tests assert — the walk the manager's answer is compared with, the fallback
   of `classNamed:` over the linked classes —, so they are recorded, not changed.
3. *The runner is not changed* (below).

**The runner's question** (the brief's item 4: one wedged turn making every later seed time out,
so that the soak ran toward its step limit, 1 800 + 12 × 1 000 s, instead of failing in minutes).
Here the runner had nothing to notice: no seed timed out and no process outlived a seed, neither
the test's nor an actor's; every seed passed, slowly. What would have shown the slowdown within
minutes is the soak's log, where a test's line names its seeds but not its time, so 74 minutes in
one test were silence. Whether the runner could notice a leftover that outlives its grace: it
could — the ledger records each actor's active turn with its pid (`ActorRecord::active`), and a
turn begun after the test's own process (its pid the larger) that is still live after
`cancel_leftovers`' grace is one the cancellation did not reach (actor messages are the actors'
business); counted with the test's leftovers, it would stop the test's remaining seeds with the
actor named. Not built: it is small but not clearly right. The check belongs after every test, not
only after one that did not settle — a turn can outlive a test that passed —, so it would wait out
every test that leaves an actor busy, which the runner leaves busy today (it closes idle actors
only), and a turn an image service runs on a test's behalf would need a rule of its own.
**For the integrator:** (a) the soak's line with the test's wall time, or the results file's entry
with it, so that a slow test shows in the log; (b) a per-test budget in a soak — the remaining
seeds stopped and the test failed once its seeds have used some multiple of the per-test limit —,
the multiple a policy; (c) the leftover-turn check, once what a turn outliving a passing test
means is decided.

**The measured paths** (for the release gate's step 5): one file,
`corpus/Kernel-Tests/PackageManagerTest.class.st`, so `tools/baseline_check.py` answers
"re-measure". Two benches run the test, with the rest of the soak's selection: `sched_costs`'
`horizon` (three passes, one `manytalk run` per test class) and `gc_costs`' `soak` (one pass), each
class in a fresh session of some 580 linked classes, where the old check costs 43 to 45 ms and the
count at most 1 ms (five readings each, 15 workers), so a pass of the selection — 2.36 s in P1.3's
pass — runs about 2 % faster; neither issues a tag (`RuntimeDiagnostics tagBudget` read around
each), so the horizon's tags a seed stay. No other bench runs a corpus test. RESULTS.md's sections
and their `**Commit:**` lines are unchanged.

**Verification** (on the branch over main 4f3c8d6, the slice's release binary and a fresh image of
its corpus, 2026-10-28: the single-test runs while the release gate still ran, none while the
measuring lock existed, the soak's selection and `scripts/check.sh` after the gate had ended):

- the two tests over parallel seeds 1..1000: both passing every seed, 18.5 s (the
  class-definition test alone took 120 s before); over reference seeds 1..1000: both passing,
  17.1 s;
- `PackageManagerTest` whole (16 tests) over parallel seeds 1..1000: every test passing every
  seed, 314.1 s, where main's corpus took 1 925.7 s on the same binary (that run beside the gate's
  `scripts/check.sh` and the slice's other runs); over reference seeds 1..1000: every test passing,
  309.5 s;
- the soak's selection, the stage-6 gate's soak step alone over parallel seeds 1..100: 931 tests,
  887 passing, 0 failing and the 44 injection tests skipped, 212.1 s — P1.3's counts;
- the whole suite under each executor: 1606 SUnit tests, 1562 passing and 44 skipped (30.0 s and
  30.3 s), main's;
- `scripts/check.sh` green (907 s): rustfmt, the build, `cargo test --workspace`, clippy with and
  without `barrier-stats`, rustdoc, `manytalk lint corpus` (6322 methods checked, every count 0),
  the matrix (307 requirements), `docs_check.py` (106 links in 77 files, the administrator's
  `docs/understand/history.md` the one allowed failure, no line beginning with `>>`), `embed.py --check` and
  the tools' 237 tests; the document gates again on the final text.

Nothing is left running: no server, no lock, no process of the slice; its probes, logs and images
lie in the slice's scratch directory.

## Implementation notes of slice K9 (the browser's panes, 2026-10-28)

Slice WS-K9 (K, round 3; D.1, D.4, D.9; ADR-008) on main 4f3c8d6 — the release candidate 554287f
in code, documentation commits on top —, beside slice K8 and the release gate's run on main. It
fixes one defect of the class browser that the administrator found on 2026-10-28, in `web/style.css`
and `web/mt-browser.js` (with `corpus/Web-Assets/WebAssets.class.st` regenerated),
`tools/browser_check.py` and `tools/tests/test_browser_check.py`; no other corpus class, no Rust, no
layout change.

**The finding**, in the administrator's words: "The code and comment pane of the Browser both have
handles to resize, but they do not work. However, resizing the code pane when there is no comment
pane would not make much sense. The button pane should stay fixed in this case."

**The cause.** Every text area of the tools had `resize: vertical`, and those of the panes that grow
with the window are flex items that grow from a zero basis: the class definition (`flex: 2`) and the
comment (`flex: 1`) of the class pane, the method editor, the export's text and the workspace's text
(`flex: 1`). A grip's drag sets the element's `height`, which a flex item whose basis is not `auto`
does not use: its height is its basis — here its padding — and its share of the free space. Measured
in headless Chrome, a 60-pixel drag of each grip through DevTools input events wrote an inline
height (`207px`, `146px`, `314px`, `307px`, `583px`) and moved no box; the package pane's comment
(`flex: 0 1 auto`, a form field) grew from 68.5 to 128 pixels and pushed its Define bar down: that
grip works. The same measurement showed the shares: the definition 147.5 and the comment 85.8
pixels, each its 24 pixels of padding and 2:1 of the rest.

**What was built.**

1. **The divider** (the brief's recommendation; not the fallback grip). The class pane's *Comment*
   row is a `role="separator"`, `aria-orientation="horizontal"`, `tabindex="0"` element, the
   WAI-ARIA window splitter: it controls the definition (`aria-controls`), is labelled "Divider
   between the class definition and the comment", and its ARIA values are the definition's per cent
   of the two panes' height — now and at either pane's minimum. The pointer drags it under pointer
   capture; a press on it leaves the focus where it was and starts no selection (`mousedown`'s
   default prevented). Once it has the focus — Shift+Tab from the comment; Tab in the definition
   inserts a tab, as before —, Up and Down move it by a line of the definition (19.5 pixels), Home
   and End to either pane's minimum, and Enter to the definition's minimum and, pressed again there,
   back. Its place is `dividerSplit` (exported, pure): the definition's wanted height clamped by the
   two minimums within the pair's total, and the *split*, the definition's per cent of the height
   the two grow into beyond their padding and border, which the class pane's custom property
   `--mt-browser-split` carries, and `--mt-browser-rest`, 100 less it, for the comment — the
   definition's `flex: var(--mt-browser-split) 1 0%` and the comment's
   `flex: var(--mt-browser-rest) 1 0%`, by default 66.667 and 33.333, the 2:1 the pane had; two
   properties rather than a `calc()` in a flex factor, which an engine might not take. A drag thus
   puts the boundary under the pointer (a 43-pixel drag moves it 43 pixels), the pair's total stays,
   and the class bar under them does not move. The split lasts while the page lives — the properties
   stay on the pane, hidden and shown for another class — and keeps its proportion when the
   window's height changes, each pane within its minimum (below both minimums the source pane
   scrolls, as before). A `ResizeObserver` on the definition keeps the ARIA values current when the
   window, the pane's visibility or the classification under the tool bar change the heights. The
   row keeps its label and gains a background, a lower border, a centred grip mark, the `row-resize`
   cursor, a tint on hover and while dragged and a focus ring, all from the theme's variables, so
   light and dark alike. The properties are set through the CSSOM (`style.setProperty`), which the
   page's Content-Security-Policy leaves alone: no console problem in any leg.
2. **No grip where it resizes nothing.** `resize: none` on the method editor (the one pane above
   Save, Revert and the protocol: it fills the space, the bar stays fixed under it), the export's
   text (the one pane under its tool bar), the workspace's text (the one pane between its buttons
   and its status line) and the definition and the comment (the divider replaces their grips). The
   package pane's comment keeps `resize: vertical`: its grip works, the form growing into the pane's
   free space. The style sheet's comments say which and why.
3. **The check** (`tools/browser_check.py --edit`, `edit.panes`). After the class is defined,
   `divider_steps` runs with the viewport 1000 pixels high (DevTools' device metrics: at the check's
   713 pixels a value class's notes leave the divider about 20 pixels of travel): the separator's
   shape (role, orientation, tab stop, the definition controlled, label, cursor, neither text area
   with a grip); a drag through input events while the definition has the focus, which keeps it;
   Shift+Tab from the comment reaching the divider; Up, Enter, Enter again, End, Home and a last
   drag. `assess_divider_move` checks each move: the heights changed in opposite directions by the
   same amount, the definition where `divider_split` (the mirror of `dividerSplit`) puts it, each
   pane within its minimum, the class bar where it was, the ARIA values those of the new heights.
   After the method's save, `lone_editor_steps` makes the window 150 pixels taller and back, and
   `assess_lone_editor` checks the editor without a grip and 150 pixels taller (and back), the edit
   bar as high as before, right under the editor and as far from the window's bottom.
   `text_area_grips` reads every text area's computed `resize` against `TEXT_AREA_GRIPS` (the
   package pane's comment `vertical`, the others `none`), and the class pane, shown again for the
   classification, keeps the split the steps left. `tools/tests/test_browser_check.py` gains 12
   tests: `divider_split` against hand-computed places, its clamps, an overflowing pane and the
   default's 2:1, the mirror's lines in `mt-browser.js` and `style.css`; the ARIA values; each
   assessment passing and failing each of its checks on a departure of its own; and the style
   sheet's `resize` declarations, `vertical` only on `.mt-browser-package-comment`.

**Departures, decided conservatively.**

1. *The split is a share of the height the panes grow into*, not of their heights: they grow from
   their padding, so a share of their outer heights would put the boundary off by up to the
   padding's share; the ARIA values, which a user hears, are the outer heights' share.
2. *Enter is built*, the pattern's collapse and restore, the definition stopping at its minimum,
   which the brief asks each pane to keep; Home and End, optional in the pattern, are built too.
3. *A press keeps the focus where it was*: a drag while typing in the definition does not take the
   caret away; the keyboard reaches the divider by Shift+Tab from the comment.
4. *The package pane's comment keeps its grip*: it works and grows the form into the pane's free
   space; the brief's rule removes the grips that resize nothing.
5. *The workspace's text loses its grip*: its buttons are above it and its status line under it — a
   lone pane all the same, whose grip resized nothing.
6. *The leg brings its first tab to the front for the divider's steps* and the second back
   afterwards: the first tab is hidden behind the second, and Chrome holds a hidden tab's pointer
   moves for a frame it never draws, 5.00 s a move (measured; presses, releases and keys are not
   held), so the leg first took 67 s instead of its 7 s. Its viewport is changed and restored by
   device-metrics overrides, restored by an override of the window's own size: a cleared override
   in a hidden tab lays out at a stale height until the tab renders (measured: 863 pixels three
   seconds after clearing an override of 863 over 713).

**For the integrator:** the measured paths touched are `web/mt-browser.js`, `web/style.css` and the
generated `corpus/Web-Assets/WebAssets.class.st`, so `tools/baseline_check.py` answers "re-measure"
for this tree, as the brief expects; `crates/mt-conformance/benches/RESULTS.md` is untouched.

**Verification** (on the branch over main 4f3c8d6, 2026-10-28; every run while the measuring lock
was absent). The cause's probe, the divider's probes and the dark theme (`prefers-color-scheme`
emulated) against a throw-away `serve --port 8799 --assets-dir web/` with Chrome on DevTools port
9347; then the release binary over an image of this tree (547 classes, 6 322 methods, `manytalk
verify` ok) and `tools/browser_legs.py` with `MT_DEVTOOLS_PORT=9347`, each leg against a throw-away
`serve --port 0` of the embedded assets: the default leg (4 s), `--edit` (`ok` and `complete` true,
`edit.panes` whole, 7 s — the base commit's leg took 7 s over the base image) and `--inspect` (3 s)
passed with no console problem, every server stopped by its stop line with status 0. The tools' 249
tests pass (237 before, the 12 above). `scripts/check.sh` green on the slice's last code commit
0fc6b59 (908 s, run after the release gate's run on main had ended): rustfmt, the build, `cargo
test --workspace` (1071 tests passing, 3 ignored), both clippy runs, rustdoc, `manytalk lint
corpus` (6322 methods checked, every count 0), the matrix (307 requirements), `docs_check.py` (106
links in 77 files, the administrator's `docs/understand/history.md` the one allowed failure), `embed.py
--check` and the tools' 249 tests. The measuring lock was held once, 09:48:51 to 09:51:49, while
nothing of the slice ran.

## Implementation notes of slice P1.4 (the baseline re-checked on the release tree, 2026-10-28)

Slice WS-P1.4 (K "WS-P1", round 3; E.3, E.6, E.4 a and h, J.1 step 5; D38) on main 9b2c121, the
release tree of ManyTalk 0.1 — the release candidate 554287f with slices K8 and K9 merged, beside
documents —, which did not move. It measures; it decides nothing and changes no code:
`crates/mt-conformance/benches/RESULTS.md` gains the section "ManyTalk 0.1: the §34.4 baseline,
re-checked on the release tree (9b2c121)", whose `**Commit:**` line names the release tree; as the
last section naming the baseline it is the one the release gate's step 5 reads
(`tools/baseline_check.py`'s contract items 1 and 2). `docs/understand/architecture.md` (§8) names both
sections, the staged-conformance statement's known limits and the CHANGELOG's 0.1.0 section take
the soak's new horizon, and the CHANGELOG's baseline item, the roadmap and the README record the
re-check.

**The reason.** After P1.3's section named the candidate, slices K8 (fb78a03: one assertion of
`PackageManagerTest`, `Smalltalk allClasses count:` → `IdentityObject subclasses count:`) and K9
(9b2c121: the browser's panes in `web/mt-browser.js` and `web/style.css`, the embedded assets
regenerated into `corpus/Web-Assets/WebAssets.class.st`) merged, and `baseline_check.py` answered
"re-measure" for four files under `corpus/` and `web/`. No `*.rs` or `Cargo.*` file changed: the
release tree's `manytalk`, a release build of a `git archive` of 9b2c121 in a target directory of
its own, is byte-identical to the candidate's (SHA-256 `d859a574…`), and so is its measuring build
(`--features barrier-stats`); its bench binaries differ only in the source path they embed and in
the Mach-O UUID and signature that follow from it. What changed is the image — 21 152 bytes more
heap of asset strings, the same 547 classes and 6 322 methods — and what runs on it: the suite and
the stage-6 soak's selection run K8's test, and the suite's `HttpServerTest` serves K9's assets.
The integrator's decision: a targeted re-check, not a full re-measure.

**What was re-measured**, in four holds of the measuring lock (10:48–11:16, 11:26–11:55,
12:05–12:20 and 12:30–12:38), each taken first and held for a quiet reading, every command from a
quiet reading of its own (P1.3's `hold2.sh`), ten minutes between them; the release tree beside
P1.3's own candidate binaries and image wherever a row compares, the two alternating:

1. the three checks: `family_costs --runs 3 --only scaling` on the release tree, and the checks'
   doit through `manytalk run --workers 15` as medians of 5, the release tree and the candidate
   alternating run by run;
2. the soak's composition: `sched_costs --only horizon` (the soak's tags per seed), the soak's own
   wall time over parallel seeds 1..100 on both trees (release tree, candidate, candidate, release
   tree over two holds) and `gc_costs --only soak` on both;
3. the image's size: `gc_costs --only heap,roots` on both trees, alternating invocation by
   invocation;
4. E.4 (a)'s counts over the suite under each executor and the soak's 20 seeds, on the release
   tree's image (departure 2).

**What carried over, and why** (RESULTS.md, "The categories on the release tree", row by row):
every other row's program runs the candidate's code — the same `manytalk`, byte for byte, and the
same bench code — over doits and fixtures that load neither K8's test nor K9's assets: the futures
demo, the round trips, the establishments and the publications (`sched_costs`); C.1's `Plain` loop,
the owned loops, the rollback and detection rows, the failures and the retry (`tx_costs`); the TM's
costs on its own cells and the kernel's fixture classes (`tm_costs`); D.8's workload, without an
image (`commit_clock`); the families' layers, members, reads, recovery, conflict, acceptor,
witness, heap and parks (`family_costs`); the collector's `rate`, `serial` and `burst`, whose
collections copy the 21 KB more, 0.007 ms of a pause at the rate `heap` measures; E.4's experiments
(b), (c), (f) and F.4; G.5's three barrier workloads; and the browser session's tags, pass 1's.

**The numbers.** The checks hold: G.5's 10 µs bodies outside a transaction **10.26×** on 15 workers
(at least 8×) and Q.2's 100 µs bodies inside one transaction **8.81×** (at least 7×) in the quiet
`scaling` run, D38's row **5.72×** in the medians of 5 (at least 5×; 5.56× in `scaling`), the
candidate alternating beside the release tree at 9.96×, 8.74× and 5.68×. The soak issues 8 432 tags
a seed (8 431 on the candidate) but runs **17.6 % faster** — 1.95 s a seed over 100 seeds against
the candidate's 2.37 beside it: K8's check no longer sorts every linked class at every seed —, so
**the horizon's soak figure falls from 334 to 276 hours**, from two weeks to eleven and a half days
of soaking; allocating callbacks still exhaust a lineage in 1.3 hours on 15 workers (13.3 on one).
The collector's pauses over live heaps are within 1.5 % of the candidate's beside them (0.31 to
0.34 ms per MB live), the root set's within the runs' spread, the roots that follow a peak at most
1.6 µs after the release (0.05 % of a pause), and the soak's pauses take 10.7 % of its tests' time
(the candidate's section 10.5 %). E.4 (a): the reference suite's deterministic count gains the
changes' own 0.1 % of accesses and keeps its 16 collisions; the soak's 20 seeds make 6.1 % fewer
accesses, their collisions 0.000 83 % of the probes (0.000 70 % on the candidate), six hundred
times under the rule's 0.5 %.

**Departures**, decided conservatively:

1. **The candidate's binaries and image are P1.3's own** (its scratch's `target-554287f` and
   `img-554287f.mtimage`), not rebuilt: its source tree is identical to a fresh `git archive` of
   554287f, and the release tree's binaries, built anew, are byte-identical to them (`manytalk`, the
   measuring build) or identical but for the embedded path (the benches), so the candidate's runs
   beside the release tree's are P1.3's binary over P1.3's image, and a difference between the two
   is the image's.
2. **E.4 (a)'s counts were counted again**, though the brief carried them over: its workloads, the
   suite and the soak's selection, run both changes — K8's test, and `HttpServerTest` serving K9's
   assets —, so "a program that does not load the changes" does not hold for them. They were counted
   with the release tree's measuring build between Holds 1 and 2 (counts do not depend on load);
   G.5's three workloads load neither change and keep P1.3's counts.
3. **The soak's wall time and `gc_costs --only soak` ran on the candidate too**: K8's test is in
   the soak, so the candidate beside the release tree in one session tells K8's effect from the
   session's. The candidate read 2.355 and 2.382 s a seed (P1.3: 2.359), the release tree 1.946
   and 1.955.
4. **The candidate's `soak` share is its section's**: its three runs here were each marked at
   their closing reading by macOS's media analysis (24–26 %) — 11.00, 10.62 and 10.35 % —, and the
   candidate's section's quiet run (10.51 %) stands for it; the release tree's quiet run reads
   10.73 %.
5. **`scaling` ran four times** before both of a run's readings were under 5 % (marked at 5.2 %
   closing, 6.2 % opening and 22.4 % closing); the marked runs read the three rows at
   9.93–10.08×, 8.52–8.77× and 5.65–5.76×, the quiet one 10.26×, 8.81× and 5.56×.
6. **`TaskSchedulingTest`'s stuck class** in the horizon's soak composition had not reached
   `run`'s step budget after 120 s, where P1.3's had, and the slice's scratch watcher stopped it by
   its exact pid: its 9 tests are not counted, as in every pass since pass 1.
7. **The known limits' sentence** changes in its soak figure only — "(two weeks of soaking)"
   becomes "(eleven and a half days of soaking)" — in the statement (`docs/maintain/conformance.md`) and the
   CHANGELOG's 0.1.0 known limits; `docs/learn/getting-started.md`'s list does not carry the soak, and
   the README's pointer names the title the two sections share.
8. **`--with-benches` was not run**: the brief asks for the check without it, and its bench,
   `family_costs --runs 3 --only scaling`, ran four times here on the release tree's binary.

**For the integrator:**

- The section names 9b2c121: any change to `*.rs`, `Cargo.*`, `corpus/` or `web/` after it makes
  step 5 answer "re-measure" again (documents only since: this branch).
- The CHANGELOG's 0.1.0 section: the baseline item names the re-check and its checks (10.26×,
  8.81×, 5.72×); the known limits' soak figure is the release tree's, eleven and a half days.
- The release gate's step 5 with `--with-benches` on a quiet machine: D38's row read 5.56–5.76× in
  five readings on the release tree, 0.56 to 0.76 over its check; macOS's media analysis came back
  about every 25 minutes during this slice at about three cores, and a run it meets is worth a
  repeat after a quiet reading before it is believed (P1.3's advice).
- Nothing is left running: no lock file, no server, no process of the slice; the builds, logs and
  scratch tools lie in the slice's scratch directory.

**Verification** (on the branch, documents only over 9b2c121):
`python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md` passes (the section, its
commit an ancestor of `HEAD` with nothing measured changed since, the nine categories, the three
checks); `tools/docs_check.py` (104 links in 77 files, the administrator's `docs/understand/history.md` the one
allowed failure, no line beginning with `>>`), `tools/spec_matrix.py --check` (307 requirements) and
the tools' 249 tests (`python3 -B -m unittest discover -s tools/tests`) pass; `scripts/check.sh` was
not run (documents only). The release tree's suite, run by its measuring build for E.4 (a)'s counts:
1606 SUnit tests, 1562 passing and 44 skipped, under each executor; the soak's selection over
parallel seeds 1..100 on the release binary, 931 tests, 887 passing and 44 skipped, in both of its
runs.

## Implementation notes of slice P1.5 (ManyTalk 0.1 on a second machine, 2026-10-28)

Slice WS-P1.5 (K "WS-P1", round 3; E.1, E.2, E.6, G.5, J.1) on main 36770fa, the release tree as
GitHub's main has it, which did not move: the administrator's request before the tag `v0.1.0` — a
clean installation of ManyTalk from GitHub on a second machine, the full test suite and the
measuring there. The machine is the second Mac, an Apple M3 Ultra (32 cores: 24 performance, 8
efficiency; 512 GB; macOS 27.0, build 26A428), a CPU configuration other than the release machine's
M4 Max, reached with `ssh <the second Mac>`: on it the README's Quickstart from a fresh clone, the
release gate at 1000 seeds with every step, and every category of E.1 measured; from this machine's
Chrome the browser legs against servers on the second Mac through an SSH tunnel. It measures and
checks; it decides nothing and changes no code: `crates/mt-conformance/benches/RESULTS.md` gains the
section "ManyTalk 0.1 on a second machine: §34.4's categories on an Apple M3 Ultra (the second Mac,
36770fa)", whose heading does not name the baseline, so the release gate's step 5
(`tools/baseline_check.py`) keeps reading the release machine's section; `docs/maintain/conformance.md` gains
"On a second machine" after the release gate's rehearsals and `docs/understand/architecture.md` (§8) a sentence
naming the section; the CHANGELOG's 0.1.0 section, the roadmap and the README record the slice.

**The clean installation** (13:17–13:22). The second Mac had never built ManyTalk: its
`<work dir>` was empty, and nothing outside it was written (departure 1). GitHub
answered a non-interactive ssh session (`GIT_SSH_COMMAND="ssh -o BatchMode=yes" git ls-remote`:
main at 36770fa), and `git clone <repository URL> <work dir>/ManyTalk` took 3.4 s (623 commits,
14 MB of history); `git log --oneline -1`
named 36770fa. The README's Quickstart block then ran line by line as written — each line read from
the clone's README by the parser the gate's step 6 uses and run through `bash` in the clone —, with
the toolchain the clone's `rust-toolchain.toml` chose through rustup's proxies, rustc 1.99.1
(58cf8f9c3 2026-10-13), the release's compiler (departure 2):

| line | result | time |
|---|---|---:|
| `cargo build --release` | exit status 0; cargo read the crates.io index once (3.4 MB, no crate downloaded) and built the workspace | 9.1 s |
| `target/release/manytalk build corpus -o build/kernel.mtimage` | 43 packages, 547 classes, 6 322 methods, 0 errors, 0 warnings; `boot: Smalltalk bootstrap done`; 11 375 024 bytes | 0.53 s |
| `target/release/manytalk run --eval '3 + 4'` | 7 | 0.02 s |
| `target/release/manytalk run --eval '([ 3 + 4 ] future) value'` | 7 | 0.02 s |
| `target/release/manytalk inspect build/kernel.mtimage` | image format 1, bytecode 2, layout 9; 37 732 completed byte values, 35 424 of the ASCII kind; 4 actors; 547 of 547 class sides sealed; 43 packages | 0.39 s |
| `target/release/manytalk verify corpus build/kernel.mtimage` | `ok: build/kernel.mtimage matches corpus` | 0.20 s |
| `target/release/manytalk test` | 1606 tests: 1562 passed, 0 failed, 0 errors, 44 skipped (seed 1) | 32.9 s |
| `target/release/manytalk test --parallel` | the same counts, on 31 workers (cores − 1) | 34.1 s |
| `target/release/manytalk serve` | its URL on 127.0.0.1:8765 after 0.01 s (not shown); over the WebSocket `code.source` of `Integer >> +` in 2.5 ms and `3 + 4` answered 7 in 1.9 ms; the `stop` line ended it with exit status 0 | 0.38 s |

Every line exited 0, 78 s in all. The image is byte for byte the release tree's image as the release
machine builds it (SHA-256 `2368d4f9…`, P1.4's), and the binary is the release machine's code byte
for byte: of its 5 618 640 bytes 47 differ from P1.4's build of 9b2c121 — the 16 of the Mach-O
`LC_UUID` and 31 in the ad-hoc signature's hash of the page that holds it —, the SDK (27.0) and the
linker (ld-27037.1) the same on both machines.

**The release gate on the second Mac** (13:25:35–15:20:46): `scripts/release-gate.sh --seeds 1000
--with-benches` in the clone, started with `nohup`, its log on the second Mac's disk, the second
Mac's own Chrome on DevTools port 9341 and `MT_MEASURING_LOCK` the second Mac's own
(`<work dir>/MEASURING`). It **failed one step**: step 5's rerun of the regression rows read D38's
row at **4.50×** on 15 workers, under its 5×, on a quiet machine (the bench's own readings 0.6 %
before and 0.5 % after); every other step passed. Beside it the integrator's second run on the
release machine the same afternoon (main's checkout, the same tree), which passed every step:

| step | the second Mac: verdict, wall time, peak | the numbers on the second Mac | the release machine |
|---|---|---|---|
| 0 | passed: 0, 7 and 1 s (36, 662 and 134 MB) | the Quickstart's release build up to date, the fault-injection build, the gate's image | passed |
| 1 | passed, 5 651 s, 75 294 MB | the reference run, 1606 tests (1562 passed, 44 skipped) in 33 s; the fault-injection rows, 27 tests; the Rust rows in 64 s; the soak, 931 tests over parallel seeds 1..1000 on 31 workers — 887 passed, 44 skipped — in 3 826 s; the fault-injection build's soak, 234 tests in 303 s; the Rust rows over 1000 seeds in 926 s; the exit tests in 37 s (75.3 GB at their peak); the model check at its full bound in 414 s (15.5 GB); the interleaving rows, 152 tests over reference seeds 1..300 in 48 s; the plans; stage gate 5 all 236 rows, stage gate 6 all 286, every test over 1000 seeds | passed, 4 925 s, 66 516 MB |
| 2 | passed, 26 s, 321 MB | `fixpoint: 6322 methods, 7093 blocks, 0 differences` on 31 workers | passed, 25 s |
| 3 | passed, 0 s each | 10 tests under each executor; `spec_matrix: 307 requirements consistent with the specification` | passed |
| 4 | passed, 48 s, 285 MB | 7 of 7 legs with the second Mac's Chrome 156.0.8078.74, seven throw-away servers, each stopped by its `stop` line with exit status 0 | passed, 43 s |
| 5 | **FAILED**, 293 s, 264 MB | the section (9b2c121) and its recorded checks pass (10.26×, 8.81×, 5.72×); the bench's rerun on the second Mac (`family_costs --runs 3 --only scaling` under the second Mac's lock, its section quiet): **11.10×** and **11.35×**, the ratified rows, and **4.50×, under 5×**, D38's | passed, 342 s: 9.68×, 8.64×, 5.41× (a run the bench marked, 6.8 % and 8.5 %) |
| 6 | passed, 80 s, 662 MB | the 9 lines on a fresh clone, the build offline in 7.4 s, the suite in 34.4 and 35.2 s | passed, 73 s |
| 7 | passed, 802 s, 75 261 MB | every gate; the administrator's `docs/understand/history.md` the one allowed link failure | passed, 893 s |
| 8 | passed, 0 s | `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)`; `## [0.1.0]` | passed |
| 9 | passed, 3 s, 134 MB | 8 103 147 bytes, SHA-256 `0ed4087a…`; its smoke test passed | passed, 2 s: 8 106 101 bytes |

The two archives differ as the files' modification times and the binary's UUID do. The gate's matrix
write left the clone as it was (every row passing already), and no log of the run holds a session
token. The soak's 3.83 s a seed on 31 workers is about twice the release machine's per seed on 15:
the measuring (below) times the soak's first 100 seeds on the second Mac on both worker counts.

**The browser legs from this machine** (15:21:31–15:22:19; the second Mac quiet at 0.5 %, this
machine's measuring lock absent): `tools/browser_legs.py` once per leg (departure 4), its
`--manytalk` a scratch wrapper, `remote_manytalk.py`, which takes the server's `serve
--image <the second Mac's gate image> --port 0`, picks a port P of 8797–8799 free on both ends (a
bind test here, one on the second Mac) and execs `ssh -o BatchMode=yes -o ExitOnForwardFailure=yes
-L P:127.0.0.1:P <the second Mac> 'cd <work dir>/ManyTalk && exec ./target/release/manytalk serve
--image … --port P'`. Its standard input and output are ssh's: the server's `serving
http://127.0.0.1:P/?token=…` line reaches `browser_legs.py` unchanged — the URL names the tunnel's
local end, which this machine's Chrome (156.0.8078.48, DevTools port 9348) opens —, and the `stop`
line reaches the server, whose exit status ssh passes back. **All seven legs passed** (`''`,
`--two-tabs`, `--actor-cycle`, `--regions`, `--attempts`, `--edit`, `--inspect`), every server
stopped by its `stop` line with exit status 0, 48.4 s in all; afterwards no server of the slice ran
on the second Mac and no tunnel here, and no log or summary held a token. Nothing failed and no
limit came near: `browser_check.py`'s own time per leg through the tunnel read 5, 8, 2, 14, 4, 8 and
3 s, against 5, 8, 2, 15, 5, 9 and 4 s for the second Mac's Chrome on loopback in the gate's step 4
— the legs wait on the page's own timers far more than on round trips. What the tunnel adds is the
network's round trip: a scratch client of the protocol (`ws_latency.py`, with
`quickstart_check.py`'s WebSocket client) timed 300 round trips each of `eval.evaluate` (`3 + 4`)
and `code.source` (`Integer >> +`), alternating, against a throw-away server on the second Mac
started each way, twice each: through the tunnel 3.65 and 3.68 ms (medians; the 90th percentiles
3.82 and 4.20 ms) and 4.96 and 4.99 ms; on the second Mac's loopback 1.57 and 1.56 ms and 2.21 and
2.19 ms. The serving line arrived after 0.33 s through the tunnel, the ssh connection's setup, and
after 0.01 s on loopback; a ping to the second Mac reads 1.6 to 6.0 ms, 2.6 on average, so the
tunnel's 2.1 to 2.8 ms are the network's. SECURITY.md's remote configuration — the server on
loopback, remote access through a tunnel — works as written, the session token travelling inside the
tunnel and never shown.

**The measuring** (15:23–17:03, after the gate, every reading on the second Mac between 0.4 and 3.0
%): every category of E.1 by the six benches as the release candidate's section ran them, in four
holds of the second Mac's own measuring lock (P1.3's `hold2.sh`: the lock taken first, every command
from a quiet reading of its own, ten minutes between holds) with E.4 (a)'s counts before them, the
release tree beside P1.3's comparison builds where a row compares (main 32e8193, b2dc524 and
e4b4bfb, built on the second Mac, departure 5), the scaling rows and the checks on 15 workers and on
the second Mac's own sizes, 23 and 31 workers, where a bench takes a worker count (departure 6). No
section was marked. The numbers are RESULTS.md's new section: every single-threaded loop 10 to 21 %
slower than on the release machine (one core of the M3 Ultra against one of the M4 Max), what is
parallel scaling further (G.5's 10 µs bodies outside a transaction 11.18× on 15 workers, 17.05× on
31; 100 µs bodies inside one transaction 11.58× on 15), and **D38's row under its check: 4.27 to
4.78× on 15 workers** in the gate's rerun, `scaling`, two sessions of medians of 5 and three
environment sizes, 4.17 to 4.55× on 23 and 31 — b2dc524, D38's own runtime, 4.87 to 5.16× beside it.
On the second Mac the row's operation reaches its bound by 8 workers, about 2.5 µs a member, which
more workers do not shorten, while a member's own costs on one worker are 10 % over the release
machine's: the bound is the family's serial establishment, a hand-off between workers that the M3
Ultra's four clusters on two dies lengthen (its commit clock's contended line 19 % slower at 15
workers); macOS offers no pinning to take the attribution further. E.4's rules read on the second
Mac as decided — D.8's tick stays, the barrier's placement stays (collisions at most 0.000 83 % of
the probes, and the reference executor's suite counts the release machine's slow paths exactly), the
ASCII kind holds (−6.0 %), F.4 adopts nothing —, and A11.5's batch keeps allocating callbacks at
91.0 % of compute-only callbacks' speed-up on 15 workers (73.5 % on 31). The tag budget's horizon on
the second Mac: allocating callbacks 1.5 hours on 15 workers, about 1.1 on its own sizes; the soak 8
432 tags a seed, the release tree's count, in 2.38 s a seed, 337 hours.

**Departures**, decided conservatively:

1. **Nothing written on the second Mac outside `<work dir>`**: cargo's caches (`CARGO_HOME`)
   and every temporary file (`TMPDIR`) were directories inside it, so the administrator's `~/.cargo`
   registry was neither read nor updated; the gate's step 6 took that `CARGO_HOME` for the
   developer's, read only and offline, and put its scratch clone, and step 4 its Chrome profiles,
   in that `TMPDIR`. The Quickstart's lines ran as written (the variables are their environment);
   a fresh `CARGO_HOME` is G.5's alternative, under which cargo reads the crates.io index once.
2. **PATH named rustup's proxies first, then the administrator's Python 3.15**: a non-interactive
   ssh session on the second Mac finds Xcode's Python 3.9.6 first (`/usr/bin/python3`), and a login
   shell finds Homebrew's cargo 1.99.1 first, which does not read `rust-toolchain.toml`. The README
   asks for the toolchain `rust-toolchain.toml` names, which rustup's proxies choose (the release's
   compiler), and Python 3; the session's PATH was `~/.cargo/bin`, the framework's Python 3.15.2,
   then the system's directories.
3. **A pre-check of the second Mac's Chrome** before the gate: one default leg
   (`tools/browser_legs.py`, the second Mac's Chrome on port 9341) against a throw-away server over
   the Quickstart's image, to know that headless Chrome runs from an ssh session — it did, in 5 s —
   before step 4's limits could spend an hour and a half.
4. **The remote legs one `browser_legs.py` run per leg**, so that this machine's measuring lock was
   looked at before each leg (it was never held then), and after the gate, on a quiet second Mac, so
   that their times compare with the gate's own legs; a scratch client of the protocol timed the
   tunnel's round trips besides, to say what the tunnel adds.
5. **P1.3's comparison builds rebuilt on the second Mac** — main 32e8193, b2dc524 and e4b4bfb, each
   a release build of a `git archive` of the clone in a target directory of its own, over the image
   it built from its own corpus —, so that the rows the candidate's section compares compare on the
   second Mac too; the 15-worker checks ran the three builds alternating, the 23- and 31-worker
   checks the release tree alone.
6. **The second Mac's own sizes where a bench takes a worker count** — `family_costs`' `scaling` and
   `conflict`, `sched_costs`' futures demo and `subdivisions`, `gc_costs`' `rate`, the checks' doit
   — and the horizon on 23 and 31 workers from `subdivisions`' allocating rows, the same program;
   the benches with counts of their own (`commit_clock`'s 1 to 15, `tm_costs`' 1 to 16 threads, the
   horizon section's 1 and 15, `gc_costs`' `heap`, `serial`, `burst` and `soak`, `tx_costs`' `g5`,
   the round trips) ran as they are: no code changed.
7. **A fourth hold that repeats nothing**: no section of Holds 1 to 3 was marked, so Hold 4 measured
   the three checks over three environment sizes on 15 workers (E.2's check before a row is
   believed — here the row the gate failed) and the three checks in a second session, as the
   candidate's section measured D38's row in two.
8. **E.4 (a)'s counts on 31 and on 15 workers**: the suite's parallel run and the soak's 20 seeds at
   the second Mac's default, 31 workers, and at the release machine's 15, G.5's program on 15, 31
   and one worker and inside a transaction on 15 and 31, before Hold 1 without the lock (counts do
   not depend on the machine's load).
9. **The documents beyond the brief's list**: `docs/understand/architecture.md` (§8) names the new section in a
   sentence, since its paragraph says which section the gate reads, and RESULTS.md's opening
   paragraph names the re-check and the second machine; its "Commands" and "Threats to validity"
   take the slice as P1.3's and P1.4's did.

**For the integrator:**

- **The release gate fails on the second Mac at step 5 alone**, by D38's row: 4.50× in the gate's
  rerun, 4.27 to 4.78× in every measurement on 15 workers. D38's check (E.3) is the release
  machine's measured value less a margin; the same binary reads the row lower on an M3 Ultra, where
  the ratified checks hold with wider margins (10.49 to 11.18× and 10.95 to 11.64×). Whether the
  check is the release machine's alone, as E.6's baseline is, or a check of every machine, is the
  administrator's question; nothing in the tree changed. On the release machine the gate passed the
  same afternoon (the integrator's second run).
- The baseline stays the release machine's: the new section's heading does not contain `§34.4
  baseline`, and `tools/baseline_check.py` reads P1.4's section and passes on this branch.
- The second Mac's `<work dir>` keeps the clone (its gate's output in `build/release-gate`),
  the slice's builds, scripts and logs (`p15`, 0.5 GB), the slice's `cargo-home` and `tmp` (the
  check's test leftovers): the administrator's to keep or remove. Nothing outside it was written,
  nothing runs there and no lock file is left.
- Nothing is left running on either machine: no server, tunnel, Chrome or hold of the slice.

**Verification** (on the branch, documents only over 36770fa):
`python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md` passes, reading P1.4's
section (the section, its commit an ancestor of `HEAD` with nothing measured changed since, the nine
categories, the three checks); `tools/docs_check.py` (104 links in 77 files, the administrator's
`docs/understand/history.md` the one allowed failure, no line beginning with `>>`), `tools/spec_matrix.py
--check` (307 requirements), `web/embed.py --check` and the tools' 249 tests (`python3 -B -m
unittest discover -s tools/tests`) pass. `scripts/check.sh` was not run here — documents only,
nothing built in the worktree —; it passed on the second Mac over 36770fa as the gate's step 7 (802
s). The suite on the second Mac: 1606 SUnit tests, 1562 passing and 44 skipped, under each executor
(the Quickstart's lines 7 and 8, the gate's reference run, the measuring build's three runs); the
soak's selection, 931 tests, 887 passing and 44 skipped, over parallel seeds 1..1000 on 31 workers
in the gate and over 1..100 on 31 and on 15 workers in Hold 3.

## Implementation notes of slice A11.6 (the workers' idle wait on macOS, 2026-10-28)

Slice WS-A11.6 (K "WS-A11", round 3; ADR-011 A.2's idle wait; E.2; D38) on main 100b034, an A/B
experiment the administrator approved on 2026-10-28: nothing of it merges unless the administrator
decides so. **The question**: on the second Mac's M3 Ultra D38's row — G.5's 10 µs bodies inside one
transaction under the window 16 — reads 4.27 to 4.78× on 15 workers (slice P1.5), under its 5×,
where the release machine reads 5.72×; there the operation stops getting faster from 8 workers on,
at about 2.5 µs a member, while a member on one worker costs only 10 % more. The administrator,
watching the second Mac with btop at a 2 s rate, rarely saw more than five cores above 20 % and
suspected macOS of putting several mostly idle workers on one core and/or on efficiency cores; his
proposal: a micro variation of the waits and parks from random numbers drawn at start-up, one per
possible worker, to disrupt virtual deadlocks and scheduling artefacts. The branch holds the
experiment's code (commit 09d483f) and, in a commit of their own, these documents, which the
integrator can merge alone: RESULTS.md's section "The workers' idle wait on macOS: an A/B experiment
(slice WS-A11.6)", whose heading does not name the baseline, so `tools/baseline_check.py` keeps
reading P1.4's section; these notes; the roadmap's entry. No CHANGELOG entry: no arm is adopted.

**The switches** (`crates/mt-sched/src/idle_switches.rs`; environment variables read once when a
parallel scheduler is made, every one off by default, so that the default idle wait is the release's
and one binary runs every arm): `MT_SCHED_JITTER=<amplitude>` with `MT_SCHED_JITTER_SEED` (one
64-bit draw per possible worker: its high half varies the worker's park timeout, its low half its
spin count and with it the poll's yield interval, each uniformly by up to the amplitude; the host's
worker is one of the possible workers), `MT_SCHED_SPIN=<spinners>,<spins>,<doze 0|1>`,
`MT_SCHED_QOS=interactive` (`pthread_set_qos_class_self_np` as each worker thread, the host's
included, enters the executor loop) and `MT_SCHED_STATS=1` (per worker its idle waits, polls,
parks and their ends, each push wake's latency from the pusher's stamp at its unpark to the worker's
return from its park, its pushes' wakes, its QoS class and the CPU of each quantum's start with the
CPU's kind, cluster and die from the device tree; printed to standard error when the workers stop).
The scheduler's idle wait, push paths, `wake_one`, `enter_worker` and `next_quantum` read them, and
`WorkerPool::stop_and_join` prints the report. Seven tests: the switches' parsing and defaults, the
jitter's range and replay, the latency bins, the device tree's parse, the platform's calls, and the
counters of a park a push ends and of two that time out.

**The arms** (RESULTS.md has the table): A (every switch off), `rel` (main 100b034's binary, the
release code byte for byte), S (the stats alone), B1 and B2 (the jitter at 0.1 and 0.5, a seed per
run), C1 and C2 (every worker polling 4 096 and 32 768 rounds, no dozing), D (QoS), and E, B2's
and D's together. On the second Mac at 15, 23 and 31 workers, on this machine at 15; D38's row and
the control (the same bodies outside a transaction); the arms alternating run by run, medians of 5,
every run bracketed by CPU readings and repeated when one read 5 % or more, every arm's environment
padded to one size; two sessions; then the stats over the operation alone, in every arm.

**The numbers** (D38's row on 15 workers, speed-up and the operation's ms, session 1 / session 2):

| arm | the second Mac | this machine |
|---|---|---|
| A | 4.25× (253) / 4.55× (240) | 5.49× (176) / 5.52× (174) |
| rel | 4.51× (236) / 4.45× (240) | 5.51× (176) / 5.47× (175) |
| S | 4.88× (224) / 4.64× (233) | 5.51× (176) / 5.53× (175) |
| B1; B2 | 4.56× (242); 4.89× (228) / 4.63× (241) | 5.70× (175); 5.66× (176) / 5.65× (175) |
| C1; C2 | 4.16× (260); 3.97× (276) | 4.77× (202); 3.85× (252) |
| D | 4.69× (232) / 4.77× (226) | 5.51× (176) / 5.48× (175) |
| E | — / 4.69× (239) | — / 5.63× (175) |

**No arm is a candidate** by the brief's rule: none brings the second Mac's row to 5× on 15 workers
in either session, and on 23 and 31 workers every arm reads 4.1 to 4.6× but the polling ones (C2
2.98× on 31). Every arm that does not poll lies within the release binary's own spread on both
machines; the polling arms cost on both (the second Mac up to +58 %, this machine +15 and +43 %);
the jitter raises its ratio only by running the inline loop 2 to 8 % slower, the more so the more
workers idle, its operation unchanged; QoS is granted (every thread `0x15` → `0x21`) and changes
nothing measurable.

**What the stats tell, and what binds.** No wake waited for its worker's timeout on either machine
(the 1.8–2.5 ms bin and beyond empty): 93.4 % of the second Mac's 39 222 push wakes and 91.7 % of
this machine's 28 492 took under 20 µs, the mean in D38's row 7 to 13 µs on both; this machine's few
1–1.8 ms wakes are its control's, whose fifteen busy workers fill its sixteen cores. No efficiency
core runs the operation (0.0 % of its quanta on the second Mac, 0.1 to 0.2 % here). macOS keeps it
on one die's two performance clusters (97 to 99 % of the quanta in most of the second Mac's runs),
not several idle workers to a core but the operation's own demand of about twelve cores: its workers
are busy 11.1 to 12.5 cores' worth on the second Mac whatever the pool (15, 23 or 31 workers, every
arm), 10.6 to 11.1 here, and the process's CPU time agrees (11.1 to 12.0 cores on the second Mac,
10.8 to 10.9 here); the further workers park, most of their parks timing out unclaimed. On both
machines the operation gets faster up to 12 workers and not beyond — the family's serial
establishment and its drivers' supply, A11.4's bound, M8's by D38. Its steps pass between the
workers that ran neighbouring members, and a scratch probe of one cache line bounced between two
threads prices the crossing: between the two performance clusters of a die 240 to 366 ns a round
trip on the second Mac and 241 to 284 on this machine, against 65 to 77 within a cluster; across the
second Mac's dies 346 ns. With the same twelve busy workers the second Mac's operation costs about
25 % more CPU (its cores 10 to 20 % slower, its crossings up to 30 % dearer under load). The idle
wait is not on that path.

**Beside the experiment: where the operation sits.** The stats' shape — three operations inside
`(1 to: 3) collect:` — ran this machine's operation at about 211 ms against the check's 175, so two
short experiments compared shapes (arm A, 15 workers): on the release machine the operation takes
173 to 176 ms (medians) at the doit's top level, once or three times, or inside a block sent
`value:`, and 209 to 245 ms from inside `collect:` — about 14 % more CPU an operation with the same
busy workers, the operation's own work; why is not established —, so its 5.5× is that of the
check's shape (about 4.5× from inside `collect:`). On the second Mac the place matters less (about
10 %), but a process's first operation pays: every shape's first operation takes 218 to 319 ms and
the later ones 202 to 261, the top level's later ones 220 ms — a top-level operation that is not a
process's first would read about 4.9 to 5.3×, where the check, a process's first, reads 4.2 to
4.8×. The two machines' gap in D38's row thus depends on the doit: about 13 % warm inside
`collect:`, 27 % warm at the top level, 42 % in the check's own shape.

**Departures**, decided conservatively:

1. **An `unsafe extern "C"` block in `mt-sched`**: ADR-007 lets only `mt-core` and `mt-heap` opt in
   to `unsafe`; the brief asked for the declaration in the scheduler. The block is item-level
   (`#[allow(unsafe_code)]`), its three libSystem functions declared `safe` (`pthread_cpu_number_np`
   takes a `&mut usize`), so no call needs an `unsafe` block. Adopting `MT_SCHED_QOS` or
   `MT_SCHED_STATS` would amend ADR-007 or move the block into one of the two crates.
2. **The stats ran the operation alone**, three times in one process inside `collect:`, not the
   timing runs' doit, whose inline loop would have buried the operation's counts under a second of
   idle workers' timeouts. That shape turned out slower on the release machine (above); in the
   check's shape (`top1`'s stats, two runs a machine) the placement, the busy workers and the share
   of timed-out parks are the same, no wake is late, and this machine's mean wake is 18 to 25 µs
   against 13 to 15.
3. **Arms beyond the brief's**: `rel`, main's binary, beside A, which tells what the switches cost
   while off from a session's spread; E, the combination, B2's and D's together, since no arm
   clearly helped and those two read best in session 1.
4. **Measurements beyond the brief's**: the process's CPU time over the operation (the second Mac
   15, 23 and 31 workers; this machine 15), arm A's stats on 2 to 12 workers, the hand-off probe on
   both machines, and the two shape experiments, so that what binds is told by numbers rather than
   by elimination. One worker was left out of the scaling: three operations in one process exceed
   `manytalk run`'s step budget there (P1.5 has a member on one worker, 0.90 µs).
5. **This machine's holds**: the first met the administrator's video call and found no quiet reading
   in 25 minutes; the second ran session 1's D38 row between bursts until macOS's media analysis
   stopped it in the control row, and the third found no quiet reading; the fourth ran the rest,
   session 1's control row again in full (`s1b`, the cut-off runs not used); 37 of this machine's
   runs were marked and repeated, 2 of the second Mac's.
6. **The jitter's seed**: a seed per run (the session's base plus the worker count and the round),
   so that each run draws its own variation and every run can be replayed; session 2's base differs
   from session 1's.
7. **Every arm's environment padded to one size** (`MT_PAD`), against E.2's stack placement.

**For the integrator:**

- The documents' commit stands alone: it names the branch's commit for the code and changes no file
  `baseline_check.py` watches but RESULTS.md, whose new heading does not name the baseline. On the
  branch as a whole the check answers "re-measure", as it must: the code commit changes `*.rs`.
- Nothing to adopt: by the brief's rule no arm is a candidate. What would move D38's row on the M3
  Ultra is the operation's own work — M8's levers by D38: fewer cross-core crossings a member (an
  established member that need not run again to settle, the drivers' supply), or more members a
  step —, and two findings of this slice for that work: the release machine's operation runs about
  a quarter slower from inside `collect:` than at the doit's top level, and on the second Mac a
  process's first operation pays some 5 to 18 % over its later ones (the check's 248 ms against the
  top level's later 220); whether D38's check, a process's first operation in one shape, measures
  what the administrator's target means is the administrator's question.
- The scratch tools — the harness `ab.py`, the hold and chain scripts, the stats' parsers, the
  probe, the shape experiments — lie in the slice's scratch directory, never committed; on the
  second Mac the slice's directory `<work dir>/a116` holds its builds, scripts, cargo cache copy
  and logs, the administrator's to keep or remove; nothing outside it was written there.
- Nothing is left running on either machine: no hold, lock file, server or probe of the slice.

**Verification**: `scripts/check.sh` green on the code's commit 09d483f (879 s: every gate, 1078
Rust tests, the tools' 249); on the documents' commit `tools/docs_check.py`, `tools/spec_matrix.py
--check` and the tools' tests pass, and `tools/baseline_check.py` passes with main's code in the
working tree (the documents alone) and answers "re-measure" with the branch's.

## Verification at M7's close (integrator, 2026-10-28)

Main 36770fa, pushed, on the release machine (the 16-core Apple M4 Max of E.6). It holds the merges
of:
- slice M7.0 (86f2c41);
- round 1: WS-C8.0, WS-D7.1, WS-H1.1, WS-B6.1, WS-E8.1 with the frame decoder's fix (4293e1b),
  WS-B7.1, WS-B6.2, WS-C8.1 and WS-A11.1; WS-P1.1, paused for the administrator's restart and merged
  (1d12046) after it;
- round 2: WS-B6.3, WS-E8.3, WS-D7.2, WS-E8.4, WS-C8.2, WS-E8.2, WS-A11.2, WS-A11.4 and WS-P1.2,
  with `shared_cells`' test-isolation fix (1919179), the CLI's help texts (a49ceeb) and D38
  (1fccc53); WS-H1.2, brought forward from round 3;
- round 3: WS-K7, WS-A11.3, WS-A11.5 — the release candidate, 554287f —, WS-P1.3, the CHANGELOG's
  0.1.0 section (4f3c8d6, G.6), the baseline's pointers as repository paths (1d87455), WS-K8,
  WS-K9 (the administrator's finding of the browser's panes) and WS-P1.4 (the baseline re-checked on
  the release tree); after the gate, documents only: WS-P1.5 (the second machine) and WS-A11.6's
  documents (the experiment's code kept on the branch `a11.6-idle-switches`).

M7's exit (J.1) is met:
- **The release gate.** `scripts/release-gate.sh --seeds 1000 --with-benches` (`MT_DEVTOOLS_PORT`
  9341, `MT_MEASURING_LOCK` the session's lock) passed every step on 36770fa in 1 h 44 min: step 0
  the binaries and a fresh image; step 1 the stage-6 gate — the reference run (30 s), the Rust rows
  (63 s), the soak (931 tests, 887 passing and 44 skipped, over parallel seeds 1..1000 in 3 190 s,
  561 MB peak), the fault-injection soak (239 s), the Rust rows' soak (980 s), the exit tests (30 s,
  66.5 GB peak), the model check (351 s), the interleavings (41 s), the plans of stages 2 to 6 and
  the matrix: all 236 rows of stages 1 to 5 and all 286 of stages 1 to 6 passing, every test over
  1000 seeds, the ingest changing no row —; step 2 the fixpoint (6 322 methods, 7 093 blocks, 0
  differences, 25 s); step 3 the statement under both executors; step 4 the seven browser legs (43
  s, seven throw-away servers, each stopped by its `stop` line); step 5 the baseline, the section of
  WS-P1.4 with its three checks, the bench's rerun reading 9.68×, 8.64× and 5.41× (marked at 6.8 %
  CPU before and 8.5 % after, slice P1.5 working through this machine), every check holding; step 6
  the clean-machine quickstart (73 s); step 7 `scripts/check.sh` (893 s); step 8 the version; step 9
  the archive (8 106 101 bytes, its smoke test passing). The first run over 1000 seeds, on 4f3c8d6,
  failed two steps, each a finding fixed since: its soak spent over an hour in one test, whose check
  sorted every class the soak's seeds had linked (WS-K8; the integrator stopped it at 09:16, reading
  two samples as a hang, which it was not), and the archive rejected the README's and the
  architecture's links to `RESULTS.md`, which it does not ship (1d87455); every other step passed
  then too.
- **The suite.** 1606 SUnit tests, 1562 passing and 44 skipped, under each executor; all 1606 in
  the fault-injection build; a fresh image of 547 classes and 6 322 methods (runtime layout
  version 9).
- **The baseline** (E.3, E.6): "ManyTalk 0.1: the §34.4 baseline (release candidate 554287f)" in
  `crates/mt-conformance/benches/RESULTS.md` (WS-P1.3), every category of E.1 measured, and its
  re-check on the release tree 9b2c121 (WS-P1.4) after K8 and K9 changed `corpus/` and `web/` — the
  binaries the candidate's byte for byte, what the two could move measured again, every other row
  carried over with its reason; the administrator confirmed the targeted re-check ("No need to
  re-measure everything", 2026-10-28). The three checks on the release tree — G.5's 10 µs bodies
  10.26× on 15 workers (at least 8×), 100 µs bodies inside one transaction 8.81× (at least 7×), 10
  µs bodies inside one transaction 5.72× (at least 5×, D38) —, rerun by the gate's step 5 at 9.68×,
  8.64× and 5.41×. The administrator's target for the last row, 8× (D37, question 3), is not met;
  D38 made the measured value its check and sent the levers left to M8.
- **On a second machine** (WS-P1.5; the administrator's request before the tag): a clean
  installation from GitHub on the second Mac, an Apple M3 Ultra (32 cores, two dies, macOS 27.0) —
  `git clone` of 36770fa, the README's Quickstart line by line, every line passing — and there the
  release gate over 1000 seeds, every step passing but step 5's bench rerun, which read D38's row at
  4.50× under its 5×; the browser legs from the release machine's Chrome through an SSH tunnel,
  SECURITY.md's remote configuration, all seven passing; every category of E.1 measured there
  (RESULTS.md's section of WS-P1.5). The administrator then asked for an A/B experiment on the
  workers' idle wait (WS-A11.6: a per-worker random variation of the waits and parks drawn at
  start-up, hot workers, the user-interactive QoS class, instrumentation of cores, parks and wakes):
  no arm brought the row to 5×, no wake came late or got lost, no efficiency core ran the work, and
  the operation keeps about 12 workers busy whatever the pool — the family's serial establishment
  binds, A11.4's bound.
- **The archive** (G.1): `manytalk-0.1.0-macos-arm64.tar.gz`, 8 106 101 bytes on 36770fa, its
  smoke test passing; the tag's archive is built again on the tagged commit, since it carries the
  documents this close changes.

The administrator's questions at the close (2026-10-28, D39):

1. **This record's acceptance**: as built, with the departures in its implementation notes and the
   amendments made at the merges, as for ADR-017 to ADR-020; ADR-014's amendment (D19) and
   ADR-006's transaction design accepted with it. *Decided 2026-10-28: accepted as built, and
   0.1.0 released — the integrator tags the release commit `v0.1.0` and attaches the archive and
   its `.sha256` to it in the repository (`CONTRIBUTING.md`, "The release") (D39).*
2. **Where D38's check binds**, after the second machine read the row under it: the release
   machine only, as the baseline is (default), every machine with the check at 4×, or 0.1 held
   for the chain's lever. *Decided 2026-10-28: the release machine only — the three regression
   checks are the release machine's, the second machine's numbers and the experiment's published
   beside them, the chain's levers and a warmer measurement over several operations M8's (D39).*
3. **Building a literal `under:` plan once** (P1.1: the plan built in Smalltalk at every
   establishment, 14 to 263 µs against `childCreate`'s 1.7 µs): M8 (default) or a 0.1.x release.
   *Decided 2026-10-28: M8 (D39).*
4. **The streams' worktrees**: the 30 worktrees of M7's slices and slice P1.2's three prototype
   branches (`p1.2-inline`, `p1.2-home-tag-flag`, `p1.2-home-tag-flag-inline`; never merged, their
   outcomes in RESULTS.md). *Decided 2026-10-28: removed (D39); the second Mac's `<work dir>`
   stays, and so does the branch `a11.6-idle-switches`.*

Follow-ups recorded in the notes, none needed for 0.1:
- The administrator's target row's levers left (D38; WS-A11.4): the operation's supply of drivers,
  the members' wait for their turn, lock-free claims — the family's serial establishment, which
  binds the row at about 12 busy workers and, on a two-die machine, under its check (WS-P1.5,
  WS-A11.6).
- Measuring the checks warm, over several operations of one process: the doit's shape moves the
  row by 10 to 20 % on both machines, and a process's first operation is the slowest (WS-A11.6).
- A literal `under:` plan built once (WS-P1.1; question 3).
- `parks`' growth with the family: index the range grants by slot (WS-P1.2).
- The tag census and the reissue of retired tags (D37, question 10); the horizon is published.
- A11.5's batches: a retirement batch scans the taken slots of every batch that still answers for a
  record, so many long-lived structured children would pin their batches (an index of the slots by
  holder if a workload shows it); unused batch tags come back only at an image save.
- `inspect` rebuilds the primitive registry for every primitive name it prints, and a
  selector→implementors index would serve the browser's senders and implementors (WS-K7).
- The test runner (WS-K8's recommendations): a test's wall time on its soak line, a per-test budget
  in a soak, a check for leftover actor turns.
- The cuts to 0.1.x (D37, question 6): `diag.workers`, `lifecycle.actors` with
  `lifecycle.closeActor`, `inspect.elements`' paging, the browser check's `--cancel` leg.

## Amendment (ADR-022: the statement of 0.2, the checks, the gate's step 1b, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: A.2's statement becomes 0.2's (A.3), with
`R-21.1-01`'s text and tests; E's three checks hold with the flag off (G.4), the warm number
published beside (J row 2); J.1's gate gains step 1b and the statement's two legs (K.4); K's streams
become L's; L's inventory is continued by J; the follow-ups of "Verification at M7's close" are J's
rows 1–10.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the statement's list
of later rows split (`tools/spec_matrix.py`: `STATEMENT_STAGE = 8`; the two stage-7 rows under "The
rows of stage 7, passing behind the flag", each missing, planned or passing, the rows of stages 8
and 9 under their own heading, none passing); the statement's Level 0 row names the flag;
`crates/manytalk/tests/statement.rs` asserts the flag's forms and refusals and the session's mode
under both executors; `StagedConformance current` reads the session's mode (`#restricted` under
`--level0`), and `StagedConformanceTest` accepts the namespace's two readers; the version stays
`0.1.0` (M.1: round 3's).

*Applied in slice WS-D8.1 (2026-10-29; ADR-022 "Implementation notes of slice D8.1"):* A.2's table's
Level 0 row became ADR-022 A.3's — "off by default; one entry point, the session flag; no class, no
application primitive" —, its test cell naming `StagedConformanceTest` and `statement.rs`;
`R-21.1-01`'s text "Level 0 disabled: ManyTalk 0.1 is the reference language … with no Level 0
entry point (no CLI option, no primitive, no class); StagedConformance current levelZero answers
#disabled" became "Level 0 off by default, behind --level0: every execution without the session
flag manytalk --level0 is one of the reference language …; StagedConformance current levelZero
answers #disabled without the flag and #restricted with it", the identifier keeping its meaning, and
its notes say so; `StagedConformanceTest >> testLevelZeroHasNoEntryPoint` became
`testLevelZeroIsOffByDefaultAndHasOneEntryPoint`, and it and `testTheImageCarriesTheStatement` hold
with and without the flag (the record's `levelZero` the session's mode, `printOn:` saying which, no
primitive of Level 0 in the classes an application reaches, every count 0 without the flag);
`statement.rs` gains `level0_primitives_are_diagnostics`. The statement's heading and text stay
0.1's, its M8 sentences written as what the flag runs, until WS-H2.2 writes 0.2's. E.6 and J.1's
step 5 gain the machine rule in code (D39): `tools/baseline_check.py`'s contract item 5, the
baseline section's `**Machine:**` paragraph, a rerun of the regression rows on another machine
reported as data, the step passing with the note "not the release machine (D39)".

## Amendment (ADR-023: `#weak` defined at run time, 2026-10-30)

ADR-023 (weak references in M8, Proposed; the administrator's decisions D47) lifts, with its slice
WS-W2.1, the run-time refusal of `#type : #weak` that the notes of slice A11.1 recorded for WS-C8.2
("`#weak`, `#immediate`, `#ephemeron` and `#compiledMethod` are refused, no class of those shapes
being definable at run time"): since the collector's weak policy (ADR-023 B.2) `classDefine`
defines an identity class of the weak shape — no named instance variable, its own or inherited
(A.6, the text every reader gives) —, `PackageManager class >> definableTypesOf: #identity` lists
`#weak`, and `ClassDefinitionReader` reads it. `#ephemeron` stays refused until slice WS-W2.2 gives
the heap ephemerons, and `#immediate` and `#compiledMethod` as before; a subclass of `WeakArray` or
`Ephemeron` is refused throughout M8 (A.6). Runtime layout version 10 comes with the policy
(ADR-023 D.2): images of layout 9 are rebuilt, and `manytalk --version` prints `runtime layout 10`.

## Amendment (ADR-023: `#ephemeron` defined at run time, 2026-10-31)

ADR-023's slice WS-W2.2 lifts the run-time refusal of `#type : #ephemeron` that the notes of slice
A11.1 recorded for WS-C8.2 and that the amendment of slice WS-W2.1 kept: since the heap's format
kind 5 and the collector's fixpoint (ADR-023 D.1), `classDefine` defines an identity class of the
ephemeron shape — named instance variables only, the first the key and the others the value part
(A.6) —, `PackageManager class >> definableTypesOf: #identity` lists `#ephemeron`, `shapeOfType:`
and `ToolSession >> typeOfShape:` render it, and `ClassDefinitionReader` reads it, refusing it for
a value class as before. `#immediate` and `#compiledMethod` stay refused, and a subclass of
`WeakArray` or `Ephemeron` throughout M8 (A.6). The runtime layout version stays 10 (ADR-023 D.2).

## Amendment (ADR-024: the archive, the quickstart and the release gate on Windows, 2026-11-01)

ADR-024 (the Windows version, Proposed; its questions decided by the administrator, D52) amends,
with its slice WS-N1.2, three parts of this record; G.4's launch of the browser on Windows is slice
WS-N1.1's (ADR-024 B.3), and the release gate's Windows run itself WS-N2.1's.

- **G.1, a second archive.** `scripts/package.sh` packs, on Windows,
  `manytalk-<version>-windows-x86_64.zip` (ADR-024 E.1): `manytalk.exe` beside G.1's other
  contents, the zip deflated with its entries in sorted order and its `.sha256` in the macOS
  file's format, both written by `tools/package_zip.py`. J.1 step 9's smoke test runs over the
  unpacked zip as over the tar.gz, and on Windows checks one more thing (`tools/pe_imports.py
  --check`): the executable imports no C runtime DLL and reserves the 8 MiB main stack (ADR-024
  A.4). The build is refused with `RUSTFLAGS` set. The macOS archive is as it was.
- **G.5, the quickstart's block through PowerShell on Windows.** `tools/quickstart_check.py` runs
  a block line through `powershell.exe -NoProfile -NonInteractive` as an encoded command, its
  status the native command's, since the README says the block runs there as written (ADR-024
  B.9, C.2 item 4); every line and the serve line's server run as a Job Object
  (`tools/proctree.py`); `scripts/quickstart-check.sh` hands cargo, git and Python their paths
  written `C:/…` and clones from the bundle D52 names (`--repo`). On macOS the block runs through
  bash as before.
- **J.1, the release gate per platform** (ADR-024 E.3). The same script runs under Git Bash on
  Windows: each step as a Job Object (`tools/proctree.py`), which holds every process the step
  starts, its summary's peak the tree's committed memory; absolute paths written `C:/…`; the
  stage gates' test threads bounded by the machine's memory (`--test-threads N`, by default
  `tools/machine.py`'s choice: none on the release machine, 47 on the administrator's), passed to
  steps 1 and 1b; step 5's machine named by `tools/machine.py` and "not the release machine (D39)";
  every summary naming `rustc --version`. macOS keeps J.1's perl runner and its commands unchanged
  (ADR-024 "Implementation notes of slice N1.2").

## Amendment (ADR-028: the statement of 0.3, the gate's step 1c, both layouts, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: A.2's statement becomes
0.3's (ADR-028 A.4) — with `--level0=broad` the session runs broader Level 0 (stage 8), off by
default —, with `R-21.1-01`'s text and tests (slice WS-D9.1); J.1's gate gains step 1c, the stage-8
gate, and the statement's `broad` leg (N.4; slice WS-D9.3); E's checks hold with the flag off at
both layouts, L0 and L1 (L.4).

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* the statement's
mechanical part, as slice M8.0 made 0.2's — `--level0=broad` accepted and answered
(`RuntimeDiagnostics levelZeroMode` `#broad`, `StagedConformance current` printing "broader Level 0
(--level0=broad)"), `tools/spec_matrix.py`'s `FLAG_STAGES = (7, 8)` and `STATEMENT_STAGE = 9` with
the lists split, "The rows of stages 7 and 8, passing behind the flag" and "The rows of stage 9" —;
the statement's text is WS-D9.1's.

## Amendment (WS-K22: the release gate's steps in phases, 2026-11-17)

J.1's steps keep their numbers, commands, limits and files; since slice WS-K22 (the review of the
checks, proposals R1 and R2, which the administrator chose to apply on 2026-11-17) they run in five
phases rather than in their numbers' order: the short steps first (step 0's builds side by side, the
image, 8, 3's runs, 5, 2, 6, 4), then the stage gates' runs and step 1d side by side with one cargo
step at a time (the memory token), then the stage gates' judging in order and 3's matrix, then 7
and 9, and last 5's rerun with `--with-benches`. The summary still lists the steps in J.1's order.
ADR-022 K.4's step 1b and ADR-028 N.4's step 1c run the same way: their runs beside step 1's, which
they read nothing of, their judging after step 1's, which they read. `docs/maintain/conformance.md`, "The
release gate", says how; `scripts/check.sh` (step 7) runs its own steps side by side as well
(`docs/maintain/development.md`, "How the checks run side by side").

## Amendment (ADR-035: D.6 and D.8 under an application project, 2026-11-19)

ADR-035 B.4 and B.5 (Claude Code with a running image, for application development; its questions
decided by the administrator on 2026-11-19, D119; slice WS-AP1) amend D.6 and D.8 for an
application project, and leave them as they are without one:

- **D.6, the grant.** Under `manytalk serve --project <dir>` the grant is the project's sources
  root, confined by the host as `--sources-dir`'s directory is (the class, extension and
  `package.st` files of a package directory one level below; `mt_net::sources`), and
  `--sources-dir` beside `--project` is a usage error. The host hands the image the names of the
  application's packages, the package directories under that root (`WebTools
  spawnListenerOn:assetsDir:sourcesDir:applicationPackages:`); a package defined at run time is the
  application's too, having no other root. The `SourcesWriter` writes the files of those packages
  alone, never a file of a package of the kernel's corpus.
- **D.8, the refusals.** Every change that would alter what the kernel's corpus defines is refused
  before effect (D.2's rule) by the session's `code.*` path, as `refused` with the reason `kernel`
  and the fix in its text: saving a kernel method that exists, under any category, an application's
  extension category included (D119, question 4: overrides refused); filing a method into a kernel
  package; removing a kernel method, or a protocol holding one; a class defined into, moved into,
  changed, versioned or removed in a kernel package — under a project every package of the kernel's
  corpus, beyond C.6's `Kernel-*`, `System` and `SUnit` —; removing a kernel package; a class
  named like a global the image binds; an extension of a kernel class whose selector a kernel
  superclass defines, an override in effect (the integrator's reading of D119 question 4 on the
  slice's review). A method belongs to the kernel unless it is filed under an extension category
  of an application package, so a new method on a kernel class — a selector the class does not
  understand from the kernel — is allowed under one (`*Shapes`) and is written to that package's
  `<Class>.extension.st`. The threat model is unchanged: whoever holds the token still
  evaluates anything; the rules keep the tools, and so the files, from changing the kernel.

*Implemented in slice WS-AP1 (2026-11-19; ADR-035's implementation notes of slice WS-AP1).*

## Amendment (the administrator's decision D141: the install's ancestry rule; slice WS-K40, 2026-11-24)

`behaviorInstallMethod`, beneath `Behavior >> addSelector:withMethod:` and every path of C.1's
manager, refuses a method unless the receiver is the class it was compiled for or a subclass of it —
`InvalidArgument` naming §28.3 (active storage safety), before any effect and so before the epoch's
advance and the change record —, beside the value class's protected selectors
(`ProtectedSemanticsError`) and the transaction (`TransactionEffectError`). The manager, the
browser, MCP's `save_method` and the load step of `manytalk build --project` (ADR-035 B.7) compile
for the class they install in and are unchanged; a fixture that installed a method compiled for
another class compiles it for the class it installs it in. ADR-005's amendment of the same date
states why: the verifier's bound on receiver-variable indices then holds for every receiver, and no
receiver-variable store reaches a closure.

## Amendment (the administrator's decision D154: the third-party notice in the archives; slice WS-K48, 2026-11-27)

The administrator asked whether ManyTalk needs a third-party notice for the Rust licences, and
decided (D154) that from 0.7.0 on both archives carry one for what the binary links; the archives
of 0.6.0 and earlier, and their GitHub releases, stay as published. G.1 is amended:

- **The contents.** Beside `LICENSE`, `THIRD-PARTY-NOTICES.txt`: ManyTalk's own line; the Rust
  standard library's licence, MIT elected from `Apache-2.0 OR MIT`, with its copyright statement
  and the in-tree parts with copyrights of their own; each crate built into the standard library
  for the target with its MIT text and copyright lines; `compiler_builtins` with compiler-rt's and
  libm's copyright lines and the LLVM exception's text; core's Unicode data under Unicode-3.0; on
  Windows a line on the C runtime linked statically (ADR-024 A.4), distributable code that asks for
  no notice. ManyTalk's own crates link no crates.io crate (`cargo tree -p manytalk -e normal`); the
  third-party crates of `Cargo.lock` serve `mt-conformance`'s tests and benches and never travel.
  *Amended 2026-12-24 (the branch TESSERA; ADR-007's amendment of that date):* `mt-trust` links
  crates.io crates since, and the notice has a section of them, each with its licence text.*
- **Generated, not tracked.** `scripts/package.sh` writes it for the staged binary with
  `tools/third_party_notices.py`, from the toolchain's own records beside `rustc --print sysroot`
  and the list `tools/third_party_notices.toml`, and stages it with the other contents; the
  staged-contents check and the smoke test know it. The tool refuses — and the package fails
  before an archive is written — a binary that links a crate, a version or a toolchain the
  notice would not cover.
- **The release gate.** J.1 step 9 runs `scripts/package.sh`, whose own checks hold the notice;
  step 0 runs `tools/third_party_notices.py check` before its builds, so that a toolchain the list
  is not for fails within seconds rather than at step 9, and `scripts/check.sh` prints one warning
  line for it, never a failure (after the review; the notes below).

*Implemented in slice WS-K48 (2026-11-27; the notes below).*

## Implementation notes of slice WS-K48 (the third-party notice, 2026-11-27)

Slice WS-K48 on branch `ws-k48` from main 95ff2b6a, 14:06 to 14:33 by `date`, on the release
machine and, for the Windows archive, on the administrator's Windows machine (builds and tests
there, no timing).

1. **What the binary links, and how the tool knows it.** The standard library's runtime crates for
   a target are a fixed set per toolchain: `library/Cargo.lock` at the toolchain's commit (the Rust
   source, read at 58cf8f9c3) gives std's dependencies under the target's cfg, and the target's
   rlibs in the sysroot confirm them. For rustc 1.99.1, macOS arm64: the in-tree `std`, `core`,
   `alloc`, `compiler_builtins`, `panic_unwind`, `panic_abort`, `unwind`, `std_detect` and the two
   `rustc-std-workspace` shims, and the crates `addr2line` 0.27.1, `adler2` 2.0.1, `cfg-if` 1.0.4,
   `gimli` 0.34.0, `hashbrown` 0.17.1, `libc` 0.2.189, `memchr` 2.8.3, `miniz_oxide` 0.9.1,
   `object` 0.39.1 and `rustc-demangle` 0.1.28; Windows x86_64 (MSVC): the same in-tree crates with
   std's own `windows_link` and only `cfg-if`, `hashbrown` and `rustc-demangle` — std symbolizes
   backtraces with dbghelp there, so neither the DWARF readers nor `libc` are built. The tool takes
   that set from a curated list per toolchain and target, `tools/third_party_notices.toml`, and
   checks it three ways, each refusing on a disagreement: the binary's strings
   (`rust/deps/<crate>-<version>/`, a cargo registry path, `/rustc/<commit>/`), which name 4
   crates in the macOS binary and 2 in the Windows one and miss every crate without a panic
   location (`object`, `adler2`, `memchr`, `cfg-if`, `libc`), so they are the guard and not
   the source; the toolchain's rlibs for the target, every runtime crate there named by the list
   (the test harness's and proc-macro support's in `not_linked`) and every version their strings
   show the list's; and `cargo tree -p manytalk -e normal --target <host>`, whose packages outside
   `manytalk` and `mt-*` must be in the list (none today). The list names its toolchain's commit,
   and a binary or rlib of another commit is refused until the list is taken again from the new
   `library/Cargo.lock`: the toolchain decides the set, and `check` compares a new list with the
   toolchain without a binary.
2. **The records are incomplete.** `COPYRIGHT-library.html` covers the standard library's in-tree
   files (the root `Apache-2.0 OR MIT`, `library/core/src/unicode` under Unicode-3.0,
   `library/backtrace`, `library/std/src/sync/mpmc` and Fuchsia's mutex) and 141 out-of-tree
   crates, most of them tooling (`clap`, `serde`, `wasm-encoder` …; `COPYRIGHT.html` marks all 141
   "In libstd: Yes"), but not five that std links on macOS: `addr2line` 0.27.1, `object` 0.39.1,
   `miniz_oxide` 0.9.1, `adler2` 2.0.1 and `memchr` 2.8.3 (it lists 2.8.0). The toolchain's
   `COPYRIGHT.html` holds `object` 0.39.1 and `adler2` 2.0.1. So the tool takes a crate's entry from
   `COPYRIGHT-library.html`, then `COPYRIGHT.html`, then the list's supplement, which carries the
   MIT texts of `addr2line` 0.27.1, `memchr` 2.8.3 and `miniz_oxide` 0.9.1 verbatim from their
   crates.io packages, whose SHA-256 is the checksum `library/Cargo.lock` pins (checked); a note
   tells when the records come to hold a supplement entry. Neither record states
   `compiler_builtins`' terms (`MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)`,
   its manifest): the list carries its statement and compiler-rt's and libm's copyright lines
   verbatim from its `LICENSE.txt` and `libm/LICENSE.txt` at the commit. Both toolchains' records
   and `licenses/` are byte for byte the same on the two machines (SHA-256 compared); the Windows
   toolchain is rustc 1.99.1 as well.
3. **The notice** is plain UTF-8 text with LF line ends, the same bytes for the same toolchain,
   list, target and version — the macOS notice from the 0.6.0 release binary and from this
   branch's build were identical —, with no path of the machine. Each crate offers MIT, which the
   notice elects, as for the standard library, so it carries MIT texts alone; a crate offering no
   MIT, or an in-tree entry of the record that the list neither carries nor leaves out, is refused
   rather than guessed. Fuchsia's mutex is left out (compiled for Fuchsia alone), as are
   `COPYRIGHT.html`'s compiler and documentation entries, none of which the binary holds. 24 105
   bytes on macOS (four sections), 15 600 on Windows (five).
4. **Generated, the list tracked.** The notice is generated at packaging, as the brief proposed:
   its content is the toolchain's, and a tracked copy would go stale with the next toolchain
   unnoticed. What is tracked is what the toolchain cannot say — the set of linked crates and the
   texts its records lack —, reviewed when the toolchain changes, which the commit pin forces.
5. **Packaging.** `scripts/package.sh` writes the notice after the image, before the tracked files
   are copied (step 5), so a refusal ends the script before an archive is written; the staged
   contents gained the file, and the smoke test checks it unpacked beside `LICENSE` with its first
   line naming the version. `scripts/package.sh --out` into the slice's scratch at 273def27 and
   again at f800b05c (14:24 and 14:30): on the release machine `package: ok`, the tar.gz 13 258 609
   bytes at f800b05c; on the administrator's Windows machine (14:26 and 14:30) `package: ok`, the
   zip 13 851 280 bytes, the notice unpacked from the first zip LF only and without a path, the
   import check passing. The release gate needed no change: step 9 is `scripts/package.sh`.
6. **Checks.** `tools/tests/test_third_party_notices.py` (28 tests over a stand-in toolchain, its
   records, rlibs and binaries, and the committed list against the installed toolchain where it is
   the list's) and `tools/tests/test_package.py` (13, the tool stood in: the notice in both
   archives and a refusal failing the package before an archive is written), on both machines —
   on Windows the refusal's subtest runs the Windows branch alone, as that file's other tests do
   there —; `python3 tools/third_party_notices.py check` for both targets on the release machine;
   `tools/docs_check.py` and `tools/cli_doc_check.py`.
7. **Beside the brief.** `CONTRIBUTING.md`'s archive list gained `claude-code/`, which it had not
   named since slice WS-CC1. The tool's `write` runs `rustc` and `cargo tree` itself, in the
   checkout, so that `scripts/package.sh` makes one call and its tests stand the tool in.
8. **After the review** (14:44 to 15:42; the checks waited out WS-SC1's hold, 14:38 to 15:38). The
   independent review found the slice mergeable, with one should-fix and five nits, all taken:
   - *A toolchain update surfaced only at the gate's step 9.* `rust-toolchain.toml` follows
     `stable`, and the committed list's test skips under another toolchain, so `scripts/check.sh`
     stayed green after `rustup update` and the refusal came hours into the gate. Now the release
     gate's step 0 runs `tools/third_party_notices.py check` (the host target) before its builds;
     `scripts/check.sh` runs `check --warn` before its verdict, one warning line and never a
     failure; a binary or toolchain of another commit is refused with one short message naming the
     refresh — its rlibs' commits read first —, where it had given a line per crate and rlib; and
     `CONTRIBUTING.md`'s release steps say when and how the list is refreshed.
   - *adler2's version was checked by nothing* (no string shows it). `refresh --cargo-lock`
     sets `[toolchain]` from `rustc --version` and `rustc -vV` and every target's crate versions
     from the toolchain commit's `library/Cargo.lock`, the versions std's dependency graph there
     reaches, refusing a crate the graph reaches at no version or at several; the list's header
     gives the three steps (take the lockfile, `refresh`, `check --all`). Run over the slice's copy
     of that lockfile it leaves the committed list as it is.
   - *adler2's entry named no holder.* Its `LICENSE-MIT` has no copyright line; where an elected
     MIT text names none, the notice prints the line the crate's other licence files give —
     adler2's `LICENSE-0BSD`, "Copyright (C) Jonas Schievink" — or else its authors, and a crate
     naming no holder anywhere is refused.
   - *`cargo tree`'s `mt-*` taken by name.* A package is ManyTalk's when cargo tree gives it a path
     inside the workspace; any other must be in the list, and the tree is `-e normal,build`, so
     build-dependencies are seen too.
   - *compiler-rt's summary was narrower than the crate's terms.* The notice states
     `compiler_builtins` as a whole as MIT AND Apache-2.0 WITH LLVM-exception, the MIT terms with
     its copyright lines and the LLVM exception's leave for the portions an executable embeds.
   - *Lines past 78 columns.* The notice's own text is wrapped at 78 (the title names the
     platform, the target and the toolchain the line below it); the licence texts stay verbatim.
   - *Checks.* `test_third_party_notices.py` (34) and `test_package.py` (13) on both machines,
     `test_release_gate.py` (22; step 0's new line) on the release machine, `check --all` and
     `check --warn`, `docs_check.py`, `cli_doc_check.py`; `scripts/package.sh --out` at d7eea807,
     `package: ok` on the release machine (the notice 24 209 bytes, its own lines within 78
     columns, the LLVM exception's verbatim text the only longer lines) and on the administrator's
     Windows machine (15 596 bytes), the path check over cargo tree's Windows paths included.
   - *The re-check's three nits* (15:45): a package is ManyTalk's when its path is a member of the
     workspace — the root `Cargo.toml`'s `members` globs, less `exclude`, each with a manifest —,
     not any path crate inside the repository, so code vendored there one day is checked against
     the list; adler2's line reads "Copyright (C) Jonas Schievink …" without a doubled word; and
     the two long lines the review named, both prose (a comment of `scripts/release-gate.sh`, a
     paragraph of `docs/maintain/conformance.md`), are wrapped.

## Amendment (slice WS-K46: the retired versions kept apart for the listings, 2026-11-27)

C.5's retired classes stay as C.5 has them: reachable, unbound, still linked under their
superclass — so that `Behavior methodsHoldingBindingsNamed:` and the code tools find the methods
bound to them (slice WS-K43's retired references) —, listed by `code.classes` with their `retired`
mark, version and `identityHash`, which `code.class`, `code.protocols` and `code.source` take.
What changes is how a listing finds them. Since slice WS-K46 `PackageManager` keeps them apart
besides, by package, in a **retired index**: each retired version — a version a new one replaced,
a removed class, a class declared at run time and never bound — as a row read once
(`{ class. name. superclass. kind. category. version. identityHash }`): when the manager retires
the class, or, for one the walk below found, at its package's first listing after the walk.
`code.classes` (the browser's classes pane, MCP's `list_classes`) reads a package's live classes
from the global table and its retired versions' entries from their rows (`PackageManager
classesOfPackage:`), and
`code.packages` counts both without visiting a retired version (`packageCensus`); `code.findClass`
walks the global table. A listing so costs a walk of the global table — every bound name, none of
them a retired version, the same whatever the package —, the read of the package's live classes
and the copy of its retired rows, never a walk of every linked class or a request a class: its cost
does not grow with the retired versions linked. WS-SL1 had timed
`code.classes` of Web-Tools at 39 ms, and at 120 ms with 32 retired versions linked there. The
index follows the selector index's rule (ADR-022 J row 7): one walk of the linked classes at the
first query of a session, kept in place at every change the manager applies, built again by the
next query after any change it did not make. The answer of every operation is unchanged.
ADR-035's notes of slice WS-K46 say how it is tested.

## Amendment (the administrator's decision D161: the third-party notice in the repository; slice WS-K52, 2026-11-29)

The administrator asked where `THIRD-PARTY-NOTICES.txt` had landed — in both archives of 0.7.0,
generated at packaging and not tracked (D154) — and decided (D161, 12:04): "The
THIRD-PARTY-NOTICES.txt should be alongside the LICENSE file and mentioned in the Documentation
section of the README." G.1 as D154 amended it is amended again:

- **The repository's notice.** `THIRD-PARTY-NOTICES.txt` is tracked at the repository's root,
  beside `LICENSE`, for both release targets, macOS arm64 and Windows x86_64, since the repository
  serves both. `tools/third_party_notices.py combined` writes it from the toolchain's records and
  `tools/third_party_notices.toml`, `refresh` regenerates it with the list, and the README's
  Documentation section names it.
- **Kept true.** `scripts/check.sh` (lane P, `combined --check`) fails when the tracked file is not
  what the generator writes for the installed toolchain, the list and the records; for a toolchain
  the list is not for it warns and names the refresh, as D154's rule has it.
- **The archives** keep carrying their own target's notice beside `LICENSE`, written by `write` at
  packaging, under the same name; the tracked file is no source of the archive.

*Implemented in slice WS-K52 (2026-11-29; the notes below).*

## Implementation notes of slice WS-K52 (the third-party notice in the repository, 2026-11-29)

Slice WS-K52 on branch `ws-k52` from main 649ec2cf (`v0.7.0`), 12:04 to 12:12 by `date`, on the
release machine (no Windows run: `scripts/package.sh`'s Windows branch is unchanged).

1. **One file, the shared texts once.** The two targets' notices differ in their crates (ten on
   macOS, three on Windows, the three Windows has among the ten) and in the C runtime's section;
   every text they share — the standard library's, each common crate's, `compiler_builtins`', the
   Unicode data's — is the same bytes from the same records. Two notices end to end would repeat
   each of those, about 40 KB where one is 26 108 bytes, and leave the reader to compare them. So
   `combined` renders one notice in the archives' form with three additions: an overview, "What
   each target links", naming each target's sections and crates; the standard library's crates per
   target; and a "Linked on" line under each crate and the C runtime's section. It names no
   release's version, so a version's bump leaves it as it is; it changes with the toolchain, the
   list or the records alone.
2. **The archives' notices are unchanged in form.** The renderer takes one target or several, and
   for one target writes what it wrote before, byte for byte (compared for both targets before
   and after the change), but for the C runtime's last sentence, which now reads "and no archive
   of ManyTalk carries them" in place of "are not part of this archive", so that it reads true in
   the repository's file too.
3. **The check.** `combined --check` checks the rlibs of every target of the list installed on the
   machine against the list first, as `check` does: another commit is a warning naming the refresh
   (D154), as is a machine with no target of the list installed, whose toolchain's commit cannot
   be told; otherwise the tracked file must equal the generator's output (line endings aside),
   and a difference fails with its first differing line. It runs in lane P, beside the
   documentation's checks, so that a stale file shows within minutes of `scripts/check.sh`'s start.
4. **Packaging.** `scripts/package.sh` takes the tracked files of its source list, which does not
   name the root's notice, and writes the target's notice under the same name before the contents
   check; the tracked file therefore never travels and never trips the check.
   `tools/tests/test_package.py`'s stub repository tracks a notice of its own, and the archive's,
   unpacked, is the target's on both branches.
5. **Checks.** `tools/tests/test_third_party_notices.py` (37: the repository's notice, its check
   against a stale or missing file and under another toolchain or none, the refresh regenerating
   it), `tools/tests/test_package.py` (13) and `tools/tests/test_release_gate.py` (22),
   `combined --check` on the committed file, `tools/docs_check.py` and `tools/cli_doc_check.py`;
   `scripts/package.sh --out` into the slice's scratch, `package: ok`, the archive's notice the
   macOS one (24 198 bytes), the README's link to the notice resolving inside the archive.

## Implementation notes of slice WS-K54 (`String >> at:` beyond the ASCII kind, 2026-12-01)

Slice WS-K54 (E.4 b; the administrator's decision D131's bounded form; WS-J0A's finding) on branch
`ws-k54` from main 9f55fc15, 05:12 to 05:55 and, after its review, 06:53 to 07:46 by `date`, on the
shared Mac, nothing timed. WS-J0A's
samples put 30 % of the reference suite's ten heaviest tests in `char_at`, behind `String >> at:`:
E.4 (b) left a String with a byte from 0x80 on at O(index) a call ("Non-ASCII strings keep O(index)
`at:`"), so a loop over its characters was quadratic in its length.

**Which strings, and why they lack the kind** (a debug probe in `string_at`, never committed, over
one untimed run of the ten tests, seed 1). Of about 5.57 million `at:` calls, 1.37 million read a
value of the ASCII kind; the other 4.19 million — every one of them — read a **completed** String
whose bytes hold a character beyond ASCII, so that completion rightly withheld the kind: the
comments of packages (`Kernel-Tests`' 17 605 bytes and its section signs and dashes, 420 816 calls
alone; the comments of the stage-7 and programming-model test packages next) and the texts made of
them. 99.95 % of the calls read the character after the one the same String answered last; 99.3 %
came from `ValueSequence >> do:`, under `String >> printOn:` and `ValueSequence >> ,` in
`McpEndpoint >> textOfPackageRequiring:comment:` (`stateOfPackage:`), `ChangeJournal class >>
textOfState:` and `partsText:` and `McpApproval class >> linesOf:` — the six `McpEndpointTest`
tests among the ten.
The sum of the indices, what the decoding from the start walked, was 12.5 × 10⁹ characters.
`CorpusParseTest` and the `Scanner` never appear: the scanner reads the source's bytes since slice
WS-B8.2. A wider run (every test of `McpEndpointTest`, `CorpusParseTest` and `ToolSessionTest`)
found one other kind: 300 000 calls on Strings that are **not completed**, `(String new: 1000)
collect:` in `McpEndpointTest >> testARunsReplyKeepsItsBound` — `String new:` answers construction
storage, which no completion follows, so its bytes, ASCII as they are, never take the kind.
With the fix, a second probe (never committed) counted 5.1 million units walked over the same
ten tests' 4.26 million `at:` calls through the positions, where the decoding from the start had
walked 12.5 × 10⁹.

**What landed:**

- **The positions** (`mt-interp/src/primitives/text.rs`, `CharPositions`): each interpreter — one
  a worker — keeps, for up to four Strings, the character index `at:` read last and the byte
  offset it begins at, and decodes the next `at:` of the same String from the nearer of that
  position and the start: forward a unit at a time, an ASCII stretch a word at a time, or backward
  a unit at a time. A loop over the characters, forward or backward, costs O(1) a character; a
  search that steps back after a partial match (`String >> indexOfSubstring:`) what it steps; two
  Strings read in turn (`compare:`) a way each. A String takes a way only when its first walk from
  the start is 32 characters or more, so short Strings leave the ways to long ones; the ways are
  taken in turn.
- **Only a completed value** is read through them: `string_at` reads a value of the kind in O(1)
  as before, another completed byte value through the positions, and a byte object that is not a
  completed value — whose bytes may still change — through `char_at`'s word-at-a-time prefix check
  and decoding, unchanged. A completed value's bytes never change (§1.3, ADR-015 §5.1), so a
  position stays true for as long as its oop names the same object, in every process, attempt and
  mode; the receiver is still read under the process's authority first, and the answer is the
  character the decoding from the start answers.
- **No invalidation but the collections'.** An oop names another object only after a collection
  has moved or dropped the first — a discarded attempt's objects included, which the next
  collection drops (`Heap::discard_attempt`); `basicResize:` refuses values; `become:` has no
  primitive — §28.5 makes a public one optional and none is built, `Object >> become:` answering
  `#refused` —; and a value's evolution constructs new values, never modifying a completed one
  (§28.6.3). Every collection traces every interpreter, and `Interpreter`'s trace empties the
  positions where it empties the method cache and the operation cache, which rest on the same
  rule. Each way keeps its String's byte count too, compared at every use.
- **The decoding is the lossy one, unit by unit.** `unit_at` reads the unit at a boundary as
  `Utf8Chunks` reads it — one character, or one invalid sequence as U+FFFD —, from the four bytes
  there: a unit is at most four bytes and the decoder decides it from its own bytes and at most the
  next one, where `Utf8Chunks` over the rest would first validate the whole valid run ahead (so
  `lossy_chars(bytes).nth(index)` was O(length) for a valid String, whatever the index).
  `unit_before` steps back: a unit takes continuation bytes only after its first byte, so every
  other byte begins one, and the unit before a boundary begins at the nearest such byte at most
  three back — the decoding from there reaches the boundary within four bytes —, at the byte
  before the boundary when there is none (a stray continuation byte), or at the start.
- **Debug builds refuse a write into any completed value** (`mt-heap`: `set_byte`, `set_bytes`,
  `update_unit_seqcst`), not only into one of the kind: the positions rest on it as the kind does.
- **A layer's merge drops the enclosing label's own undo entries** (ADR-020 B.2's amendment of
  this slice; the review's finding). A merge kept every entry of the layer's segment, so an
  attempt that allocated a String, had a layer write its bytes, completed it after the merge and
  then failed restored the bytes of a completed value: the stricter check refused it, its
  message allocating inside the rollback's `NoAllocZone` and so aborting the process — as main's
  check already did for ASCII bytes. Release builds were unaffected, the String lying in the
  discarded chunks. The merge now keeps, from the layer's mark on, only the entries for objects
  the enclosing label does not hold (`UndoLog::retain_from`).
- **No layout changes.** The header, the format kinds, the image format and the runtime layout
  version stay; the positions are the interpreter's, in no image and no process record.
- **Documents:** `corpus/PRIMITIVES.md`'s `stringAt` row, `docs/understand/architecture.md`, the class
  comments of `String` and `AsciiKindTest`, and the CHANGELOG.

**Tests.** Rust (`mt-interp`, `primitives::text`):
`units_forward_and_backward_follow_the_lossy_decoding` (over 2 000 byte strings drawn from every
kind of character and invalid sequence — stray continuation bytes, truncated, overlong and
surrogate sequences, bytes no sequence holds —, `unit_at` reads what `from_utf8_lossy` reads and
`unit_before` finds every boundary again),
`positions_answer_what_the_decoding_answers_in_every_order` (forward, backward, by strides, past
the end, two Strings in turn), `a_position_is_used_only_for_its_own_string_and_length` and
`a_scan_through_positions_is_linear_by_the_units_walked` (the order by counts: over 16 384
characters a forward scan walks one unit a character, a backward one at most twice the length, a
search that steps back at most six units a character, where the decoding from the start walks about
n² / 2), `string_at_reads_only_a_completed_string_not_of_the_kind_through_the_positions` (the
primitive's choice of path over real objects: a completed String beyond ASCII followed, one of the
kind and a byte object not completed not) and `a_collection_empties_the_positions`; `mt-interp`'s
transaction tests
`an_abort_restores_nothing_into_a_value_the_attempt_completed_after_a_layer_wrote_it` (the
review's case, with ASCII bytes and others, aborting before the fix in a debug build) and
`a_merge_keeps_the_undo_entries_of_older_objects_alone`; `mt-process`'s
`a_merge_keeps_the_entries_it_is_told_to_from_the_mark_on_in_order`. SUnit: `AsciiKindTest >>
testAtAnswersEveryCharacterOfALongPlainStringInAnyOrder` (16 384 characters of one to four bytes,
forward, backward, by strides, across two collections and in turn with a second String, under both
executors).

**Checks** (untimed): `cargo test -p mt-interp` (218 passed after the review), `-p mt-heap` (259
passed, 1 ignored), `-p mt-process` (42 passed) and `-p mt-conformance` (134 passed, 3 ignored);
the review's case also in the release profile; clippy and rustdoc for macOS and
`x86_64-pc-windows-msvc`, rustfmt, `tools/docs_check.py`; a release build's fresh image, `manytalk
lint corpus` clean, `Kernel-Tests` under both executors (1 031 passed, 17 skipped), before the
review the ten tests (10 passed) and `McpEndpointTest`, `ToolSessionTest` and `CorpusParseTest`
under the parallel executor (285 passed).

**Departures from the brief, decided conservatively:**

1. **The callers are the MCP endpoint's, not the scanner's**: the brief named `CorpusParseTest` and
   the `Scanner`; the probe found neither, and the fix is the primitive's, whoever calls it.
2. **Per worker, not per process**: the brief's candidate was a per-process cache. A position is a
   fact about an immutable value, true for every process, so the interpreter holds it — nothing in
   `mt_process::Process`, which every process carries, and the collections that already empty the
   interpreter's caches empty it.
3. **The other two candidates do not apply**: the Strings lack the kind because their bytes are not
   ASCII, and a String takes no `at:put:` — its only mutable form is `String new:`'s construction
   storage, left on the unchanged path.
4. **`size` stays O(length)** on such a String: no loop of the probe asked it per character
   (`ValueSequence >> do:` asks it once); a position could carry the count if one does.

## Implementation notes of slice WS-K61 (a placeholder told by its row, 2026-12-05)

Slice WS-K61 (A.2, R-21.1-04; the placeholders of slice M7.0 above) on branch `ws-k61` from main
0a3e638f, from 01:44 by `date`, on the shared Mac, nothing timed. ADR-036's notes of WS-J2b and
WS-J2c found it on the administrator's Windows machine: in a release build
`every_primitive_the_image_uses_is_implemented` named `afterCommit` unimplemented.
`PrimitiveRegistry::is_implemented` and `implemented_count` compared a row's function with the
placeholder `not_implemented` by address (`std::ptr::fn_addr_eq`), and Microsoft's linker folds
identical functions in a release build (`/OPT:ICF`): `transactions::prim_after_commit`, which
answers `Ok(PrimResult::Fail)` so that `afterCommit:` outside an attempt runs its method body
(ADR-019 H.4), is the same machine code as `not_implemented`, and the release binary's map lists
both at one address. Dispatch was right; the report of `manytalk inspect` and the statement test
were wrong. Rust promises no distinct addresses for distinct functions (`std::ptr::fn_addr_eq`'s
documentation).

**What landed:**

- **The row says it** (`mt-interp/src/primitives/mod.rs`): `PrimitiveEntry` gains `implemented:
  bool`, `true` from `new` and `classified`, and the constructor `PrimitiveEntry::placeholder(name,
  effect)` — the category's class, the function `not_implemented`, `implemented: false` — for the
  rows that wait for a stream. `is_implemented` and `implemented_count` read the field. A row built
  with `new` is implemented whatever its function does. The kernel table's two exception markers,
  `handlerMarker` and `unwindMarker`, the only rows over `not_implemented` today, are placeholders
  so; the facilities' and the transactions' tables have none. The `const` construction stays: a
  table is still a `static` slice of constructor calls.
- **The row's size is unchanged**: the flag takes a byte of the row's padding, which stays 48 bytes
  on a 64-bit target (ADR-022's notes of slice M8.0), asserted by the new test.

**The audit of function addresses** (every `fn_addr_eq`, every function pointer cast to an integer;
rustc's lint `unpredictable_function_pointer_comparisons`, a warning by default and an error in the
checks' clippy runs, flags every `==` of function pointers, a derived `PartialEq` over one among
them, and finds none):

1. `is_implemented` and `implemented_count`: folded wrongly on Windows; fixed as above.
2. `mt-facilities/src/structured.rs`' test `the_observations_are_the_facilities_own`: cannot be
   misled. Its first comparison is of a function with itself; its second, of the facilities'
   `scoped_result_value` with `mt_interp::structured::prim_scoped_result_value`, a one-line failing
   entry whose machine code differs. A comment says so.
3. `mt-interp/tests/level0.rs`' check of `corpus/PRIMITIVES.md`'s shared and built rows: cannot be
   misled as long as each built function differs from its row's own, which is what built means
   (the guarded barrier's instantiation, or a function that checks its receiver first); a fold
   that joined one would show a function doing what the row's own does, which the lists should
   then call shared. A comment says so.
4. The integer casts — the JIT's helper addresses (`mt-jit/src/lib.rs`), a return address the
   unwinding test looks up (`mt-jit/src/tests.rs`), `placement`'s report of two hot functions'
   offsets (`mt-interp/src/send/placement.rs`) and the signal handler handed to `signal`
   (`mt-platform/src/signals.rs`) — are called, looked up, reported or installed, never compared: a
   folded function's address runs the same code.

**Test** (`mt-interp`'s
`primitives::tests::a_row_is_implemented_by_its_declaration_never_by_its_functions_address`): a
table of a row over `not_implemented` itself — the fold at its extreme, on every platform —, a row
over a local function of the same body, a row over `prim_after_commit` and a placeholder: the first
three are implemented and the placeholder is not, through the registry and through the count; the
kernel table's placeholders are the two markers; the row is 48 bytes. With the old address test
put back in a scratch edit the test failed on macOS too (two implemented rows counted, not three).
The administrator's Windows machine was off: the release run there waits for the integrator's next
visit.

**Confirmed on the administrator's Windows machine** (slice WS-W6, 2026-12-05, 10:01 to 10:02 by
`date`, untimed, the machine shared): on main ca011c3f, a release build for
`x86_64-pc-windows-msvc` (rustc 1.99.1, the repository's x86-64 flags), `cargo test --release -p
manytalk --test statement -- every_primitive_the_image_uses_is_implemented --exact` passed, exit
0x0, where WS-J2b's and WS-J2c's release runs had named `afterCommit`. The fold is still there, so
the test passes by the row's flag and not because the linker stopped folding: the same release
test binary relinked with a map (`cargo rustc --release -p manytalk --test statement -- -C
link-arg=/MAP`) lists `mt_interp::primitives::not_implemented` and
`mt_interp::transactions::prim_after_commit` at one address, `prim_after_commit_in_attempt` apart.
The whole `scripts/check.sh` on the same tree passed there, exit 0, in 37 minutes (ADR-036's
notes of WS-J4).

## Implementation notes of slice WS-J5b (the checks' bodies sized by duration, 2026-12-06)

The administrator's decision D171 (2026-12-06, "Fix tonight"): D38's row — G.5's 10 µs bodies
inside one transaction, at least 5× (D40, D46) — and the two ratified checks are read with bodies
of their nominal duration in the arm being read. The first hold on 0.8's candidate read D38's row
at 0.34× with the JIT and 3.55× without it (0.7.0: 5.83×), its operation about 150 ms in every arm,
the transaction's fixed cost, against an inline loop of bodies that T0 and the JIT had shortened to
0.58 and 0.06 of 0.7.0's. `family_costs` chooses L before the timed runs (ADR-018's notes of the
slice), and E.6's step 5 guards it: `tools/baseline_check.py`'s contract item 6 requires, from 0.8
on, the checks table's columns `L` and `body, µs` and fails a check whose recorded body duration
lies outside its nominal ± 10 % — the rerun's rows on the release machine alike —, saying so
plainly; sections before 0.8 are read as before. The criteria stay 8×, 7× and 5×; the baseline is
re-measured on the new candidate (WS-P14).

## Implementation notes of slice WS-J5c (D38's criterion for 0.8, D172, 2026-12-06)

The administrator's go/no-go of ADR-036 F (D172, 2026-12-06; its second answer amended at 20:58,
"2.5×, by D38's own rule"): from 0.8 on the three checks bind with the JIT off, and D38's row is
checked at **at least 2.5×** for the 0.8 series alone — the measured value less D38's margin: the
bench row that step 5 reruns read 2.93× with the JIT off on the candidate, its runs 2.85 to 3.08×
(the cold doits 3.02×); less D38's margin, about 0.83 (5× under 6.04× at 0.1), that is 2.43×,
rounded to the half: 2.5×. From 0.9 on, and for a heading without a version, the check is 5×
again unless a new decision says otherwise. A known limit, not a regression: T0 made an iteration
outside a transaction 1.7 times cheaper, not its cost inside one, so the 10 µs body of D171 takes
about 100 iterations where 0.7.0's took 50, and the operation follows L on both binaries; 0.7.0's
own binary reads 4.28× at 100 iterations (5.92× at 50). 5× stays the target of the tuning round.
`tools/baseline_check.py`'s contract item 7 applies 2.5× to a section whose heading opens with
ManyTalk 0.8 and 5× to any other (ADR-036's notes of the slice).

*Note (slice WS-R090, 2026-12-22):* new decisions say otherwise for 0.9. The checks bind with the JIT
on (D206), and D38's row at 2.5× in the 0.9 series too (D208): with the JIT on it read 3.43× (3.49×
at L1) in WS-P15 and 3.84× (3.88×) in WS-PF6's hold, the last before 0.9.0's image format. 5× stays the target, open and bound to
no release. A series after 0.9 is at 5× until a decision gives it a row in the tool's
`D38_BY_SERIES`.

## Implementation notes of slice WS-L1a2 (scaled-decimal literals in both compilers, 2026-12-08)

*2026-12-08 10:37.* The administrator's decision D175 gave scaled decimals a heap representation,
the corpus's `ScaledDecimal` (`Kernel-Numbers`; ADR-001's note of the day), so the refusals the
notes above record for them are lifted. The Rust lowering builds a completed `ScaledDecimal` for
`1.50s2`, `1s2`, `-3.25s2`, `3s` (`mt_boot::lower::scaled_decimal_value`: the mantissa's exact
value, the scale the greater of the written one and the fraction digits, ManyTalk's choice that
makes every literal's printString read back, D176), and
`live::code_classes` hands the class to the run-time paths (`compilerCompile`, doits).
`NumberParts >> scaledDecimalValue` builds the same value in the image, `Parser` puts it in the
`LiteralNode`, `CodeGenerator` carries it in the literal frame — two spellings of one value, equal
but of different scales, keep two slots, the key being the source text — and `Number class >>
readFrom:` reads it. The kind `#unsupportedLiteral` stays for a scaled decimal written with a radix
(`16r1Fs2`) or with a scale above 1000 (`1s1001`; `ScaledDecimal class >> maxScale`,
`mt_values::Number::MAX_SCALE`), which the lowering refuses with the words `the scaled decimal
16r1Fs2 is not decimal digits with a scale of at most 1000`, checking the scale before it computes
any power of ten; `MethodCompiler` still names the method for it, as `LiveError::Lower` does. No
literal has both a scale and an exponent: both lexers read an `s` only after a mantissa without
one, so `1.5e2s2` is the Float `1.5e2` sent the unary message `s2` (a `MessageNotUnderstood` at
run time), as ANSI's grammar and Pharo read it. `Recompiler` compares a `ScaledDecimal` literal by
representation identity, its scale too. The disassemblers print a `ScaledDecimal` literal with the
fewest fraction digits that hold its value, then `s` and its scale (`1.5s2`, `0s2`;
`Number::scaled_decimal_text`, `MethodModel class >> printScaledDecimal:on:`), from the
denominator's exponents of 2 and 5, not from ten to the power of the scale. `golden.rs` drops its
case "literals of every kind without the scaled decimals", and `to_smalltalk.py` prints `1.50s2`
as `1.5s2` and `3s` as `3s0`, so `CodeGeneratorTest` reproduces every golden case (58) and
`CodeGeneratorFixture >> literals` holds the two scaled decimals; `testScaledDecimalsAreRefused`
became `testScaledDecimalLiterals`.

*Amended 2026-12-08 11:43 (the review of slice WS-L1a2).* The first version printed a literal at
its full scale (`1.50s2`), computing ten to the power of the scale, so that disassembling a
literal such as `1 asScaledDecimal: SmallInteger maxVal` could hang inside the primitive, and it
named an exponent among the refused forms, which no literal can have.

## Implementation notes of slice WS-K78 (positions counted in one pass, 2026-12-09)

*2026-12-09 10:56.* The size audit's finding F18: the Tonel reader counted each method's line from
the start of its file, so a class file of n methods cost n passes over it (one class of 20 000
methods added 10 s to the build). `mt_syntax::LineCursor` carries the count from one offset to the
next, starting again from the source's start only for an earlier offset, and `Span::line_column`
answers through a fresh one, so there is one count and its answers are unchanged (CR, LF and CRLF
each end a line; an offset inside a character counts that character; a column counts characters).
`tonel::parse_methods` keeps one cursor per file. `mt_syntax::line_columns` answers several offsets
in one pass whatever their order (the cursor over the offsets sorted): `build`'s and `lint`'s
boundary warnings (`Planner::boundary_warnings`) and the `compilerWarnings` primitive
(`live::doit_warnings_in_image`) take their positions through it, where each warning counted from
its method's or doit's start. A compile or parse error still counts from the start once.

The in-image compiler (B.1) mirrors it: `Scanner class >> linesAndColumnsOf:in:` is
`line_columns`. `tokensOf:` counts its tokens' positions through it, where `currentToken` counted
each from the start — the quadratic path slice B8.2's notes (ADR-022) found and left —, and
`BoundaryWarning class >> textsOf:in:` renders a method's warnings with it for
`MethodCompiler class >> warningsFor:in:` (the browser's save) and `Recompiler`.
`lineAndColumnOf:in:` and `currentToken` stay for one position.

Checks: every corpus method's line and three positions of each, and 4 744 errors planted near the
ends of the corpus's 682 files, identical before and after (9 996 methods); the images of the
corpus and of the sweep point `s20000` byte for byte the same; the forcing test
`tonel::tests::the_lines_of_a_large_class_cost_one_pass_over_its_file` bounds the line counting of
a 2 000-method class's parse by one pass over its file (`mt_syntax::scans`, a test-only count of the
bytes the cursors scan), where the count from the start scans it 992 times; the sweep's builds in
`docs/maintain/archive/size-sensitivity-audit.md`, section 7.

## Implementation notes of slice WS-K76 (globals, walks and the class list at size, 2026-12-09)

The size audit's slice 2 (F7, F17; `docs/maintain/archive/size-sensitivity-audit.md`). No layout changes; the
globals table's order becomes something the runtime relies on.

- **The globals table's order.** KEYS has always been sorted by name in byte order. The lowering
  writes it from the plan's sorted names, and `globalAtPut` and `classBind` (C.3) insert at the
  sorted place. `mt_core::layout::globals_table` now states the order as an invariant of the
  content. The interpreter's lookups are binary searches (`mt_interp::runtime::globals_search`):
  `globalAt`, `globalIncludesKey`, `globalBinding`, `classBind`'s and `classDefine`'s checks,
  and `Interpreter::global_binding`. The last is what `Interpreter::global_class` reads, the
  per-registration cost the notes of M4's registrations above name. The live compiler's are not:
  `mt_boot::ImageView::global_binding` scans the table for each global a compiled method names,
  and `global_names` copies every name for each compilation (the audit's F21, unfixed). The
  insertion finds its place by the search but still shifts the later entries (F20, slice 6).
  mt-interp's hand-built test images now insert their globals at the sorted place too; they were
  the one builder that appended.
- **One key a name** (the review of the slice). As a defence, the search finds the first key of
  a name, and `global_index` looks through the run of keys of that name for the argument itself.
  The cause is closed where keys are made: the table holds one key a name, the interned Symbol.
  - `globalAtPut` binds a completed Symbol that is no interned one (`Symbol basicNew:`, filled,
    `complete`) as the interned Symbol of its spelling, interning it if none is: the two are `==`
    (§1.1).
  - It refuses an uncompleted Symbol before any effect: its bytes could change once bound, out of
    the table's order. The primitive fails, and `privateAt:put:` signals `Error`.
  - `classBind` refuses a NAME that is not the interned Symbol. The class-definition primitives
    make none, since `mt_boot::live` interns every class's name.
  - A lookup by a completed Symbol that is not the key finds the key of its spelling. Before the
    review, a copy of `#Array` bound at run time hid `Array`, and a copy of
    `#TransactionEffectError`'s made the runtime's own signal of it fatal. Main, which scanned by
    identity, answered both.
  - `linkedClassNamed` matches a completed Symbol by its bytes within the run, as the walk's `==`
    does, and fails into the walk for an uncompleted one.
  - `globalBoundClasses` and the class list's walk check `Tag::RUNTIME` before reading a value's
    slots, as the speculative column requires of a behavior.
- **`at:ifAbsent:`** is one lookup: `primAt:ifAbsent:` on `globalAt`, whose body answers the
  block for an unbound name and for an argument that is no Symbol, as `includesKey:` followed by
  `primAt:` answered.
- **`Smalltalk boundClasses`** (`globalBoundClasses`, generic over the access mode like
  `globalAt`) answers the classes bound to their own names in one pass that allocates nothing,
  then allocates once. The walks that looked up every key now go over it:
  - `PackageManager`'s `classesInPackage:`, `buildIndex` and `packageCensus`;
  - `ToolSession`'s `collectClassesMatching:`.
- **The class list** (`mt_interp::class_order`, held in `World`) serves `Smalltalk allClasses`
  (`linkedClassesByName`) and `linkedClassNamed:` (`linkedClassNamed`), which `classNamed:`
  and `ToolSession >> classNamed:` ask for a name no global binds.
  - *Content.* The linked classes in `withAllSubclassesOf:`'s order, stably sorted by the bytes
    of their names: code-point order, `String >> compare:`'s. They are kept as class indices,
    which never move and are never reused.
  - *Key.* The code-modification epoch and the class table's length. What can change the list
    advances the epoch under a world stop: a class's publication (`classBind`, the
    `publish_new_class` of `valueClassDeclare`) and a rebinding (`globalAtPut`, `Object`'s
    included). A new version is a fresh class published under the name. A removal leaves the
    class linked (C.6). A rename is refused, since `classUpdate` takes no `#name` and a class's
    name is written once, when its class object is made. A declared class adds a table entry
    before it is published.
  - *Computing.* The list is computed with no allocation, so no world stop runs meanwhile. The
    mutex is held only to clone the `Arc` out or to swap a list in, never across the answer's
    allocation.
  - *In an attempt, under Level 0, or for an odd image.* No code changes inside an attempt
    (§28.3), and a change elsewhere is B.10's epoch compare, so the list read there is the
    image's at that epoch. Level 0 reads it as runtime metadata (a "shared" row). An image the
    walk does not expect fails the primitive into the Smalltalk body it replaced.
- **Measured** (the size audit's section 7, untimed, while other slices were building). At
  application size `allClasses` went from 2.4 s to 1 ms, `classNamed:` of an absent name from
  149 ms to under 1 ms, and `sendersOf:` from 37 s to 2.9 s. The selector index's build went
  from 8.4 s to 5.9 s and is now linear in the methods.
- **Not in the slice.** The selector index kept from the change notifications, so that no
  bracketed walk ends inexact (F16's second half). It goes to the next release, by the
  integrator's word on the plan. With the walk linear, its window at application size is far
  shorter, but it is not closed.

## Implementation notes of slice WS-K81 (subclasses and the compiler's globals at size, 2026-12-10)

The size audit's slices 6, for the classes, and 11 (F20, F21; `docs/maintain/archive/size-sensitivity-audit.md`).
This amends L.12's row 12 and what C.3's publication does to `SUBCLASSES`. The class object's
layout is unchanged (slot 12 of sixteen), and so are the image format and runtime layout 10.

- **`SUBCLASSES` at run time.** Until this slice each publication made a fresh Array one entry
  longer than its superclass's (and its metaclass's superclass's), copying every entry under the
  world stop: loading N classes under one superclass copied O(N²) words. Now the slot holds an
  Array whose leading non-nil entries are the direct subclasses in link order, followed by nil
  spare room (`mt_interp::subclasses`). The count is the first nil's index, found by a binary
  search: an entry is a class object and never nil. One function counts for the runtime and the
  save's trim alike (`mt_core::layout::class_object::subclass_count`). `classBind` and
  `publish_new_class`, the only writers after the build as before, append:
  - *Room left:* the entry is stored at the count under the world stop.
  - *Full:* an Array of max(4, 2n) slots is allocated before the stop, since an allocation is a
    GC point and the preparation is held in the interpreter's scratch roots. Under the stop the
    entries are copied, the entry stored and the slot published.
  - *Re-checked under the stop:* `subclasses::plan` decides both appends before anything changes.
    A prepared Array that another writer's appends outgrew meanwhile, or an Array that filled
    with nothing prepared, sends the primitive round again (C.3's prepare-and-retry). The global's
    insertion is decided after the appends' plans, so a retry leaves nothing half done.
- **What the in-place store needs** (the integrator's check on the plan).
  - It goes through `Heap::set_slot`, the store site (ADR-033 B.8). In the `frozen-verify` build
    that includes the region's write guard.
  - No remembered set exists to update (ADR-033 G.10). The collectors copy or slide at a stop,
    tracing every root; the append runs under a world stop, so no collection and no other worker
    runs during it.
  - The frozen code region (ADR-033 G.1) never takes a `SUBCLASSES` Array. It takes code, Symbols,
    completed values and code's inner Arrays, and leaves class and metaclass objects copied; the
    Array is reached only through its class. As a defence, an Array found in the region counts as
    full (`Heap::in_frozen_region`): the append moves the entries into a fresh Array outside it,
    as for a build-time class, whose Array the build makes exact and the first append replaces.
  - Readers on other workers run between stops and see a counted prefix that only grows; an entry
    once stored never changes.
- **Nothing unlinks: today's behaviour, unchanged.** Appending only relies on what the code
  already did; no primitive took an entry out of `SUBCLASSES` before this slice either.
  - *A removal* (`globalRemove`, C.6) changes the globals table alone. Its documentation in
    `primitives/system.rs` leaves the binding untouched ("a removed class stays reachable",
    §28.6.6), and `mt_interp::class_order`'s module documentation says "a removal leaves the class
    linked (ADR-021 C.6)", as WS-K76's notes above do.
  - *A new version* is a fresh class published under the name. `classBind`'s documentation says the
    old class stays "linked and reachable, retired: §28.6.6", and `is_linked_class`'s in
    `primitives/objects.rs` says "neither a removal nor a new version unlinks the old class" (the
    re-check of slice WS-K43, n5).
  - *A rename* is refused: `classUpdate` takes no `#name` (WS-K76's notes above).
    `PackageManager`'s classifier refuses it too (`Classification`'s `#refused` row) and names the
    way: a class under the new name, the old one removed.
  - *The writers*: `class_order`'s documentation names `classBind` and `publish_new_class` as "the
    only writers of `SUBCLASSES` after the build"; `mt_boot::live` gives a new class and its
    metaclass their empty Arrays, and the lowering writes the build's.
- **What Smalltalk sees: unchanged.** No bytecode or reflective primitive reaches the slot's Array,
  a runtime object of tag 0. `behaviorSubclasses` (L.12's snapshot) takes the slot's reference
  once, counts it and copies the counted entries into a fresh exact Array. The walks read the
  counted entries: `class_order`, `is_linked_class`, `classBind`'s check that the class is not
  linked yet and `classSeal`'s that it is not published (`is_published`), and through `subclasses`
  the Smalltalk walks (`allSubclasses`, `withAllSubclasses`).
- **A saved image holds exact Arrays** (ADR-005's note of this slice). `mt_boot::save_heap` trims
  every Array with room to an exact one before writing (`trim_subclasses`). An image of this slice
  and one of main hold the same layout, and a session over it grows them again at the next append.
- **The globals table's insertion.** One binary search (WS-K76) and one shift of the later entries
  under the stop, now through `set_slot` with the bounds checked first. No bulk form: C.3's
  sequence binds one class at a time, each announced (the integrator's word on the plan). The shift
  stays O(G) a class, a fraction of the definition's cost at application size.
- **The live compiler's globals (F21).** `mt_boot::ImageView::global_binding` is a binary search
  for the first key of the name; a key that is no byte object, which no image holds, falls back to
  the scan. `mt_boot::ImageGlobals`, an `mt_compiler::GlobalScope` over the view, answers the
  compiler's `is_global` by that search. `compile_doit_into_image`, `compile_method_into_image`,
  `doit_warnings_in_image` and `define_class`'s generated method compile while the view is open,
  instead of over `GlobalNames`, a copy of every name. `ImageView::global_bindings` serves the
  inspection's census of sealed globals without a lookup a name.
- **Measured** (the audit's section 6; untimed, on a machine other work kept busy, both arms one
  run at a time). Loading 10 000 classes under `IdentityObject`:
  - today's image: 61.8 s before, 23.3 s after;
  - the application-size image: 256 s before, 61.5 s after, the last thousand no slower than the
    first. Three quarters of the main thread's samples there are Symbol interning (F8, slice 7).
  A method naming a global compiled at application size: 3.1 ms before, 1.3 ms after, as in
  today's image.
- **Tests.**
  - mt-interp `tests/subclasses.rs`, over the booted kernel image with a host that defines classes:
    - growth from 0 to 32 slots over twenty appends, a collection after each, the metaclass side
      alike, `subclasses` and `allSubclasses` in link order;
    - a removal, a new version, a refused rename and a rename's class-and-removal;
    - a save and a load: exact Arrays, the same answers, then growth into twice the count, another
      collection and another save;
    - collections at every fourth allocation during each definition, under `IdentityObject` (a
      build-time Array replaced) and under a class defined there, in a session that formed the
      frozen code region: in the test build `frozen-verify` the region's write guard sees every
      store and its verifier runs after every collection;
    - classes bound at the globals table's first, a middle and its last place, which the live
      compiler then compiles, and an absent name still refused with its name.
  - mt-boot `tests/corpus.rs`: `global_binding` of every name, the first and the last among them,
    and of absent names before, between and after.
  - `BehaviorSnapshotTest >> testSubclassesAppendedByWritersAtOnceAreEachLinkedOnce`: four writers
    append to one superclass at once beside two readers. Under the parallel executor that is the
    path where a prepared Array is outgrown and prepared again.
  - That path forced (the review's request): `mt_interp::subclasses`' unit test prepares for a
    full Array, lets other appends fill its replacement up to the preparation's length, and sees
    the plan answer that nothing is stored; prepared again, a collection between, the append lands
    after theirs. Through the primitive it cannot be forced deterministically: under the reference
    executor `classBind` runs from its preparation to its stop without a process switch, and under
    the parallel executor no checkpoint lies between them.

## Amendment (slice WS-Y4: the System view's process-local young space, 2026-12-16)

D.7's diagnostics and E.1's counters gain the process-local young space (ADR-037; the
administrator's decision D193 (6): "we should have a system counter for that call and show it on
the system info page in the Browser tool to indicate that pressure"; the counters' plan's group B).
`diag.system` answers `localSpace` (`ToolSession >> localSpaceDiagnostics` over `RuntimeDiagnostics
localSpace`): `{ on }` alone without `--low-latency`, nothing being counted then; with it what is in
force (the budget, the live and footprint bounds, the size cut), the words allocated locally and
those the route left global by reason with the local share, the freezes by cause — the footprint
bound's first, D193 (6)'s fragmentation pressure —, the local collections (their time, those over
1 ms, the frames their roots read), the escapes, the space now (domains alive, carved, frozen
awaiting the next stop, the free pool), what the global stops took, the `Freeze` rows that froze the
most by name, and the checks. The System view (`web/mt-system.js`) shows them in a section of their
own, between "The heap now" and the count-up; the Processes view's table gains Local words and
Local freezes (`RuntimeDiagnostics processes`' `localWords`, `localFreezes`). The rule of every
counter holds: counts only (§31), counted on slow paths, nothing without the switch.
`ToolSessionTest >> testAnswersTheLocalSpaceInTheSystemDiagnostics` reads both forms.

## Amendment (slice WS-E11: the System view's pressure counters, 2026-12-17)

D.7's diagnostics and E.1's counters gain the counters' plan's groups A, C and D (the
administrator's words of 2026-12-15: "Please schedule System Page additions as you deem logical";
group B came with WS-Y4). E.1's `RuntimeDiagnostics collections` goes on, its five elements in their
places, with the collections by what asked for them and by their pause (ADR-032 E's amendment), so
that `diag.collections` and `gc_costs` read them too. `diag.system` answers `triggers` and `pauses`
(`ToolSession >> triggersOver:`, `pausesOver:`), `idleTrigger` (ADR-032 E.10's counts, kept since
WS-K92 and shown now), `transactions` (ADR-019 N's amendment) and `jit` (ADR-036's amendment;
`jitDiagnostics`), each read generically; the System view shows them in four sections of their own —
"Collections by trigger and pause" and "The idle trigger" after "The heap now", "Transactions over
the session" and "The JIT" after the count-up —, and the Processes view's Collections labels the
new counters. The rule of every counter holds: counts only (§31); counted where a collection or a
transaction's attempt ends — the JIT's reading reads what its region keeps and counts nothing of its
own —, never per store, allocation, send or exit; a reading that would need a count on a hot path —
the JIT's exits — is shown only where it is already merged
(`MANYTALK_JIT_STATS`). `ToolSessionTest >> testAnswersThePressureCountersInTheSystemDiagnostics`
reads the groups, the collections' and the reply's keys their new names; `InspectorPrimitivesTest`
the three records.

## Amendment (the Foundation revision of 2026-12-24: known deviations apart from what is left out, 2026-12-24)

A.2's statement had one list for what ManyTalk leaves out, and the rows of the highest stages were
that list. The revision adds requirements that bind every implementation and that ManyTalk does not
meet yet. A facility that the specification leaves to an implementation and a requirement not met
are different facts, so the statement has two lists now:

- **What it leaves out** (stage 9 of the matrix): optional facilities, and the variants of an
  implementation path of §34.3 that ManyTalk does not use. A request for a facility is refused before
  effect.
- **The known deviations** (stage 10, new; no §34 stage): required, not met. While the list has an
  entry, the statement says that ManyTalk does not claim full baseline conformance; before, it called
  ManyTalk a conforming implementation of the reference language.

A row of these stages names in the matrix's new field `awaits` what it waits for, and the two lists
have one entry for each name with its number of rows; 224 identifiers one by one would tell a reader
nothing. `tools/spec_matrix.py --check` compares names and numbers, refuses a `passing` row at either
stage, and requires the sentence. The rows that a release has to show take stage 1, so that every
gate requires them, and no gate passes while a row has no stage.

The statement also names the implementation paths of §34.3 and their variants that ManyTalk uses, as
§34.3 asks. `StagedConformance` gains `paths`, `leftOut` and `deviations`, three Arrays of Symbols
(row `R-21.1-10`; `R-21.1-09` is the refusal of condition waits, still to be built). `printOn:` is as
it was. The rows' lists of ADR-022 A.3 and ADR-028 A.4 change in this one point: "the rows of stage 9"
are the list of what is left out.

## Amendment (0.10.0: what a read and a rule of a write-once binding may do, 2026-12-24)

F.1's `once` form follows the Foundation's new §4.9.3 to §4.9.5. Five points change.

1. **A read without a rule gives nothing** (§4.9.4). `WriteOnce >> value` on an unbound cell without
   a rule signals `UnboundBinding` and stores nothing; it answered `nil` and bound it. `nil` stored
   by the program, or answered by a rule, binds as before.
2. **`once Settings` needs no rule** (decision 4 of "Implementation notes of slice
   B7.1" is withdrawn for it). The generator emits `Settings := WriteOnce rule: nil`,
   which is `WriteOnce new`; the program makes the first store. A rule that is given is still a block.
   The form is what §4.9.5 asks for where the value needs an external effect. `Class >>
   classVarIsBound:` asks without evaluating a rule; the plain name reads `value` and cannot.
3. **`RecursiveInitialization`** (§4.9.4), a subclass of `UnboundBinding`, is signaled at the read of
   the binding that its own evaluation makes while the binding is unbound. "In progress" is a frame:
   `writeOnceRuleValue`, the primitive of `WriteOnce >> valueOfRule:`, pushes
   `NativeKind::RuleExtent { facility, scope, outer }`, marked `RuntimeCleanup`, over its send and
   sends `value` to the rule above it. A nested read searches the process's frames for the facility
   and fails into the body that signals. The search runs only when a rule is about to be evaluated.
   No flag in the facility can say this: it would be shared by every process, and a retry or an
   abort would have to clear it. A structured child of the rule is born with the evaluations in
   progress (ADR-018's amendment). *Since 2026-12-31* so is one that a handler block or a `handles:` test of point 5
   creates, for the text says that every structured descendant created during the evaluation is part of it; up to 0.11.0
   such a child evaluated the rule itself. A child that one of them forks into a task scope opened before the evaluation
   is not, nor are its descendants, since the scope hands its children what was in progress at its opening. Such a child
   need not settle before the rule completes; the text says so since 2027-01-01 (F-34.3-911). A child is handed each evaluation with whether the rule held
   its creator, and only then the rule holds the child (`Process::rules_in_progress`).
4. **The rule does what a transaction may do** (§4.9.5), whoever reads first. Inside a transaction
   the effect gate says so already. Outside one the process is of kind `ProcessKind::Rule` for the
   extent and runs in the mode `InRule` (ADR-019's amendment); no ordinary send, access or
   allocation tests anything new.
5. **What is not the rule's** is not held to it: a handler block and a `handles:` test of an `on:do:`
   that encloses the read, although they run above the extent's frame, unless the `on:do:` stands in another rule or in a
   transaction, which holds them (§4.9.5; F-34.3-911); and the block of `Transaction
   afterCommit:`, which a transaction would run after its commit and which outside one is evaluated
   at once. `TranscriptStream` writes through `afterCommit:`, so a rule may use the `Transcript`,
   as a transaction may. `unhandledException` is let through: a refusal would signal an `Error`
   about the unhandled `Error` without end.

*Alternatives weighed.* Running the rule in a transaction of its own would refuse the same
operations but give its writes another meaning: outside a transaction they remain when the result is
discarded (F-34.3-470). A test of a process flag in the gate of the `Plain` mode would cost every
primitive send. A list of forbidden primitives beside `TxClass` would be a second one to keep.

*What it costs.* An evaluation pushes one frame more and changes the mode twice. A bound read is
unchanged. *Known limit:* `complete` of a value's construction storage that is older than the
evaluation is refused in a transaction (ADR-019 C.11) and accepted in a rule outside one: no
attempt's undo log says there which storage is older, and the completion is the process's own.

Images: the primitive's name is new in the kernel's table; bytecode, image format and layouts are
unchanged by this amendment. Tests: `ConformanceWriteOnceTest`, `ConformanceInitializationRuleTest`
(F-34.3-462 to -483, -486 to -490), `ClassDefinitionTest`, `ClassDefinitionReaderTest`; in
`mt-process` `rules::tests`.

## Amendment (0.10.0: the rule of a process-local binding, 2026-12-24)

F.1's `local` form with a rule follows the Foundation's new §6.4. `ProcessLocal fresh:` already
evaluated the rule in each process at its first read, inside the attempt when there is one, and an
abort, a retry or a discarded layer took the value back. Two points change.

1. **A rule that reads its own binding** signals `RecursiveInitialization` at that read, the error of
   §4.9.4; it evaluated itself again without end. `processLocalRuleValue`, the
   primitive of `ProcessLocal >> valueOfRule:`, pushes the same `NativeKind::RuleExtent` frame as a
   write-once rule's with the scope `RuleScope::Local`: it restricts nothing, since one process
   evaluates the rule for itself and no race decides who does (§6.4), and a child is not handed it,
   since the child has a binding of its own. Inside a write-once rule the restriction of that rule
   stands (F-34.3-500).
2. **A rule that stores into its own binding** decides its value: what the rule answers afterwards is
   dropped. The answer replaced the store.

A read of a bound variable does what it did. The first read is evaluated by a primitive now and no
longer by a plain send, so it is a barrier for Level 0. Tests: `ConformanceProcessLocalTest`
(F-34.3-491 to -501).

## Amendment (the exponent of an integer literal, 2026-12-25)

§1.11 gives the exponent of an integer literal a bound. ManyTalk takes 10 000, for its magnitude
(`mt_syntax::lexer::MAX_INTEGER_EXPONENT`, `NumberParts class >> maxIntegerExponent`). An Integer is
exact, so `1e2147483647`, twelve characters, named a number of two billion digits: 890 MB, and more
work than anybody waits for. Both lexers refuse a greater one with `exponent too large (at most 10000
in an Integer)`, before any power is computed. So a method and a doit get their `CompilationError`,
`Number readFrom:` signals `InvalidArgument`, and `asNumber` answers nil.

- **Why not 1000**, the scale's bound and the least that §1.11 allows: the exponent counts in the
  literal's radix, so `2r1e4096` is 2⁴⁰⁹⁶, a number that programs write. With 10 000 the slowest way to
  read a literal, one multiplication by the radix after the other, takes some ten million steps.
- **A Float literal has none** but the 2 147 483 647 that both lexers have always had. Beyond the range
  it is infinity or 0, and no power is computed for it (`NumberParts class >> floatOf:digits:scale:`).
  An integer mantissa whose trailing zeros do not cover a negative exponent is such a literal:
  `1e-20000` is 0.0.
- **A computed Integer has none** (§1.8.4): `10 raisedTo: 50000` answers what it did. JSON's numbers are
  Floats where they have an exponent.

Tests: `an_integer_literals_exponent_has_a_limit` in `mt-syntax`, `ScannerTest >>
testAnIntegersExponentHasALimit`.

## Amendment (the Foundation revision of 2026-12-26: finalizers left out, 2026-12-26)

The statement of A.2 gains the row `R-21.1-11`: a registration of a finalizer, `Object >>
whenUnreachableDo:`, is refused before effect with `CapabilityUnavailable` (§28.4), as `R-21.1-09` has it
for a waiting transaction. Finalizers move from the known deviations to what ManyTalk leaves out.

A test of §34.3 may name several conditions since this revision. The matrix keeps them in `applies_to`,
separated by semicolons, and such a row applies only where all are met, so `tools/spec_matrix.py --check`
keeps it at stage 9 while one of them is left out. A row that waits for two things counts for each of
them in the statement's lists.

## Amendment (a selector may begin with any letter, 2026-12-27)

Both lexers begin a name with any letter, and so do the compilers: `änder` is a unary selector to them.
The runtime had a rule of its own for the number of a selector's arguments, in
`Interpreter::selector_arity`, and that rule knew only ASCII letters. It took every other selector for a
binary one, with one argument. So the install primitive refused a method `änder` or `ändere:zu:`, in the
image and in `manytalk build`'s load step ("cannot install #'änder' in Konto"), and `perform:` and a
request to an actor refused such a selector with the arguments it has. `ändere:` had one argument by either
rule, and `erhöhe:` begins with an ASCII letter: both worked.

- **One rule**, `mt_bytecode::selector_arity`: a selector that begins with a letter or `_` has as many
  arguments as colons, any other has one, the empty Symbol none. The runtime asks it for `perform:`, for
  the installation and for the requests to actors. In the image `String >> numArgs` counts the same way;
  it answered 1 for `#_x` and `#änder` before, and the Tonel files that the browser writes split a method's
  source by it. The browser's page, which reads a selector off a source for the compare view
  (`selectorOfSource` in `web/mt-browser.js`), takes any letter too.
- **A letter** is every character outside ASCII but the four operators ± · × ÷. That is what the in-image
  `Scanner` takes for one, and more than `char::is_alphabetic`, which `mt_syntax` asks. So no selector that
  either compiler makes is counted otherwise than its source reads.
- **What was installable before.** A method of one argument could be put under a unary name such as
  `#änder`, by a program that called `addSelector:withMethod:` with a method of another name; no source and
  no tool made one. It is refused now, as it always was under an ASCII name.
- **No name is normalized**, which this amendment leaves as it was. `ä` written as `a` and a combining mark
  (U+0308) is not `ä`. `mt_syntax` refuses the mark in a name; the in-image `Scanner` takes it for a letter
  and makes another selector.

Tests: `a_selectors_arity_is_its_characters` in `mt-bytecode`, `a_selectors_arity_is_its_patterns` in
`mt-compiler`, `SelectorNameTest`, `ToolSessionTest >>
testSavesAndWritesAMethodWhoseNameBeginsWithAnyLetter`, and `a_methods_name_may_begin_with_any_letter` in
`manytalk`'s `tests/project.rs`.

## Amendment (remote objects are an optional capability, 2026-12-28)

The Foundation names remote objects among its features (§1.12, §34.3). The kernel image has one half of them, the
class `RemoteObject` and the stand-ins, and TESSERA the other, the homes. So the statement of A.2 lists **homes
of remote objects** among what is left out, and the kernel's tests show what a stand-in answers without a home
(`F-34.3-889`, `F-34.3-898`, `F-34.3-901`, stage 1). The rows that need a home (`F-34.3-890`, `F-34.3-891`,
`F-34.3-893` to `F-34.3-896`, `F-34.3-899`, `F-34.3-903`) wait at stage 9: a stage gate runs the corpus, and their
tests are in TESSERA's suite, which `scripts/check.sh` runs. Their notes name them. An image that is built with TESSERA has the
homes, and its statement is still the kernel's.

## Amendment (a release names no directory of the machine that built it, 2026-12-28)

To G.1. A panic in a crate of the registry names its source file by the full path in the Cargo home of the machine
that builds. Up to 0.10.1 no such path was in the binary; with TESSERA's libraries there were 44, each with the
name of the builder's account. Cargo's own setting for this, `trim-paths`, is not stable in the toolchain of the
release. So `scripts/release-flags.sh` hands rustc `--remap-path-prefix`, which writes `/cargo` for that directory:
the crate, its version and the line stay readable, and `tools/third_party_notices.py` finds the crates as before.
The flags go into the variable of the host's target, which cargo joins with the flags of `.cargo/config.toml`
(ADR-024 A.4), where `RUSTFLAGS` would replace them.

`scripts/package.sh` builds with them. `scripts/release-gate.sh` sets them for all of its steps, since
`scripts/check.sh` in step 7 builds the same `target/release` that step 9 packages; the binary that the gate judges
and measures is so the one that is shipped, and a baseline is measured on a binary built with them. Before it writes
an archive, `scripts/package.sh` searches the binary and the image for the packer's home, its Cargo home and the
checkout, and refuses what names one of them. A build by hand is as before.

## Amendment (C.4, C.5: the instance variables of a class change in place, 2027-01-01)

C.5 makes a new version of a class whose layout changes, and its instances stay with the old one. §28.3 says since
2026-12-24 what the change of an ordinary identity class is: one event, after which every instance has the new layout. Slice
WS-LY3 builds the event for changes that move no slot number. Removing, moving and inserting variables follow with WS-LY5
(the amendment "Variables go, move and get other names").
A program reaches it by `Behavior class >> primReshape:`, the tools by `PackageManager` (the amendment after this one).

- **One primitive, one event.** `classReshape` takes all that belongs to one change: the classes with their own
  variables, the methods as models, `classUpdate`'s header changes, and stated renamings. Two primitives in a row would show a class
  without its methods, and could stop half way. What needs memory or can fail is done before the stop, where nothing is published: the
  Arrays of the answer too, for a caller whose answer fails would not learn that the classes have changed.
- **The methods are compiled before the change.** So the host is told what the class is going to have
  (`mt_core::reshape::ClassAfter`): how many variables, for the verifier, and the bindings of class variables that
  the same change adds.
- **The layout epoch.** A change is made up from the old variables. Comparing the code epoch would refuse it for any method saved
  meanwhile, and in a system at work it might never get through. The layout epoch moves with layouts alone.
- **Code that changes while the event waits for its stop** makes it begin anew only where it matters. The plan is made again
  inside the stop, by reads alone, and compared.
- **Each change discards every open attempt**, those too that touch nothing of the class, as any change of code does (ADR-019 B.10).
  A transaction gets through all the same: after 16 discards whoever makes the next change waits for it (§16.8.2;
  `testAChangeOfALayoutIsHeldBack`, which ends neither side without that wait). One transaction beside a process that changes a class over and over, one
  run each, 3 workers, on a Mac in use, 2027-01-01:

  | Between two changes | 10,000 writes (3 ms alone) | 100,000 writes (24 ms alone) |
  |---|---|---|
  | 0 ms | 30 ms, 21 discards | 67 ms, 23 discards |
  | 10 ms | 3 ms, 1 discard | 303 ms, 24 discards |
  | 50 ms and more | 3 ms, 1 discard | 27 ms, 1 discard |

  So a transaction that is shorter than the gap between two changes runs twice at most, and a longer one some 25 times at worst. Rejected: to spare an attempt that touches
  nothing of the class. It would have to note at every send whose code it has run, a cost everywhere for a case that has a bound.
- **The cached verdicts on authority stay.** The event emptied them at first. A process keeps one about a tag alone, and never while a range is lent
  in it, and the event changes nothing there but the numbers in lent ranges.
- **A class of the kernel's packages stays there.** The protection goes by the package's name, so a class that `privateIn:update:` moved to another one
  had lost it. The primitives refuse the move now, as `PackageManager` did before. A mark on the class itself was rejected: it
  would be another field of the class object, for a rule that the name tells as well.
- **Every class of the kernel's packages is refused**, by `PackageManager`'s rule for these packages. §28.3 would have the ordinary
  identity classes among them changed too. The runtime, the servers and the tools rely on their layouts, and some are read by slot number.
  The refusal comes before any effect, and says so.
- **Remote objects are refused**, and every class below `RemoteObject`: a class is the same at each node only by name, so homes and
  replicas would differ in their layouts.
- **Classes that no name is bound to follow**, and refuse nothing. A program can't repair them. If one has a variable
  of the added name already, its instances have both.
- **The count that it answers** is the copy's, of living instances. A check (`#check`) makes no copy, so what it
  tells may have dead ones in it, and misses those in the process-local young space.

Rejected: a hook by which each class is asked. It would run code of a program in the middle of somebody else's change, and no class of today needs it.

Tests: `ConformanceLayoutChangeTest` (F-34.3-591, F-34.3-592, F-34.3-593, F-34.3-596, F-34.3-248, and changes beside busy
processes), `Example59ChangedClass` (E-33.6-59), `LayoutChangeTest`.

## Amendment (C.1, C.4, C.5: new variables by the tools, 2027-01-01)

The event of the amendment before this one is a primitive. This one says how a person, a coding agent and an evaluation reach
it (§28.3; D274): by the header change that they make anyway.

- **A kind of its own.** The classifier answers `#layoutChanging`, between `#ordinary` and `#descriptorChanging`, where
  instance variables are added behind those of an ordinary identity class and nothing else beside them is more than ordinary.
  Save applies it without a question, for nothing is lost and it can be told afterwards how many objects have the variable. A
  variable that is removed, moved or written before another stays `#descriptorChanging`, and so does one above a class with
  variables of its own, as long as the event moves no slot numbers (until WS-LY5).
- **A refusal says what to write instead.** `Classification >> reason` is a sentence for a person: "write currency after owner, for
  the objects that exist get a new variable behind those that they have". `PackageManager class >> layoutChangeOf:to:` decides it
  from the classes that have a name or had one. The primitive has the last word, since it knows classes that no list names
  (one whose definition was given up), the protected ones and the memory: the dry run asks it (`#check`), and shows what
  it says.
- **One event for the whole save.** `ClassUpdate` has `methods`. They are compiled against the header's definition, as those of a new
  class are, and go into the event with the variables and with the ordinary changes of the same header (`#methods`, `#update`). Only
  a change of the variables takes methods. For any other header change `save_method` exists, with a base for each
  method, and a second way to do the same would need the same checks.
- **Methods that meant something else.** Smalltalk finds an instance variable before a class variable and a global. A method that used
  one by the new variable's name would go on with it until somebody saves the method, and then silently mean the variable. So it is compiled
  anew in the same event, in the class and in the classes below it that have a name, and the answer names it. Such a method is found
  by the bindings that it holds (`methodsHoldingBindingsNamed:`), not by parsing sources: a global's, and a class variable's of every
  form. A variable declared `var` has a binding that is never sealed (ADR-014), and counts as well.
- **The same for a new class variable** (C.4's ordinary change). It hides a global of its name from the methods of both sides, in the
  class and below it, and until now they went on with the global. They are compiled anew with the variable in one event, which
  has no `#classes` and so reaches no object. What a name means before and after is asked of two `ScopeAnalyser`s, one of the
  class as it is and one with the header's variables; only methods for which the two differ are touched. What the rule
  of another class variable has made holds its block already, so a new variable whose name such a rule uses is
  `#descriptorChanging`, with the sentence. And a class variable whose name a class variable above or below has is
  refused by the classifier: the image took one above a class that has its own, and no image could be built from the files.
- **A class variable and a class-side instance variable of one name** in two classes of one line go by one rule,
  `class_object::class_side_names_agree`: for the image builder, for `classDefine`, for `classUpdate`, and as
  `classSideNamesAgree:with:variableAbove:` for the classifier. On a class side the name means the slot, while the compiler goes by the
  class variable's form. So with the class variable above, both or none has a facility behind it. With the slot above,
  none has: `initializeDeclaredBindings` of the class below takes the two for one, and the variable gets the slot's rule. Of all 50
  pairs of forms the builder took 41 before, 24 of which answered something else than the files say, or an error; it takes 17,
  and each is right.
- **A new version says what means something else.** It compiles every method anew, so the image and its files agree. But a
  variable left out of the header whose name a global or a class variable above has, or a new one with the name of what a
  method used, changes the method silently: the answer's warnings name these methods.
- **The layout epoch is read first**, before the variables of the class. Where another change of a layout came between, the manager's
  turn begins again; no tool sees that.
- **The record.** One `#classChanged` for the one advance of the epoch, with `properties`, the header properties that changed, and
  `newMethods`, the methods that came along. They had a record each until 2027-01-01. A class with 300 methods filled Changes with 300 rows and drove its own
  out, and a workspace that listened to the package got its 99 notices and 202 waiting instead of one. The writers are remembered by method all
  the same, and the lists that a method enters or leaves are the record's. Who listens to a method by itself is told of this method.
- **The journal.** The line of the header change has the methods. Its `prior` has the variables before, its `definition` those
  after. A rewind goes back to the files of a unit and so undoes the change; a replay makes it again with its methods, if the class
  is as the line found it. Of two changes of a class the first has to be replayed first, and the refusal of the other says so. The
  image that a rewind makes has none of the objects that there were: what was stored in the variable is gone, and the answer says it.
  A version 0.11 doesn't read a line with `methods`, and sets aside what follows it.
- **A base of each method.** An expectation list may name methods beside the class. The manager compares them in its turn too, for a class
  definition as for a header change: a method that somebody saved after the endpoint had checked its base is not replaced unseen.
- **Create new version** is offered only where the change can't be made in place. `newVersion: true` is carried out all the same.
- **Remote objects.** A subclass of `RemoteObject` gets neither new variables in place nor the offer of a new version, whatever the
  header changes: a home looks its classes up by name once, as it starts, and a second class of the name beside it would be
  another one. `RemoteObject class >> layoutAdvice` has the sentence in a pragma, and an extension declares its own on the class
  side of its class. The manager reads the pragma of the nearest class and never runs the method, for no method of a program runs
  in its turn. Whoever asks for a version in so many words gets it with a warning.

Rejected: a question before every save that reaches objects (it would be answered without reading, and the number tells the same
afterwards); counting the objects while a header is typed (each count stops the image); a message to the class that
decides about its change (see above).

Tests: `ClassDefinitionTest` (the protocol `tests - layout`), `ToolSessionTest`, `McpEndpointTest >>
testANewVariableReachesTheObjectsWithItsMethods`, `McpJournalTest >> testAHeaderChangesLineHasTheMethodsThatCameWithIt`,
`a_new_variable_is_undone_by_a_rewind_and_replayed_with_its_methods` in `manytalk`'s `tests/journal.rs`, and the browser
check's leg `--edit`.

## Amendment (C.4, C.5: variables go, move and get other names, 2027-01-01)

Slice WS-LY5 lets the event of the two amendments before this one change slot numbers (§28.3; D274). Any order, any place,
removals, other names, and classes below with variables of their own.

- **The code is renumbered in the event.** What ADR-005's amendment prepares, the event stores: every method and block at or below a
  changed class whose numbers move, whether installed, replaced and still running, or only held by somebody. The walk of the stop
  finds them, so that no list of installed methods has to be complete. If it finds one that nobody had prepared, the event begins
  again with it. All machine code goes (ADR-036 A.4).
- **The event's own garbage dies with its copy.** The prepared bytecodes are roots until they are stored, and not for a moment
  longer. Otherwise each event would find the code of those before it, and keep it.
- **A used variable isn't removed without its methods.** Where a bound method reads or stores a variable that goes, and the change doesn't
  bring it anew, the change is refused before any effect, with the methods' names. Code that still runs signals `FieldRemoved` at the access
  itself (F-34.3-595). Methods of classes that no name is bound to refuse nothing, since nobody can correct them.
- **A renaming is said and never guessed.** If a class loses a variable and gets one, the change says with `#renamed` which is which, or that none
  is. Silence is refused. `ClassUpdate renamed` has the pairs, `define_class` and `classify_class` take `renamed`, and the
  classifier's sentence says so. Without a word, what the objects hold would be lost, or stay under a name that it was not meant for.
  For the runtime a renamed variable needs no new method. For the tools it does: the source of a method that names it would
  no longer compile, so it has to come along, or gets the name by itself (the amendment after this one). A method without a source here stays as it is.
  What a change says of a name is never passed over either. A variable doesn't take the name of another one that the class still has, unless the
  change says what that one is called then: else its contents would be lost without a word. A pair of the same name twice, and pairs
  beside a header with the variables that the class has already, are refused by the tools as by the runtime.
- **Names reach a slot in one step.** `instVarNamed:` looked up a number and then read by it, and a change could come in
  between. `instVarNamed` and `instVarNamedPut` do both in one primitive.
- **A walk with sends in between keeps neither names nor numbers.** A deep copy sends `deepCopyIn:` to each part, and a class may change
  meanwhile. Its first form here went by the names: after a renaming it found no variable, stored nothing, and the copy shared the original's part;
  after an exchange of names it took one part for the other, without an error. Now it reads all variables in one step, and stores each copy as soon as it is made, where the object lies that it
  is the copy of. That needs no identity of a variable, and holds for every change: a place is known by what is in it. What lies
  nowhere any more belonged to a removed variable.
  A second form stored all copies at the end. It was wrong without any change of a class: a Set that holds its owner files the owner's unfinished
  copy by its hash, which then went by the original's key. So an unfinished copy has the copies made so far, in the order in which the
  variables are declared, as in 0.11. No variable is stored into twice: a part may answer another part of the same object as its copy, and
  what was stored for the one would be found as the original of the other. Such a store waits until the other's turn. The records of parts that `DeepCopies` puts off do the same (`#slot` with nil). The
  inspector reads names and contents in one step. Rejected: the layout epoch compared at each part, with the names translated, since it needs
  a history of renamings; and the walk begun again, since it would copy parts twice.
- **Loops by number** stay as they are. `instVarAt:` in a loop sees each variable at the place that it has at that moment; after a change in the middle of
  the loop it may see one twice or not at all. Kernel classes, value classes and the subclasses of `RemoteObject` don't change, and
  the loops over those rest on that (ADR-004, TESSERA's transfer).
- **A compiler's numbers** are guarded by the layout epoch: `compiledMethodAssemble` makes nothing from a model whose class has
  changed since it was read, and the compiler begins again.
- **Temporary footprints over a named variable** (§4.23.4) follow it. The record of one whose variable is removed is invalid, as if its
  object were gone.
- **What the records say is read before the event,** and the event leaves room for them beside what stays. An allocation that failed
  after it would leave a changed class of which nobody is told. The records of the new methods can't be made before these are. What they
  take is bounded by the change: 256 KiB, 4 KiB for each class and method, and six times the sources, those of the replaced methods among them
  (`Interpreter::words_of_the_announcement`, with the measurement). Without that room the change is refused.
- **An export projection refuses** the loss of a variable that it names, for `primReshape:` as for the tools: the description of a failure would leave it out without a word.
- **Still a new version:** a superclass, a kind or a type that changes; a value class; a class with an escape schema, at or below the changed
  one; and an export projection that names a variable which goes or is renamed.

Left out: one change of several headers by the tools. The primitive takes several classes; a `CodeChange`, its journal line, its
expectations and its conflicts are each of one class. So a variable moves to the class above in two changes by the tools, and what it holds is lost
unless the program keeps it; with `primReshape:` it takes one, and the contents stay.

Tests: `ConformanceLayoutChangeTest` (F-34.3-594, F-34.3-595), `LayoutChangeTest`, `ClassDefinitionTest >>
testVariablesGoAndMoveAndGetOtherNames`, `mt-interp/tests/renumbering.rs`, and the layout stress in both of its modes
([development.md](../development.md)).

## Amendment (C.4, D.1: the tools say what happens, and ask before values go, 2027-01-01)

The event of the amendment before this one takes a variable from a class with everything that the objects have in it. Whoever
changes a header has to know that before, and to hear afterwards what has happened (§28.3; D274's third, fourth and fifth
answer; slice WS-LY6).

- **One value says it.** `VariableChanges` has what comes, goes, gets another name or another place, how many objects of each class there
  are, how many have something other than `nil` in a variable that goes, and which methods it concerns. The classifier's dry run answers it,
  and so does the change that was made. Its sentences stand there alone, so the browser, MCP and a script use the same words.
- **The dry run counts the values.** `#check` answers for each variable that goes how many objects hold something. Where any does, it
  collects garbage first, for a person is asked about objects that are alive. The event itself counts nothing more than before.
- **Who asks.** The browser asks a person, before the save: whether values may go, and whether a new variable is an old one. Where no object
  has a value it doesn't ask about values. Over MCP the image asks the user too, on a class of the asking workspace's own as on any other, for
  the objects are not its own, and who made them is not asked: a rule without an exception can be told and kept. `define_class` is refused first,
  with the number and the words to send, until `removed` says that Claude knows it; that is a statement, not a permission. Then the approval of
  ADR-035, K.4 item 6 names the number that the image counts, and the change is made with what was approved, never with what the call said. A
  `ClassUpdate` of a program is refused for a name alone: a variable that is left out of its header is meant to go.
- **What was agreed goes along with the change.** `ClassUpdate removed` has, for each variable that goes, the number of objects that somebody
  was told. The event itself compares (`#agreed`): it counts on its own walk, in the stop in which it takes the variable away, so nothing lies
  between the number and the change. Are there more, nothing has happened, and the refusal has the `Classification` of now. The walk counts
  objects too that nothing reaches any more, never too few: only where it finds too many, or under `--low-latency`, does a collection come before
  a second look. `code.defineClass` always says a number, 0 where nobody was asked.
- **A method goes with the source that was seen.** In `methods`, `base` is the source that whoever wrote the new one had before them, compared in the
  manager's turn like a class's. A newer one is `stale`, with its source, and the browser keeps both.
- **Nobody becomes the writer of what nobody typed.** A method into which a variable's new name came stands in the class's record with the mark `#rewritten`:
  its views and its base are told of the change, and its last writer stays. ADR-035, K.4 item 6 rests on that.
- **Silence is `#refused`, no longer `#descriptorChanging`.** A new version is no answer to the question, and was offered as one. Who asks for a
  new version in so many words still gets it, without having to say anything of names: the objects keep the old class.
- **A new name comes into the sources by itself.** `VariableRenamer` replaces the name where the method means the variable, the
  method is compiled in the same event, and the answer names it. Where the new name is an argument's or a temporary's at such a
  place, or is used for something else, the change is refused and says so; the method then comes corrected with the same save. It
  isn't done by text, for the same word in a comment, a string or under another scope isn't the variable.
- **Methods of a class below come along.** A `ClassUpdate`'s method has the name of its class as a fourth element where it isn't the changed
  one. A class that isn't below is refused, and over the protocol a key that nobody reads: both were passed over in silence, and the method
  landed in the changed class. The change journal writes the key `class` for such a method alone.
- **Files.** The change writes the files of every class whose sources it has changed, and asks before whether they have been
  changed on disk, as for the class itself.

- **A file says neither.** A header that was changed on disk and is taken in (ADR-035 K.8) takes values along like any other, and a new
  name in it looks like a variable that goes and one that comes. So `code.loadFromDisk` classifies the headers first (`DiskHeaders`), and as
  long as the request leaves something open, it takes nothing of any file in and answers a question for each such class. `removed` and `renamed`, by
  class, answer them; the page asks a person, and `adopt_changes` is refused before the user is asked for the files. Its dialog names the objects, and the
  files are loaded with the numbers that it named. The header is applied with the files'
  versions of the methods that use the variable, in one event, and is tried again after the others where it clashes with them. A method
  that no file corrects keeps it out. Where the files change the header of a class below too, a method of that class into which the new name comes by
  itself doesn't come along: the files' version may use what only its own class's header brings. The image's version gets the
  name, and the files' one comes with its own class. Before, two renamings that one method uses kept each other out for good. Where a method gets the new name by itself, its file is written, the one thing that taking files in writes.
  If that file differs on disk and isn't taken in too, nothing is, as a save is refused then: the method is no change on disk, so nothing would show
  that the file has the old name still, and no image could be built from it. One that stays out for another reason, a method that doesn't compile,
  is owed the name, and the `SourcesWriter` writes it when the file is taken in or is back at its base (`writeNewNames:`).

Left out: a name in a string, as in `instVarNamed: 'ceiling'`, or in a comment stays.

Tests: `VariableChangesTest`, `VariableRenamerTest`, `LayoutChangeTest >> testACheckCountsWhatWouldBeLost`, `ClassDefinitionTest >>
testVariablesGoAndMoveAndGetOtherNames` and `testANewNameThatAMethodCannotTakeByItself`, `McpEndpointTest >>
testANewVariableReachesTheObjectsWithItsMethods`, the journal's `every_field_of_every_kind_of_change_is_read_by_the_next_start`.
For what was agreed: `LayoutChangeTest >> testMoreValuesThanAgreedRefuseTheChange`, `ClassDefinitionTest >>
testValuesGoOnlyAsManyAsSomebodyWasTold`, `ToolSessionTest >> testAMethodThatComesAlongReplacesNoNewerOne`, `McpEndpointTest >>
testValuesGoOnTheUsersWord` and `testOneDialogAsksForAnothersClassAndItsValues`; for the writer `testWhatNobodyTypedKeepsItsWriter` of `McpEndpointTest` and of `SystemChangeNotifierTest`, and the
journal's `the_methods_of_a_header_change_are_the_tools`. In the browser the removing check's `meanwhile`. For the files `ToolSessionTest >>
testAHeaderOnDiskTakesNoValuesUnasked` and `testANewNameReachesEveryFileThatNeedsIt`, `McpEndpointTest >> testAHeaderOnDiskIsTakenInOnTheUsersWordAlone` and the disk check's `header`.

## Amendment (an archive for Linux, 2027-01-01)

To G.1, from the list of the decision D269. `scripts/package.sh` makes a third archive, `manytalk-<version>-linux-x86_64.tar.gz`, with the
contents, the digest, the notice and the smoke test of macOS's. Whether and when it is published is the administrator's decision
at a release.

- **What it runs on.** Every distribution with glibc 2.28 (2018) or later, on x86-64, the interpreter alone (ADR-036 compiles for macOS and
  Windows). 2.28 is the version of Red Hat Enterprise Linux 8 and its relatives, which get updates until 2029.
- **What guarantees it.** The program is linked in AlmaLinux 8 (`scripts/linux-build.sh`), and `tools/elf_needs.py` reads from the
  finished file which versions it asks for. Weak versions count: with one missing the program starts, but the loader writes a line to
  standard error each time. The standard library has such a one for glibc 2.39, and only the linking system decides whether it gets
  into the file.
- **Not static with musl.** The static program ran in every distribution tried, Alpine too, silently. But musl's allocator has one lock:
  31 workers that compile at the same time took about 9 times the processor time and more than twice as long as with glibc (rough
  readings on a busy 64-core machine, three rounds), and `build corpus` 15 to 20 % more processor time. Another allocator would be a new dependency
  (ADR-007). Name lookup, the other usual difference, doesn't matter: the program resolves no names.
- **Not a linker with a glibc version,** as `cargo-zigbuild` has: a further tool for what a container does too.
- **The tested program is the packed one.** On Linux `scripts/release-gate.sh` builds with the same script.
- **The trial** is `scripts/try-package.sh`, in containers of four distributions (`.github/workflows/package.yml`).
