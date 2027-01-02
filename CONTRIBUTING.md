# Contributing to ManyTalk

## Taking part

Questions, reports and suggestions are welcome from everybody: open an
[issue](https://github.com/bojingler/ManyTalk/issues) or start a
[discussion](https://github.com/bojingler/ManyTalk/discussions). A weakness of security goes to the address in
[SECURITY.md](SECURITY.md) instead.

The code itself is changed by the project's own people only: at GitHub, a pull request can be opened by collaborators alone. That
does not rule out that you become one. If you would like to contribute, say so in a discussion, and what you have in mind.

What follows is for whoever changes ManyTalk.

## The specification is the contract

`spec/foundation_specification.md` and `spec/companion.md` define the language. Code implements
them; it does not reinterpret them. When the implementation and the specification disagree, the
disagreement is raised explicitly: either the code changes, or a specification revision is
proposed, recorded in `CHANGELOG.md` under "Specification" and in an ADR.

Every normative requirement has a stable identifier in `conformance/matrix.toml`
(see [docs/maintain/conformance.md](docs/maintain/conformance.md)). A change that implements a requirement adds or
updates the test that carries its `<conforms: 'ID'>` pragma and flips the matrix row.

## How work is organised

- **Milestones and rounds** follow the specification's own implementation sequence (§34) and
  [the engine plan](docs/maintain/archive/engine-plan.md); what comes next, in order, is in
  [docs/maintain/roadmap.md](docs/maintain/roadmap.md), each one's scope and exit criteria in its ADR, and the
  administrator's decisions, cited by number (D45), in [docs/maintain/decisions.md](docs/maintain/decisions.md).
- **Work streams** own crates and corpus packages; see
  [docs/maintain/development.md](docs/maintain/development.md). Cross-stream interfaces are fixed by ADRs first.
- **Architecture decision records** in `docs/maintain/adr/` record every load-bearing decision with
  status Proposed, Accepted or Superseded. Changing a layout described in the architecture
  ([docs/understand/architecture.md](docs/understand/architecture.md), an index of its twelve parts in
  `docs/understand/architecture/`) requires a new or amended ADR.
- **Documentation is part of done.** A change that adds, changes or removes behaviour updates the
  relevant documents in the same change: `CHANGELOG.md`, `docs/maintain/roadmap.md`,
  `docs/maintain/decisions.md` for an administrator's decision, the architecture part that describes it
  (`docs/understand/architecture/`), rustdoc, corpus class comments, and `docs/use/cli.md` for a command, an
  option, an environment variable or a measuring feature's command-line effect. Generated documents
  (`docs/maintain/coverage.md`) are never hand-edited.
- **The documents have four layers** (D264, D268), and a page belongs to one: `docs/learn/`, short steps that build on each other;
  `docs/use/`, references to look up; `docs/understand/`, why it is as it is; `docs/maintain/`, the records. The first three describe
  the present, without dates, decision numbers or work slices, and each fact has one home, to which other pages link. The skills in
  `claude-code/` and `tessera/claude-code/` are no layer of them: they are made for a coding agent and keep their dense form.
- **So are the pages for readers:** `README.md`, `SECURITY.md`, `docs/understand/what-is-different.md` and the four pages on why (`ownership.md`, `processes.md`, `transactions.md`,
  `errors-and-restarts.md` there),
  the steps in `docs/learn/`, `docs/use/installing.md`, `docs/use/language.md`, `docs/use/language/`, `docs/use/library.md`, `docs/use/library/`,
  `docs/use/glossary.md`, `docs/use/web-tools.md` and `docs/use/web-tools/`,
  `docs/use/claude-code.md` and `docs/use/claude-code/`, `docs/use/compatibility-plan.md`, `docs/understand/programming-model/`, `corpus/README.md` and the
  skills in `claude-code/`. Checks run the examples of the skills, of the steps, of the references of the language and the library, and of the four pages on why
  (`tools/page_examples.py`), and refuse dates, decision numbers and the like there (`tools/docs_check.py`); nothing reads what
  the pages say. Whoever writes an entry under the CHANGELOG's
  Added, Changed or Removed therefore searches these pages for the names, numbers and defaults that the
  entry changes, and for the overview that would now lack it, and repairs them in the same change.
  Before a release they are read whole ("The release", step 2).

## Gates

`scripts/check.sh` must pass before a change is considered complete:

- `cargo fmt --all --check`
- `cargo build --workspace`
- `cargo test --workspace`, since M9 with the model check of broader Level 0's chain at its small
  bound among them (`level0_chain_model`; ADR-028 N.3, N.5)
- `cargo clippy --workspace --all-targets -- -D warnings`, and again over the measuring features
  no release ships: `barrier-stats` over `mt-authority` and `manytalk` (ADR-021 E.4 a),
  `level0-stats` over `mt-interp` and `manytalk` (slice WS-L1.5), `level0-trace` over `mt-interp`,
  `mt-facilities` and `manytalk` (ADR-028 K.2) and `placement` over `mt-heap`, `mt-interp` and
  `manytalk` (ADR-025 H.4, H.5)
- `cargo clippy --workspace --all-targets -- -D warnings` for `x86_64-pc-windows-msvc` and
  `aarch64-pc-windows-msvc`, with the default features and with `--all-features`, and `cargo doc`
  for `x86_64-pc-windows-msvc` (ADR-024 A.5): the Windows version compiles and lints on the Mac at
  every check. A contributor installs the two targets once, `rustup target add
  x86_64-pc-windows-msvc aarch64-pc-windows-msvc`; building ManyTalk needs neither, and on Linux the
  check runs without them and says at its end that it left this step out
- `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS="-D warnings"`
- `manytalk lint corpus` (no capture-plan findings and no boundary captures: a block literal sent
  to a boundary operation that captures a `var` cell no plan snapshots or a process-owned `self`;
  a test of the rejection itself declares `<expectsBoundaryRejection>`; and the checks of the
  sources ADR-021 F.6 and C.2 add: `missing-class-comment` and `missing-package-comment` — every
  class file and every `package.st` carries its comment — and `code-modification-primitive`, a
  code-modification primitive declared anywhere but the definitions of `Behavior`, `Class`,
  `ValueClass` and `SystemDictionary`)
- `manytalk test --level0 --filter Conformance-LevelZero` under both executors over a freshly built
  image (ADR-022 K.5): restricted Level 0's tests, which run only under the flag; since M9 the same
  under `--level0=broad` (ADR-028 N.5): broader Level 0's stage-8 tests, which run only under that
  value
- `manytalk test` over the whole image suite under both executors, on the release binary (slice
  WS-K14): the suite's per-test limits are too short for the debug binary
- `tools/spec_matrix.py --check` (no orphaned or missing conformance IDs, and the
  staged-conformance statement's rows as the matrix has them, ADR-021 A.2: since M9 its list of the
  rows of stages 7 and 8 exactly those, each `missing`, `planned` or `passing` behind the flag, and
  its lists of what is left out and of the known deviations exactly what the rows of stages 9 and 10
  await, none `passing`; ADR-022 A.3, ADR-028 A.4)
- `tools/docs_check.py` (every relative link in a `*.md` file resolves, but for the administrator's
  links that `tools/docs_check_allow.txt` names, none today, and no line outside a fenced code block
  begins with `>>`)
- `tools/cli_doc_check.py` (`docs/use/cli.md` names every command, option, environment variable and
  feature of the `manytalk` command line, and none it no longer has)
- `tools/architecture_check.py` (every tracked file is in a part of `docs/understand/architecture/` or in
  the index's exemptions, every entry names a file, and each commit since `origin/main` that
  changes a part's module changes that part or carries `Architecture: unchanged (reason)`; D194)
- `web/embed.py --check` (the image's embedded copy of `web/` is current)
- `python3 -B -m unittest discover -s tools/tests` (the Python tools' tests)

The same checks run at GitHub, in parts, for every push to `main` and every pull request
(`docs/maintain/development.md`, "The checks at GitHub"). `scripts/check.sh --part NAME` repeats one of them.

## The release

A release is a milestone's close, or a round's end that the administrator names one, turned into a
tag and an archive (ADR-021 G and J; the first was ManyTalk 0.1, version `0.1.0`, decided by the
administrator, D37; the second ManyTalk 0.2, version `0.2.0`, ADR-022 M as the administrator's
decision D47 amends it; the third ManyTalk 0.2.1, version `0.2.1`, at the end of the round "the
platform levers", ADR-026 D (a) as the administrator's decision D62 chose it; the fourth ManyTalk
0.2.2, version `0.2.2`, at the end of the round "the levers' follow-ups", ADR-027 E (a) as the
administrator's decision D69 chose it; the fifth at M9's close, ManyTalk 0.3.0, version `0.3.0`,
ADR-028 P.1 as the administrator's decisions D74, item 9, and D76 took it; the sixth at the end of
the collector's build, ManyTalk 0.4.0, version `0.4.0`, ADR-032 H as the administrator's decision
D94, question 11, took it; the seventh at the end of the sliding compaction's build, ManyTalk
0.5.0, version `0.5.0`, ADR-034 F.3 as the administrator's word of 2026-11-20 took it; the eighth
at the end of stage C's build, the frozen code region, ManyTalk 0.6.0, version `0.6.0`, ADR-033
H.3 as the administrator's decisions D136 and D148 took it, with the MCP commands as a preview; the
ninth, MCP's own release, ManyTalk 0.7.0, version `0.7.0`, ADR-035 I as the administrator's
decisions D136, question 4, and D153 took it, with the method cache of two ways; the tenth, the
JIT's release, ManyTalk 0.8.0, version `0.8.0`, ADR-036 F as the administrator's decisions D163,
D164 and D167 took it, with the JIT on by default under the parallel executor; the eleventh, the
0.8 series' patch release, ManyTalk 0.8.1, version `0.8.1`, as the administrator's decision D181
took it, with round L's first library slices and the size audit's fixes; the twelfth, the series'
second patch release, ManyTalk 0.8.2, version `0.8.2`, as the administrator's decision D198 took
it, with the process-local young space behind `--low-latency`, the idle trigger and the size
audit's next fixes; the thirteenth, ManyTalk 0.9.0, version `0.9.0`, as the administrator's
decisions D198 (2), D201 and D204 took it, with image format 2, the hashed symbol table and method
dictionaries of ADR-038 and ADR-039, and the low-space signal; the fourteenth, the 0.9 series'
patch release, ManyTalk 0.9.1, version `0.9.1`, as the administrator's decision D213 took it, with
`ensure:` and cancellation as §8.3 has them and the defects its reviews found; the fifteenth, the
series' second, ManyTalk 0.9.2, version `0.9.2`, as the administrator's decision D215 took it, with
the defects that a comparison of the specification with the code found; the sixteenth, the series'
third, ManyTalk 0.9.3, version `0.9.3`, as the administrator's decision D217 took it, with more of
them, in children, lent storage and waiting accesses above all; the seventeenth, ManyTalk 0.10.0,
version `0.10.0`, as the administrator's decisions D221 and D241 took it, with the changes to the
Foundation, image format 3 and a full baseline of its own; the eighteenth, the 0.10 series' patch
release, ManyTalk 0.10.1, version `0.10.1`, as the administrator's decision D258 took it, with the
faults of isolation that the review of 0.11's first part found; the nineteenth, the series'
second, ManyTalk 0.10.2, version `0.10.2`, as the integrator's decision D260 took it, with a recursion
without an end and a number too large for `bitShift:` that no longer end the program; the twentieth,
ManyTalk 0.11.0, version `0.11.0`, as the administrator's decision D259 and the integrator's D262 took it,
with TESSERA in the repository, loans of parts, image format 4 and a full baseline of its own; the
twenty-first, ManyTalk 0.11.1, version `0.11.1`, as the administrator's decision D275 took it, with repairs alone; the twenty-second, its second, ManyTalk 0.11.2, version
`0.11.2`, as the administrator's decision D280 took it, with four repairs; the twenty-third, its third,
ManyTalk 0.11.3, version `0.11.3`, as the integrator's decision D286 took it, for what is saved):

1. **The gate.** `scripts/release-gate.sh --seeds 1000` (WS-D7, WS-D8, WS-D9, WS-H6.2, WS-RC1,
   WS-FC4; ADR-021 J.1, ADR-022 K.4, ADR-028 N.4, ADR-032 G.4, ADR-034 E.4, ADR-033 G.8) passes on the release candidate
   with every step green: the stage-6 conformance gate over both executors, since M8 the stage-7
   gate on its results (step 1b), since M9 the stage-8 gate on both (step 1c), since 0.4.0 the
   collector's correctness checks at the machine's copy-thread counts (step 1d: the heap's tests at
   every count, the suite under both executors at every count, GC stress, the aligned comparison
   against the oracle, C.3's determinism test and an oversubscription soak; since 0.5.0 also the
   sliding compaction's, every collection compacting; since 0.6.0 the frozen code region's
   verifiers at the machine's counts, and every aligned comparison and determinism test with the
   region formed and at `off`), since 0.8.0 the JIT's (the parallel runs with the JIT as it ships,
   beside a soak and its fault-injection run, the fixpoint and the statement at `--jit off`, and
   step 3's check of the JIT's default), the bootstrap fixpoint, the
   staged-conformance statement under both executors without the flag and under `--level0` and
   `--level0=broad`, the browser checks, the §34.4 baseline measured on that candidate, the README
   quickstart from a fresh clone, `scripts/check.sh`, the version and the archive. The stage-7 gate, `scripts/stage7-gate.sh`
   (ADR-022 K.4; slice WS-D8.2), runs every row of stages 1 to 6 with the flag off, the suite and
   `Conformance-LevelZero` with `--level0` under both executors, and `tools/level0_diff.py`, which
   fails when a test's outcome or failure message under the flag differs from the reference
   executor's without it; the release gate runs it with `--skip-stage6 --stage6-out`, on the stage-6
   gate's results of its step 1. The stage-8 gate, `scripts/stage8-gate.sh` (ADR-028 N.4; slice
   WS-D9.3), adds what `--level0=broad` asks: every row of stages 1 to 7 through the stage-7 gate
   inside it, the suite and `Conformance-LevelZero` with the example `Example20Level0SuffixRecovery`
   under both executors with the flag's value `broad`, the fault-injection and one-worker runs, and
   `tools/level0_diff.py` over its outcomes, its workloads and the trace check of the recorder's log
   (ADR-028 K.2); the release gate runs it with `--skip-stage7 --stage7-out --stage6-out`, on the
   results of steps 1 and 1b. The release gate runs on a machine with Chrome installed and a free
   `MT_DEVTOOLS_PORT` for the browser checks, and with `--with-benches` under the measuring lock
   `MT_MEASURING_LOCK`, so that the baseline's regression rows are measured again on a quiet
   machine, step 5's rerun since M9 unbracketed (`--brackets off`; ADR-028 M row 4d) and since 0.9
   with the JIT on, the arm the checks bind, as the release ships (`MANYTALK_JIT=on`; D206; in the
   0.8 series the JIT off, D172); a rehearsal
   runs `--seeds 100`, and `--dry-run` lists the thirteen steps with their commands and limits
   (`docs/maintain/conformance.md`, "The release gate"). Since slice WS-K22 the gate runs the same steps in
   phases — the short ones first, then the three stage gates' runs and step 1d side by side (one
   step that runs cargo at a time), their judging in order, `scripts/check.sh` and the archive, and
   last the baseline's rerun —, and `scripts/check.sh` runs its test binaries side by side within
   three quarters of the memory, beside the clippy runs, the Python checks and the reference legs
   (`docs/maintain/development.md`, "How the checks run side by side"). Between releases `scripts/check.sh`
   and the stage gates are what every merge keeps green.

   **Measuring** (ADR-021 E.2, ADR-022 G.2). A number the release states is measured on a quiet
   machine — total CPU usage below 5 % in the second sample of `top -l 2 -n 0 -s 2` — under the
   measuring lock, the medians of 5 runs; every run is bracketed by CPU readings, and a run read at
   5 % or more is repeated, kept and marked when its repeat reads so too; two settings — the flag on
   and off in one binary, or two builds — alternate run by run, two builds compiled from sources at
   paths of the same length (a binary embeds its sources' paths, which alone moved C.1's loop by 0.5
   to 1.4 %, ADR-022's notes of slices L1.3 and P2.2); every table names its commit, binary, command
   and conditions; and the regression checks bind the release machine, a rerun elsewhere being data
   (the administrator's decision D39). Since ADR-026 (C.1; the administrator's decision D61) every
   change a round carries is measured over two code layouts: L0, the commit as Cargo builds it, and
   L1, the same commit with `-C metadata=placement-N`, N the machine's seed
   (`tools/platform_study.py seed`: 1 on the release machine and on the administrator's Windows
   machine), the builds alternating run by run; a change is kept by A.1's rule over both layouts
   (`tools/platform_study.py keep`), and from 0.2.1 on every baseline row carries its reshuffle
   beside it, the checks unchanged (C.2). Every row is measured after the version's bump, which
   re-lays out the one-unit build (ADR-027's finding P5.5-1; ADR-028 L.3), so the close's baseline
   is taken on the candidate that carries the release's version. A change confined to Windows is not
   measured on the release machine: `tools/platform_study.py same-code --build base=MAIN --build
   lever=BRANCH --builds DIR` shows that the release `manytalk` built from the branch has main's
   code there — the same code sections, symbols, hot offsets and image (ADR-027 A.1, C.7) —, and
   should any of them differ the change is not Windows-only: the leak is removed, or the release
   machine's rows are measured. A measured build contains the measuring kit, since each build's
   benches are its own commit's. A timing taken outside these rules is data, never a measurement.
   **Advisories** (ADR-007, "The rule for a change and for advisories"). Before the gate somebody asks for the known
   security holes of every third-party package in `Cargo.lock`: `cargo deny check advisories`, or GitHub's advisory
   list with each package and its version (`gh api /advisories`, `ecosystem=rust`, `affects=NAME@VERSION,…`), beside
   a version that is known to be affected, so that an empty answer means something. The date and the result go into
   the release's entry in `docs/maintain/decisions.md`. A package that is affected is updated first. Read on 2026-12-27 for
   `main` with TESSERA: 116 packages, none affected.
   **The update from the last release.** Before the gate, running groups of TESSERA are updated from the last published version to
   the candidate, one process after another, on macOS and on Windows, and must lose nothing:
   `python3 -B tessera/tools/update_run.py --old DIR`, two to three minutes; its last line begins `update_run: 12 cases, 0 failed`
   ([the page](tessera/docs/update-run.md) says how DIR is made). What a machine that has run the new version can't do any more, such
   as going back, stands in the CHANGELOG.
2. **The documents.** `CHANGELOG.md` cuts `## [x.y.z] - <date>` from `[Unreleased]` — Added,
   Changed, Removed, Fixed, since 0.6.0 Security, Specification, a *Known limits* subsection, and
   an empty `[Unreleased]` above it (ADR-021 G.6) —, `SECURITY.md`'s "Supported versions" names the
   series, `docs/use/releases.md` gets the release's line and `docs/maintain/roadmap.md` closes the milestone,
   somebody who did not write them reads the pages for readers whole against the CHANGELOG's sections since
   the last such reading ("How work is organised"),
   `docs/maintain/adr/README.md` records the milestone's or the round's ADR as accepted (ADR-021 for 0.1,
   ADR-022 for 0.2, ADR-026 for 0.2.1, ADR-027 for 0.2.2, ADR-028 for 0.3.0, ADR-032 for 0.4.0,
   ADR-034 for 0.5.0, ADR-033 and ADR-035 for 0.7.0 at the administrator's acceptance, D157;
   ADR-036 for 0.8.0 at J0's go, before its build, D167; none of its own for 0.8.1, D181; for 0.8.2
   ADR-037, the young space's, accepted before its build, D193; for 0.9.0 ADR-038 and ADR-039,
   accepted before their build, D201; none of its own for 0.9.1 to 0.9.3, D213, D215, D217; for 0.10.0
   ADR-040, ADR-041 and ADR-042; none of its own for 0.10.1, D258, and 0.10.2, D260; for 0.11.0
   ADR-T01; none of its own for 0.11.1 to 0.11.3, D275, D280, D286), and
   the toolchain of the release build (`rustc --version`) is recorded in the CHANGELOG section and
   the baseline (G.3). Should that toolchain not be the one `tools/third_party_notices.toml` names —
   `scripts/check.sh` warns, the release gate's step 0 fails, `scripts/package.sh` refuses —, the
   list is refreshed before the gate as its header says: `python3 tools/third_party_notices.py
   refresh --cargo-lock <library/Cargo.lock at the toolchain's commit>`, then `check --all`, and
   the crates the toolchain's records lack go into its supplement (D154); the refresh regenerates
   the repository's `THIRD-PARTY-NOTICES.txt` beside `LICENSE` (or `python3
   tools/third_party_notices.py combined` does, once the list is complete), which is committed with
   the list, `scripts/check.sh` failing while the tracked file is not what the generator writes
   (D161).
   `[workspace.package] version` is the version `manytalk --version` prints with the image format,
   bytecode and runtime layout versions beside it (G.2).
3. **The archive.** `scripts/package.sh` builds the release binary, a fresh image with sources
   and the archive `manytalk-<version>-macos-arm64.tar.gz`, on Windows `manytalk-<version>-windows-x86_64.zip`
   and on Linux `manytalk-<version>-linux-x86_64.tar.gz`
   — `manytalk`, `kernel.mtimage`,
   `corpus/`, `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/`, `spec/`,
   `claude-code/`, `CREDITS.md` and this file, the tracked files of a clean checkout, and since 0.7.0
   `THIRD-PARTY-NOTICES.txt`, generated for the binary from the toolchain's copyright records by
   `tools/third_party_notices.py`, which refuses a binary that links a crate the notice would not
   cover (D154), and nothing else, every relative link of its Markdown resolving inside it — with
   its SHA-256 beside it, and smoke-tests it in a scratch directory (unpack, `./manytalk
   --version`, `./manytalk run --eval '3 + 4'` with the image found next to the executable,
   `./manytalk verify corpus kernel.mtimage`, the notice beside `LICENSE`; G.1, J.1 step 9;
   `docs/maintain/development.md`). The binary is built with the flags of `scripts/release-flags.sh`, as the gate
   builds it, and the script refuses a binary or an image that names a directory of the machine that built
   it (G.1's amendment of 2026-12-28). On Linux it builds in a container of an older system, and needs Docker for that
   (G.1's amendment of 2027-01-01; [the package for Linux](docs/maintain/development.md#the-package-for-linux)); before a
   release the workflow `package` at GitHub makes the archive too and tries it in four distributions. The archive is unsigned and not notarised (D37, question 15): the
   Gatekeeper note of `docs/use/installing.md` tells its user what to do.
4. **The tag.** After the administrator accepts the release's record as built, the integrator tags
   the release commit `v<version>` and publishes the release on GitHub under that tag, with the archives
   for macOS, Windows and, from 0.12 on, Linux, and their `.sha256` files. The repository is public (D162). `SECURITY.md` names
   the security contact (D41; G.7 as amended).

## Conventions

- Rust edition 2024; `unsafe` only in the crates that opt in at crate level, `mt-core`, `mt-heap`
  and `mt-platform` — the platforms' foreign calls behind safe wrappers: Windows' since D52, and
  since D94 the collector's on macOS and Linux too, the copy threads' placement, the machine's
  memory and the pages a heap gives back (ADR-007 as amended by D52 and D94; ADR-024; ADR-032
  D.8) —, each block with a `// SAFETY:` comment. Another crate calls a
  platform's functions through `mt-platform`'s wrappers, never `unsafe` of its own.
- Code for one processor architecture (`cfg(target_arch = …)`) keeps every arm compiled by
  `scripts/check.sh` — its Windows step compiles `x86_64` and `aarch64` — and its ADR names the
  arms (ADR-024 D.4, point 2); the workspace has none today.
- A `compare_exchange_weak` stands in a loop that retries on failure: on ARM64 without the ARMv8.1
  atomics — Windows' default instructions, which a build that bypasses `.cargo/config.toml` gets —
  it may fail spuriously (ADR-024 D.4, point 5). All twelve do today (`mt-heap`'s `gc_par.rs`,
  the parallel copy's, three times and `space.rs` twice, `mt-platform`'s `windows.rs` twice,
  `mt-authority`'s `tables.rs` twice, `mt-interp`'s `level0_predictor.rs`, a bounded retry,
  `mt-ledger`'s `lib.rs`, `mt-values`' `domain.rs`).
- Every crate has a `//!` crate-level comment naming the specification sections it implements
  and the invariants it maintains.
- Every corpus class has a class comment; every package a package comment (`manytalk lint`
  checks both since slice WS-C8.2). Kernel code is Level 0-friendly and uses ManyTalk's facilities
  (ADR-009 Decision 3); a compatibility question becomes a row in `docs/use/compatibility-plan.md`,
  not a kernel feature. Corpus code follows the language conventions of `docs/maintain/development.md`:
  immutable temporaries with `var` for cells (ADR-012), one `under:` plan per operation (ADR-013),
  sealed class-side state — constants, or one of the forms `var`, `local`, `dynamic` and `once`
  (ADR-021 F.1) — and system services (ADR-014).
- A class is a subclass of one of the three roots, never of `Object` itself (Foundation §1; ADR-021 F.7):
  of `IdentityObject` or `ValueObject`, or of `RemoteObject` for a remote object of TESSERA's, resident in one
  home and a stand-in outside it (ADR-T01 B.1, D; the decision T10). A class with mutable state, or a class-side-only class whose
  protocol is external effects or mutation of its arguments, is an identity class; a class whose
  instances are immutable and compared by content is a value class (`#kind : #value` with
  `#fields`, factories over `basicNew` and `complete`, no `=`, `hash` or `new` of its own); a
  class-side-only helper with a pure protocol is an abstract value class (`#superclass :
  #ValueObject, #kind : #abstract`). Row `R-1-01` (`Conformance-Execution.ObjectBranchesTest`)
  asserts in the image that `Object subclasses` is exactly the roots (three)
  and that a class defined at run time under `Object` is refused before effect.
- **A text that a user can read** says first what is wrong and then what to do. It names no ADR, decision, slice or
  milestone; the number goes into the comment beside it. A section of the specification may stand at its end, in
  brackets, where a rule of the language was broken. The texts of assertions and internal faults are for us and may cite.
  `tools/tests/test_messages.py` checks the image's texts, the page's and the crates'.
- Commit messages: imperative subject line, body explaining the why, references to spec sections
  (`§4.16.3`) and conformance IDs (`F-34.3-017`) where relevant. A commit that changes a module
  of a part of the architecture (its `**Modules:**` paragraph) changes that part or carries a line
  `Architecture: unchanged (reason)`, kept on one line — a bug fix's reason says so, and its
  CHANGELOG entry is its only document (D194; `tools/architecture_check.py`).