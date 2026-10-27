# Development guide

## Prerequisites

- macOS on Apple Silicon (first target); the Rust code stays portable.
- Rust 1.99 or newer on the stable channel (`rust-toolchain.toml` names the channel with rustfmt
  and clippy; `rustup` installs it), edition 2024.
- Python 3 for the tools in `tools/` and the scripts that run them (standard library only).
- Google Chrome only for the browser checks (`tools/browser_check.py`, the release gate's step 4).
- No Node.js toolchain: the web tools are plain HTML, CSS and ES modules served by the image.

## Commands

| Command | Purpose |
|---|---|
| `scripts/check.sh` | All gates: rustfmt, build, test, clippy, rustdoc, `manytalk lint corpus` (capture plans and boundary captures; since slice WS-C8.2 also the class and package comments and the code-modification primitives' declarations), the conformance-matrix check with the staged-conformance statement's rows (ADR-021 A.2), `tools/docs_check.py` (every relative link in `*.md` resolves, no line begins with `>>`), `web/embed.py --check` (the embedded `WebAssets` up to date), tool tests |
| `scripts/release-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--no-browser] [--with-benches]` | The release gate of ManyTalk 0.1 (ADR-021 J.1), M7's exit as one command around the stage-6 gate, derived from it: step 0 the release binaries (plain and `--features fault-injection` in `target/fi`) and a fresh image in DIR (default `build/release-gate`); 1 `scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build` (the matrix written only at 1000 seeds or more, a rehearsal below runs it with `--dry-run`); 2 the fixpoint `manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel` (built by WS-B6.3); 3 the statement, `manytalk test --filter Conformance-Statement` under both executors and `spec_matrix.py --check`; 4 the browser checks through `tools/browser_legs.py`, every flag but `--cancel`, each leg against its own throw-away `serve --port 0`, the token redacted from every log (`--no-browser` skips them); 5 the baseline present, `tools/baseline_check.py` (`--with-benches` reruns the regression rows under the measuring lock); 6 the clean-machine quickstart, `scripts/quickstart-check.sh`; 7 `scripts/check.sh`; 8 the version line and the CHANGELOG's `## [0.1.0]` heading; 9 `scripts/package.sh --no-build` and the archive's smoke test (built by WS-H1.1); every step built since slice D7.2; `--dry-run` lists the ten steps and runs nothing; each step in its own process group under a wall-clock limit, its log, wall time and peak resident size in the summary; exit 1 when any step failed (docs/conformance.md "The release gate") |
| `scripts/quickstart-check.sh [--warm] [--repo PATH\|URL] [--commit REV] [--fresh-cargo-home] [--keep]` | The README's quickstart verified on a clean machine, the release gate's step 6 (ADR-021 G.5 as amended): clones the repository at the commit (HEAD by default) into a scratch directory, builds with the developer's `CARGO_HOME` read only under `CARGO_NET_OFFLINE=true` and a fresh `CARGO_TARGET_DIR` (`--fresh-cargo-home`: a fresh `CARGO_HOME` with the network allowed), runs the `sh` block under `## Quickstart` line by line under time limits — the `serve` line replaced by one `code.source` and one `eval.evaluate` round trip over the WebSocket and `stop` — and expects every exit status 0; `--warm` runs in the checkout, reusing its `target/` (docs/conformance.md "The release gate") |
| `python3 tools/baseline_check.py [RESULTS.md] [--with-benches]` | The release gate's step 5 (ADR-021 E.1, E.3): the last `§34.4 baseline` section of `crates/mt-conformance/benches/RESULTS.md` names a commit with no change to code, corpus or web since, fills every §34.4 category, and holds the two ratified numbers and the owner's target; `--with-benches` reruns `family_costs --only scaling --runs 3` on a quiet machine under the measuring lock (docs/conformance.md "The release gate") |
| `scripts/stage5-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]` | The stage-5 gate of M5 (ADR-019 Q.6) as one command: the release binaries (plain and `--features fault-injection` in `target/fi`) and a fresh image in DIR (default `build/stage5-gate`), the reference runs, the Rust rows, the parallel soaks over seeds 1..N (default 1000), `conformance_results.py --stage 5 --require-mode reference,parallel --require-soak N` (after the stage-4 count as a dry run; `--dry-run` writes no matrix), the stage plans, `conformance_sync.py --check`, the exit tests `tx_stress`, `shared_cells` and `tx_grants` in release and the interleaving rows over reference seeds 1..300; each step under a wall-clock limit that stops its process group, its log, wall time and peak resident size in DIR; exit 1 when any step failed (docs/conformance.md "The stage-5 gate") |
| `scripts/stage6-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]` | The stage-6 gate of M6 (ADR-020 R.6) as one command, derived from the stage-5 gate: the release binaries and a fresh image in DIR (default `build/stage6-gate`), the reference runs, the Rust rows (F-34.3-059's companion in `tx_rows`), the parallel soaks over seeds 1..N (default 1000) — stage 5's selection with M6's runtime suites (`NestedTransactionTest`, `TransactionalCollectionTest`, `FamilyLitmusTest`, `ChildFailureExportTest`, `TransactionLocalGrantTest`, `FamilyDiagnosticsTest` and `ToolSessionTest`'s family legs), the fault-injection build's with `TransactionalCollectionTest` —, the exit tests `tx_stress`, `shared_cells`, `tx_grants` and `tx_families` and the model check `family_model` at its full bound in release, the interleaving rows of stages 5 and 6 over reference seeds 1..300, the stage plans and the matrix, and last `conformance_results.py --stage 6 --require-mode reference,parallel --require-soak N` after the stage-5 count as a dry run; each step under a wall-clock limit, its log, wall time and peak resident size in DIR; exit 1 when any step failed (docs/conformance.md "The stage-6 gate") |
| `scripts/package.sh [--out DIR] [--no-build]` | The release archive of ADR-021 G.1 (slice WS-H1.1), J.1's step 9 as one command: `cargo build --release -p manytalk`; the version read from `manytalk --version`, which names the archive `manytalk-<version>-macos-arm64.tar.gz`; `python3 web/embed.py --check` (the archive carries no `web/`: the image embeds the browser tools' assets); a fresh image with sources from `corpus/`; the contents under one directory of the archive's name — `manytalk`, `kernel.mtimage`, `corpus/`, `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/`, the sources and documents as the checkout's tracked files (`git ls-files`: nothing untracked travels), nothing else, checked against that list —; the tar.gz without macOS metadata, extended attributes or the packer's ownership, and its SHA-256 beside it in DIR (default `build/release`); then the smoke test in a scratch directory: unpack, `./manytalk --version` (the same line), `./manytalk run --eval '3 + 4'` with no `--image`, no `$MANYTALK_IMAGE` and no `build/` — the image found next to the executable, from the unpacked directory and from an unrelated working directory, nothing built —, `./manytalk verify corpus kernel.mtimage`; exit 1 on any failure, with the commit and a warning for a dirty working tree in the summary; `--no-build` packages `target/release/manytalk` as it is (after a gate that built it); `tools/tests/test_package.py` runs the script over a stub repository (`scripts/check.sh`) |
| `cargo build --workspace` | Build every crate |
| `cargo test --workspace` | Rust-side tests |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | Crate documentation |
| `python3 tools/spec_matrix.py` | Regenerate `conformance/matrix.toml` skeleton and `docs/coverage.md` |
| `python3 tools/spec_matrix.py --check` | Verify matrix against the specification (orphans, missing IDs) and the staged-conformance statement of `docs/conformance.md` against the matrix (ADR-021 A.2: the rows of stages 7 to 9 listed exactly and none `passing`, the withdrawn rows listed exactly, the statement's rows `R-21.1-01..08` present) |
| `python3 tools/docs_check.py [--root DIR] [--allow FILE]` | Every relative link in the repository's `*.md` files resolves (ADR-021 H; gate in `scripts/check.sh`): inline links, images and reference definitions, fragments and queries dropped, URLs and links inside code ignored; `tools/docs_check_allow.txt` names the links the owner owns whose targets are not in the tree yet (today `README.md`'s link to `docs/history.md`, D37 question 11), reported as known failures without failing the check, and reported for removal once they resolve; and no line outside a fenced code block begins with `>>` (slice WS-H1.2): a selector split from its class at a line break (`Behavior` ending one line, `>> addSelector:` beginning the next) renders as a block quote, so the check names the file and line, and the fix moves the line break and changes no word |
| `python3 tools/conformance_sync.py [--sync\|--check\|--report]` | Link `<conforms: 'ID'>` pragmas in `corpus/` to matrix rows; `--sync` flips missing → planned |
| `python3 tools/conformance_results.py RESULTS.json... [--stage N] [--require-mode reference\|parallel\|reference,parallel] [--require-soak N] [--dry-run]` | Record a test run (results schema in `docs/conformance.md`) as passing/failing; `--stage N` is the milestone gate; `--require-mode` fails unless every file declares that `run.mode`, and `reference,parallel` requires both executors to be present, so the worst outcome over both decides each row (the stage-2 gate); several files are ingested together (the stage-2 gate takes the plain build's, the fault-injection build's and the Rust rows' files, and the parallel soak's); `--require-soak N` demands a soak entry with `seeds_run >= N`; a `skipped` test never flips a row |
| `MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows` | Run the Rust-harness conformance rows and write their results-schema entries (`mt-conformance::<module>::<test>`) into the file, merged into an existing one; the matrix links those names by hand (`--test lease_rows` adds stage 4's companion, `--test tx_rows` stage 5's row R-3.4.1-01, over 64 seeds of each executor or `MT_SOAK_SEEDS` in a soak, which recorded itself skipped until WS-A9.4) |
| `python3 tools/stage_plan.py --stage N [--check]` | Report the stage-N conformance plan (`conformance/stageN-plan.toml`; stages 2 to 6 — WS-D4 planned the 75 stage-4 rows in M4's round 1, with the conformance packages' test skeletons; WS-D5 planned the 39 stage-5 rows in M5's round 1, with every row's test skipping until its slices merged — all of them run since WS-A9.4 —; WS-D6 planned the 51 stage-6 rows in M6's round 1 — slice M6.0 had committed the plan empty —, every row's test skipping with `needs <slices> (ADR-020 S)` until its slices merged — all of them run since WS-F4.2, and WS-D6's round 2 reviewed every ambiguity —, and J.5's nine rows flagged `m6b`) per form, package, facility, stream, runtime checkpoint and flag; `--check` fails when it disagrees with the matrix or with the stage's vocabulary; `tools/stage2_plan.py` is `--stage 2` under its original name |
| `python3 -B -m unittest discover -s tools/tests` | Tests of the Python tools (gate in `scripts/check.sh`) |
| `python3 tools/browser_check.py [--two-tabs \| --actor-cycle \| --regions \| --attempts \| --edit \| --inspect] <url> <screenshot.png>` | Drive the served tool page in headless Chrome over DevTools: connection, main menu, evaluation, transcript, the processes tool's Actors section, the system browser down to a method source, console problems, screenshot; `--two-tabs` evaluates in two tabs at once and checks the processes tool lists both connection tasks; `--actor-cycle` creates an actor request cycle from the workspace and checks the Actors section highlights it (a throw-away server only: the actors stay deadlocked); `--regions` checks the region and lease inspector (ADR-018 K): a region and its registrations under *lifecycle*, the generic rendering of lease fields, and from a second tab a lease a scope's child holds and returns — reported unavailable before WS-F3.6, a plain scope watched instead (`regions.complete`) —, and since M5 a shared region (ADR-019 J.9) under *lifecycle* as its manager's tab and a holder's see it, its lease from the second tab and the grant in the lifecycle description its lending doit takes (`regions.shared`; a throw-away server); `--attempts` checks the provisional-attempts view (ADR-019 N): an attempt one tab holds at a checkpoint listed from a second tab under *Provisional attempts* and marked in the processes table, then released from that tab's workspace, the generic rendering, and a transaction waiting at its retry point under a borrow, its access edge in a wait cycle (`attempts.complete`); `--edit` checks the browser's editing half (ADR-021 D.1, D.9: a package and a value class defined from the browser, a method saved with its compile error marked, its change event in a second tab, re-read and removed, Ctrl-I in the editor, the generated method shown derived, the class header classified before its save, the new version created with the old class listed retired and `inspect.object` showing both descriptors, the Tonel export, the class and the package removed; `edit.ok`, `edit.complete` true since slice WS-E8.2); `--inspect` checks the inspector (D.3: a value and an identity object opened, their fields, hashes and kinds, an ID observed on request, a shared region's object readable and another principal's not; `inspect.ok`); Chrome's DevTools port is `MT_DEVTOOLS_PORT` (default 9333), and a check refuses to start while something listens there (`docs/web-tools.md`) |
| `python3 web/embed.py [--check]` | Regenerate (or verify) `corpus/Web-Assets/WebAssets.class.st` from `web/` |
| `cargo test -p mt-boot --test corpus` | Read and compile the whole corpus; fails on any read or compile error |
| `MANYTALK_PHARO_SOURCES=<file> cargo test -p mt-syntax --release -- pharo` | Parser acceptance over the Pharo 12 sources (skipped without the variable) |
| `MANYTALK_PHARO_SOURCES=<file> cargo test -p mt-compiler --test pharo_sources --release` | Compiler property tests over the Pharo 12 sources: under `#classic` every method compiles or fails by policy; ADR-012 §8: every method that compiles is converted in memory and compiles under `#immutable` with zero rejections, bytecode equal up to the reclassified temporaries (prints how many gained `var`, by reason) |
| `cargo test -p mt-boot --test temporaries` | ADR-012 on the corpus: converting it changes nothing, no redundant snapshot plan is left, and every method compiles under `#immutable` to the bytecode of its `--to-classic` form under `#classic` up to the reclassification |
| `MANYTALK_UPDATE_GOLDEN=1 cargo test -p mt-compiler --test golden` | Rewrite the compiler's golden disassembly file after an intended change; then `python3 crates/mt-compiler/tests/golden/to_smalltalk.py` regenerates the golden cases of `Kernel-Compiler-Tests`' `CodeGeneratorTest`, which reproduces them in the image (`--check` tells whether the class is current) |
| `cargo test -p manytalk --test fixpoint [-- --nocapture]` | `verify --fixpoint --package Kernel-Objects` with the debug binary on a fresh image: 0 differences within `scripts/check.sh`'s 60 s (about 12 s; `--nocapture` prints the summary and the wall time), and the command's refusals (an unknown package, `--package` without `--fixpoint`, an image without sources); `cargo test --release -p manytalk --test fixpoint -- --ignored --nocapture` runs the ignored whole-corpus test, the fixpoint over every package under the parallel and the reference executor (about 20 s and 80 s in release; minutes with the debug binary, so `check.sh` does not run it) |
| `manytalk build corpus -o build/kernel.mtimage [--no-sources] [--no-boot]` | Compile the corpus into an image: lower, run `Smalltalk bootstrap` in the shared boot process (ADR-009), save; `--no-boot` writes a pre-boot image |
| `manytalk verify corpus build/kernel.mtimage` | Recompile and compare against the image |
| `manytalk verify corpus build/kernel.mtimage --fixpoint [--package P] [--parallel]` | The bootstrap fixpoint (ADR-021 B.4, B.5; slices WS-B6.2 and WS-B6.3): after `verify`'s checks, every method that has a source — of every class of the image, package by package in load order, or with `--package P` of the classes of P — is recompiled in the image by the in-image compiler (`MethodCompiler`, under the package's temporaries policy) and compared with the method `build` installed — `Recompiler fixpointReport` (`fixpointReportFor: 'P'`), run in a process as `run --eval` runs an expression but without a step budget; each package's methods are compiled by the callbacks of one `parallelCollect:`, which `--parallel` spreads over the parallel executor's workers, the comparison serial —; prints one line per difference, `Class>>selector: <what>: image <x>, recompiled <y>`, with both disassemblies, then `fixpoint: N methods, M blocks, D differences` and the wall time with the executor; exit 1 on a difference, when no class belongs to P, or for an image built `--no-sources`. The whole corpus takes about 20 s under `--parallel` on 15 workers and 80 s under the reference executor in release; the release gate runs `verify corpus <image> --fixpoint --parallel` (step 2) |
| `manytalk run --eval '3+4' [--image PATH] [--seed N] [--parallel] [--workers N] [--secondary-pool N]` | Evaluate an expression headlessly in the image — found in this order (ADR-021 G.1, slice WS-H1.1; `test` and `serve` look the same way, `session::ensure_image`): `--image`, else `$MANYTALK_IMAGE` (a value naming no file is an error, not skipped), else `build/kernel.mtimage` in the working directory, else `kernel.mtimage` **next to the executable** (the directory of `std::env::current_exe`, canonicalised: the release archive's layout, so `./manytalk run --eval '3 + 4'` works from the unpacked archive and through a symlink into `PATH`); when none exists it is built into `build/kernel.mtimage` of the working directory from `corpus/` in the working directory, else from `corpus/` next to the executable — in a process under the reference executor, or with `--parallel`/`--workers N` under the parallel executor (ADR-011 A.2: N worker threads, default cores − 1, over the shared heap); `--secondary-pool N` configures the secondary pool of `Task execute:on: #secondary` (§6.6; N worker threads of its own beside the default pool's under the parallel executor, the reference executor's one worker serves both); `SystemClock sleepMillis:` lasts its duration under either executor (the monotonic clock, ADR-011 notes "WS-K3"); a deadlock prints `deadlock: parked at #x waiting for #y` and exits 1 |
| `manytalk inspect build/kernel.mtimage` | Describe an image: header, segments, classes, primitives, well-known classes, what the boot phase sealed (`sealed: N of M class sides, … class variables, … globals`, ADR-014), the package records `Smalltalk packages` carries (`packages: N (… under a #classic policy)`, ADR-021 C.1, slice WS-B7.1) and the idle actors the image carries (`actors: N`, ADR-017 H; terminated actors do not travel since layout version 4) |
| `manytalk version` (also `--version`, `-V`) | Print `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 8)`: the release version with the image format, bytecode and runtime layout versions this build expects (ADR-021 G.2, slice M7.0) — what a report of an image mismatch (`verify`'s "mismatch: runtime layout version") should quote |
| `manytalk inspect corpus` | Describe a corpus directory: the packages in load order with their temporaries policy (`#immutable` or `#classic`, ADR-012 §6) and class-variables policy (`#classVariables`, ADR-014 §6), classes, methods and requirements, and the class-side variables declared with a form — one line per form, `var` (ADR-014 §2), `local`, `dynamic` and `once` (ADR-021 F.1, slice WS-B7.1), each entry `Class.name` with its rule when it declares one (`ClassSideFormsFixture.Cache := [ Dictionary new ]`) |
| `manytalk convert <dir> [--in-place \| --out DIR] [--to-classic] [--initialised] [--verbose]` | ADR-012 §7 and ADR-014 §6 converter over a corpus or one package: marks `var` on every plain temporary that breaks the assign-once rule or that a closure captures in a re-executed inlined block, and on every class variable or class-side instance variable that a method of its class, a subclass or an extension assigns outside a class-side `initialize`; nothing else; a dry run without `--in-place`/`--out`; `--to-classic` is the inverse (drops markers, expands `\| x := e \|`), `--initialised` folds a scope's first binding statement into `\| x := e \|`; idempotent, the output is re-read and re-analysed before it is written, manifests are never edited |
| `manytalk lint <corpus-dir> [--fix]` | Compiles the corpus as `build` does and reports (`file:line:column: <check>: …`, exit 1 on findings) the capture-plan findings of ADR-012 and ADR-013: `redundant-snapshot` (a literal plan entry that names an immutable binding, or an empty literal plan), `unknown-snapshot` (a name the block does not capture: `InvalidCapture` at run time) and `plan-selector` (a keyword-per-facet selector such as `futureSnapshotting:`, or the specification's M4 forms `fork:borrowing:`, `fork:snapshotting:borrowing:allocating:`, `parallelCollect:allocatingFrom:named:`, `parallelDo:snapshotting:borrowingDisjoint:` and their kin on the structured operations); `--fix` removes redundant names, turns an empty plan into the plain message (`futureUnder: #()` → `future`, `execute: b under: #()` → `execute: b`, `fork: b borrowing: #()` → `fork: b`, …) and rewrites the selectors into the `under:` forms (`futureSnapshotting: n transferTo: r` → `futureTransferTo: r under: n`, `on: b snapshotting: n capacity: c` → `(on: b under: n) capacity: c`, `fork: b borrowing: { q } allocating: { a }` → `fork: b under: q , a`, `parallelCollect: b allocatingFrom: g named: #growth` → `parallelCollect: b under: (AllocationRequest fromLease: g named: #growth)`, `parallelDo: b borrowingDisjoint: r` → `parallelDo: b under: (BorrowRequest exclusiveEach: r)`; compatibility row 31), leaving unknown names, unknown facet keywords and effect-reordering rewrites to the author (exit 1 while findings remain); and `boundary-capture` (slice A13): a block literal sent to a boundary operation (`<boundaryBlock:kind:>`) that captures a `var` cell no literal plan names or `self` of an identity class — the warnings `manytalk build` prints; `scripts/check.sh` requires none in the corpus, and a test of the rejection declares `<expectsBoundaryRejection>`; and three checks of the sources (slice WS-C8.2): `missing-class-comment` and `missing-package-comment` (ADR-021 F.6, `file:line` of the header: a class file or a `package.st` without a comment, CONTRIBUTING.md) and `code-modification-primitive` (C.2, `file:line:column`: a `<primitive:>` declaration of `behaviorInstallMethod`, `behaviorRemoveSelector`, `bindingsSeal`, `classBind`, `classDefine`, `classSeal`, `classUpdate`, `globalAtPut`, `globalRemove` or `valueClassDeclare` anywhere but the class definitions of `Behavior`, `Class`, `ValueClass` and `SystemDictionary`, an extension method included), none with a fix |
| `manytalk test [--image PATH] [--filter TEXT]... [--coverage -o build/results.json] [--seed N \| --seeds A..B] [--timeout S] [--parallel] [--workers N]` | Run the image's SUnit tests (the image found as `run` finds it), one logical process per test under the reference executor (ADR-011 A.1), or under the parallel executor with `--parallel`/`--workers N` (A.2; `run.mode` `parallel`, a seed is a repetition, 10 s per test unless `--timeout`), once per seed; `--filter` is repeatable (a test runs when it matches any); `--coverage` writes the results schema that `tools/conformance_results.py` ingests (`run.mode`, `run.seed`/`run.seeds`, per test `seed` or `seeds_run`/`failed_seeds`, `orders`, `checkpoints`); every failure message names its seed; a deadlock is an `error`; an unhandled `TestSkipped` (`TestCase >> skip:`) is `skipped` with its reason; after each test the `Transcript` service is drained and the actors the test spawned that are still accepting and idle are closed (their records reclaimed, ADR-017 amendment "M4 slice 0") |
| `manytalk serve [--image PATH] [--port N] [--assets-dir web/] [--sources-dir corpus/] [--open]` | Start the image's web server (the image found as `run` finds it) on 127.0.0.1: prints `serving http://127.0.0.1:<port>/?token=…` once and serves the browser tools; `--open` then launches the default browser on that URL through `/usr/bin/open` (off by default: the URL carries the session token, SECURITY.md; ADR-021 G.4, slice WS-E8.1); `--assets-dir` serves the page from disk while developing `web/`; `--sources-dir` grants the working copy the image was built from, whose Tonel files the browser's method saves and removals — and since slice WS-E8.2 its class definitions, header changes, new versions and package definitions — then rewrite (`fileWrite`, ADR-021 D.6; docs/web-tools.md). The listener is an actor (ADR-017 J) under the reference executor whose turns park on their socket operations; sleeps last their duration (the monotonic clock, ADR-011 notes "WS-K3"); a clean stop — a line `stop` or the end of standard input when it is a terminal, a pipe or a socket, or the page's `server.stop` — exits 0; standard input at `/dev/null` (a script's background job) stops nothing, and Ctrl-C ends the process at once. Start a background job of an interactive shell with `< /dev/null` |
| `cargo build --features fault-injection -p manytalk` | A development binary whose `RuntimeFaultInjection failAt:class:operation:nth:during:` installs a governor (production binaries answer `#notAvailable`) |
| `cargo test --release -p mt-conformance --features commit-no-tick --test tx_stress --test shared_cells --test tx_rows --test tx_grants` | The TM's stress, litmus, row and grant tests with every writing commit under ADR-019 D.8's alternative commit clock, `tm::NoTick` (no tick at commit; `mt-authority`'s feature `commit-no-tick`, which `--features mt-authority/commit-no-tick` also gives `mt-interp`'s tests and `manytalk`); without the feature they run under the default, `tm::Tick` |
| `cargo test --release -p mt-conformance --test family_model -- --include-ignored [--nocapture]` | ADR-020 C.8's model check of the family protocol (`stateright`, a dev-dependency of `mt-conformance` only) at its full bound, about 6 minutes and 17 GB at its peak since slice WS-A11.2 added the acceptor's role and the owner's sleep (179 193 347 states; 18 s and 2.6 GB before); without `--include-ignored` the bounded configuration and the seeded defects that `cargo test` runs; `--nocapture` prints each seeded defect's counterexample in ADR-020's terms |
| `cargo test --release -p mt-conformance --test tx_families [-- --nocapture]` | ADR-020 R.4's family harness at the tm level (slice WS-T4.1): families of `mt_process` records driven through `mt_authority::tm` beside ordinary writers, ordinary readers and other transactions — on worker threads with a collector, and step-interleaved on one worker over 100 seeds per layout (10 in a debug build) —, with the exit tests `members_never_see_an_inconsistent_view` (and its negative control) and `readers_never_see_a_family_in_part`; `MANYTALK_GC_STRESS=N` collects every N steps of the seeded runs (default 61); `--nocapture` prints each run's tally |
| `cargo bench -p mt-conformance --bench commit_clock [-- --quick] [--runs N] [--only disjoint,1024] [--kinds cell,stripe] [--ids blocks,per-attempt]` | ADR-019 D.8's measurement over the real `tm` (std only, `harness = false`, not run by `scripts/check.sh`): 8-read/4-write commits — disjoint, over 1 M, 1 024 and 64 shared locations — at 1, 4, 8 and 15 workers with and without the tick, commits per second, aborts and read-version extensions per commit, the wasted work of aborted attempts, and D.8's rule; `--quick` is a smoke run. Every section of the three benches reads the machine's CPU usage (`top`, user + sys) before and after it and marks a reading of 5 % or more, the owner's limit of a quiet machine, for a repeat. Numbers and D.8's decision (the tick stays) in `crates/mt-conformance/benches/RESULTS.md` |
| `cargo bench -p mt-conformance --bench tm_costs [-- --only ordinary,transactional,readers,false-sharing,fixtures]` | ADR-019 D.9's per-access costs of the protocol on the real heap: ordinary and transactional reads and writes of cells, `var` bindings and stripes, commits by location, extensions, reads at 1, 4 and 16 threads, and WS-T2.0's false-sharing probe on the real layout and on the kernel image's fixtures; `CARGO_PROFILE_BENCH_LTO=thin cargo bench …` measures what cross-crate inlining of the heap's accessors would gain |
| `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench tx_costs [-- --base-manytalk PATH --base-image PATH] [--fi-manytalk PATH]` | ADR-019 D.9's measurements on the kernel image: rollback coverage, conflict detection and failure publication as Smalltalk loops through `manytalk run --eval` inside and outside `Transaction atomic:` (each doit times itself; the image is built from `corpus/` next to the binary), an internal retry's rollback and re-entry in-process by logged entry and discarded byte, the reserved-failure path with a release build of the feature `fault-injection` in a target directory of its own, and C.1's dispatch-bound `Plain` loop against another build (e4b4bfb's, in its own target directory) |
| `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench family_costs -- --runs 5 [--only layers,members,reads,recovery,acceptor,witness,heap,scaling,conflict] [--workers 1,2,4,8,15] [--manytalk PATH --image PATH]` | ADR-020 Q's measurements (slice WS-F4.3; `harness = false`, not run by `scripts/check.sh`): through `manytalk run`, `atomicNested:` layers against flattened `atomic:` and a layer's undo-logged write and discard per entry, a member's overhead for an empty body against M4's invocation, a member's reads by where they are answered (own redo, D, P, the base), a doom with its whole-transaction retry, and G.5's program inside `Transaction atomic:` on 1 to 15 workers under windows 0 and 16 (`scaling`; `conflict`: every body incrementing one shared counter); in-process, re-executions counted by attempt ids, an establishment's validation and merge by contribution size, R_est's deduplication, the fold, a family extension, the witness's recording and checks, a relabel and a discard per member by the parent's chunk list, and the space a member's first chunk keeps; every section brackets itself with CPU readings as the other benches do. Numbers in `crates/mt-conformance/benches/RESULTS.md` and ADR-020's Evidence |

## Repository map

```
spec/            normative documents: mission, Foundation Specification, Companion
docs/            development, getting started, web tools, architecture, roadmap, conformance (with
                 the staged-conformance statement and the release gate), glossary, compatibility
                 plan, programming-model narratives, ADRs, generated coverage
tools/           Python, standard library only: spec_matrix.py (the specification's bullets), the
                 conformance tools (conformance_sync.py, conformance_results.py, stage_plan.py),
                 docs_check.py, baseline_check.py, browser_check.py with browser_legs.py,
                 quickstart_check.py; their tests in tools/tests/
conformance/     matrix.toml — requirement ID → stage → test → status; the stage plans
crates/          Rust workspace (see below)
corpus/          ManyTalk sources in Tonel format, one package per directory; PRIMITIVES.md is the
                 interpreter's primitive contract; README.md lists packages and conventions
corpus/Kernel-Compiler
                 the in-image compiler (ADR-021 B.1, WS-B6): the front end mirroring mt-syntax
                 (Scanner, Parser, the ProgramNode tree, PolicyRules, ClassDefinitionReader), the
                 models mirroring mt-bytecode (MethodModel and its parts), the back end mirroring
                 mt-compiler and the verifier (ScopeAnalyser, BindingRules, CodeGenerator,
                 ManifestBuilder, BoundaryRules, BytecodeVerifier, MethodCompiler) and the
                 bootstrap fixpoint (Recompiler); its tests in corpus/Kernel-Compiler-Tests
corpus/System    the system services — Transcript, SystemChangeNotifier and PackageManager, the
                 one writer of code modification (ADR-021 C) —, RuntimeDiagnostics, and
                 StagedConformance, the image's copy of the staged-conformance statement
corpus/Conformance-Statement
                 the statement's tests, one per facility 0.1 leaves out (ADR-021 A.2)
corpus/Kernel-Shared
                 shared storage, shared regions, SharedDictionary, SharedQueue, and the facilities
                 of the class-side forms and caches, WriteOnce and SharedCache (ADR-021 F.1, F.2)
web/             development copy of the browser UI assets, embedded into the image (corpus/Web-Assets,
                 regenerated by web/embed.py); the release archive carries corpus/, not web/
scripts/         check.sh (every gate), the stage gates stage5-gate.sh and stage6-gate.sh,
                 release-gate.sh (the release gate, ADR-021 J.1), quickstart-check.sh (the
                 clean-machine quickstart, ADR-021 G.5), package.sh (the release archive and its
                 smoke test, ADR-021 G.1)
spikes/          throwaway experiments with their own Cargo workspaces; results in RESULTS.md files
```

### Crates (dependencies point downward; traits break cycles)

| Crate | Responsibility | Spec |
|---|---|---|
| `mt-core` | Oop tagging, header layout, IDs, error categories; no logic | §1–2, §4.11.4 |
| `mt-heap` | the shared heap of atomic words with per-worker handles (`SharedHeap`, `Heap`), TLABs and per-attempt chunks with a chunk list per label (ADR-020 A.5), object formats, value completion with the reference-free mark (ADR-016 §2), the safepoint handshake (`handshake`: attention word, per-slot acknowledgement, lent roots), stop-the-world moving GC with its counters (the collections, their pauses, the live words and roots of the last; `RuntimeDiagnostics collections`, ADR-021 E.1), IdTable, image save/restore | §2, §3.2–3.3, §29 |
| `mt-values` | value descriptors, nominal and exceptional equality domains, completion, semantic `=`/`hash` | §1.2–1.10 |
| `mt-ledger` | admission slabs and records, minimal failure representation (24 packed bits, the origin in the handle's `ORIGIN` slot), settlement walkers, fault injection; the lease and scope record types with the inline aggregate (ADR-018 A.5) | §27.6 |
| `mt-authority` | ownership domains, regions, subdivisions and footprints held by id (retired tags, the tag budget; ADR-018 A.7), leases, grant table, transfer/escrow, shared storage, access barrier, boundary validation (`Recipient::Owner`, `validate_result`, `validate_structured`); consumes `Quiescer` | §4, §7 |
| `mt-process` | `Process`, segmented stacks, frames with epochs, contexts, unwinding, cancellation state, dynamic bindings, checkpoints; the attempt record (ADR-019 B.3) with its layers and member link, and the closed-child families (`mt_process::family`, ADR-020 A.2) | §5–6, §8, §17.1 |
| `mt-sched` | the scheduler: process slots and bands, park/wake, the seeded decisions of reference mode, checkpoints and schedule scripts (`mt_sched::schedule`), services and timers, deadlock detection; per-worker deques with batch stealing, spawning into spinning idle workers and the per-pool injection queues of parallel mode, the band-change protocol of `Task priority:`, a secondary pool with workers of its own; implements `Quiescer` (M2 slices 1–2, M2 exit) | §27 |
| `mt-bytecode` | opcode definitions and verifier | ADR-005 |
| `mt-interp` | interpreter loop, send/method cache with code-modification epoch, closures and capture manifests, primitive registry with effect classification, the wait protocol (`Step::Parked`, `Resend`), the executor of both modes (`mt_interp::executor`: the reference loop and the parallel workers' loop with the attention-word safepoint), the session-wide `World`, the concurrency primitives of M2; since M7 the compiled-code primitives of the in-image compiler (`compiledMethodAssemble` and the immutable reads `methodBytecodes`, `methodLiterals`, `methodHeader`, `methodTemps`, `methodDisassemble`), the class-definition primitives (`classDefine`, `classSeal`, `classBind`, `classUpdate`, `globalBinding`, `globalRemove`; ADR-021 C.3), `behaviorInstanceShape`, and `objectId`, `ownerOf`, `collectionStats` and `tagBudget` for the inspector and the baseline (`corpus/PRIMITIVES.md`) | §5–6, §28, §30 |
| `mt-facilities` | the facility primitives joined to the registry after the kernel table: shared storage as versioned cells, transfer units, boundary assessment, the trusted failure encoder (M2 slice 1) with its export projections (ADR-016 §3); endpoints, cancellation capabilities, actors, task scopes, parallel collections, reductions follow | §4.14, §4.17, §7, §9–15, §19.11 |
| `mt-tx` | transaction attempts, undo/redo/read-set, acceptor loop, witnesses, failure export | §16–20 |
| `mt-syntax` | lexer, parser, AST (temporaries with their ADR-012 form), Tonel reader (incl. the package policies `#temporaries` and `#classVariables`, class-side declarations with their form — `var`, `local`, `dynamic`, `once` — and rule, ADR-021 F.1), chunk-format reader | ADR-004, ADR-012, ADR-014, ADR-021 F.1 |
| `mt-compiler` | scope analysis, the assign-once rule (`bindings`), capture manifests, non-local-return analysis, declarative-form validation, codegen with the desugaring of the class-side forms `local`, `dynamic` and `once` to their facilities' `value` and `value:` (ADR-021 F.1), the boundary-capture warnings (`boundaries`), the converter (`convert`, and `class_side` for class-side declarations) and the capture-plan checks of `manytalk lint` (`plans`: redundant and unknown snapshot names, keyword-per-facet selectors and their rewrite) | §6.8–6.9, ADR-004, ADR-012, ADR-014 |
| `mt-net` | sockets, files, clock, entropy on a bounded blocking-service pool; `fileRead` under `--assets-dir` and, since M7, `fileWrite` under `--sources-dir`, whose paths `mt_net::sources` confines to the Tonel files of one directory's packages (ADR-021 D.6) | §27.1, §30 |
| `mt-boot` | corpus → image builder (`plan`: the boot planner, its refusal of a third root of `Object`, the generated `initializeDeclaredBindings`; `lower`: the declarations record's pairs and the package records), verify, inspect; the live lowering into a running image (`live`): `compile_doit_into_image`, `compile_method_into_image` (`compilerCompile`), `assemble_method_into_image` (`compiledMethodAssemble`: a `MethodModel` re-verified by `mt_bytecode::verify_method`, ADR-021 B.2) and `define_class` with `declared` (`classDefine`: a class of any kind, its forms' facilities built into region 0, C.3, C.8) | ADR-005, ADR-009, ADR-021 B, C |
| `mt-conformance` | Rust-side suites: GC stress, randomised scheduling, ledger invariants, injection, SC litmus, model checks; the benches (`tx_costs`, `tm_costs`, `commit_clock`, `family_costs`) with their numbers in `benches/RESULTS.md` | §34.3, §34.4 |
| `manytalk` | the CLI binary: `build`, `inspect`, `verify` (with `--fixpoint`), `run`, `test`, `serve` (with `--open` and `--sources-dir`), `convert`, `lint`, `version`, `help`; the image lookup (`session::ensure_image`, ADR-021 G.1) | — |

## Work streams

| WS | Name | Owns (M7's streams and their files per ADR-021 K in the second sentence) |
|---|---|---|
| A | VM core | mt-core, mt-heap, mt-values, mt-ledger, mt-authority, mt-process, mt-sched, mt-interp. WS-A11 (M7): `mt-interp/src/primitives/system.rs` and the snapshot primitives of `objects.rs`, `corpus/System/RuntimeDiagnostics.class.st`, `mt-authority`'s tables, the collection counters of `mt-heap`, E.4's rules in `mt-core`, `mt-sched` and `mt-authority` |
| B | Compiler, bootstrap, image | mt-syntax, mt-compiler, mt-bytecode, mt-boot. WS-B6 (M7, the in-image compiler): `corpus/Kernel-Compiler/*`, the compiled-code reflection primitives and `compiledMethodAssemble` in `objects.rs`, `Compiler`'s façades, `crates/manytalk/tests/fixpoint.rs`, `verify --fixpoint`; WS-B7 (the forms' compiler side and the package records): `mt-syntax/src/tonel.rs`, `mt-compiler`'s desugaring, `mt-boot/src/plan.rs` and `lower.rs`, `manytalk inspect corpus`'s listing of forms |
| C | Corpus | corpus/*, programming-model docs. WS-C8 (M7): `corpus/System/PackageManager.class.st` and its `CodeChange` values, `SystemChange`'s kinds, `corpus/Kernel-Shared/SharedCache*.class.st` and `WriteOnce`, the class comments every package still lacks, `Examples-ProgrammingModel`'s narratives, `docs/programming-model/`, `docs/compatibility-plan.md`, `corpus/README.md` |
| D | Conformance and fault injection | tools/, conformance/, corpus/Conformance-*, mt-conformance. WS-D7 (M7): `corpus/Conformance-Statement` and `corpus/System/StagedConformance.class.st`, the new legs in `Conformance-Schemas` and `Conformance-ValueEvolution`, `scripts/check.sh`, `scripts/release-gate.sh`, `scripts/quickstart-check.sh`, `tools/docs_check.py`, `tools/baseline_check.py`, the statement's check in `tools/spec_matrix.py`, `tools/tests/*` but `test_browser_check.py`, `docs/conformance.md` |
| E | Web tools | mt-net, corpus/Web-*, web/. WS-E8 (M7): `corpus/Web-Tools/*`, `corpus/Web-Server/HttpServer.class.st`, `web/*`, `web/embed.py`, `tools/browser_check.py` and `tools/tests/test_browser_check.py`, `docs/web-tools.md`, ADR-008's notes, `crates/manytalk/src/serve.rs` (`--open`, `--sources-dir`), `mt-net`'s `fileWrite` |
| F | Concurrency facilities | mt-facilities |
| G | Transactions | mt-tx and the day-one hooks (ADR-006) |
| H | Documentation | README, CHANGELOG, CONTRIBUTING, SECURITY, docs/, ADR index, doc gates. WS-H1 (M7, documentation and the release): `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `docs/development.md` (every stream sending its rows), `docs/architecture.md`, `docs/getting-started.md`, `docs/glossary.md`, `docs/roadmap.md`, `docs/adr/README.md`, `scripts/package.sh`, the image lookup order of `crates/manytalk/src/session.rs` (ADR-021 G.1), the `docs/history.md` question |
| P | Performance baseline | crates/mt-conformance/benches, RESULTS.md. WS-P1 (M7): `sched_costs`, `gc_costs`, the `barrier-stats` feature's counters in `mt-authority/src/barrier.rs`, the experiment branches of ADR-021 E.4, `Cargo.toml`'s profiles |

Cross-stream interfaces are fixed by ADRs before parallel work starts on both sides. In M7
`crates/manytalk/src/cli.rs` is the integrator's: each stream sends its flag's parsing and help
text as a small change, merged in the order ADR-021 K fixes (M7.0 the version line, B6.2
`--fixpoint --package`, E8.1 `--open`, B6.3 the whole-corpus `--fixpoint`, E8.4 `--sources-dir`);
`mt-interp/src/primitives/objects.rs` is split by row between WS-B6 and WS-A11, and the other
shared files are listed in K's "Shared files and the order of integration".

## Conventions

- The specification is the contract; see `CONTRIBUTING.md`.
- One acceptance point per effectful operation: validate → reserve ledger capacity → accept
  atomically under quiescence → settle without allocation.
- No native frame lives across a logical suspension point; every primitive that re-enters
  Smalltalk pushes frames and returns to the interpreter loop.
- Every runtime allocation carries an `AllocationClass` (Application, Admission, Settlement,
  Reporting) so fault injection can distinguish them.
- Standard Smalltalk first: syntax extensions only as shortcuts that desugar to a standard form.
- Temporaries (ADR-012): a plain `| x |` is an assign-once binding — exactly one assignment
  statement at its declaring level, before any read or capture — `| x := expr |` an initialised
  binding (the initialiser is a primary: parenthesise a message, `| x := (a foo: b) |`) and
  `| var x |` a mutable cell. Bindings are captured by copy without a capture plan; a plan names
  `var` cells only (`manytalk lint` reports redundant entries). Every rejection names the fix
  (`declare | var x |`). A package of unconverted classic code declares `#temporaries : #classic`
  in `package.st` (every plain temporary a cell) or is converted with `manytalk convert`; doits
  always compile under `#immutable`.
- One plan per operation (ADR-013): what enters a child beyond its immutable bindings travels in
  one `under:` argument — `[ ... ] futureUnder: #(total)` for a `var` cell, `scope fork: [ ... ]
  under: (BorrowRequest exclusive: footprint)` from M4 — never in a scope, a process or a global.
- Class-side state is constants (ADR-014): bind it in the class-side `initialize`, which runs in
  the boot phase (`Smalltalk bootstrapClasses`) and is sealed afterwards (`bootstrapSeal`); an
  assignment or a reflective store (`classVarNamed:put:`) into it after that fails with
  `ImmutableError`. A declaration may name another form of §4.9.1 before the name (ADR-021 F.1,
  slice WS-B7.1; `[ form ] name [ := rule ]`): `var` (`#classVars : [ 'var Armed' ]`,
  `#classInstVars : [ 'var cache' ]`) only for a cell with a named writer — it stays a shared
  cell, boundary validated (ADR-011 E.3) —; `local` for one value per process (`'local Cache :=
  [ Dictionary new ]'`, a `ProcessLocal`), `dynamic` for a binding of an extent (`'dynamic Current
  := nil'`, a `DynamicBinding`, bound by `Current value: x during: [ … ]` and never stored into)
  and `once` for a value its first reader computes (`'once Default := [ … ]'`, a `WriteOnce`).
  Those three are constants holding their facility: the standard form is the constant used
  through the facility's `value` and `value:`, the plain name its shortcut, compiled to the same
  bytecode (D6), and the boot generates the class-side `initializeDeclaredBindings` that binds
  them before `initialize` runs. No lazy initialisation otherwise; every global binding is
  sealed, and `Smalltalk at:put:` rebinds one as code modification (it advances the
  code-modification epoch and is refused inside a transaction); mutable system state belongs to
  a service, an actor from M3, reached through a sealed reference. Unconverted classic code
  declares `#classVariables : #classic` in `package.st` or is converted with `manytalk convert`.
- The two roots of `Object` (Foundation §1; ADR-021 F.7): a class is a subclass of
  `IdentityObject` or `ValueObject`, never of `Object`; a class-side-only helper with a pure
  protocol is an abstract value class (`#superclass : #ValueObject, #kind : #abstract`), one whose
  protocol is external effects or mutation of its arguments an identity class, and an immutable
  object compared by content a value class (`#kind : #value`, `#fields`, factories over `basicNew`
  and `complete`, no `=`, `hash` or `new` of its own). `Conformance-Execution.ObjectBranchesTest`
  (row `R-1-01`) asserts in the image that `Object subclasses` is exactly the two roots and that a
  class defined at run time under `Object` is refused before effect (`Behavior primDefine:`, slice
  WS-A11.1); the boot planner refuses a third root from WS-B7.1 on, and the D27 boundary-capture
  warning of `manytalk lint` applies to every identity class, which is what the rule buys.
- The compiler enforces the temporaries rule (ADR-012), the corpus passes plans with `under:`
  only (ADR-013; `manytalk lint` reports a keyword-per-facet selector), the boot phase seals
  class-side state and global bindings (ADR-014), and `manytalk lint` requires a comment on every
  class and package and the code-modification primitives declared only by `Behavior`, `Class`,
  `ValueClass` and `SystemDictionary` (ADR-021 F.6, C.2).
- Code modification by tools goes through `PackageManager apply:`, the one writer (ADR-021 C.1):
  one request per change, refused before effect or applied whole, published to
  `SystemChangeNotifier`; the primitives stay individually atomic, so a test's fixture may still
  call `Behavior >> addSelector:withMethod:` directly.

## Debugging and fault injection

- **Reference mode (ADR-011 A.1, M2 slice 1).** `--reference` is the default executor: one
  worker, every scheduling decision drawn from `--seed N` (default 1) — the quantum
  while another process is runnable, the band, the order of simultaneous wakes, the yield at a
  checkpoint no script declares — so a failing run replays from its seed. Under `manytalk test`
  (and the boot phase of `build`) a sleep ends on a virtual clock, as soon as nothing else can run
  and no service operation is pending, so sleeps replay with the seed and cost no time; `run` and
  `serve` sleep in real time on the monotonic clock, as the parallel executor does (ADR-011 notes
  "WS-K3"). `--seeds A..B` runs each selected test once per seed and reports the worst outcome;
  `--band-weights a,b,c` sets the weighted round-robin of the three bands (default `1,4,16`);
  `--ledger-children N` and `--ledger-endpoints N` set the admission-ledger capacities (defaults
  65536 and 16384), and
  `--mailbox-capacity N` the default capacity of a mailbox spawned without one, which admits by
  rejecting (default 1024; Foundation §15.10, slice A14; `capacity: #unbounded` opts out),
  `--ledger-actors N` the actor table's (default 4096, ADR-017 A.2): the actors that exist at
  once, since a terminated actor's record is reclaimed once nothing refers to it (ADR-017
  amendment "M4 slice 0"); `manytalk test` closes the actors a test leaves idle when it ends, so
  their records are reclaimed too; `--ledger-leases N` and `--ledger-aggregates N` set the
  capacities of lease records (default 16384) and of scope records with their aggregates (default
  4096; ADR-018 A.5), which bound the leases and the structured operations alive at once;
  `--orec-stripes N` sizes the session's striped orec table (a power of two from 16 to 2²⁸,
  default 2¹⁸ = 2 MiB; ADR-019 D.1), allocated when a session is wired: the orecs of region 0's
  slots, class-side `var` slots and byte and word units since WS-T2.2;
  `--speculation-window N` how many positions past a closed-child family's frontier may run
  ahead inside a transaction as candidates (ADR-020 J.2; default 16, the drivers' claim chunk; 0
  runs every member after its predecessors, M6a's serial readiness; read since slice WS-F4.2,
  and `RuntimeDiagnostics speculationWindow` answers it);
  `--timeout S` bounds one test by the wall clock (no limit by default in reference mode: a
  parked test is reported as `deadlock: parked at #x waiting for #y` at once and a runaway one
  exhausts the step budget); what a test that did not settle left running is cancelled before the
  next seed, and the test's remaining seeds are skipped should some of it outlive the cancellation
  by the time limit (`docs/conformance.md`).
- **Parallel mode (ADR-011 A.2, M2 slice 2).** `--parallel` (or `--workers N`) runs N worker
  threads — default cores − 1 — over one shared heap: per-worker TLABs, a stop-the-world
  collector under the safepoint handshake, per-worker deques with batch stealing, spawns handed
  to spinning idle workers, idle workers that poll briefly and then sleep until a push wakes one
  of them, the real clock. Nothing is drawn from the seed (a seed labels a repetition),
  installed scripts are honoured, a suspected deadlock is confirmed with the world stopped, and a
  test is limited to 10 s by default. `--secondary-pool N` adds a secondary pool with N workers
  of its own (`Task execute:on: #secondary`). A parallel failure reproduces as a loop: `manytalk
  test --parallel --seeds 1..5000 --filter Class>>testSelector`. The 1000-seed soaks of the
  stage-2 and stage-3 gates are in `docs/conformance.md` (the stage-3 selection adds the actor
  suites; since M4 slice 0 it runs at the default `--ledger-actors`, the records of terminated
  actors being reclaimed, and since WS-K2 its time is linear in the seeds); the futures
  benchmark of ADR-011 Evidence ("M2 exit measurements") measures scaling.
- **GC stress.** `MANYTALK_GC_STRESS=N manytalk test ...` collects at every N-th allocation of
  each worker, in either mode, with a full world stop each time (`N=1`: at every allocation). In
  a debug build `SharedHeap::set_slot` asserts that a stored reference lies in the active space,
  so a Rust local that held an oop across a GC point (an allocation, a quiescence, a park) panics
  where it is stored. Slow: run it per package (`--filter Conformance-Transfer`).
- **Ledger watch.** `MANYTALK_LEDGER_WATCH=1 manytalk test ...` prints, after each test seed,
  `ledger watch: <test> [seed n] left k endpoint record(s) live (pending, ready, abandoned)` when
  the seed ended with more live endpoint records than it began with — how a test that leaks a
  record is found in a soak instead of the later test that asserts none is live. A record a late
  producer frees afterwards shows up too; a leak is one that stays.
- **Checkpoints and scripts.** `Checkpoint reach: #name` is arrive-and-hold; a `ScheduleScript`
  (`corpus/System`) installed through `TestCase >> runSchedule:during:` forces an order; names
  bound to a role (`checkpoint:for:`, `thread:sequence:`) constrain only the process whose name
  is the role, and `checkpoint:for:occurrence:` only the role's *n*-th arrival there (any
  process's with a `nil` role; ADR-018 I), so a script can hold the third turn of an actor or the
  second callback of a collection. `RuntimeDiagnostics checkpointTrace` is the pass trace of the current test, the
  oracle two runs of one seed must agree on; the parallel executor records it only once a test
  clears the trace or installs a script (the test runner does both), so an unscripted run reads no
  clock at its passes (`Scheduler::records_trace`, ADR-021 E.4 d); `RuntimeDiagnostics processes` and `ledgerCounts`
  are the §31 diagnostics.
- **Debug guards.** `mt_core::no_alloc::NoAllocZone` is armed by the ledger during settlement;
  in debug builds the global allocator (`mt_heap::guard`) and `Interpreter::alloc` panic on an
  allocation inside it, so `cargo test` proves §27.6.8. `Heap::set_gc_stress` collects at every
  allocation (the interpreter's hand-built tests run under it).
- **Fault hook (ADR-011 G).** `mt_ledger::check(point, class, operation)` is the hook the runtime
  calls before an allocation on behalf of an obligation (`Ledger::check` also logs the attempt for
  the exhaustion rows); it is a no-op unless the cargo feature `fault-injection` is enabled
  (`cargo test -p mt-ledger --features fault-injection`, `cargo test -p mt-interp --features
  fault-injection`, `cargo build --features fault-injection -p manytalk`), in which case
  `mt_ledger::set_governor` installs a `FaultGovernor` — `mt_ledger::CountingGovernor` with its
  `(point, class, operation)` filter — process-wide; the corpus form is `RuntimeFaultInjection
  failAt:class:operation:nth:during:`, which installs it for the block's extent and answers
  whether it fired. Production images are built without the feature and the primitive answers
  `#notAvailable`.
