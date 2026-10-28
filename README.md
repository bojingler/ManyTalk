# ManyTalk

ManyTalk is a parallel Smalltalk: several CPU cores execute Smalltalk `Process` instances
simultaneously inside one image. Images are headless and expose a web application for
interaction. The first outcome is a Smalltalk image corpus and a VM for macOS.

If you are intrested in the motivation and history of the project, please visit [Background and Technical Overview](docs/history.md)

The language is defined by a normative semantic contract, the
[Foundation Specification](spec/foundation_specification.md), completed by the
[Companion](spec/companion.md). The specification is the contract; the implementation tracks its
coverage in a conformance matrix.

## Status

| Milestone | Spec stage | Status |
|---|---|---|
| M0 Foundation | — | done (2026-10-17) |
| M1 Executable reference core | 1 | done (2026-10-17) |
| M2 Scheduler and independent concurrency | 2 | done (2026-10-18): a seeded reference executor with checkpoints and a parallel executor running N workers over one shared heap (ADR-011, ADR-015); futures, tasks with cancellation and priority, pools, shared storage, transfer endpoints and failure publication; immutable temporaries, one `under:` plan per operation and sealed class-side state (ADR-012 to ADR-014); a web server with one task per connection and a processes tool; every stage-1 and stage-2 row passing under both executors, with a 1000-seed soak; 545 SUnit tests, 538 passing, 7 skipped without `--features fault-injection`; futures of 100 µs and more scale 10–12× on 15 workers, and shorter ones move to M4's parallel collections |
| M3 Actors | 3 | done (2026-10-18): actors with a home region and turn authority (ADR-017, runtime layout version 3); one-way messages and requests run as turns in acceptance order, with non-reentrant exclusion across waits; bounded mailboxes with rejecting or waiting admission; transfer envelopes accepted all-or-none; the lifecycle of §15.7; `RuntimeDiagnostics actors` and `waitChains` with cycles; idle actors saved in the image; the `Transcript` and `SystemChangeNotifier` services and the web listener are actors, with a clean server stop and an actor inspector in the processes tool; beside it, reference-free values and declarative export projections (ADR-016 §2–3), and primitives that receive application storage now go through the access barrier; every stage-1 to stage-3 row passing under both executors, with a 1000-seed soak; 665 SUnit tests, 656 passing, 9 skipped without `--features fault-injection` |
| M4 Structured execution | 4 | done (2026-10-19): grants and borrows — owners suspended through retained aliases, exclusive and read-only borrows, disjoint plans, sequential lending, delegation and allocation-free returns (§4.15–4.16); allocation leases with bounded redelegation, one quota per lease tree, consolidation and temporary footprints (§4.21–4.23); task scopes, parallel collections, reductions and transfer collections, each taking its plan with one `under:` keyword and accepted all or none over the full admission ledger, with bounded aggregates and the fault-injection rows of §27.6.10 (ADR-018, runtime layout version 5, 48-bit pids); cheaper children — runtime-protected processes, regions created at a child's first allocation and retired with their owners, scheduler drivers — so 10 µs callbacks of one `parallelCollect:` reach 10.2× on 15 workers and cost 0.6 µs each on one; structured work inside actor turns; terminated actors' records reclaimed; a region and lease inspector in the web tools; the §33.6 examples 1–3, 8, 12–14, 23 and 27–29 and the corpus patterns of §4.22.11, §4.22.12.5 and §4.23.9; every stage-1 to stage-4 row passing under both executors, with a 1000-seed soak; 897 SUnit tests, 869 passing, 28 skipped without `--features fault-injection`; follow-up slice A9 (2026-10-19, after the Foundation revision of that day): structured children allocate under default allocation leases without an allocation plan, private allocation is a request, redelegation has no depth and an owner may make a lease nondelegable (ADR-018 amendment, runtime layout version 6); examples 13, 27 and 28 withdrawn, example 30 added; 903 SUnit tests, 875 passing, 28 skipped; the stage-4 gate passing with all 179 rows of stages 1 to 4; slice A10 (same day): a scoped result readable once its fork has settled, waiting for that fork before the join (D21); slice A11 (same day): observing a cancelled producer signals `ProducerCancelled`, an ordinary failure, instead of cancelling the observer (D22); slice A12 (same day): the parallel sequential fold `parallelFold:` withdrawn, a sequential fold being `inject:into:` (D26); slice A13 (same day): compile-time warnings for a block sent to a boundary operation that captures a `var` cell without a snapshot or a process-owned `self`, run-time capture failures that name the capture and the fix, and the corpus idiom for work over a receiver (D27); slice A14 (same day): mailboxes bounded by a published default capacity unless declared otherwise, runtime admission exhaustion never waited for (D30); slices A15–A16 (2026-10-20): the admission ledger's walks take one step per live record, and a settlement skips the endpoint sweep it does not need (D31); 915 SUnit tests, 885 passing, 30 skipped; the stage-4 gate passing with all 188 rows |
| M5 Transactions | 5 | done (2026-10-21): `Transaction atomic:` with its abort boundary — owner-only state rolled back through an undo log, execution state (lexical cells, dynamic bindings, process-local state, allocation) restored, internal retry with backoff and cancellation at the retry point, `afterCommit:`, code changes dooming attempts; TL2 over every shared location inside transactions and out, with strong isolation — `SharedStorage` cells, `var` bindings with an inline orec, region-0 objects and class-side `var` slots under striped orecs; failure export across the boundary (typed reconstruction, `TransactionFailure`, a reserved failure under exhaustion, descriptions read in the attempt's view) and the Foundation's §18.1 rule for warnings and notifications; the effect gate (`TransactionEffectError` before any effect); `AccessSuspended` with the waiting forms `awaitAt:` and `awaitAt:put:`, and waits on transaction-local grants; shared regions of ordinary objects (`SharedRegion create`, allocation by selection, lending through the management capability); the web tools' provisional-attempts view and shared regions in the region and lease inspector; examples 16–19 with `SharedDictionary` and `SharedQueue` updates under `Transaction atomic:` (ADR-019, runtime layout version 7, one transactional memory in both executors); the commit clock decided by measurement — one clock ticked by writing commits — and the §34.4 costs of transactions recorded (an empty transaction 1.0 µs, a shared read 9–19 ns, ordinary code within 1 % of before); every stage-1 to stage-5 row passing under both executors, with a 1000-seed soak; 1117 SUnit tests, 1081 passing, 36 skipped without `--features fault-injection`; the stage-5 gate passing with all 227 rows |
| M6 Closed parallel transactions | 6 | done (2026-10-23): `Transaction atomicNested:`, a closed child transaction inside a transaction; `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations closed child transactions — members of a family established in logical order, each with a witness of the reads and the authority verdicts its evaluation depends on —, later members running ahead of their turn as candidates within a speculation window (`--speculation-window`, 16 by default) and promoted or re-executed at their turn, a failed member's sibling cancellation derived only after its establishment, whole-outer-attempt retry when an established outcome loses its justification, failures across child boundaries; plans' borrows and allocation leases inside transactions as transaction-local grants returned at each member's establishment; families as trees in the web tools' provisional-attempts view; the §33.6 examples 4, 15 and 24–26; a `stateright` model check of the family protocol (ADR-020); M6's costs measured, the owner's scaling target met (100 µs bodies inside one transaction 7.95× on 15 workers); every stage-1 to stage-6 row passing under both executors, with a 1000-seed soak; 1266 SUnit tests, 1222 passing, 44 skipped; the stage-6 gate passing with all 277 rows |
| M7 First outcome: ManyTalk 0.1 for macOS | — | in progress: ADR-021 (Proposed, 2026-10-23), decided by the owner the same day (D37), says what 0.1 contains and leaves out — a staged-conformance statement with tested refusals, the in-image compiler at the bootstrap fixpoint, code modification with one writer and the editing browser with an inspector, the §34.4 baseline with M4 parity as its target, the class-side forms `local`, `dynamic` and `once`, packaging for macOS arm64 and a release gate —; slice M7.0 built its vocabulary (2026-10-23: version 0.1.0, `manytalk --version`, runtime layout 8, `Compiler compile:in:classified:`, the placeholder primitives); round 1 running: WS-C8.0 built (2026-10-23: the 42 direct subclasses of `Object` re-parented under the two roots, `SessionToken` and `WebSocketFrame` as values, row R-1-01's first leg); WS-D7.1 built (2026-10-23: the staged-conformance statement in docs/conformance.md and in the image as `StagedConformance current`, rows R-21.1-01..08 passing, `docs_check.py` in the gates, the release gate's frame); WS-H1.1 built (2026-10-24: `scripts/package.sh` with its smoke test, the image found next to the executable and through `$MANYTALK_IMAGE`, the quickstart block and the archive section); WS-B6.1 built (2026-10-24: the in-image compiler's front end, `Kernel-Compiler` with its scanner, parser, policy rules, models and header reader, every corpus method parsed in the image); WS-E8.1 built (2026-10-24: the browser saves, removes and exports methods, with change events across tabs and `serve --open`); WS-B7.1 built (2026-10-24: the class-side forms `local`, `dynamic` and `once` compiled to their facilities, the boot planner refusing a third root of `Object`, `Smalltalk packages`); WS-B6.2 built (2026-10-24: the in-image compiler's back end and `manytalk verify --fixpoint --package`, 0 differences over `Kernel-Objects`, `Kernel-Collections` and `System`); WS-C8.1 built (2026-10-24: `PackageManager`, the one writer of code modification, through which the browser saves and removes methods; `WriteOnce` and `SharedCache`); WS-A11.1 built (2026-10-24: the class-definition primitives — a class of any kind defined at run time, sealed and bound last, its forms' facilities in region 0 with the boot's generated method, row R-1-01 complete —, the footprint registration in O(log n), one-version snapshots of methods and subclasses, `objectId`, `ownerOf:`, the collection and tag-budget counters); round 2: WS-B6.3 built (2026-10-24: the bootstrap fixpoint over the whole corpus with `parallelCollect:`, 0 differences in about 20 s on 15 workers, the class-side forms desugared in the image, the browser's save compiled in the image); WS-E8.3 built (2026-10-26: the browser's inspector — an evaluation's object one click away, its kind, hashes, descriptor and fields read under the session's own authority, the numeric object ID only on request, its owner as a diagnostic); WS-D7.2 built (2026-10-27: the release gate complete — the browser checks, the baseline's presence and the clean-machine quickstart as its steps 4 to 6, rehearsed over 100 seeds —, a run-time exception class's schema validated before the class exists, F-34.3-187); WS-E8.4 built (2026-10-27: the collection counters and the leases' regions in the diagnostics, cancelling another tab's connection from the Processes view, a failed evaluation's logical stack and callbacks' unhandled errors in the Transcript, and `manytalk serve --sources-dir`, under which the browser's method saves rewrite the Tonel files); WS-C8.2 built (2026-10-27: classes of every kind defined at run time through `PackageManager`, a class header classified before it is saved — no change, ordinary, descriptor-changing or refused —, ordinary header changes in place, new versions with the old class retired and its values kept, class removal through `Smalltalk removeKey:`, `manytalk lint` checking class and package comments); WS-E8.2 built (2026-10-27: the browser defines and removes packages and classes, edits a class's header and comment — classified before it is saved, Create new version for a descriptor-changing header —, lists retired classes with their version, and under `--sources-dir` writes every class and package change to the Tonel files; the editing half complete, `--edit` whole); WS-H1.2 built (2026-10-27: the release documentation for 0.1 — the statement's pointer, `--open` and editing in the README, getting-started's "Edit in the browser" and class-side forms, `SECURITY.md`'s code modification, architecture's §9 —, and `docs_check.py` failing on a line that begins with `>>`); WS-A11.2 built (2026-10-27: closed children toward M4 parity — a family member's hand-in establishes its own and its successors' successes under the family's acceptor's role, the owner woken only for what is its own; the hot shared locks try before they block; G.5's 10 µs bodies inside one transaction at 6.02× the inline loop on 15 workers, 1.90× before on the same machine and below the owner's 8×, the two ratified checks holding); WS-P1.1 built (2026-10-27: the §34.4 baseline's first pass — every category of ADR-021 E.1 measured on the round-1 base, in `crates/mt-conformance/benches/RESULTS.md`, with two new benches, `sched_costs` and `gc_costs`; the tag budget's horizon: a lineage's tags last about two hours of allocating parallel callbacks on 15 workers and decades of browser sessions; the ratified checks holding, the owner's target at 1.79× on that base); WS-A11.4 built (2026-10-27: D38's one more lever — a family's acceptor's holder taking each shared lock once per run of establishments — built in two forms and measured, neither kept; G.5's 10 µs bodies inside one transaction stay at 6.04× the inline loop on 15 workers, below the owner's 8×, and per D38 the release gate checks the row at at least 5×; the bound left, the operation's supply of drivers and the members' wait for their turn, goes to M8); WS-P1.2 built (2026-10-27: the baseline's experiments decided by their rules — `#[inline]` on the heap accessors a shared read crosses crates for, which recovers 109 % of thin LTO's gain, so the release profile written out in `Cargo.toml` keeps `lto = false`, and the dispatch-bound loop runs 14.2 % faster; the barrier's caches stay direct-mapped, collisions at most 0.000 49 % of the probes as the `barrier-stats` measuring build counts them; the home-tag flag dropped; the ASCII mark for long strings and a worker-local batch of subdivision records handed to slice A11.3; no root that follows a peak worth a fix; `parks`' growth with the family located and named for M8); round 3: WS-K7 built (2026-10-27: a reader of the CLI's output that closes early ends the command quietly instead of a panic; `PackageManager`'s method changes refuse a name bound to no class, and a package's classes come from the global table; `MethodCompiler`'s boundary warnings read the declarations of the method's own sends; the release archive carries `spec/` and `CONTRIBUTING.md`, its links checked); WS-A11.3 built (2026-10-27: the ASCII kind — completion records that a String's characters are all ASCII in the header's format kind, so `at:` and `size` answer it in constant time — at 16 384 characters what at 16, the prefix check's 19.3 % of the loop gone; non-ASCII strings and the other rows unchanged; runtime layout version 9); WS-A11.5 built (2026-10-27: a structured child's first allocation takes its fresh subdivision's record from its worker's batch of reserved subdivision records instead of under the authority tables' write lock, so callbacks that allocate reach 100.0 % of compute-only callbacks' speed-up on 15 workers, 70.2 % before; the tag budget exact, its remaining fewer by the batches' unused tags); WS-P1.3 built (2026-10-28: the §34.4 baseline 0.1 publishes, every category of ADR-021 E.1 measured on the release candidate 554287f in `crates/mt-conformance/benches/RESULTS.md`, with E.4's decisions, the machine and the release gate's three checks — G.5's 10 µs bodies 10.17× on 15 workers, 100 µs bodies inside one transaction 8.79×, 10 µs bodies inside one transaction 5.68× against D38's 5× —; the tag budget's horizon now about an hour and a quarter of allocating parallel callbacks on 15 workers, the batch having made them faster); WS-K8 built (2026-10-28: the release gate's 1000-seed soak spent about four seconds a seed in `PackageManagerTest`'s two-process class-definition test, whose check that one class bears the name sorted every class the session had linked — removed and replaced classes stay linked —; it counts the name among `IdentityObject`'s subclasses, 40 ms a seed); WS-K9 built (2026-10-28, after the owner's finding: the browser's text panes had grips that resized nothing — a pane that grows with the window takes its share of the space —; the class definition and the comment now share the class pane through a divider, the *Comment* row, dragged with the pointer or moved with the arrow keys, the tool bar under them fixed, and a lone pane — the method editor, the export's text, the workspace's text — fills its space without a grip); WS-P1.4 built (2026-10-28: the §34.4 baseline re-checked on the release tree 9b2c121 — the candidate's binaries, byte for byte, over an image with K8's test and K9's assets —: what those can move measured again, every other category carried over from the candidate's section; the release gate's three checks hold, 10.26×, 8.81× and 5.72× for D38's row; K8's fix runs the stage-6 soak 17.6 % faster, so its tags last eleven and a half days of soaking instead of two weeks); WS-P1.5 built (2026-10-28, the owner's request before the tag: a clean installation from GitHub on a second machine, an Apple M3 Ultra with 32 cores — the Quickstart passing as written, the release gate at 1000 seeds passing every step but step 5's rerun of D38's row, which reads 4.50× on 15 workers there, under its 5×, while the ratified rows read 11.10× and 11.35× —, the browser legs from the release machine's Chrome through an SSH tunnel, and every §34.4 category measured there, in `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.1 on a second machine") |

ManyTalk 0.1 implements the reference language — stages 1 to 6 of the specification's sequence under
both executors, Level 0 disabled (§21.1) —; it leaves out Level 0 (ordered speculation, stages 7–8),
replay, public `become:`, unrestricted native integration, describers, persisted non-quiescent
images, parcels, a debugger, platforms other than macOS on Apple Silicon and remote access, each
refused before effect with a test: see the staged-conformance statement in
[docs/conformance.md](docs/conformance.md#the-staged-conformance-statement-of-manytalk-01), of which
the image carries its own copy, `StagedConformance current`. ManyTalk 0.1's §34.4 performance
baseline — every category measured on the release candidate, with the release gate's three checks —
is the section "ManyTalk 0.1: the §34.4 baseline" of `crates/mt-conformance/benches/RESULTS.md` in
the repository. See [docs/roadmap.md](docs/roadmap.md) for scope and exit criteria of every
milestone.

## What is different

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process.
- **Four levels of parallelism.** Implicit ordered speculation (Level 0), futures, structured
  task scopes and parallel collections, and tasks and actors — each with explicit semantics.
- **Values and identities.** `Object` splits into `ValueObject` and `IdentityObject`; value
  equality and hashing are runtime-protected, not application methods.
- **Transactions with execution-state rollback** and safe failure export across abort
  boundaries.
- **Immutable by default.** Temporaries are assign-once bindings unless declared `var`,
  class-side state is sealed after its class's initialisation, and every capture or authority plan
  is one explicit value passed with `under:` — what crosses a process boundary, and who may change
  shared state, is visible in the source (ADR-012 to ADR-014, accepted and
  implemented 2026-10-17).
- **Headless by default.** The image serves its own browser-based tools.

## Quickstart

From a checkout, on macOS with the stable Rust toolchain `rust-toolchain.toml` names (`rustup`
installs it) and Python 3. Every line's expected effect stands beside it; the block is what
`scripts/quickstart-check.sh` runs line by line on a fresh clone (ADR-021 G.5), so it is kept
true.

```sh
cargo build --release                                           # the VM, target/release/manytalk: no dependency is downloaded or built (cargo reads the crates.io index once, for a test-only dependency); seconds to minutes
target/release/manytalk build corpus -o build/kernel.mtimage    # compile the corpus into an image: "… 0 errors, 0 warnings", "boot: Smalltalk bootstrap done", under a second
target/release/manytalk run --eval '3 + 4'                      # evaluate an expression in that image: prints 7
target/release/manytalk run --eval '([ 3 + 4 ] future) value'   # spawn an independent child and await its result (the seeded reference scheduler): prints 7
target/release/manytalk inspect build/kernel.mtimage            # describe the image: versions, segments, classes, primitives, the idle actors it carries
target/release/manytalk verify corpus build/kernel.mtimage      # prove the image matches the sources: "ok: build/kernel.mtimage matches corpus"
target/release/manytalk test                                    # the image's SUnit suite, one process per test under the reference executor: every test passes or is skipped, none fails; seconds
target/release/manytalk test --parallel                         # the same suite on cores − 1 worker threads over one shared heap: the same counts
target/release/manytalk serve                                   # serve the browser tools on 127.0.0.1 and print their URL; type stop to stop
```

Open the printed URL (it carries the per-launch session token), or start the server with
`target/release/manytalk serve --open` to have the default browser open it. The page opens on the
system browser of the live image, which edits it too — save a method, define a package or a class,
change a class's header (classified before it is saved; a descriptor-changing header becomes a new
version of the class), export the Tonel text —, with the workspace, the transcript, the processes
tool, the region and lease inspector and the object inspector behind the other menu items; the
edits live in the running image unless `serve --sources-dir corpus/` writes them back to the Tonel
files ([Getting started](docs/getting-started.md), section 7).
`scripts/check.sh` runs the build, test, lint and documentation gates.

## The release archive

ManyTalk 0.1 for macOS on Apple Silicon also comes as `manytalk-0.1.0-macos-arm64.tar.gz`, built
by `scripts/package.sh` with its SHA-256 beside it (ADR-021 G.1): the `manytalk` binary, a
`kernel.mtimage` built from the `corpus/` it also carries, and this documentation — no installer,
nothing to build.

```sh
shasum -a 256 -c manytalk-0.1.0-macos-arm64.tar.gz.sha256   # "manytalk-0.1.0-macos-arm64.tar.gz: OK"
tar xzf manytalk-0.1.0-macos-arm64.tar.gz                   # unpacks into manytalk-0.1.0-macos-arm64/
cd manytalk-0.1.0-macos-arm64
xattr -dr com.apple.quarantine .                            # only if a browser downloaded the archive: see the Gatekeeper note
./manytalk --version                                        # manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)
./manytalk run --eval '3 + 4'                               # 7 — the image is found next to the executable, no --image needed
./manytalk verify corpus kernel.mtimage                     # "ok: kernel.mtimage matches corpus": the image was built from these sources
./manytalk serve                                            # the browser tools, as above
```

**Gatekeeper.** The archive is unsigned and not notarised (the owner's decision D37, question 15).
A copy that a browser downloaded carries macOS's quarantine attribute, and Gatekeeper then refuses
to run `manytalk` ("cannot be opened because the developer cannot be verified" or "Apple could not
verify …"). Either remove the attribute from the unpacked directory after checking the digest —
`xattr -dr com.apple.quarantine manytalk-0.1.0-macos-arm64`, the line above — or, after the first
refusal, allow it under System Settings › Privacy & Security ("Open Anyway") and run the command
again. A copy fetched with `curl` or `git`, or built from source as above, carries no quarantine
attribute.

`manytalk run`, `test` and `serve` find the image in this order: `--image`, `$MANYTALK_IMAGE`,
`build/kernel.mtimage` in the working directory, then `kernel.mtimage` next to the executable;
with none of them they build one into `build/kernel.mtimage` from `corpus/` in the working
directory or next to the executable. So `./manytalk` works from the unpacked directory and through
a symlink into your `PATH`, and a checkout's `build/kernel.mtimage` still wins inside the
repository. An image is code — see [SECURITY.md](SECURITY.md) before running `manytalk` in a
directory you do not trust.

## Documentation

- [Getting started](docs/getting-started.md) — from a checkout or the archive to the image, the
  browser tools and editing in the browser, futures, structured concurrency and transactions
- [Web tools](docs/web-tools.md) — the system browser and its editing half, the workspace,
  transcript, processes tool, region and lease inspector and object inspector: URL and token flow,
  protocol ops, security headers, one task per connection, writing the sources with `--sources-dir`
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md)
- [Conformance](docs/conformance.md) — how the specification is turned into tests; the
  staged-conformance statement of ManyTalk 0.1 and the release gate
- [Programming-model examples](docs/programming-model/README.md) — the §33.6 examples, each an
  executable class with its narrative
- [Compatibility plan](docs/compatibility-plan.md) — classic behaviour the kernel deliberately
  lacks, and the deferred bridges
- [Glossary](docs/glossary.md) — the specification's vocabulary and ManyTalk's
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)

## License

MIT; see [LICENSE](LICENSE).
