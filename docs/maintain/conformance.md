# Conformance

The specification is turned into tests through a matrix of stable requirement identifiers. The
administrator's decisions this document cites by number (D32, D74) are in
[decisions.md](decisions.md).

## Identifiers

| Prefix | Source | Example |
|---|---|---|
| `F-34.3-nnn` | Foundation §34.3 "Required interaction tests", one per bullet, numbered in document order | `F-34.3-017` |
| `C-6-nnn` | Companion §6 "Integration and Required Tests" bullets | `C-6-003` |
| `X-27.6.10-nn` | Foundation §27.6.10 resource-exhaustion injection rows | `X-27.6.10-04` |
| `E-33.6-nn` | Foundation §33.6 required executable programming-model examples | `E-33.6-12` |
| `R-<section>-nn` | Hand-selected normative statements elsewhere ("must", "must not") that need a direct test | `R-4.16.3-01` |

The `R-` rows are seeded by `tools/spec_matrix.py` (`SEEDED`: the normative examples, the
instrumentation row `R-3.4.1-01`, and since M7 `R-1-01` — §1's roots of `Object`, ADR-021 F.7, three
with `RemoteObject` (ADR-T01 B.1, the decision T10) —
and the staged-conformance statement's `R-21.1-01` to `R-21.1-11`, ADR-021 A.2, all at stage 1).

Identifiers never change meaning. If the specification is revised, a withdrawn bullet keeps its
ID with status `withdrawn`; new bullets get new numbers. `tools/spec_matrix.py` holds to this
(`stabilize`): the extractors number the `F-34.3`, `C-6` and `X-27.6.10` families by position,
and a generated bullet then keeps the ID of the matrix row that carries its text, while a bullet
the matrix does not know yet takes its family's next free number. The specification's revision of
2026-10-19 inserted eleven bullets in the middle of §34.3; they are F-34.3-189 to F-34.3-199, in
document order between F-34.3-066 and F-34.3-067, and no other row moved. The revision of
2026-12-08 (scaled decimals in the baseline numeric domain, §1.8.4; D175) inserted three after
F-34.3-201: F-34.3-231 to F-34.3-233, stage 1, in `ValueEqualityTest`.

The revision of 2026-12-24 marks every bullet of §34.3 with its class (B, F or I, with the feature
or the path that an F or I test belongs to), divides the section under headings, and adds 596
bullets: F-34.3-234 to F-34.3-827, in document order, F-34.3-828 after F-34.3-681, and, since
2026-12-25, F-34.3-829 after F-34.3-230, F-34.3-830 after F-34.3-729, F-34.3-831 and F-34.3-832 after
F-34.3-075, and F-34.3-833 and F-34.3-834 after F-34.3-673. It also adds 30 examples to §33.6 (E-33.6-31
to E-33.6-59, and E-33.6-60 since 2026-12-25) and two rows to §27.6.10 (X-27.6.10-09 and X-27.6.10-10). It withdraws F-34.3-194, "nested parallel
collections inside a transaction", for F-34.3-380 to F-34.3-385. Ten rows have a new wording and
keep their identifiers; `REWORDED` in `tools/spec_matrix.py` holds each with its new text. Three of
these rows lost their leg on a transaction's retry to an implementation-path row: F-34.3-014 to
F-34.3-234, F-34.3-135 to F-34.3-626 and F-34.3-155 to F-34.3-627. Two rows, one of the ten among
them, now ask for an extension that ManyTalk does not provide, so that their tests show less than
the rows say. The tests stay and show a seeded row each:

- F-34.3-198 (another process writes a captured cell between snapshot and abort) needs live shared
  lexical bindings; the test over a shared cell is R-17.2-02's;
- F-34.3-040 (borrowed cells and borrowed referents) needs borrowed lexical bindings; the test that
  the request for one is refused is R-6.8.5-01's.

The extension TESSERA adds no row to this matrix. What it claims it claims under its own specification and its
own profile, MT-P0-1, in `tessera/docs/conformance-0a.md` to `-0c.md`.

The sections "Stage 4 plan" to "Stage 6 plan" below name these rows, and F-34.3-194, as they were
planned.

The revision of 2026-12-26 lets an implementation collect an actor that nothing can reach (§4.12.4). It
withdraws F-34.3-326, whose outcome turns round, for F-34.3-844, gives F-34.3-327 a new wording, and adds
F-34.3-845 to F-34.3-847, F-34.3-859 to F-34.3-862 and the example E-33.6-61.

The same revision makes finalizers an optional capability (§28.4), and lets a mark name more than one
condition. The tests that concern finalizers are F tests now, or name finalizers beside their path or
their other feature. Five rows asked for a finalizer and for something else. They keep their identifier
for the something else, and the finalizer's half has one of its own: F-34.3-277 and F-34.3-848,
F-34.3-302 and F-34.3-849, F-34.3-329 and F-34.3-850, F-34.3-334 and F-34.3-851, F-34.3-821 and
F-34.3-852.

## The matrix

`conformance/matrix.toml` has one entry per identifier:

```toml
[[requirement]]
id = "F-34.3-017"
text = "exclusive borrowing revoking access through retained aliases"
source = "spec/foundation_specification.md:8152"
stage = 4
tests = ["Conformance-Ownership.ExclusiveBorrowTest>>testRetainedAliasRevoked"]
status = "missing"   # missing | planned | passing | failing | withdrawn
class = "B"          # §34.3 only: B | F | I
applies_to = ""      # an F row's feature, an I row's path and variant; absent for B
awaits = ""          # stages 9 and 10 only: what the row waits for
```

`applies_to` and `awaits` may name several things, separated by semicolons. A test whose mark names
several conditions applies only where all of them are met, so such a row waits at stage 9 as soon as one
of them is left out.

Every name in a mark is one of §34.3's own tables of features, paths and variants. `tools/spec_matrix.py`
refuses a mark with any other name, an empty variant or a condition too many, and a test that does not
begin with `- **B**`, `- **F** (…)` or `- **I** (…)`, with the line and what is wrong. One name is shorter
in the marks than in the table, and the tool knows it: "cancellation of a scope child".

`id`, `group`, `text`, `source`, `class` and `applies_to` belong to the specification and are written
only by the generator. `stage` and `awaits` are assigned by hand ("Stages" below). `tests` is
written by `conformance_sync.py` from the corpus pragmas. `status` moves `missing → planned` through
the sync and `planned → passing | failing` through a test run; `withdrawn` is set by hand. `notes`
is free text. `docs/maintain/coverage.md` is generated from the matrix and never hand-edited.

### Stages

| Stage | A row of this stage |
|---|---|
| 0 | is not assigned yet. No release has such a row: `conformance_results.py --stage N` fails on one |
| 1 to 8 | is required by the gate of its §34 stage and of every later one. A row that a revision adds and that the next release has to show takes stage 1, whatever its subject; the rows of stages 7 and 8 run behind the flag |
| 9 | needs something that the specification leaves to the implementation and ManyTalk does not provide: an optional facility, or a variant of an implementation path that it does not use |
| 10 | is required of every implementation, and ManyTalk does not meet it yet: a **known deviation** |

A row of stage 9 or 10 names in `awaits` what it waits for, in the words of the staged-conformance
statement, whose two lists `spec_matrix.py --check` compares with the matrix. No such row is
`passing`: once ManyTalk provides the thing or meets the requirement, the row takes the stage whose
gate requires it.

## Tools

All tools are Python standard library only (3.11+), live in `tools/` and share the row model and
the renderers in `tools/matrixlib.py`, so each of them rewrites the matrix in the identical
layout. Every tool answers `--help`.

| Command | Purpose |
|---|---|
| `python3 tools/spec_matrix.py` | Extract the bullets from `spec/` and merge them into the matrix, preserving `stage`, `tests`, `status`, `notes`; regenerate `docs/maintain/coverage.md` |
| `python3 tools/spec_matrix.py --check` | Fail when a bullet has no row, a row no longer matches the specification, a status is inconsistent, the coverage page is stale, or the staged-conformance statement below disagrees with the matrix (ADR-021 A.2, as amended: its list of the rows of stages 7 and 8 names exactly those rows, each `missing`, `planned` or `passing` behind the flag; its lists of the facilities left out and of the known deviations name exactly what the rows of stages 9 and 10 await, each with its number of rows, none of them `passing`; its list of the withdrawn rows exactly the `withdrawn` rows; its own rows `R-21.1-01..11` exist and are named; while there are deviations it says that ManyTalk does not claim full baseline conformance) (gate in `scripts/check.sh`) |
| `python3 tools/conformance_sync.py` | Print the mapping requirement ID → test selectors found in `corpus/` |
| `python3 tools/conformance_sync.py --sync` | Write those selectors into the `tests` fields, flip `missing → planned` (and `planned → missing` when a row's tests all disappeared), regenerate `docs/maintain/coverage.md` |
| `python3 tools/conformance_sync.py --check` | Fail when a selector in the matrix is not defined in the corpus, a pragma names an unknown ID, a pragma is malformed, a selector is defined twice, or `--sync` would change the matrix; hand-linked Rust test names (`mt-conformance::<module>::<test>`) are kept by `--sync` and exempt from the corpus lookup |
| `python3 tools/conformance_sync.py --report` | Per-stage counts of rows with and without tests and their statuses |
| `python3 tools/conformance_results.py RESULTS.json [...]` | Set `passing`/`failing` from one or more results files (schema below); a `skipped` test is listed with its reason and never counts as passing; `--stage N` additionally fails unless every row of stage 1..N is passing, and on any row of stage 0; `--require-mode reference\|parallel` fails unless every file declares that `run.mode`, and the comma list `reference,parallel` admits either mode and requires each to be present (both executors ran; the worst outcome over both decides every row); `--require-soak N` fails unless every test of the gated stages passed with `seeds_run >= N` or is skipped with a message; `--dry-run` reports without writing |
| `python3 tools/stage_plan.py --stage N [--check]` | Report the stage-N plan (`conformance/stageN-plan.toml`, sections "Stage 2 plan" to "Stage 7 plan" below; stage 4's vocabulary is ADR-018 M.4, stage 5's ADR-019 Q.5, stage 6's ADR-020 R.5 with the flag `m6b` of J.5's rows, which WS-D6 planned in M6's round 1, stage 7's ADR-022 K.1 with the flags `level0` and `deterministic` and the form `differential`, which WS-D8.1 planned in M8's round 1) per test form, package, facility, stream and — for stages 3 to 7 — runtime checkpoint, and the rows a stage's flag marks; `--check` fails when the plan and the stage-N rows of the matrix disagree, an entry is malformed against the stage's vocabulary (`STAGES` in the tool; a flag is `true` or absent), or an `interleaving` row lists fewer matrix tests than orders (covered by the tools' tests) |
| `python3 tools/stage2_plan.py [--check]` | The same for stage 2 under the tool's original name (`stage_plan.py --stage 2`) |
| `python3 tools/baseline_check.py [RESULTS.md] [--with-benches] [--this-machine MODEL:P:E]` | The release gate's step 5 (ADR-021 E.6, J.1): the §34.4 baseline section of `crates/mt-conformance/benches/RESULTS.md` complete under its contract and measured on an ancestor of `HEAD` with nothing measured changed since, else "re-measure"; the two ratified numbers and the administrator's target as checks; the machine they bind, the section's `**Machine:**` paragraph against the machine the tool runs on (D39, slice WS-D8.1); `--with-benches` reruns the regression rows on a quiet machine under the measuring lock, verdicts on the release machine and data elsewhere; the checks bind with the JIT off in the 0.8 series, D38's at 2.5× there (D172, slice WS-J5c), and with the JIT on from 0.9 on (D206, slice WS-R090), D38's at 2.5× in the 0.9 series too (D208), the rerun running in the arm of the tree's release ("The baseline check" below) |
| `python3 tools/quickstart_check.py lines\|run [--root DIR] README.md` | The half of `scripts/quickstart-check.sh` that reads README.md's quickstart block and runs it line by line, the serve line's interaction replaced (ADR-021 G.5; "The quickstart check" below) |
| `python3 tools/browser_legs.py --manytalk BIN --image IMAGE --out DIR -- FLAG...` | The release gate's step 4 (ADR-021 D.9, J.1): every leg of `tools/browser_check.py` against one throw-away server whose session token never reaches a log, each leg's verdict read from its summary, a flag the check does not offer yet "not built yet"; `--offered` lists the flags it offers ("The release gate" below) |
| `python3 tools/gc_checks.py counts\|heap-tests\|aligned\|determinism …` | The release gate's step 1d (ADR-032 G.4; slice WS-H6.2): the machine's copy-thread counts, `cargo test -p mt-heap` at them (`MT_COPY_COUNTS`), the aligned comparison of the oracle build's `Copier` against the parallel copy at every count, collection by collection, and C.3's determinism test seed by seed ("The collector's checks" below) |
| `python3 -B -m unittest discover -s tools/tests` | The tools' own tests (fixtures with small corpus trees and matrices; gate in `scripts/check.sh`, which since slice WS-K85 runs the same modules eight at once through `tools/tool_tests.py`) |

`--corpus`, `--matrix` and `--coverage` override the repository paths; the tests use them.

## Tests

### Corpus tests and the `<conforms:>` pragma

Behavioural requirements are tested in ManyTalk, in `corpus/Conformance-*` packages, with the
SUnit framework of the corpus. A test method claims the requirements it covers with one pragma
per requirement, each argument a string literal:

```smalltalk
{ #category : #tests }
ValueEqualityTest >> testIdenticalFieldsUnequal [
	<conforms: 'F-34.3-047'>
	<conforms: 'F-34.3-048'>
	| a b |
	...
]
```

Rules the scanner enforces (`conformance_sync.py --check`):

- Only the form `<conforms: 'ID'>` is recognised; `<conforms: #(...)>`, symbols or other
  literals are reported as malformed. Several requirements mean several pragmas.
- Every ID must be a row of the matrix.
- A method is addressed as `Package.Class>>selector`; class-side methods as
  `Package.Class class>>selector`. The package is the `#name` of the directory's `package.st`
  manifest (ADR-004), or the directory name when there is none. Extension methods
  (`*.extension.st`) belong to the extending package.
- The same selector must not be defined twice in the corpus.
- Pragmas are recognised anywhere in the method body outside strings and comments; a pragma on
  a method that is not an instance-side `test*` method is accepted with a warning, because SUnit
  will never run it and the row could never become `passing`.

### VM-internal tests and the `cargo test` adapter

Parser goldens, bytecode verifier, image round-trip, GC fuzzing, ledger invariants, scheduler
stress, SC litmus tests and model checks are Rust tests in their crates and in `mt-conformance`.
A Rust test that covers a matrix row (a `rust-harness` row of the stage-2 plan) names it in a
`// conforms: X-27.6.10-01` comment and runs its body through `mt_conformance::results::RowTest`
(ADR-011 I, harness requirement 13):

```rust
// conforms: F-34.3-030
#[test]
fn claim_racing_abandonment_accepts_exactly_one() {
    RowTest::new("ledger_rows", "claim_racing_abandonment_accepts_exactly_one")
        .over_seeds(64)
        .run(|| { /* the assertions, once per seed */ });
}
```

When the environment variable `MT_RESULTS` names a file, `run` writes one version-1 results
entry named `mt-conformance::<module>::<test>` into it — `passed`, or `failed` with the panic
message (the panic is re-raised, so `cargo test` still fails) — with `seeds_run` for a seeded
test, merging into whatever the file already holds: a `manytalk test --coverage` run (its `run`
metadata is kept) or the entries of the other Rust tests of the same invocation; a new file gets
`run.tool`, `run.mode` (`MT_RESULTS_MODE`, default `reference`: the Rust rows are deterministic
per seed) and `run.started`. A relative `MT_RESULTS` is taken from the repository root (`cargo
test` runs the binary from the crate directory), so `MT_RESULTS=build/rust.json` from the root
lands beside the corpus run's file. Without `MT_RESULTS` the adapter is inert. Linking is by hand: the
matrix row lists the Rust name in `tests` beside any corpus companion (`conformance_sync.py`
keeps names of that shape across `--sync` and `--check` does not look for them in the corpus;
`stage2_plan.py --check` requires every linked `rust-harness` row to list one), and
`conformance_results.py` ingests Rust and corpus results alike. The three stage-2 rows live in
`crates/mt-conformance/tests/ledger_rows.rs` (F-34.3-030, F-34.3-033, C-6-004), stage 4's companion
in `lease_rows.rs` and stage 5's row R-3.4.1-01 in `tx_rows.rs`, which recorded itself with
`RowTest::record(Status::Skipped, ..)` and the slices it waited for until they merged ("Stage 5
plan"); stage 6's companion of F-34.3-059, `members_never_see_mixed_versions`, lives in `tx_rows.rs`
too and records itself skipped the same way until WS-T4.1 and WS-F4.1 have merged ("Stage 6
plan").

### Programming-model examples

The §33.6 examples are classes in `corpus/Examples-ProgrammingModel/` whose class comments are
the documentation; `docs/understand/programming-model/` holds the narrative form.

## Results schema

`manytalk test --coverage` writes one JSON document per run; `conformance_results.py` ingests it.
`conformance/samples/results-sample.json` is a complete example.

```json
{
  "version": 1,
  "run": {
    "tool": "manytalk test --coverage",
    "manytalk": "0.11.0",
    "image": "build/kernel.mtimage",
    "mode": "reference",
    "seed": 1,
    "started": "2026-10-17T09:30:00Z",
    "duration_ms": 1234
  },
  "results": [
    {"test": "Conformance-Values.ValueEqualityTest>>testIdenticalFieldsUnequal", "status": "passed"},
    {"test": "Conformance-Values.ValueEqualityTest>>testEqualValuesEqualHashes", "status": "failed",
     "message": "Assertion failed: hash 17 ~= 23"},
    {"test": "Conformance-Mutation.OrdinaryMutationTest>>testMutationThenException", "status": "skipped",
     "message": "needs --reference checkpoints"}
  ]
}
```

- `version` (optional, must be `1` when present).
- `run` (required object): free-form metadata. Recommended keys: `tool`, `manytalk` (version),
  `image`, `mode` (`parallel` or `reference`; required by `--require-mode`, the stage-2 gate),
  `seed` (a single-seed run) or `seeds` (`"A..B"`, a soak), `schedules` (whether installed
  scripts were honoured), `started` (ISO 8601 UTC), `duration_ms`. Since slice WS-LS1
  `manytalk test` also writes `low_space`, `{"episodes": n, "criticals": m}`: the low-space
  episodes and entries into critical of the run's session (ADR-032 E.11.4 part 1).
- `results` (required array), one object per executed test method:
  - `test` (required): the selector in the matrix form `Package.Class>>selector`. Emit every
    test that ran; the tool ignores tests no row lists, so the runner needs no knowledge of the
    matrix.
  - `status` (required): `passed`, `failed` (an assertion failed, in the test or in a child of it
    with nothing but assertions and skips beside it: D245), `error` (an unexpected
    exception) or `skipped` — the test declared that it cannot run in this image through
    `TestCase >> skip: reason` (the `TestSkipped` exception of `corpus/SUnit`, which `manytalk
    test` maps to this status with the reason as `message`; the fault-injection tests skip with
    `needs feature fault-injection` in a build without the cargo feature) or, for a Rust row,
    `RowTest::record(Status::Skipped, ..)`.
  - `message` (optional string or `null`): the failure reason; shown for `failed` and `error`.
    `manytalk test` prefixes it with the seed (`[seed 7] ...`).
  - `seed` (optional integer, single-seed runs), `seeds_run` and `failed_seeds` (optional, a soak:
    how many seeds ran and at most ten that failed), `orders` (optional array of the schedule
    scripts the test completed; empty for an unscripted test), `checkpoints` (optional array of
    the checkpoint names passed, recorded for a failing entry and, since slice WS-D8.2, for a
    passing entry of a single-seed run whose test completed a script: its pass trace, which
    `tools/level0_diff.py --traces` compares with the flag and without it, ADR-022 F.2) — the M2
    additions of ADR-011 A.1, written by `manytalk test` since slice 1 and by the `cargo test`
    adapter. `seeds_run`, when present, must be a non-negative integer; `--require-soak` reads it.
  - `duration_ms` (the test's wall time over its seeds, in milliseconds) and `leftover_turns`
    (when an actor turn outlived one of its seeds, how many did, a queued one counted since slice
    WS-K79, each turn of an actor that the reports name as one entry) — written by `manytalk test` since slice WS-D8.1 (ADR-022 J row 8; "Reference mode"
    below) and, like any further key, ignored by the tools.
  - since slice WS-K77 (the size-sensitivity audit's F19 and F10; [cli.md](../use/cli.md#test)):
    `leftovers` (how many processes the test began outlived their cancellation, so that the next
    tests ran in a fresh session), a knock-on's first run (`knock_on_of`, the earlier test;
    `knock_on_process`, what it left; `knock_on_status` and `knock_on_message`, the first run's
    outcome — the entry's own are the rerun's), `slow_at_size` and `steps` (a test that passed only
    within limits scaled for a large image), and `run.limits_scale` (the scale, when above 1);
    ignored by the tools as well.

The same test may appear several times (seeds, modes, several files on one command line); its
worst outcome counts (`error` > `failed` > `passed` > `skipped`; at equal severity the entry with
the larger `seeds_run`). A row becomes `failing` when any of its tests failed or errored,
`passing` when every listed test passed, and keeps its status otherwise (a listed test skipped
or absent): a partial run never demotes a row silently, it warns, and every skipped test is
printed with its reason (`F-34.3-027: ... skipped: needs feature fault-injection; status kept
(planned)`). A skip never counts as passing — a row whose only tests are skipped stays `planned`
— while the same test `passed` in another file on the command line outranks the skip, which is
how the fault-injection rows (X-27.6.10-01, X-27.6.10-02, F-34.3-027) become `passing` from the
fault-injection build's results file beside the plain build's. `withdrawn` rows never change.
Exit codes: 0, 1 when a gate fails, 2 on an invalid file; every gate runs and reports before the
tool exits. `--require-mode reference|parallel` fails unless every ingested file declares that
`run.mode` (each offending file is named); `--require-mode reference,parallel` admits files of
either mode and additionally fails unless each mode is declared by at least one file, so that with
the worst-outcome rule a row passes only when both executors pass its tests — the "both modes
must agree" of reference mode below. `--require-soak N` fails unless every test listed by a
non-withdrawn row of the gated stages (1..N of `--stage`; every assigned stage without it)
appears `passed` with `seeds_run >= N`, or `skipped` with a message — each skip is printed, so a
fault-injection test skipped in a build without the feature stays visible, never silent; an
absent test, a failure, too few seeds, a missing `seeds_run` or a silent skip are listed and fail
the gate. The results are applied either way.

## From `missing` to `passing`

```sh
# 1. The requirement exists (after a specification revision, regenerate the rows first)
python3 tools/spec_matrix.py                       # matrix rows and docs/maintain/coverage.md
grep -n 'id = "F-34.3-047"' conformance/matrix.toml

# 2. Write the test in corpus/Conformance-*/ with <conforms: 'F-34.3-047'>, then link it
python3 tools/conformance_sync.py --check           # unknown IDs, typos, orphan selectors
python3 tools/conformance_sync.py --sync            # tests = [...], status missing -> planned

# 3. Run the suite and record the outcome
manytalk test --coverage -o build/results.json      # emits the results schema
python3 tools/conformance_results.py build/results.json --stage 1
                                                    # planned -> passing | failing; exit 1 unless
                                                    # every stage-1 row is passing
scripts/check.sh                                    # all gates, including spec_matrix --check
```

`conformance_sync.py --sync` and `conformance_results.py` both regenerate `docs/maintain/coverage.md`, so
`spec_matrix.py --check` stays green after either.

## Reference mode

`manytalk --reference` runs the same binary with: Level 0 off (unless `--level0` is given, in either
form, below), no check elision, and a single-worker deterministic seedable scheduler with named
checkpoints (`Checkpoint reach: #beforeClaim`). Race requirements are written as scripted
interleavings against those checkpoints. The parallel scheduler then runs the suite as an N-seed
soak; both modes must agree. Both run the same transactional memory (ADR-019 E.1, decided 2026-10-20
as decision D32): the reference executor runs it deterministically, its conflicts arising from seeded
preemption inside attempts and from scripts, instead of the global mutex the first plan named. From
stage 7 reference mode without `--level0` is the differential oracle for Level 0 (§21.4), §34.2's
reference executor with Level 0 disabled.

`--reference --level0` is restricted Level 0's **deterministic form** (ADR-022 A.2, F.4; the
administrator's decision D40, question 2): a test form, never the oracle. Its one worker runs each
speculative attempt as one more scheduler entry, which the seed interleaves with the continuation
and a script orders through the runtime-internal checkpoints `#level0Issued` to `#level0Rewound`
(ADR-022 N.2), so that a stage-7 row replays from its seed and runs under both executors, as a
`passing` row must (`--require-mode reference,parallel`); its outcomes are compared with the
oracle's, never taken for them (F.2). `--reference` without the flag stays the
oracle. The attempts arrived with slice WS-L1.1, the holds on a helper's checkpoints with
WS-L1.2 and the differential check with WS-D8.2 (`tools/level0_diff.py` and
`scripts/stage7-gate.sh`, below; ADR-022 L).

`--reference --level0=broad` is broader Level 0's deterministic form (ADR-028 A.3, K.4): a test form
as well, never the oracle, which stays `--reference` without the flag. The attempt entries are
seeded interleavings and the runtime-internal checkpoints `#level0Validated`, `#level0Published` and
`#level0Recovered` (R.2) are scriptable, so that a stage-8 row replays from its seed and runs under
both executors and a script orders another process's write between two releases (D.7). A script
binds such a checkpoint to the owner's role, since every process's resolution arrives at them
(slice WS-L2.1's finding 2). Its runs' outcomes are compared with the oracle's
(`tools/level0_diff.py results`), and the trace check reads a log of them from the recorder's build
(K.2; "The stage-8 gate").

Since M2 slice 1 (ADR-011 A.1) reference mode is the default executor of `manytalk test`. `manytalk test --seed N`
fixes the quantum, the band, the wake order and the yield at an unscripted checkpoint, and
`--seeds A..B` aggregates over seeds. The corpus harness is `Checkpoint`, `ScheduleScript`,
`TestCase >> runSchedule:during:` and `RuntimeFaultInjection` (`corpus/System`, `corpus/SUnit`),
and `Kernel-Tests.SchedulerTest` exercises it.

Since M2 slice 2 (ADR-011 A.2) the parallel executor exists: `manytalk test --parallel`
(`--workers N`, default cores − 1) runs the same tests on N workers over the shared heap.
Installed scripts are honoured and unscripted checkpoints proceed without a decision. A seed is a
repetition: the label of one run, not a schedule. A suspected deadlock is confirmed with the world
stopped, and a test is limited to 10 s of wall clock unless `--timeout` says otherwise. The
1000-seed soak of the stage-2 gate (below) runs in this mode.

**A soak's lines, its budget and the turns it leaves** (ADR-022 J row 8, the runner slice WS-K8
recommended; slice WS-D8.1). A soak's line ends with the seeds run and the test's wall time over
them — `Kernel-Tests.PackageManagerTest>>testX ... ok [1000 seeds, 12.345 s]` —, and every entry of
the results file carries `duration_ms`, so a test whose seeds grow slow shows in the log, where
WS-K8's 74 minutes in one test were silence. `--test-budget K` is a soak's per-test budget: once a
test's seeds have used `K` times the per-test limit — `--timeout`, else the parallel executor's
10 s —, its remaining seeds are not run and the test is an error that names its budget (`the test's
budget is spent: its N seed(s) took T s, past K times the per-test limit of L s`), as a timeout is;
`K` is a policy, 20 by default (200 s a test under the parallel executor's default limit), and 0
sets none. A seed that has begun always ends, and a test whose last seed ends past the budget has
run its seeds; a reference soak without `--timeout` has no budget, its seeds having no limit to
multiply. After every seed the runner counts the actor turns still active or, since slice WS-K79,
still queued — once it has drained the `Transcript` service, whose turn for the runner's own flush
is not counted — that an actor accepted after the test's own process began (a message's turn has
its pid from its acceptance on): turns that outlived their test. They are a
**report, never a failure** (the administrator's decision D40, question 8):
the summary names them after its count line (`leftover turns: N actor turn(s) outlived the seed
of their test, S of them of actors the test spawned, after M test(s) …` and, per test, the seeds
and the actors, an
image service's marked as an actor the test did not spawn — the turns of actors a test spawned are
the ones that look like a leak), the results entry carries `leftover_turns`, and the runner neither
waits for them nor cancels them (actor messages are the actors' business, §8.1), nor what they
began; it cancels the processes the test itself began, and a process that still lives after its
cancellation ends with the session, the next tests running in a fresh one (slice WS-K77;
[cli.md](../use/cli.md#test)). Under either executor a turn the test's last operation started may still be
running when the runner looks — the `SystemChangeNotifier`'s publication of a method a test
installed and removed, say —, so the report reads what is live at that moment, by design, and the
tests it names vary from run to run with the same seed (six to eight in the reference runs of the
suite in WS-D8.1's, two to five in the parallel ones).

### Schedule scripts

`mt_conformance::schedule::ScheduleScript` is the Rust form of a scripted interleaving: the
checkpoints a scenario passes through plus happens-before constraints (`order("c1BeforeCommit",
"c0Commit")`, or `sequence(&["accept", "claim", "handoff"])`). `validate()` rejects unknown and
duplicate names, self-orders and cycles before the run starts, so an impossible script fails
instead of hanging; `ScheduleProgress` then answers the scheduler's question at each
`Checkpoint reach:` — proceed, or park until the predecessors are reached. A checkpoint may pin
the frame kind and method it expects (ADR-003: "park inside primitive X" is ambiguous once
cleanups run).

## Fault injection

Every runtime allocation carries an `AllocationClass` (`Application`, `Admission`, `Settlement`,
`Reporting`, §27.6.1). `mt_conformance::fault` fixes the API shape the runtime and the tests
share:

- `InjectionPoint`: the seven rows of §27.6.10, each knowing its row, requirement ID
  (`X-27.6.10-01`..`07`), Smalltalk symbol (`#beforeCompoundAcceptance`) and required result.
- `Governor`: `fn should_fail(&self, point: InjectionPoint, class: AllocationClass) -> bool`,
  consulted by the runtime through a `FaultInjection` handle before every obligation-related
  allocation; `Err(InjectedFailure { point, class })` means the allocation behaves as an allocator
  failure.
- `CountingGovernor::new(point, class, nth)`: fail the n-th allocation of class C at point P,
  exactly once; `seen()` and `fired()` let a test prove the injection point was reached.
- `Xorshift64Star`: the seeded generator for randomised tests (print the seed on failure).

The corpus-facing form, with the cargo feature `fault-injection`
(`cargo build --release --features fault-injection -p manytalk`, which forwards to `mt-interp`
and `mt-ledger`), is `RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission
operation: #escrowPublish nth: 1 during: [...]`; the operation discriminator (ADR-011 G) targets
one acceptance — `#childCreate`, `#endpointCreate`, `#escrowPublish`, `#claim`, `#abandon`,
`#regionCreate`, `#sharedStorageCreate`, `#safeCallableCreate`, `#failureEncode` or `#any`.
Debug builds additionally assert that settlement paths never allocate (`mt_heap::guard`).
`AllocationClass`, `InjectionPoint` and `FaultOperation` live in `mt-core` since M2 slice 0.

`corpus/Conformance-Exhaustion` holds the stage-2 injection rows (X-27.6.10-01, X-27.6.10-02,
F-34.3-027). Each test runs its scenario through a helper that installs the governor for the
block's extent and fails the test unless the governor fired, so no injection passes vacuously.
In an image built without the feature the primitive answers `#notAvailable` and the helper calls
`self skip: 'needs feature fault-injection'`: `TestSkipped` (an `Exception` with a typed escape
schema carrying the reason) ends the test, `TestResult` counts it apart from passes and failures
(`skipped`, `skippedCount`, the summary line), `TestRunner isolated` reads it from the outcome's
`#TestSkipped` tag, and `manytalk test` reports the status `skipped` with the reason, which
`conformance_results.py` lists and never counts as passing. The seven tests therefore pass only in
the fault-injection build (`cargo build --release --features fault-injection -p manytalk
--target-dir target/fi`, then `target/fi/release/manytalk test --filter ConformanceExhaustionTest
--coverage -o build/results-fi.json`), whose file the gate reads beside the plain build's. The
hooks the rows need all exist (ADR-011 G and its round-2 notes): `childCreate` checks
`(beforeCompoundAcceptance, admission)` before `reserve` and `(beforeCompoundAcceptance,
application)` before the handle, then `(afterChildAcceptance, application)` at materialisation;
`regionCreate` checks `(beforeCompoundAcceptance, admission)` before any effect;
`sharedStorageCreate` `(beforeCompoundAcceptance, application)`; `transferReceiverCreate` both
classes before the handle; escrow publication both classes before revoking the producer's
authority (`Failed` with `admissionExhaustion`/`applicationExhaustion`, no escrow); the encoder
`(duringFailureEncoding, reporting)`. `RuntimeDiagnostics ledgerCounts` gives the footprint
`{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints. readyEndpoints.
abandonedEndpoints. discardedUnits. regions. sharedStorages }`; a creation that fails before
anything is established leaves the whole record unchanged, while a scenario that spawns a task
compares elements 1 to 8 only, because the task's process region stays counted (M2 frees no
region).

## Stage 2 plan

Milestone M2 (ADR-011) turns the 59 stage-2 rows green. This section assigns every row
its facility, test form, package and blocker, lists the rows that are ambiguous as written, and
specifies what the scripted-interleaving harness must provide. The machine-readable companion is
`conformance/stage2-plan.toml` (one `[[row]]` per matrix row with the same fields plus the full
assertion sketch); `tools/stage2_plan.py --check` keeps it in step with the matrix. The plan was
written before ADR-011 (the M2 interface record) existed: blockers name facilities, never
primitives, and the per-stream lists are provisional until that ADR is accepted.

*Amended 2026-10-17 (ADR-011):* the record exists. Its section I supersedes the per-stream lists
below (the stage-2 rows per stream are listed there and are authoritative; `stage2-plan.toml`
mirrors them), and its sections answer the 13 harness requirements: A.1 (1, 2, 5, 6, 7), C.4/C.5
(3), C.2/C.4 `transferReceiverCreate`/`childCreate` (4), I (8, 13), G (9, 10), F.2 (11), E.3 (12).
In the scripted-interleaving example, `recipient control cancel` reads `recipient cancel`, because
`Task execute:` answers the control handle (§8.11.3). Checkpoint names are consumed once and
bound to process roles, undeclared names are unconstrained, and scripts declare per-role
sequences (ADR-011 A.1, rules from the spike).

*Amended 2026-10-17 (WS-D, round 2):* every stage-2 row now has its test in the assigned form —
see "The harness in use" below for the patterns, the runtime-internal checkpoints the tests bind
and which of them exist, and the forward-written legs. Where ADR-011 decided against a sketch
below, the test follows the record: a `TransferReceiver` crosses as a non-authorizing reference
(C.5), so F-34.3-146's receiver leg asserts that a safe-callable capture observes state only and
`claim`/`abandon` through it fail with `OwnershipError` outside the recipient, not
`InvalidCapture`; a transfer-mode child's observation handle answers `nil` from `value` (C.3
`Succeeded(nil)`), which is what F-34.3-112 asserts "claims nothing" with.

*Amended 2026-10-17 (WS-D and the merge, round 2):* every stage-2 row passes in reference mode
(seeds 1, 7 and 1..20) once the tests follow the landed semantics (ADR-011 "Implementation notes
(round 2, WS-D and the merge)"): a child's failure arrives *typed* when its class has a typed
escape schema (F.3), so `value` on a future whose result or body failed the boundary signals
`BoundaryViolation` and a non-recipient's `claim` through a capture signals `OwnershipError`, not
`IndependentFailure` (F-34.3-006, -132, -143, -146, C-6-003); `Future >> cancel` and
`cancellation` exist and refuse with `OwnershipError` (F-34.3-131); `futureTransferTo:` answers
the receiver (§8.11.3), so a test that asserts the producer's own outcome spawns it with `Task
execute:transferTo:` and reads the task's `observation` (F-34.3-011, -026, -027, -031, -032,
-033, -112, C-6-010, C-6-015, C-6-016); C-6-015's first order holds the producer inside masked
publication, because a producer parked at an application checkpoint is cancelled by the
abandonment (§4.20.2) instead of publishing; a typed reconstruction delivered by `value` carries
the observer's signal context, not `nil` (F-34.3-188); and a footprint comparison across a task
spawn uses the ledger elements only (X-27.6.10-01). The fault-injection rows pass in the
fault-injection build and skip (`TestCase >> skip:`) elsewhere.

### Vocabulary

Facilities (what a row exercises): `futures-tasks`, `outcome-observation`, `handles` (§8.11
table, cancellation capabilities), `shared-storage` (§4.14), `transfer` (units, endpoints, claim,
abandonment, managed discard, §4.17–4.20, §33.5), `capture-boundary` (capture plans and boundary
validation, §6.8, §7, Companion §5), `safe-callables` (§6.9), `failure-encoding` (trusted encoder,
escape schemas, `MinimalFailure`, §19), `ledger-admission` (§27.6), `process-lifecycle`
(cancellation delivery, termination, Companion §1).

Test forms:

| Form | Meaning | Where |
|---|---|---|
| `sunit` | An in-image SUnit test, possibly with several processes, that asserts an outcome every schedule must produce; no order is forced | `corpus/Conformance-*`, `corpus/Examples-ProgrammingModel` |
| `interleaving` | An SUnit test that declares a `ScheduleScript` (below) so that a race bullet becomes one or more scripted orders; one test method per order, every method claiming the row | `corpus/Conformance-*` |
| `rust-harness` | An `mt-conformance` test for a property the image cannot observe (ledger records, the access barrier on a discarded unit, a two-worker race inside one ownership domain); linked by hand in `tests`, reported through a `cargo test` adapter | `crates/mt-conformance` |
| `fault-injection` | A `Governor` script over the seven `InjectionPoint`s behind the cargo feature `fault-injection`; the test is `skipped` (status kept) in builds without the feature, so the gate run builds with it | `corpus/Conformance-Exhaustion` |

Packages: `Conformance-Concurrency` (futures, tasks, outcomes, handles, process lifecycle),
`Conformance-Transfer` (shared storage, units, endpoints, `TransferResult build:`),
`Conformance-Closures` (capture and boundary rows), the existing `Conformance-SafeCallables`,
`Conformance-Schemas` (escape-schema rows, with their own fixture exception classes declared through
`#escapeSchema` headers), `Conformance-Exhaustion` (injection rows), `Examples-ProgrammingModel`
(E rows), and `mt-conformance` for the Rust forms.

Counts: 42 `sunit`, 11 `interleaving`, 3 `rust-harness`, 3 `fault-injection`. Per package:
Transfer 13, Concurrency 12, Schemas 12, Closures 7, Examples 5, SafeCallables 4, Exhaustion 3,
mt-conformance 3.

### Rows

Abbreviated sketches; the full assertion of every row is in the TOML. "Orders" are the scripted
orders of an interleaving row (one test method each).

**Conformance-Concurrency**

| ID | Facility | Form | Blocked by | Sketch |
|---|---|---|---|---|
| F-34.3-006 | futures-tasks | sunit | futures, boundary validation of results, failure publication | `[ OrderedCollection new ] future value` signals the safe boundary failure, `awaitOutcome isFailed`, object not exposed; values and shared references are answered |
| F-34.3-013 | process-lifecycle | interleaving | task control (cancel), runtime checkpoint at region creation's pre-acceptance point | Orders `cancelBeforeRegionAcceptance` (logged descriptor nil) and `cancelAfterRegionAcceptance` (descriptor published, region unusable by others) |
| F-34.3-106 | outcome-observation | interleaving | controlled futures, awaitOutcome | Orders `cancelWhileProducerParked`, `cancelBeforeProducerStarts`: outcome `isCancelled`, observer continues uncancelled |
| F-34.3-107 | outcome-observation | sunit | futures, awaitOutcome, failure publication | `awaitOutcome` under `on: Error do:` answers `isFailed` with tag `#Error`; the handler never runs |
| F-34.3-108 | outcome-observation | interleaving | task control, runtime checkpoint when `awaitOutcome` parks | Orders `cancelObserverWhileParkedInAwaitOutcome`, `cancelObserverBeforeWait`: observer Cancelled, its `ensure:` ran, producer still pending |
| F-34.3-109 | outcome-observation | interleaving | same script as 108 | After the observer's cancellation the producer is released and completes; the test's `awaitOutcome isSucceeded` |
| F-34.3-110 | outcome-observation | sunit | futures, awaitOutcome, SharedStorage | `awaitOutcome result == awaitOutcome result == value` for a shared-reference result; body ran once |
| F-34.3-131 | handles | sunit | task control and observation handles | `observation cancel` / `priority:` fail with `OwnershipError` before effect; task completes |
| F-34.3-132 | handles | sunit | task control, boundary validation of handles | Passage of a control handle by snapshot or shared slot rejected; a leaked alias gets `OwnershipError` before target inspection |
| F-34.3-133 | handles | sunit | futures (Process reference as result) | Another process's `Process`: identity operations work, lifecycle and context protocol signal `OwnershipError` |
| F-34.3-213 | outcome-observation | sunit | futures, task control, transfer-mode futures, `ProducerCancelled` | `value`, `join`, `result`, `Task >> join` and `claim` on a cancelled producer signal `ProducerCancelled` carrying the description; unhandled it fails the observer, not cancels it (slice A11) |
| F-34.3-214 | outcome-observation | sunit | futures, task control, cancellation delivery | an observer cancelled before it observes a cancelled producer ends cancelled, not failed (slice A11) |
| C-6-001 | process-lifecycle | sunit | task control, termination, descriptors and Process references as results | After termination: Process reference identity-only, descriptor grants nothing, control handle `cancel` a no-op, alias (if a global may hold one) `OwnershipError` |
| C-6-002 | process-lifecycle | interleaving | task control, futures, termination | Orders `creatorTerminatesWhileChildPending`, `childCompletesBeforeCreatorTerminates`: the child's outcome is independent of the creator's |

**Conformance-Transfer**

| ID | Facility | Form | Blocked by | Sketch |
|---|---|---|---|---|
| F-34.3-011 | transfer | interleaving | endpoints, termination bookkeeping, runtime checkpoints in publication, endpoint state observable by holders | Orders `recipientTerminatesWhileProducerInsidePublication` (late publication discarded), `publicationBeforeRecipientTermination` (Ready → Abandoned), `claimBeforeRecipientTermination` (Claimed, never back in escrow) |
| F-34.3-017 | shared-storage | sunit | SharedStorage, boundary validation of stored values | `at:put:` of an owned object → `BoundaryViolation`, slot unchanged; values and shared references stored; read-only write rejected first |
| F-34.3-026 | transfer | sunit | TransferResult build:, transfer-mode futures, claim | Field mutated to producer-owned storage after unit definition: publication fails safely, state `#failed`; a value survives |
| F-34.3-028 | transfer | interleaving | endpoints (claim), task control, runtime checkpoint at claim's pre-acceptance point | Orders `cancelBeforeClaimAcceptance` (no root, auto-abandoned at termination) and `cancelAfterClaimAcceptance` (root logged, Claimed, recipient-owned) |
| F-34.3-029 | transfer | sunit | endpoints (claim) | Second `claim` → `AlreadyClaimed`; first root still usable |
| F-34.3-031 | transfer | interleaving | endpoints, termination bookkeeping, runtime checkpoints in publication | Orders `recipientTerminatesWhileProducerPending` (abandoned without waiting for P; P cancelled, its cleanup block running on, its unit kept) and `producerPublishesBeforeRecipientTerminates` |
| F-34.3-032 | transfer | interleaving | endpoints (abandon), masked publication checkpoint | Orders `abandonWhileProducerInsidePublication` (late completion → discard), `abandonBeforeProducerOffers` (P cancelled, keeps its unit), `abandonAfterReady` |
| F-34.3-112 | transfer | sunit | transfer-mode futures, claim, awaitOutcome | `value` / `awaitOutcome` on a receiver claim nothing; state stays `#ready`; one claim works |
| C-6-003 | shared-storage | sunit | SharedStorage, futures, termination | Shared reference answered by a terminated manager still reads, writes and attenuates |
| C-6-010 | capture-boundary | sunit | boundaryAssessmentFor:mode:, units, claim | Positive assessment, then mutation to an outside owned object, then completion: publication rejects, no escrow, no recipient authority |
| C-6-015 | capture-boundary | interleaving | assessment, endpoints (abandon), runtime checkpoints in publication | Orders `assessedThenAbandonedBeforePublication`, `assessedThenPublishedThenAbandoned`: the assessment object still says admissible while the endpoint is Abandoned |
| C-6-016 | capture-boundary | interleaving | same methods as C-6-015 | The actual publication establishes nothing claimable and no recipient authority; sunit companion dissolves the unit after a positive assessment |
| R-33.5-01 | transfer | sunit | TransferResult build:, units, registration as membership observation | Block runs locally under a fresh region's domain, domain restored on every exit, region sealed, failure leaves it unsealed with mutations in place; transaction leg appended in M5 |

**Conformance-Closures**

| ID | Facility | Form | Blocked by | Sketch |
|---|---|---|---|---|
| F-34.3-034 | capture-boundary | sunit | futures, capture plans, boundary validation of captures | `[ self helper ] future` and `[ self ] future` from an owned receiver fail at creation; a value receiver passes |
| F-34.3-035 | capture-boundary | sunit | futures, capture manifests | `[ 3 + 4 ] future` from a method with owned receiver and unused owned temporaries is accepted; manifest names neither |
| F-34.3-036 | capture-boundary | sunit | futures, capture plans | Mutable cell without policy → `InvalidCapture` before acceptance; `futureUnder: #(count)` accepted (ADR-013; the specification's `futureSnapshotting:`) |
| F-34.3-037 | capture-boundary | sunit | futures, capture plans | Snapshot read during setup: `f value = 6` and `count = 100` after a post-creation assignment |
| F-34.3-038 | capture-boundary | sunit | futures, capture plans, SharedStorage | Snapshotting an owned collection rejected; snapshotting a read-only shared reference accepted and its write still fails |
| F-34.3-041 | capture-boundary | sunit | futures, logical reflection on boundary environments | Reflection inside the child sees imported bindings only; home receiver and omitted temporaries unavailable |
| F-34.3-042 | capture-boundary | sunit | futures, failure publication (CannotReturn schema) | `[ ^ 1 ] future`, and a `^` in a block that the child makes: `awaitOutcome isFailed` with tag `#CannotReturn`; the creating method returned normally |

**Conformance-SafeCallables**

| ID | Facility | Form | Blocked by | Sketch |
|---|---|---|---|---|
| F-34.3-143 | safe-callables | sunit | futures, capture plans, boundary validation of closures | Snapshotted ordinary block rejected before acceptance; `asSafeCallable` version accepted; block inside a result fails publication |
| F-34.3-146 | safe-callables | sunit | task control (fixture), transfer receiver (fixture) | Owned collection, region control, task control handle and receiver all `InvalidCapture`; the actor leg appended in M3 (`Conformance-Actors`, "Stage 3 plan"), the borrowed leg in M4 (a skeleton since WS-D4, "Stage 4 plan") |
| F-34.3-147 | safe-callables | sunit | SharedStorage, futures | Read-only capture rejects writes before touching the slot, reads work, read-write capture writes; same inside a future |
| F-34.3-157 | safe-callables | sunit | futures, boundary validation of results | Callable answering an owned collection: fine locally, safe boundary failure as a future's result, `size` variant answers 0 |

**Conformance-Schemas** (all exercised through future failure publication: `awaitOutcome` for
data, `value` for the control-delivering reconstruction, §19.11.10)

| ID | Form | Blocked by | Sketch |
|---|---|---|---|
| F-34.3-173 | sunit | encoder, failure publication, tag identity accessor | Two classes with `#tag : #Twin`: same `tagName`, distinct tag identity; only the right class handler catches |
| F-34.3-174 | sunit | encoder, failure publication | Subclass without schema: `ExceptionEscapeSchema for:` nil, standard safe failure, superclass handler does not catch |
| F-34.3-175 | sunit | encoder (extraction), SharedStorage log | Overridden accessors, printer, `=`, `hash`, serializer never sent; stored field value encoded |
| F-34.3-176 | sunit | encoder (reconstruction), SharedStorage log | `new`/`initialize` counted once (the producer's signal); reconstruction adds nothing |
| F-34.3-177 | sunit | encoder (reconstruction) | `on: ConformanceValidationFailure do:` catches the reconstruction with its payload |
| F-34.3-178 | sunit | encoder (omissions) | Omitted `workingObject` reconstructed as nil; description lists the omission, references nothing |
| F-34.3-179 | sunit | encoder (complete value encoding) | Value payload with non-key field survives: same class, `note = 'x'`, equal to the original |
| F-34.3-182 | sunit | encoder (descriptive delivery) | Descriptive schema: standard safe failure with the tag and `isDescriptive`; class handler does not catch; truncation marked |
| F-34.3-183 | sunit | encoder (causal bounds), exception cause protocol | `#causalLimit : 2`: depth-5 chain truncated and marked, a cycle represented boundedly, encoder terminates |
| F-34.3-185 | sunit | encoder (reconstruction) | Fresh identity (logged `identityHash` differs), `signalContext` nil, not resumable |
| F-34.3-186 | sunit | descriptor immutability, class-layout change protocol | Descriptor `instVarAt:put:` → `ImmutableError`; layout/schema edit rejected, descriptor and version unchanged; new class gets a new tag |
| F-34.3-188 | sunit | awaitOutcome, failure publication | Two `failureDescription`s are equal safe records, no `Exception`; two `value`s are reconstructions, never the producer's instance |

**Conformance-Exhaustion**

| ID | Facility | Form | Injection | Sketch |
|---|---|---|---|---|
| F-34.3-027 | transfer | fault-injection | `beforeCompoundAcceptance` / `admission` (publication) | Producer outcome a safe failure with the admission reason, state `#failed`, claim delivers it without allocation, governor `fired` |
| X-27.6.10-01 | ledger-admission | fault-injection | `beforeCompoundAcceptance` / `admission` (and `application`) | Future, transfer-mode future, SharedStorage and region creation each signal `ResourceExhausted`, answer nothing, leave every count unchanged |
| X-27.6.10-02 | ledger-admission | fault-injection | `afterChildAcceptance` / `application` | Child accepted, body never runs, `awaitOutcome isFailed` with the application reason, `value` signals without allocation, child record settled and authority returned |

**Examples-ProgrammingModel**

| ID | Facility | Form | Blocked by | Sketch |
|---|---|---|---|---|
| E-33.6-05 | outcome-observation | sunit | controlled futures, task control, awaitOutcome | Supervisor reads a dependency's cancellation as data and falls back; a cancelled observer task has outcome Cancelled; producer unaffected |
| E-33.6-09 | capture-boundary | sunit | futures, capture plans | Snapshotted ordinary block rejected; `asSafeCallable` version answers 6 |
| E-33.6-11 | shared-storage | sunit | SharedStorage, futures, capture plans | Callable writing explicit shared slots from two futures; lexical-cell version rejected |
| E-33.6-21 | handles | sunit | task control and observation handles, futures | Shared observation handle joins but cannot cancel (`OwnershipError`) |
| E-33.6-22 | handles | sunit | cancellation capability issuance, futures, awaitOutcome | Delegated capability cancels the task from a helper future; `awaitOutcome isCancelled` |

**mt-conformance** (`rust-harness`)

| ID | Facility | Sketch |
|---|---|---|
| F-34.3-030 | transfer | Claim and abandonment proposed concurrently from two workers against one Ready endpoint over N seeds: exactly one accepts, never both deliver and discard; sunit companion for the two sequential orders |
| F-34.3-033 | transfer | After managed discard every retained oop into the unit fails the barrier with `OwnershipError`, the domain is Discarded, no descriptor or Process reference revives authority; sunit companion for `#abandoned` and the abandoned condition; M4 adds an in-image retained-alias leg (a skeleton since WS-D4, "Stage 4 plan") |
| C-6-004 | transfer | Recipient drops its receiver and terminates: the ledger endpoint record is Abandoned at termination, a later publication routes to Discarded, settlement allocates nothing |

### Rows ambiguous or only partly testable as written

- **F-34.3-030 claim racing with abandonment.** Endpoints are bound to one process domain in the
  minimum protocol, and both operations are issued by that process, so the race cannot be built
  in the image until a second execution exists in the receiving domain (actor turns, stage 3) or
  the endpoint-transfer extension. Stage 2 tests the linearization in Rust and the ordering
  contract (§4.20.5) as two sequential SUnit orders.
- **F-34.3-033 managed discard without authority revival.** No live application code can hold an
  alias into a discarded unit: the producer's code ends before publication and the recipient
  never had access. The alias leg is a barrier assertion in Rust until borrows (stage 4) create
  a legal retained alias; the SUnit companion covers the observable endpoint consequences.
- **C-6-004 automatic abandonment of unreachable unclaimed endpoints.** Same observability gap;
  a ledger-level assertion unless ADR-011 gives `RuntimeDiagnostics` an endpoint inspection.
- **C-6-001 retained aliases after termination.** Whether a global binding may hold a
  process-owned reference is undecided (ADR-002, §4.9). If not, there is no legal path by which a
  live process holds an alias to a terminated process's mutable storage in stage 2; the
  descriptor, Process-reference and control-handle legs are testable now, the alias leg waits for
  borrows.
- **C-6-015 / C-6-016 stale shareability assessment through revocation.** Stage 2 has no
  discretionary revocation of shared references, and a producer cannot observe the revocation of
  its own authority at publication. Abandonment of the endpoint (cross-process) and dissolution of
  the unit (same process) are the revocations a live holder can observe; the plan uses both and
  records the narrower reading.
- **F-34.3-027 resource failure before escrow publication.** The seven injection points carry no
  operation discriminator; failing the publication's compound acceptance rather than the
  creation's needs an operation key on the `Governor` or a documented `nth:` count (requirement 9
  below).
- **F-34.3-146 owned, borrowed and actor-exclusive captures.** Only the owned leg and the
  owner-bound capabilities exist in stage 2; the borrowed (M4) and actor-exclusive (M3) legs are
  appended to the row later — the actor-exclusive leg since M3 (WS-D3,
  `ActorIsolationTest>>testSafeCallablesCannotCaptureActorExclusiveStorage`). The same applies to
  the transaction leg of **R-33.5-01** (M5).
- **F-34.3-183 bounded causal encoding.** The corpus `Exception` has no cause protocol yet; the
  design round must fix how a cause is attached before the chain and the cycle can be built.
- **F-34.3-186 schema-changing edits.** No runtime class-definition protocol for identity classes
  existed before M7 (only `ValueClass named:fields:equalityKey:`); the layout-change leg needed the
  §28.3 code-modification protocol or a declarative route named by ADR-011. The
  descriptor-immutability leg was testable in M2 and passes since. *Settled in M7* (ADR-021 C.5, I;
  slice WS-D7.2): the layout-change leg runs over `PackageManager`'s new-version workflow, in
  `ConformanceSchemasTest >> testALayoutChangeIsRoutedToANewClassAndDescriptor` (a value class
  defined through the manager, a field added to its `#fields`: refused as an ordinary header change
  (a `ClassUpdate`), naming `#fields`, nothing changed; applied as a new version (a `ClassSave` with
  `newVersion: true`), routed to a new class with a fresh descriptor and nominal domain, the name
  rebound, the old value keeping its class, descriptor, domain and hash) and `ValueEvolutionTest >>
  testAnEqualityRevisionThroughThePackageManagerIsANewVersion` (an `#equalityKey` revision as a new
  version: equality by the new key in the new domain, none across the two); both skip, naming
  WS-C8.2, while the manager answers `unavailable` for class definitions, and the row keeps its
  stage and its status, a skip leaving a passing row as it is.

### Rows per implementation stream (provisional until ADR-011; superseded by ADR-011 section I on 2026-10-17)

A row appears under every stream whose deliverable it waits for; the TOML lists the primary stream
first. WS-D (this stream) owns the harness, the `RuntimeFaultInjection` corpus class and the
`cargo test` adapter for the Rust rows; WS-B is not on the critical path of any stage-2 row
(capture manifests and the declarative `#escapeSchema` headers already exist).

- **WS-A (reference executor, scheduler, ledger, authority and barrier, boundary validation,
  shared storage as versioned cells, `MinimalFailure`, process termination, runtime-internal
  checkpoints):** every row except F-029, F-112 and the E rows other than E-33.6-11 (53 rows). It
  is the primary stream for 13: F-013, F-017, F-027, F-033, F-041, F-147, F-186, C-6-001, C-6-003,
  C-6-004, X-27.6.10-01, X-27.6.10-02, E-33.6-11. All 11 interleaving rows (F-011, F-013, F-028,
  F-031, F-032, F-106, F-108, F-109, C-6-002, C-6-015, C-6-016) wait for its reference executor
  and runtime-internal checkpoints; the schema rows wait for its boundary-relative validation and
  `MinimalFailure`; the Rust rows F-030, F-033, C-6-004 are tests of its crates.
- **WS-F (futures, controlled futures, tasks and the §8.11.2 handles, `awaitOutcome`, transfer
  endpoints and `futureTransferTo:`, failure publication through the trusted encoder):** every row
  except F-017 and C-6-003 (57 rows); it is the primary stream for 45 of them, including all
  Outcome-observation rows, all Conformance-Schemas rows and all transfer-endpoint rows. Encoder
  ownership (WS-F or WS-G) is for ADR-011 to fix; the schema rows move with it.
- **WS-C (corpus: `SharedStorage`, `TransferResult build:`, `TransferUnit`, `ExceptionEscapeSchema`
  tag accessor, the exception cause protocol, `boundaryAssessmentFor:mode:`, the example classes):**
  F-017, F-026, F-173 to F-176, F-183, F-186, C-6-010, C-6-015, C-6-016, R-33.5-01 (primary) and
  the five E rows. 17 rows.
- **WS-E (processes tool, logical lifecycle inspection API):** secondary for C-6-001 and F-186; a
  ledger or endpoint inspection surfaced for the tool would also give C-6-004 and X-27.6.10-01 an
  in-image companion test.

### Scripted-interleaving harness

The reference executor (ADR-003) is one deterministic seedable worker with named checkpoints; the
schedule-injection hook `Checkpoint reach: #name` is ADR-003's and ADR-006 hook 12's idiom for
forcing orders such as §20.11's C1-before-C0. The design round decides the primitive. What the
stage-2 tests need from it:

**Declaring a script.** A test builds a `ScheduleScript` in standard Smalltalk from checkpoint
names and order constraints, installs it for the dynamic extent of the scenario, and asserts at
the end that the script completed. One test method per order, so that a row with two orders has
two methods and both must pass:

```smalltalk
ConformanceTransferTest >> testCancellationBeforeClaimAcceptance [
	<conforms: 'F-34.3-028'>
	| script log recipient |
	script := ScheduleScript named: #cancelBeforeClaimAcceptance.
	script sequence: #(#claimBeforeAcceptance #cancelRequested #claimResumes).
	log := SharedStorage size: 2 initial: nil.
	self runSchedule: script during: [
		recipient := Task execute: [ ... receiver claim ... ] under: #(log).
		Checkpoint reach: #claimBeforeAcceptance.   "runtime-internal; the test waits for it"
		recipient control cancel.
		Checkpoint reach: #cancelRequested ].
	self assert: (log at: 1) isNil
]
```

`TestCase>>runSchedule:during:` (SUnit) validates the script (unknown, duplicate, self-ordered and
cyclic names fail before anything runs, as `ScheduleScript::validate` does), installs it, runs the
block, then fails the test unless every checkpoint was reached, and uninstalls it. `ScheduleScript`
is the Smalltalk form of `mt_conformance::schedule::ScheduleScript`: `checkpoint:`,
`checkpoint:in:` (frame-context pin), `order:before:`, `sequence:`, `named:`. A test method
carries only `<conforms:>` pragmas; nothing about the script is declared through pragmas, so
`conformance_sync.py` is unchanged.

**Roles and occurrences.** `checkpoint:for:` and `thread:sequence:` bind a name to a process
role, the arriving process's name (`Process >> name:`): other processes pass the name
unconstrained, and the role's first arrival consumes it — a second process of the role arriving
there fails the run (`already reached`). `checkpoint:for:occurrence:` (ADR-018 I, since M4)
binds the role's *n*-th arrival at the name instead, counted from the install, and lets the
role's other arrivals pass unconstrained before and after it; with a `nil` role it counts every
process. Every turn of an actor runs under the actor's name, so the third turn of `'A'` is
`checkpoint: #actorTurnStarted for: 'A' occurrence: 3` without relabelling the turn, and the
unnamed invocations of a parallel collection are `checkpoint: #callbackStarted for: nil
occurrence: 2`. A process held at a bound occurrence re-arrives once released without being
counted again (its primitive re-executes); after it has passed, its own later arrivals are new
ones. A name is declared once, with at most one occurrence.

**Checkpoints.** `Checkpoint reach: #name` in application code is a managed wait: the process
parks until every declared predecessor of `#name` has been reached, then records the reach and
continues. Parking is a cancellation point when the process is unmasked, exactly as every other
managed wait (ADR-003); a checkpoint that need not park delivers nothing. Runtime-internal
checkpoints are reached by the facilities at their "suspension permitted before acceptance" points
and inside masked publication (the names used by the plan: `#regionCreateBeforeAcceptance`,
`#claimBeforeAcceptance`, `#escrowPublishBeforeAcceptance`, `#awaitOutcomeParked`); they carry
the frame context ADR-003 asks for, and a script may pin it with `checkpoint:in:`. Masking is
preserved while parked inside a masked region, which is how F-34.3-032's late publication is
built. A checkpoint named by no installed script is a no-op in parallel mode and a seeded
*decision point* in reference mode: the scheduler may switch to any other runnable process there,
so multi-process `sunit` tests are explored across seeds without scripts. A checkpoint the script
declares without constraints behaves the same way. In parallel mode an installed script is
honoured as well (the parallel scheduler parks on the same `ScheduleProgress`), so interleaving
tests run in the soak too.

**Observation channel.** Processes report to the test through a `SharedStorage` of symbols or
values snapshotted into them (`log at: 1 put: #claimed`), never through owned objects; handles
that cross as results are non-authorizing (`Process` references, observation handles, region
descriptors, and — requirement 3 — transfer receivers for state observation).

**Seeds and replay.** `manytalk test --reference --seed N` fixes every scheduling decision; the
default seed is 1 and the seed is printed in every failure message. A parallel-mode failure names
its seed too, but replaying that seed repeats the test, not its interleaving: a reproduction is
a loop over seeds (`--parallel --seeds 1..5000 --filter ...`). `--seeds 1..1000` runs each
selected test once per seed and aggregates. A failure reproduces with the same seed, image and
filter; the optional `checkpoints` trace in the results entry lists the reached names in order for
the failing seed.

**Preemption and deadlock.** The reference worker preempts at safepoints after a seeded quantum
so busy loops cannot hang a single-worker run. When every process is parked and an installed
script is incomplete the runner fails the test with `error` and the message
`deadlock: parked at #x waiting for #y` built from `ScheduleProgress::remaining`; without a
script, all-parked with the test not finished is reported as `deadlock` too. In parallel mode a
per-test wall-clock timeout (default 10 s) yields `error: timeout`. A test whose process did not
settle — a timeout, a deadlock, an exhausted step budget — has what it left cancelled: its own
process and every independent child started after it, run once more for the time limit so they
settle before the next seed; should some still live, the test's remaining seeds are not run and
its message says so (ADR-018 "Implementation notes (integrator, M4 close)").

**Both orders exercised.** Each order is a test method that claims the row and asserts
`script isComplete` through `runSchedule:during:`; the row is `passing` only when every method
passed, and the results entry names the completed script in `orders`. A test that wants to assert
over several orders in one method may install several scripts in turn; each must complete.

**Fault-injection scope.** `RuntimeFaultInjection failAt: #point class: #class nth: n during: [...]`
installs the governor for the whole runtime for the dynamic extent of the block (reference mode
runs nothing else, so this is deterministic) and answers whether it fired; a test fails if the
point was never reached, so an injection can never pass vacuously. Injection tests are `skipped`
with the message `needs feature fault-injection` in builds without the feature.

### Results schema additions

Version stays 1; every addition is optional and `conformance_results.py` already ignores unknown
keys, so existing files remain valid.

- `run.mode`: `"reference"` or `"parallel"` (already recommended, now required for stage gating);
  `run.seed` (integer) for a single-seed run; `run.seeds` (string such as `"1..1000"`) for a soak;
  `run.schedules` (boolean): whether installed scripts were honoured.
- Per result: `seed` (integer) in a single-seed run; `seeds_run` (integer) and `failed_seeds`
  (array of at most 10 integers) in a soak, with `message` naming the first failing seed;
  `orders` (array of script names completed by this test; empty for unscripted tests);
  `checkpoints` (array of reached names, for a failing entry).
- A soak file holds one entry per test with the worst outcome over all seeds; a per-seed layout
  (the same test repeated) stays legal and aggregates the same way.

`conformance_results.py` has both options: `--require-mode reference|parallel` (in since M2
slice 1; the comma list `reference,parallel` since slice 2) fails unless every ingested file
declares that `run.mode` (with the list: one of them, and each by some file); `--require-soak N`
(in since WS-D round 2; the soak files that satisfy it come from the parallel executor, WS-A2) fails
unless every test listed by a row of the gated stages appears with `seeds_run >= N` and
`passed`, or `skipped` with a message (each skip is listed, so fault-injection tests skipped in
the parallel build are visible, not silent). `manytalk test` writes every addition above:
`run.mode`, `run.seed` or `run.seeds`, `run.schedules`, and per entry `seed` or
`seeds_run`/`failed_seeds`, `orders` (from `scheduleInstall`/`scheduleUninstall`) and
`checkpoints` for failing entries; the `cargo test` adapter writes `seeds_run` for a seeded Rust
row and an empty `orders`.

### The stage-2 gate

```sh
# 1. The reference run: the plain build (the fault-injection tests skip) and the fault-injection
#    build (the seven injection tests asserted for real), both files on the command line
cargo build --release -p manytalk
./target/release/manytalk build corpus -o build/kernel.mtimage
./target/release/manytalk test --coverage -o build/results.json
cargo build --release --features fault-injection -p manytalk --target-dir target/fi
./target/fi/release/manytalk test --filter ConformanceExhaustionTest --coverage -o build/results-fi.json
# 2. The Rust rows, through the cargo test adapter (a relative path is taken from the root)
MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json --stage 2 --require-mode reference
# 3. The soak (parallel executor, ADR-011 A.2): the packages that hold every stage-1 and stage-2
#    test, plus the scheduler and facility suites, over 1000 seeds; the injection tests in the
#    fault-injection build; the Rust rows over 1000 seeds, merged into the soak file
./target/release/manytalk test --parallel --seeds 1..1000 --filter Conformance- \
    --filter Examples-ProgrammingModel --filter SchedulerTest --filter ConcurrencyFacilitiesTest \
    --filter HandOverTest --filter SharedCellLitmusTest --filter TaskSchedulingTest \
    --filter RuntimeTablesTest --filter ReferenceFreeValueTest --filter ExportProjectionTest \
    --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 --filter ConformanceExhaustionTest \
    --filter ExportProjectionTest --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance --test ledger_rows
# 4. The gate: both executors, every row of stages 1 and 2, every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 2 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage2_plan.py --check
python3 tools/conformance_sync.py --check
```

`--stage 2` keeps its meaning (every row of stages 1 and 2 `passing`, `withdrawn` exempt). Step 2
is the reference half on its own: 100% in reference mode. Step 4 ingests the reference files and
the soak files together, which states the whole gate in one command:

- `--require-mode reference,parallel` requires both executors to be present;
- the worst-outcome rule fails a row that either executor fails;
- `--require-soak 1000` requires every test of the gated rows to have passed over 1000 seeds.

At equal outcome the entry with the larger `seeds_run` wins, so the soak files' entries carry the
seed count. A single-seed reference entry never satisfies the soak, and a soak entry never hides a
reference failure.

**Why a selection.** The soak runs the packages that hold every test a stage-1 or stage-2 row
lists — `Conformance-*` (the fault-injection tests skip in the plain build and run in the
fault-injection build's soak) and `Examples-ProgrammingModel`. It adds eight classes of
`Kernel-Tests`:

- `SchedulerTest` and `ConcurrencyFacilitiesTest`, the executor's and the facilities' own suites;
- `HandOverTest`, ADR-015's cross-worker visibility tests for the hand-overs H1, H2, H4 and H6;
- `SharedCellLitmusTest`, the store-buffering, message-passing and IRIW litmus tests on executor
  workers;
- `TaskSchedulingTest`, `Task priority:` with its band changes and the pool designators of
  `Task execute:on:` (ADR-011 C.4, H.1; M2's exit);
- `RuntimeTablesTest`, the paths that change runtime-shared tables run from several processes at
  once — symbols interned through `asSymbol` and the live compiler, value classes defined and
  published as code modifications — checking symbol identity, `subclasses` and the class table
  (ADR-015 H7; M2's exit);
- `ReferenceFreeValueTest` and `ExportProjectionTest`, ADR-016 §2–3: reference-free values
  admitted without the walk across futures and shared cells, and failures carrying identity
  graphs through `#projection` as `ProjectedDescription`s, typed and descriptive, with their
  marks and bounds. `ExportProjectionTest >> testExhaustionEndsInTheMinimalFailure` skips in the
  plain build and runs in the fault-injection build's soak.

The 182 tests take 533 s over 1000 seeds under 15 workers, about 0.5 s per seed, with a peak
resident size of 333 MB (load average 3.9–5.5; 170 tests and 519 s before M2's exit, 168 tests
and 524 s before the merge with ADR-012 to ADR-014). ADR-016's two classes bring the selection
to 201 tests: 200 seeds took 86 s under 15 workers (193 passing, the 8 fault-injection tests
skipped), and the fault-injection build's 20 tests (`ConformanceExhaustionTest` and
`ExportProjectionTest`) 5 s (WS-V, 2026-10-18). WS-A4's H5 test
(`HandOverTest >> testActorTurnsHandOverTheBehaviour`, ADR-015 notes) brings the selection to
202 tests; with `ActorTest` beside it (45 tests, which ADR-017 L adds to the stage-3 soak), 247
tests took 107 s over 200 seeds under 15 workers (238 passing, 9 skipped), with
`--ledger-actors 100000` because actor records are never freed (ADR-017 open question 4; WS-A4,
2026-10-18). The whole suite takes 82 s per seed in
parallel mode, because a few Kernel and Web-Server tests run for seconds, so 1000 seeds of it
would take a day.
The full suite runs once under each executor instead: `manytalk test --parallel --timeout 120`
must report the same counts as `manytalk test`. `WebSocketFrameTest>>testSixtyFourBitLength` alone
runs for more than the 10 s default limit of parallel mode.

**The Rust rows.** The cargo test adapter writes the Rust rows (`MT_SOAK_SEEDS=1000` makes every
row test run 1000 seeds, a deterministic body repeated) into the same schema, and they are gated
the same way. Merging them into the corpus run's file (`MT_RESULTS=build/results.json`) works as
well.

**The fault-injection tests.** They are `skipped` in the plain build's files and `passed` in the
fault-injection build's files. The worst-outcome rule makes the pass count, so the three
injection rows are `passing` only when the fault-injection files are on the command line.

**Interleaving tests.** They additionally run under `--seed 7` and `--seeds 1..20` in reference
mode, to show that their scripted orders hold under every seed: a fully constrained script is
seed-independent (ADR-011 A.1 rule 4). In parallel mode a seed is a repetition, not a schedule.
Installed scripts are honoured, and the real interleaving of the workers explores the rest.

### The harness in use

> ADR-012 is applied to the tests: a temporary assigned once (such as a test's `log`) is imported
> by copy without any plan, and the snapshot plans that remain name `var` cells whose snapshot is
> the test's subject. ADR-013 is applied too: those plans are the one `under:` argument of the
> operation (`Task execute: [ ... ] under: #(log)`, `[ ... ] futureUnder: #(counter)`), migrated by
> `manytalk lint corpus --fix` (check `plan-selector`); the specification's `futureSnapshotting:`
> is the same plan written one keyword per facet.

The stage-2 tests of `corpus/Conformance-Concurrency`, `-Transfer`, `-Closures`,
`-SafeCallables`, `-Schemas` and `-Exhaustion` share these patterns:

- **Roles.** A spawned body names its process first (`Processor activeProcess name: 'producer'`);
  the script binds the checkpoints of that process with `checkpoint: #name for: #producer`, so
  the same checkpoint name in another process (the test's own `awaitOutcome`, say) passes
  unconstrained. Recipients of transfers are tasks, so that a receiving domain can terminate
  inside a test (`Task execute: [...] under: #(log)` when `log` is a `var` cell).
- **Holds and releases.** The test waits for a runtime-internal arrival with `Checkpoint await:`
  (not a declared edge), acts (`task cancel`, `receiver abandon`), then releases the held process
  by reaching the predecessor the script declared (`order: #cancelRequested before:
  #claimBeforeAcceptance`). Declared edges form a DAG: the wait side is `await:`, never a second
  edge, which would be a cycle `install` rejects.
- **Observation channel.** Processes write Symbols, values and protocol objects into a
  `SharedStorage` (`log at: 1 put: receiver state`); a `TransferReceiver` crosses into the log as
  a non-authorizing reference whose `state` any holder reads. Owned objects never cross; a root's
  size does.
- **Footprints.** `RuntimeDiagnostics ledgerCounts` before and after: `at: 6` ready endpoints,
  `at: 8` discarded units, `at: 1` children (X-27.6.10-01 is one equality of the whole Array).
- **One method per order**, each claiming the row (and the sibling row where two rows share the
  scenario: F-34.3-108/109, C-6-015/016); a sunit companion carries the same-process legs.
- **Runtime-internal checkpoints bound by the tests**, all present since M2 round 2:
  `#childAccepted` and `#awaitOutcomeParked` (slice 1), `#regionCreateBeforeAcceptance`
  (F-34.3-013; in `regionCreate` before any effect, so a hold and a cancellation there establish
  nothing), `#sharedWriteBeforeAcceptance`, `#claimBeforeAcceptance` and `#claimAccepted`
  (F-34.3-028, F-34.3-011; the latter reached by the corpus façade after the primitive),
  `#abandonBeforeAcceptance`, `#escrowPublishBeforeAcceptance` and `#escrowPublished` (F-34.3-011,
  F-34.3-031, F-34.3-032, C-6-015/016; both at the producer's settlement, masked). A hold at
  `#escrowPublishBeforeAcceptance` is the only way to put a producer "inside publication" while
  the recipient acts: parked at an application checkpoint the producer is a cancellation target
  of the abandonment (§4.20.2). A late publication that finds its endpoint abandoned re-validates
  and discards without ever passing `#escrowPublished`. A held settlement runs again only on its
  hold's release: one picked before it — after a moot wake of the parallel executor or a
  cancellation request — parks at its checkpoint again (slice WS-K28; until then the producer
  could complete before the release once the recipient had abandoned, about one seed in 30 000 to
  90 000 under `--parallel --level0`). A process held at any other checkpoint outlasts a moot wake
  likewise since slice WS-WK; a cancellation request ends its hold.
- **Producer observation.** `futureTransferTo:` answers the receiver (§8.11.3), so a test that
  asserts the producer's outcome spawns it with `Task execute:transferTo:` inside the recipient
  and logs `task observation`, a `Future` that crosses as a protocol object.
- **Typed delivery.** A child's failure whose class has a typed escape schema reaches `value` as
  a fresh instance of that class (`BoundaryViolation`, `OwnershipError`, `Error`, ...; ADR-011
  F.3); `IndependentFailure` is the descriptive and minimal delivery only.
- **Skips.** A test that cannot run in this image calls `self skip: 'reason'` (`TestSkipped`);
  the Exhaustion tests skip without the cargo feature.

### Harness requirements for the design round

1. `Checkpoint reach: #name` as a managed wait honouring an installed `ScheduleScript` in both
   executors; parking is a cancellation point when unmasked; a no-op (parallel) or seeded decision
   point (reference) when no script names it.
2. Runtime-internal checkpoints, with frame context, at every "suspension permitted before
   acceptance" point of the stage-2 facilities and inside masked escrow publication; the plan
   names `#regionCreateBeforeAcceptance`, `#claimBeforeAcceptance`,
   `#escrowPublishBeforeAcceptance`, `#awaitOutcomeParked`.
3. Endpoint state (`receiver state`) observable by any holder as a lifecycle observation; `claim`
   and `abandon` stay bound to the receiving domain; a receiver crosses as a non-authorizing
   reference for that purpose.
4. The recipient creates its endpoint and spawns the producer (`futureTransferTo:`), so a task can
   be the receiving domain; the plan does not need designation of another process's domain.
5. A seeded preemption quantum in the reference worker and all-parked deadlock detection reporting
   `ScheduleProgress::remaining`; a wall-clock timeout per test in parallel mode.
6. `manytalk test --reference --seed N` and `--seeds A..B` with the results additions above;
   failure messages print the seed.
7. `ScheduleScript` and `Checkpoint` classes in the corpus plus `TestCase>>runSchedule:during:`
   in SUnit; one test method per order.
8. `SharedStorage` early in the stream order: it is the observation channel of every
   multi-process test (and the fixture of eight rows).
9. `RuntimeFaultInjection failAt:class:nth:during:` installing the governor runtime-wide for the
   block's extent and answering whether it fired; an operation discriminator on the `Governor`
   (or a documented `nth:` per scenario) so F-34.3-027 can target publication rather than creation.
10. Ledger counts (children, endpoints, regions, shared storages) readable by tests through
    `RuntimeDiagnostics` or a Rust companion, for X-27.6.10-01/02 and C-6-004.
11. An exception cause protocol (F-34.3-183) and a tag-identity accessor on
    `ExceptionEscapeSchema` (F-34.3-173).
12. A decision on whether a global binding may hold a process-owned reference (C-6-001).
13. The `cargo test` adapter emitting the results schema for the three Rust rows.

## Stage 3 plan

Milestone M3 (ADR-017) turns the 11 stage-3 rows green: F-34.3-007 ("actor waits with
active-turn exclusion"), the six "Actors" bullets of §34.3 (F-34.3-113 to F-34.3-118), the three
mailbox bullets of Companion §6 (C-6-007 to C-6-009) and example 6 of §33.6 (E-33.6-06), every
stage-1 and stage-2 row staying green, under both executors and over the 1000-seed soak (ADR-017
L). `conformance/stage3-plan.toml` is the machine-readable plan — one `[[row]]` per row with its
full assertion sketch — and `python3 tools/stage_plan.py --stage 3 --check` keeps it in step with
the matrix. The rows' tests are WS-D3's `corpus/Conformance-Actors`; example 6 is
`Examples-ProgrammingModel.Example06ActorWaitCycle` with its narrative in
`docs/understand/programming-model/06-actor-wait-cycle.md`. The first versions of the row tests that WS-A4
wrote in `Kernel-Tests.ActorTest` carry no `<conforms:>` pragma and stay there as runtime tests,
so each row is proven once. Five of them checked nothing that the row's test does not, and went on
2026-12-24.

### Vocabulary

Facilities: `actor-exclusion` (§13.1, §15.9.1), `turn-initialization` (§13.2–13.3, §15.9.4),
`actor-isolation` (§14.1, §14.3, §34.1), `actor-composition` (§15.9.2–15.9.5),
`actor-diagnostics` (§31.1), `mailbox-admission` (Companion §3.1–3.5) and `actor-lifecycle`
(§15.7–15.8, Companion §3.7). The forms are stage 2's; an `interleaving` row of stage 3 also names
the runtime-internal checkpoints of ADR-017 G its scripts bind (`checkpoints`:
`actorSendBeforeAcceptance`, `actorAccepted`, `actorTurnStarted`, `actorTurnEnded`,
`actorClosing`, and since M4 `actorClosed`, ADR-018 I's checkpoint after the closing
transition), and an `interleaving` row of any stage lists at least one matrix test per order.
Streams: `WS-A4` (the actor core, whose code makes every row pass) and `WS-D3` (the tests).

Counts: 7 `sunit`, 5 `interleaving`, 3 `fault-injection`; Conformance-Actors 11, Conformance-Exhaustion 3,
Examples-ProgrammingModel 1 (slice A14 added four rows of the Foundation and Companion revision of
2026-10-19: C-6-017 to C-6-019 and X-27.6.10-08).

### Rows

| ID | Facility | Form (orders; checkpoints) | Tests | Sketch |
|---|---|---|---|---|
| F-34.3-007 | actor-exclusion | interleaving (`waitingTurnKeepsExclusion`; `#actorTurnStarted`, `#actorTurnEnded`) | `ActorExclusionTest` (1) | A turn waits on a future, a message accepted meanwhile stays queued; held at `#actorTurnEnded` in its cleanup the turn is still active and the message not started; then the later turn starts |
| F-34.3-113 | actor-exclusion | interleaving (`parkedTurnExcludesLaterTurns`; `#actorTurnStarted`, `#actorTurnEnded`) | `ActorExclusionTest` (1) | A turn parked on a request to an actor whose turn is held at `#actorTurnStarted`: `RuntimeDiagnostics actors` shows it active with the later message queued, its edge `#future`/`#active`; held at `#actorTurnEnded` it still excludes the later turn |
| F-34.3-114 | actor-exclusion | sunit | `ActorExclusionTest` (2) | A requester on a request queued behind a busy turn is not helped into it (edge `#queued`; served later by a turn Process that is not the requester's); the A→B→A cycle starts no second turn of A and never runs B's request on A's process; cancelling the client's request breaks it |
| F-34.3-115 | turn-initialization | sunit | `ActorCompositionTest` (2) | A continuation runs after the earlier turn's `ensure:`, in another Process with another pid, with the default process-local value and no binding of the earlier turn; its `ZeroDivide` escapes the earlier turn's handler to the reporter; the earlier request's cancellation does not reach it |
| F-34.3-116 | actor-isolation | sunit | `ActorIsolationTest` (4) | Futures and tasks made in a turn cannot capture actor-owned state, the behaviour or a transfer descriptor (`BoundaryViolation`), nor a planless cell (`InvalidCapture`); transferred storage moves authority both ways (the retained aliases fault with `OwnershipError`); the §15.9.3 coordinator outlives its turn and reports outcomes as data by a later message |
| F-34.3-117 | actor-diagnostics | sunit | `ActorDiagnosticsTest` (3) | The A↔B cycle is one chain with `cycle` true, `#active` and `#queued` known edges and retained exclusion; a chain leading into the cycle is marked too; a checkpoint wait is an unknown edge, a waiting sender a `#pending` one; read-only diagnostic data; inspection resolves nothing |
| F-34.3-118 | actor-composition | interleaving (`completionAfterAnInterveningTurn`; `#actorSendBeforeAcceptance`) | `ActorCompositionTest` (2) | §15.9.2: B's completion held before acceptance while an intervening turn of A changes the version; the completion is not applied; a duplicate and an unknown identifier are refused (sunit companion) |
| C-6-007 | mailbox-admission | sunit | `ActorMailboxTest` (1) | A full rejecting mailbox refuses an envelope one-way and as a request (`MailboxFull`); ledger and record unchanged; the sender keeps, unseals and writes its unit |
| C-6-008 | mailbox-admission | interleaving (`cancelBeforeWaitingSendAcceptance`, `acceptWaitingSendBeforeCancellation`; `#actorSendBeforeAcceptance`, `#actorAccepted`) | `ActorMailboxTest` (2) | A woken waiting sender cancelled before acceptance accepts and transfers nothing and releases its slot; cancelled after acceptance, its message runs and its unit stays moved |
| C-6-009 | actor-lifecycle | interleaving (`closeWhileSendersAwaitCapacity`; `#actorSendBeforeAcceptance`, `#actorClosing`, `#actorClosed`) | `ActorMailboxTest` (2) | Closing while one sender holds a handed slot and another waits: both get `ActorUnavailable` and keep their units, the queued request fails `ActorTerminated`, the queued note is reported `#discarded`; companion: the actor closes itself |
| E-33.6-06 | actor-composition | sunit | `Example06ActorWaitCycle` (3) | The warehouse/pricer cycle shown by `waitChains` and broken by cancellation; the correlation-identifier composition with §15.9.5's three notifications; a stale quote after an intervening restock |
| C-6-017 | mailbox-admission | sunit | `ActorMailboxTest` (1; slice A14) | An actor spawned without a capacity declaration: `Actor defaultMailboxCapacity` messages queue behind a held turn, the next send is `MailboxFull`; one declared `#unbounded` accepts it |
| C-6-018 | mailbox-admission | fault-injection | `ConformanceExhaustionTest` (1; slice A14) | An admission failure at `#actorSend` is `ResourceExhausted`, never `MailboxFull`: footprint unchanged, the envelope still the sender's |
| C-6-019 | mailbox-admission | fault-injection | `ConformanceExhaustionTest` (1; slice A14) | A waiting mailbox with room under an admission failure ends the send at once with `ResourceExhausted` |
| X-27.6.10-08 | mailbox-admission | fault-injection | `ConformanceExhaustionTest` (2; slice A14) | §27.6.10's message-acceptance row: rejecting or waiting, the sender gets a resource failure without waiting, nothing accepted |

M2 rows with an actor leg (ADR-017 L): F-34.3-146 gains the actor-exclusive leg the stage-2 plan
left to M3 (`ActorIsolationTest>>testSafeCallablesCannotCaptureActorExclusiveStorage`: safe
callables made in a turn cannot capture actor-owned storage, `InvalidCapture`), so the stage-2
gate runs it too. F-34.3-030's optional in-image claim/abandon race across actor turns is not
written: the turns of one actor never overlap, so a claim and an abandonment issued by two turns
are the two sequential orders `Conformance-Transfer` already has, and the race stays the Rust
row's.

### Rows ambiguous or only partly testable as written

- **F-34.3-114 helping and inlining.** Helping is an executor policy the image cannot watch. A
  queued message has a record and a pid but no process (ADR-017 C.2), so the tests assert the
  consequences: the wait edge stays `#queued`, no second turn of the actor exists, and the message
  runs later in a turn Process distinct from the waiting one.
- **F-34.3-116 retained aliases.** Captures are refused at creation, so independent work never
  holds an alias into actor storage through them. The retained-alias legs are the transfers in
  which an alias legitimately exists and must fault: storage transferred out of the actor to a
  coordinator (§14.3, the actor's alias faults) and a coordinator's own unit transferred into an
  actor (the coordinator's alias faults).
- **C-6-008 "the Task is established".** The sender is cancelled inside the send façade (held at
  `#actorAccepted`), so the request's `Task` never reaches it; the establishment is observed
  through acceptance's other effects — the unit moved, the message ran, nothing is left behind.
- **C-6-009 the release point.** The script releases the woken sender after the transition, not
  at `#actorClosing`: that checkpoint precedes the transition, so a release there lets the sender
  race the closing under the parallel executor, and an acceptance before the transition — its
  message then drained — is a legal outcome of §15.7 that this order does not assert. In M3 the
  release point was a checkpoint `#closed` the test reached after `close` returned; since M4 it is
  the runtime's `#actorClosed`, arrived at inside `close` right after the transition, the drain
  and the senders' wake (ADR-018 I).

### The actor harness

The tests share `ConformanceActorCase` (no tests of its own) and the behaviours
`ConformanceActorProbe`, `ConformanceCorrelatingActor` and `ConformanceCorrelationWorker`:

- **Observation channel.** A behaviour logs into a `SharedStorage` given as its spawn arguments
  (cell 1 counts the entries): Symbols, Integers, actor references, `Process` references. A
  reply that is an Array would be actor-owned and fail the request (§15.5), so verdicts are
  logged, not answered.
- **Names.** Every actor has a name of its own: its turns' processes carry it, the scripts bind
  roles to it, and `RuntimeDiagnostics actors` — which lists every actor of the session,
  terminated ones included (ADR-017 A4.5) — is searched for the newest record with that name and
  the identity hash of the reference (`rowOf:`).
- **One turn, one role.** A turn passes `#actorTurnStarted` under its actor's name and may
  relabel itself (`Process >> name:`) before it waits, so a script binds `#actorTurnEnded`,
  `#actorSendBeforeAcceptance` or `#actorAccepted` of that one turn; a declared name is consumed
  by one arrival, and a second turn arriving under the same role would be a script error
  (`InvalidSchedule`). A test settles every actor its script names (two request round trips)
  before it installs the script, so no init turn arrives at a declared checkpoint. Since M4 a
  script may instead bind one turn by its occurrence (`checkpoint: #actorTurnStarted for: 'A'
  occurrence: 3`, ADR-018 I), the other turns of the actor passing unconstrained.
- **Holds and inspections.** The test waits for a process to park at the held checkpoint
  (`RuntimeDiagnostics processes`), inspects (`actors`, `waitChains`, the log), then reaches the
  predecessor the script declared. Busy turns poll a flag cell with `Processor yield`, a
  cancellation point, so closing and request cancellation end them cooperatively.
- **Leftovers.** No test leaves a turn running or a sender waiting; a test that counts ledger
  records waits until the count returns to its value before the scenario.

### The stage-3 gate

The stage-2 gate with `--stage 3` and the extended soak selection (ADR-017 L):

```sh
# 1. The reference run: the whole suite in the plain build (the fault-injection tests skip) and
#    the fault-injection build's injection tests
cargo build --release -p manytalk
./target/release/manytalk build corpus -o build/kernel.mtimage
./target/release/manytalk test --coverage -o build/results.json
cargo build --release --features fault-injection -p manytalk --target-dir target/fi
./target/fi/release/manytalk test --filter ConformanceExhaustionTest --coverage -o build/results-fi.json
# 2. The Rust rows
MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows
# 3. The soak (parallel executor): the stage-2 selection plus the actor suites (Conformance- already
#    matches Conformance-Actors; ActorTest is new). The selection spawns about 90 actors per seed;
#    terminated actors' records are reclaimed (ADR-017 amendment), and since slice WS-W2.3 a
#    collection reclaims an idle actor nothing reaches, so the actor table's default capacity holds.
./target/release/manytalk test --parallel --seeds 1..1000 --filter Conformance- \
    --filter Examples-ProgrammingModel --filter SchedulerTest --filter ConcurrencyFacilitiesTest \
    --filter HandOverTest --filter SharedCellLitmusTest --filter TaskSchedulingTest \
    --filter RuntimeTablesTest --filter ReferenceFreeValueTest --filter ExportProjectionTest \
    --filter Conformance-Actors --filter ActorTest --filter PrimitiveBarrierTest \
    --filter TranscriptServiceTest --filter SystemChangeNotifierTest \
    --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 \
    --filter ConformanceExhaustionTest --filter ExportProjectionTest --filter ActorTest \
    --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance --test ledger_rows
# 4. The gate: both executors, every row of stages 1 to 3, every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 3 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage_plan.py --stage 3 --check
python3 tools/stage_plan.py --stage 2 --check
python3 tools/conformance_sync.py --check
```

`--stage 3` requires every row of stages 1 to 3 `passing` (98 rows); the stage-2 gate (`--stage
2`, 87 rows) runs from the same files. The interleaving tests of stage 3 also run over reference
seeds (`manytalk test --filter Conformance-Actors --seeds 1..300`): their scripts hold under every
seed.

**Figures** (WS-D3, 2026-10-18; 16-core Apple Silicon, other streams building meanwhile). The
whole suite is 624 tests, 616 passing and the 8 fault-injection tests skipped, under each
executor (`manytalk test`, 84 s for seed 1; `manytalk test --parallel --timeout 120`, 84 s). The
extended selection — the stage-2 selection's 201 tests plus `ActorTest` (36),
`Conformance-Actors` (21) and `Example06ActorWaitCycle` (3), 261 tests — took 143 s for 200 seeds
under 15 workers (253 passing, the 8 fault-injection tests skipped; the stage-2 selection alone
took 86 s), the fault-injection build's 20 tests 5 s, and the gate over those files passed with
`--require-soak 200`: all 98 rows of stages 1 to 3, and the 87 of the stage-2 gate. The actor
suites do not scale linearly with the seeds: actor records live for the session (ADR-017 open
question 4), so every `RuntimeDiagnostics actors` snapshot grows with the actors spawned so far —
the 60 actor tests took 21 s for 100 seeds and 121 s for 300, while the actor tests that take no
snapshot scale linearly. Extrapolated, 1000 seeds of the extended selection take about half an
hour, two thirds of it in the actor suites. Under `MANYTALK_GC_STRESS=3` the 24 new tests pass
over 20 reference seeds; under `--parallel` 23 pass over 40 seeds, and C-6-008's acceptance-first
order exposed a runtime defect of the request-with-envelope path (ADR-017, "Implementation notes
(WS-D3)"), fixed in A4.7. The gate's soak runs without stress. After the merge of the actor core
and WS-D3 (2026-10-18), the whole suite is 634 tests, 625 passing and 9 skipped, under each
executor; the extended selection — 274 tests with A4.7's `ActorTest` (45) — took 161 s for 200
seeds, the gate passing at `--require-soak 200` (98 and 87 rows); C-6-008's acceptance-first order
passes 40 parallel seeds under `MANYTALK_GC_STRESS` 3 and 7 each.

**At M3's close** (integrator, 2026-10-18; main after the merges of WS-A4, WS-D3, WS-K1 and
WS-E4). The whole suite is 665 tests, 656 passing and the 9 fault-injection tests skipped, under
each executor (86 s each). The soak selection above — 297 tests, with WS-K1's
`PrimitiveBarrierTest` and the services' `TranscriptServiceTest` and `SystemChangeNotifierTest` —
passed 1000 parallel seeds under 15 workers in 3056 s (288 passing, 9 skipped) with a peak
resident size of 1.25 GB; both figures grow with the actor records the session keeps (ADR-017
open question 4; M2's 182-test soak took 533 s and 333 MB). The fault-injection build's 65 tests,
`ActorTest` among them, passed 1000 seeds in 325 s; the Rust rows passed with
`MT_SOAK_SEEDS=1000`; the gate passed with all 98 rows of stages 1 to 3 at `--require-soak 1000`,
and the 87 of stage 2.

`PrimitiveBarrierTest` (WS-K1; ADR-002, the note on primitives) joined the extended selection. Its
9 tests check that the primitives receiving application storage — value completion, the
`StringBuilder` appends, `Exception >> signal`, `Error >> defaultAction`, the host primitives, the
schedule-script and checkpoint names — refuse a retained alias into a unit an actor owns now, with
`OwnershipError` before any effect. No row lists them; they are in the soak because every row's
isolation rests on the barrier. Each test spawns one keeper actor, 9 per seed, which the raised
`--ledger-actors` covers: at the default capacity of 4096 records, 1000 seeds exhaust the table.
1000 seeds of the 9 tests took 6.3 s under 15 workers (2026-10-18). From M4 slice 0 the runner
closed each keeper when its test ended and the record was reclaimed; since slice WS-W2.3 (ADR-023
D.4; the administrator's decision D47) a collection reclaims each idle keeper once nothing reaches
it, so the default capacity holds.

**Freeing actor records** (M4 slice 0, WS-A5, 2026-10-18; ADR-017, "Amendment (M4 slice 0,
D17)"). The soak runs at the default `--ledger-actors` (4096): a terminated actor's record is
reclaimed once nothing refers to it, and `manytalk test` closed the actors a test left idle, so
the actor table held the image's actors and those of one test, and `RuntimeDiagnostics actors`
stayed as short. The actor suites now scale linearly: their 69 tests (`ActorTest`,
`Conformance-Actors`, `Example06ActorWaitCycle`) took 11.9 s for 100 parallel seeds and 35.9 s for
300, with peaks of 34 MB and 57 MB — 22.9 s, 136.1 s, 89 MB and 171 MB on fef329d with
`--ledger-actors 200000`. The soak selection's 297 tests passed 200 parallel seeds in 535 s with
a 183 MB peak (587 s and 321 MB before, its other suites dominating the time), the fault-injection
build's 65 tests 200 seeds in 16 s, and the gate passed at `--require-soak 200` with all 98 rows
of stages 1 to 3 (87 for stage 2). The whole suite is 670 tests, 661 passing and 9 skipped, under
each executor; `Kernel-Tests` `ActorReclamationTest` is not in the soak selection (its first test
spawns twice the table's capacity of actors). Since slice WS-W2.3 (ADR-023 D.4; the administrator's
decision D47) the runner closes no actor: a collection reclaims a finished test's idle actors that
nothing reaches, the runner collecting between two tests once the tests since its last collection
have left sixteen of them, and the stage-3 soak over 200 parallel seeds held at most 22 actor
records at once (ADR-023's notes of slice W2.3).

**A linear soak** (WS-K2, 2026-10-18; ADR-017, "Fix notes (WS-K2, M4)"). The selection still grew
faster than its seeds — 7.3 s for 10 parallel seeds, 76.2 s for 40 and 540.0 s for 200 on fd163e2
— and 421 s of the 540 were one test: `TranscriptServiceTest >> testContentsKeepsTheRecentOutput`
searched `Transcript contents`, which holds the session's output up to 16384 characters, with a
`String >> at:` that copied and decoded the whole string at every call and an `indexOfSubstring:`
that copied the candidate at every position, so each seed searched further than the one before at
about 100 µs a character. With both reading in place, the selection's 297 tests (288 passing, 9
skipped) take 5.1 s, 20.6 s and 112.7 s for 10, 40 and 200 parallel seeds under 15 workers —
0.51, 0.52 and 0.56 s per seed — with a 183 MB peak at 200. What remains above linear is four
tests, 14.4 s of the 112.7: the contents search, which grows with the buffer until it is full
(1.7 s for 200 seeds), and three that grow with the run-time value classes the selection declares
at every seed and never removes, about 17 per seed — `RuntimeTablesTest`'s two definition tests,
which look their classes up in `ValueObject subclasses` (3.7 s and 3.4 s), and `HandOverTest >>
testOwnedWordsSurviveCollectionsLedElsewhere`, whose collections copy them (5.6 s); the other 293
tests scale by 5.0 from 40 to 200 seeds. The fault-injection build's 65 tests passed 200 seeds in
16.4 s and 1000 in 84.4 s, and the gate passed at `--require-soak 200` with all 98 rows of stages 1
to 3 (87 for stage 2). `ActorMailboxTest >> testClosingWhileSendersAwaitCapacity` failed about once
in 1600 parallel seeds since M3 (5 of 8000 on fd163e2: closing could cancel a turn before its first
send); it now waits for that turn and passed 8000. The whole suite is 676 tests, 667 passing and 9
skipped, under each executor, in 12.5 s instead of 88 s, and `--parallel` no longer needs
`--timeout 120`: `WebSocketFrameTest >> testSixtyFourBitLength` and `HttpServerTest >>
testServesScriptsAndStylesWithoutAToken` had spent their time indexing long strings.

## Stage 4 plan

Milestone M4 turns the 75 stage-4 rows green (ADR-018 M.1; 77 since the
specification's revision of 2026-10-19 added F-34.3-193 and F-34.3-197, 86 since its
default-allocation revision of the same day, below, and 89 since the revision observing scoped
results per child): the borrow
bullets of §34.3 (F-34.3-018 to F-34.3-024), its §6.8 and §11.9 bullets (F-34.3-005, F-34.3-039,
F-34.3-040, F-34.3-044 to F-34.3-046), the structured-outcome bullets (F-34.3-012, F-34.3-067 to
F-34.3-077, F-34.3-079), "Delegated allocation" (F-34.3-092 to F-34.3-101, F-34.3-104), the
stage-4 part of "Required illustrative outcome" (F-34.3-134, F-34.3-136, F-34.3-137, F-34.3-140,
F-34.3-141) and "Recursive allocation delegation" (F-34.3-158 to F-34.3-167, F-34.3-170 to
F-34.3-172), Companion §6's structured-admission bullets (C-6-011 to C-6-014), §27.6.10 rows 4, 5
and 7 (X-27.6.10-04, -05, -07), the §33.6 examples 1–3, 8, 12–14, 23 and 27–29 and the corpus
patterns R-4.22.12.5-01 and R-4.23.9-01 — every row of stages 1 to 3 staying green, under both
executors and over the 1000-seed soak (ADR-018 M.5). `conformance/stage4-plan.toml` is the
machine-readable plan, one `[[row]]` per row with its full assertion sketch, and `python3
tools/stage_plan.py --stage 4 --check` keeps it in step with the matrix; a tool test pins M.1's
counts. The default-allocation revision of 2026-10-19, which M4's follow-up slice A9 implements
(ADR-018 amendment A9), adds F-34.3-202 to F-34.3-209 and E-33.6-30 and withdraws F-34.3-095,
F-34.3-140, F-34.3-141, F-34.3-158, F-34.3-159, E-33.6-13, E-33.6-27, E-33.6-28 and
R-4.22.12.5-01: their plan entries stay, saying why, and no test claims them. The rows' tests are WS-D4's: the packages `Conformance-Borrowing`,
`Conformance-Allocation` and `Conformance-Structured`, and additions to `Conformance-Exhaustion`
and `Conformance-Closures`. The examples and patterns are WS-C5's (`Examples-ProgrammingModel`,
round 2). Two stage-2 rows gain legs (M.2): F-34.3-146 a borrowed leg in
`Conformance-SafeCallables`, F-34.3-033 an in-image retained-alias leg in `Conformance-Transfer`.

**Skeletons first.** In round 1 nothing structured runs, so every test of a stage-4 row — and the
two legs — is written as the specification demands, with the assertions it will make, and calls
`self skip: 'needs <slices> (ADR-018 N)'` as its first statement, naming the slices of ADR-018 N
it waits for (`WS-A6.1` to `WS-A6.4`, `WS-A8.1` to `WS-A8.4`, `WS-F3.1` to `WS-F3.6`).
`manytalk test` reports such a test `skipped` with that reason; `conformance_sync.py --sync` links
it, so its row is `planned`, and `tools/conformance_results.py` never counts a skip as passing,
so no stage-4 row turns `passing` before its tests run. Round 2 removes each skip as the slices it
names merge, fixes what the implementation reveals and brings every row green. WS-F3.6 removed the
skips of the 56 skeletons that waited for it: 55 run under both executors and in the fault-injection
build, five after a change of the test (ADR-018 "Implementation notes (WS-F3, round 2)"), and
F-34.3-137's skips again, waiting for the administrator's decision on the category of a dead
temporary descriptor. WS-D4's round 2 reviewed those changes (each kept, ADR-018 "Implementation
notes (WS-D4, round 2)"), ran every skeleton over 1000 reference and 300 parallel seeds — one race
of a test was closed (F-34.3-022's second order) — and under `MANYTALK_GC_STRESS`, linked
X-27.6.10-05's Rust companion, and recorded the results: 61 of the 62 rows of the conformance
packages are `passing`, F-34.3-137 is `planned`, and the 13 examples and patterns are WS-C5's:
its round 2 wrote their tests in `Examples-ProgrammingModel` (`planned` until the gate ingests
their results; ADR-018 "Implementation notes (WS-C5)").

**Suspended authority (D23; ADR-019 I.1, Q.3; WS-A9.1).** Since M5's slice WS-A9.1 an access
whose authority a live ordinary grant suspends signals `AccessSuspended`, the refinement of
`OwnershipError` its handlers also receive, and the stage-4 tests that observe one compare with
`#AccessSuspended` (`faultOf:` answers the class name; a `should:raise:` names the class):
F-34.3-018 and F-34.3-020 (the writers of a read-only borrow, through the owner's alias and every
read-write `SharedReference`), F-34.3-019 (the owner's aliases during an exclusive borrow, whose
`should:raise:` the subclass satisfied before), F-34.3-098, F-34.3-104 and F-34.3-204 (the owner's
probes of a node under a live allocation or default lease), F-34.3-136 (the builder's aliases into
ranges it lent) and F-34.3-165 and F-34.3-170 (the owner while the lease tree holds). Missing
authority keeps `OwnershipError` — a sibling's, a descendant's or a stranger's access, a write
under the writer's own read-only lease (F-34.3-020's borrower), a write through a read-only
`SharedReference` (F-34.3-018), a slot not lent (F-34.3-092), a child's activation and blocks
(F-34.3-207), a stranger's scope operations (F-34.3-076) —, and so do refused establishments
(F-34.3-097, F-34.3-134, F-34.3-161, F-34.3-208). `conformance/stage4-plan.toml`'s assertions
say which; the row counts are unchanged.

### Vocabulary

Facilities (`STAGES[4]` of `tools/stage_plan.py`): `borrowing` (§4.11, §4.15–4.16.2),
`disjoint-plans` (§4.16.3–4.16.4), `capture-boundary` (§6.8.5–6.8.7), `allocation-leases`
(§4.21), `redelegation` (§4.22), `temporary-footprints` (§4.23), `task-scopes` (§10, §8.6–8.10),
`parallel-collections` (§11.1–11.8), `transfer-collections` (§11.9), `reductions` (§12),
`structured-admission` (Companion §4) and `exhaustion` (§27.6.10). The forms are stage 2's: 53
`sunit` rows (12 of them examples and patterns), 14 `interleaving`, 8 `fault-injection`, no
`rust-harness` row — X-27.6.10-05 has a Rust companion, WS-A8's
`mt-conformance::lease_rows::nested_return_allocates_nothing` (ADR-018 M.1). Packages:
Conformance-Allocation 29, Conformance-Structured 17, Examples-ProgrammingModel 13,
Conformance-Exhaustion 7, Conformance-Borrowing 7, Conformance-Closures 2. Primary streams — the
stream whose code makes the row pass: WS-A6 8, WS-A8 30, WS-F3 24, WS-C5 13; WS-D4 writes the
conformance packages' tests, and WS-A7 (drivers, cheaper children) and WS-E5 (the inspector)
contribute. An `interleaving` row names the runtime-internal checkpoints of ADR-018 I its scripts
bind: `scopeForkBeforeAcceptance`, `scopeForkAccepted`, `scopeJoinParked`,
`collectionBeforeAdmission`, `collectionAdmitted`, `callbackStarted`, `leaseGranted`,
`leaseReturnBeforeAcceptance`, `leaseReturned`, `collectionHandoffBeforeAcceptance`,
`collectionHandoffAccepted` and `actorClosed`.

### Rows

The tests are those `conformance_sync.py` links (the count per class; X-27.6.10-05's Rust
companion linked by hand, declared in its plan entry's `companions`), the streams the plan's
(primary first). Since round 2 every test of a conformance package runs but F-34.3-137's; the
examples and patterns are WS-C5's, written in its round 2 (one class per example, the pattern
tests in examples 23 and 28; since slice A9 example 28 is withdrawn, and example 12's tests
also claim the stage-6 pattern R-4.22.11-02).

| ID | Facility | Form (orders; checkpoints) | Tests | Streams |
|---|---|---|---|---|
| F-34.3-018 | borrowing | sunit | `ConformanceBorrowTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-019 | borrowing | interleaving (`ownerAliasDuringExclusiveBorrow`; `#leaseReturned`) | `ConformanceBorrowTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-020 | borrowing | interleaving (`writersDuringReadOnlyBorrow`; `#leaseReturned`) | `ConformanceBorrowTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-021 | borrowing | sunit | `ConformanceBorrowTest` (2) | WS-A6, WS-F3, WS-D4 |
| F-34.3-022 | borrowing | interleaving (`cancelWhileBorrowing`, `cleanupFailsDuringReturn`; `#leaseReturnBeforeAcceptance`, `#leaseReturned`, `#scopeJoinParked`) | `ConformanceBorrowTest` (2) | WS-A6, WS-F3, WS-D4 |
| F-34.3-023 | disjoint-plans | sunit | `ConformanceDisjointPlanTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-024 | disjoint-plans | sunit | `ConformanceDisjointPlanTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-039 | capture-boundary | sunit | `ConformanceClosuresTest` (1) | WS-F3, WS-D4 |
| F-34.3-040 | capture-boundary | sunit | `ConformanceClosuresTest` (1) | WS-A6, WS-F3, WS-D4 |
| F-34.3-005 | parallel-collections | sunit | `ConformanceCollectionTest` (2) | WS-F3, WS-D4 |
| F-34.3-012 | task-scopes | interleaving (`cancelOwnerWhileChildrenRun`, `cancelOwnerWhileJoining`; `#scopeJoinParked`) | `ConformanceScopeTest` (2) | WS-F3, WS-A6, WS-D4 |
| F-34.3-071 | task-scopes | interleaving (`failureThenOwnerCancelled`) | `ConformanceScopeTest` (1) | WS-F3, WS-D4 |
| F-34.3-072 | task-scopes | interleaving (`cleanupFailsAfterCancellation`; `#scopeJoinParked`) | `ConformanceScopeTest` (1) | WS-F3, WS-D4 |
| F-34.3-073 | task-scopes | sunit | `ConformanceScopeTest` (1) | WS-F3, WS-D4 |
| F-34.3-074 | task-scopes | sunit | `ConformanceScopeTest` (1) | WS-F3, WS-D4 |
| F-34.3-075 | task-scopes | sunit | `ConformanceScopeTest` (1) | WS-F3, WS-D4 |
| F-34.3-076 | task-scopes | sunit | `ConformanceScopeTest` (2) | WS-F3, WS-A6, WS-D4 |
| F-34.3-193 | task-scopes | sunit | `ConformanceScopeTest` (1; the revision of 2026-10-19) | WS-F3, WS-D4 |
| F-34.3-210 | task-scopes | sunit | `ConformanceScopeTest` (1; slice A10) | WS-F3, WS-D4 |
| F-34.3-211 | task-scopes | sunit | `ConformanceScopeTest` (1; slice A10) | WS-F3, WS-D4 |
| F-34.3-212 | task-scopes | sunit | `ConformanceScopeTest` (1; slice A10) | WS-F3, WS-D4 |
| F-34.3-197 | borrowing | sunit | `ConformanceScopeTest` (1; the revision of 2026-10-19) | WS-F3, WS-A6, WS-D4 |
| F-34.3-067 | parallel-collections | sunit | `ConformanceCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-068 | parallel-collections | sunit | `ConformanceCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-069 | parallel-collections | sunit | `ConformanceCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-070 | reductions | sunit | `ConformanceCollectionTest` (1; the fold's test withdrawn with the fold, slice A12) | WS-F3, WS-D4 |
| F-34.3-079 | parallel-collections | sunit | `ConformanceCollectionTest` (2) | WS-F3, WS-D4 |
| F-34.3-044 | transfer-collections | sunit | `ConformanceTransferCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-045 | transfer-collections | sunit | `ConformanceTransferCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-046 | transfer-collections | interleaving (`cancelBeforeHandoff`, `cancelAfterHandoff`; `#collectionHandoffBeforeAcceptance`, `#collectionHandoffAccepted`) | `ConformanceTransferCollectionTest` (2) | WS-F3, WS-D4 |
| F-34.3-077 | transfer-collections | sunit | `ConformanceTransferCollectionTest` (1) | WS-F3, WS-D4 |
| F-34.3-092 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-093 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-094 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-095 | allocation-leases | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-096 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-097 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-098 | allocation-leases | interleaving (`ownerReadsInstalledFreshNode`; `#leaseReturned`) | `ConformanceAllocationLeaseTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-099 | allocation-leases | interleaving (`siblingReadsInstalledFreshNode`; `#leaseReturned`) | `ConformanceAllocationLeaseTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-100 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-101 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-104 | allocation-leases | interleaving (`cancelledChildHoldsLeaseInCleanup`) | `ConformanceAllocationLeaseTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-202 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-203 | allocation-leases | sunit | `ConformanceDefaultAllocationTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-204 | allocation-leases | interleaving (`ownerReadsInstalledDefaultNode`; `#leaseReturned`) | `ConformanceDefaultAllocationTest` (1; slice A9) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-205 | allocation-leases | sunit | `ConformanceAllocationLeaseTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-207 | allocation-leases | sunit | `ConformanceDefaultAllocationTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-134 | temporary-footprints | sunit | `ConformanceTemporaryFootprintTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-136 | temporary-footprints | interleaving (`builderAliasDuringRangeBorrow`; `#leaseReturned`) | `ConformanceTemporaryFootprintTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-137 | temporary-footprints | sunit | `ConformanceTemporaryFootprintTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-140 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-A8, WS-F3, WS-D4 |
| F-34.3-141 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-A8, WS-F3, WS-D4 |
| F-34.3-158 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-A8, WS-F3, WS-D4 |
| F-34.3-159 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-A8, WS-F3, WS-D4 |
| F-34.3-160 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-161 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-162 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-163 | redelegation | interleaving (`siblingReadsDescendantFreshNode`; `#leaseReturned`) | `ConformanceRedelegationTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-164 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-165 | redelegation | interleaving (`ownerExcludedUntilOutermostReturn`; `#leaseReturned`) | `ConformanceRedelegationTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-166 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-167 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-170 | redelegation | interleaving (`cancelTreeWhileDescendantsHold`; `#leaseReturned`) | `ConformanceRedelegationTest` (1) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-171 | redelegation | sunit | `ConformanceRedelegationTest` (1) | WS-A8, WS-F3, WS-D4 |
| F-34.3-172 | redelegation | sunit | `ConformanceRedelegationTest` (2) | WS-A8, WS-A6, WS-F3, WS-D4 |
| F-34.3-206 | redelegation | sunit | `ConformanceRedelegationTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-208 | redelegation | sunit | `ConformanceRedelegationTest` (1; slice A9) | WS-A8, WS-F3, WS-D4 |
| F-34.3-209 | redelegation | sunit | `ConformanceRedelegationTest` (2; slice A9) | WS-A8, WS-F3, WS-D4 |
| C-6-011 | structured-admission | fault-injection (`#beforeCompoundAcceptance`, `#admission`) | `ConformanceStructuredExhaustionTest` (2) | WS-F3, WS-D4 |
| C-6-012 | structured-admission | fault-injection (`#beforeCompoundAcceptance`, `#admission`) | `ConformanceStructuredExhaustionTest` (2) | WS-F3, WS-A6, WS-D4 |
| C-6-013 | structured-admission | fault-injection (`#afterChildAcceptance`, `#application`) | `ConformanceStructuredExhaustionTest` (1) | WS-F3, WS-D4 |
| C-6-014 | structured-admission | fault-injection (`#afterChildAcceptance`, `#application`) | `ConformanceStructuredExhaustionTest` (1) | WS-F3, WS-D4 |
| X-27.6.10-04 | exhaustion | fault-injection (`#duringTransferCollectionAssembly`, `#application`) | `ConformanceStructuredExhaustionTest` (1) | WS-F3, WS-D4 |
| X-27.6.10-05 | exhaustion | fault-injection (`#duringNestedLeaseReturn`, `#admission`) | `ConformanceStructuredExhaustionTest` (1), companion `mt-conformance::lease_rows::nested_return_allocates_nothing` | WS-A8, WS-F3, WS-D4 |
| X-27.6.10-07 | exhaustion | fault-injection (`#duringAggregateConstruction`, `#reporting`) | `ConformanceStructuredExhaustionTest` (2) | WS-F3, WS-D4 |
| E-33.6-01 | allocation-leases | sunit | `Example01PrivateNodeInBorrowedSlot` (1) | WS-C5, WS-A6, WS-F3 |
| E-33.6-02 | allocation-leases | sunit | `Example02AllocationLeaseGrowth` (1) | WS-C5, WS-A8, WS-F3 |
| E-33.6-03 | allocation-leases | sunit | `Example03FailureKeepsInsertedNode` (1) | WS-C5, WS-A8, WS-F3 |
| E-33.6-08 | parallel-collections | sunit | `Example08SafeCallableInCollection` (1) | WS-C5, WS-F3 |
| E-33.6-12 | redelegation | sunit | `Example12RecursiveConstruction` (2; slice A9) | WS-C5, WS-A8, WS-F3 |
| E-33.6-13 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-C5, WS-A8, WS-F3 |
| E-33.6-14 | redelegation | sunit | `Example14PartialProgress` (1) | WS-C5, WS-A8, WS-F3 |
| E-33.6-23 | temporary-footprints | sunit | `Example23PartitionedInitialization` (1) | WS-C5, WS-A8, WS-A6, WS-F3 |
| E-33.6-27 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-C5, WS-A8, WS-F3 |
| E-33.6-28 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-C5, WS-A8, WS-F3 |
| E-33.6-29 | exhaustion | fault-injection (`#duringFailureEncoding`, `#reporting`) | `Example29MinimalFailureUnderExhaustion` (1) | WS-C5, WS-A8, WS-F3 |
| E-33.6-30 | allocation-leases | sunit | `Example30DefaultAllocationGrowth` (2; slice A9) | WS-C5, WS-A8, WS-F3 |
| R-4.22.12.5-01 | redelegation | sunit | — (withdrawn 2026-10-19, ADR-018 A9.5) | WS-C5, WS-A8, WS-F3 |
| R-4.23.9-01 | temporary-footprints | sunit | `Example23PartitionedInitialization` (1) | WS-C5, WS-A8, WS-A6, WS-F3 |

Counts: 8 `fault-injection`, 15 `interleaving`, 66 `sunit` (nine of them withdrawn, without tests)

Stage-2 rows with an M4 leg (ADR-018 M.2), skeletons in round 1 (a skip leaves a `passing` row as
it is) that run since WS-F3.6 and pass:

- F-34.3-146 (`Conformance-SafeCallables.SafeCallableTest>>testBorrowedCapturesAreRejected`):
  a structured child holding an exclusive borrow uses the borrowed
  storage, but a safe callable it builds over that storage is `InvalidCapture`, captured directly
  or snapshotted; a callable over a value read from it is admitted.
- F-34.3-033 (`Conformance-Transfer.ConformanceTransferTest>>testBorrowersRetainedAliasRevivesNothingAfterDiscard`):
  after an explicit `lease return` the borrower's retained alias
  faults with `OwnershipError`; the owner then defines and publishes the region as a unit, the
  recipient abandons it, the unit is discarded, and neither the region descriptor nor the
  borrower's `Process` reference revives any authority.

### Rows ambiguous or only partly testable as written

The plan's `ambiguity` fields carry each stance in full; in short:

- **Identity and positions.** `Process` answers no pid, so a callback finds its own through
  `RuntimeDiagnostics processes` under a name it gives itself (F-34.3-005).
  `StructuredFailure >> positions` are 1-based input positions (WS-F3's answer; the ledger keeps
  them 0-based and the delivery adds one; F-34.3-045).
- **Release points.** A settling holder of leases arrives at `#leaseReturnBeforeAcceptance` once
  during its result assembly and passes `#leaseReturned` once — per holder, not per lease —
  under its own name, recorded before its outcome becomes visible (WS-F3's answer, ADR-018
  "Implementation notes (WS-F3, round 2)"), so scripts bind a borrower's role (F-34.3-019, -020,
  -022) and a role's first pass (F-34.3-163, -165, -170). F-34.3-024 finds each `#leaseReturned`
  before the next `#leaseGranted` in the trace (B.7).
- **Exceptions the record does not name.** An ineligible destination is `OwnershipError` and a
  duplicate lease name `InvalidArgument` (F-34.3-097); growth refused by a live grant is
  `BorrowConflict` (F-34.3-100, B.3 step 1); an object outside the lease's fresh storage is
  `InvalidFootprint` or `OwnershipError` (F-34.3-134); a sealed destination refuses `scopeFork`
  and `collectionRun` with `RegionSealed` (the integrator's decision in F3.6; F-34.3-172).
- **What cannot be constructed.** A transfer callback's aliases die with its process before the
  handoff (F-34.3-044: observed as nobody but the invoker having authority over a claimed unit); a
  holder-bound lease never reaches a descendant (F-34.3-160: tested as the refused passages); the
  F-34.3-033 leg publishes after the borrowing child settled, because a scope exits only after its
  children and a producer publishes only at its settlement; a subregion's or a range's descriptor
  holds objects of its region and crosses no future's result boundary, so F-34.3-021's foreign
  footprint is a whole region's (round 2).
- **Masking.** An `ensure:` block that completes normally runs unmasked, so F-34.3-079's masked
  leg runs inside a cleanup the unwinder arms; a scope's exit is a cancellation point, empty or
  not (WS-F3's answer), and an empty collection or reduction has its own point before its answer.
- **Lexical cells.** No constructor makes a borrowed-binding request: F-34.3-040 names the cell
  in the plan's borrowing facet (B.9's `InvalidCapture`).
- **Region membership** has no query: it is observed through registration and the owner's
  ordinary access after the outermost return (F-34.3-093, -164).
- **A dead temporary descriptor** (F-34.3-137): a borrow of it is `OwnershipError` — the issuer
  is checked first against a footprint whose record is gone (B.3, G.3) — where §4.23.6 and the
  test expect `InvalidFootprint`; the test skips until WS-A8's A8.5 settles the category.
- **X-27.6.10-05's Rust companion** is linked by hand beside the corpus test and declared in the
  plan entry's `companions` (round 2), which `tools/stage_plan.py` requires of any `mt-conformance::`
  test on a row that is not `rust-harness`.

### The structured harness

The stage-4 packages share the stage-3 harness's habits — logs in `SharedStorage`, polling waits
that yield, one test method per scripted order, scripts named after their orders — and add:

- **Lenders and holders.** Lendable storage lives in an explicit `OwnedRegion`: a process's
  default region has no control, so nothing in it can be registered or lent (ADR-018 open
  question 13). A test builds the owner's data there, registers the slots a child may use
  (`registerRangeOf:from:length:`, `registerSubregionContaining:`, `registerDisjointRanges:`,
  `RegionControl >> wholeRegionFootprint`, `SharedStorageControl >> footprint`) and lends them in
  the one `under:` plan of the fork or collection (ADR-013): a `BorrowRequest` (`exclusive:`,
  `readOnly:`, `exclusiveEach:`, `sequential:`), an `AllocationRequest` (`into:named:`,
  `fromLease:named:`, `withQuota:`), or a `CapturePlan` composing them with snapshots. The owner
  is the lender; a child holds what the plan grants, through its `ChildAuthority`.
- **Holding a holder.** A row that needs a lease to stay alive while another process looks — the
  owner's retained alias, a sibling, a cancelled child in its cleanup — holds the holder at a
  test checkpoint inside the child (or inside its `ensure:` block), lets the other process act
  and observe, then reaches the predecessor that releases it. The runtime checkpoints of
  ADR-018 I order the rest: `#leaseReturnBeforeAcceptance` and `#leaseReturned` around a return,
  `#scopeForkAccepted` after a fork's acceptance, `#scopeJoinParked` before the owner parks in a
  join, `#callbackStarted` when an invocation starts, `#collectionHandoffBeforeAcceptance` and
  `#collectionHandoffAccepted` around a transfer collection's handoff.
- **Roles and occurrences.** A fork names its process (`Processor activeProcess name:`) and a
  script binds it by that role; the invocations of a collection have no name, so a script binds
  them by occurrence (`checkpoint: #callbackStarted for: nil occurrence: 2`, D4.1), and every turn
  of an actor runs under the actor's name (`for: 'A' occurrence: 3`).
- **Faults as data.** A child reports a fault it provokes — `OwnershipError` through a retained
  alias, `BoundaryViolation` at a store, `BorrowConflict`, `InvalidFootprint` — into a log as a
  Symbol (`ConformanceAllocationCase class >> faultOf:` and its kind), so that its own outcome
  stays success and the test asserts the fault itself. Children never capture the test case or
  other process-owned objects: a structured child's captures pass the structured boundary rule
  unless the plan lends them (ADR-018 B.4), so helpers children call are class-side methods.
- **Records.** `RuntimeDiagnostics ledgerCounts` gains `{ leases. leasesCapacity. scopes.
  aggregatesCapacity. temporaryFootprints }` as elements 11 to 15 (ADR-018 J) and `{ offerChannels.
  offers }` as 16 and 17 (ADR-041 I.1): a refused
  establishment leaves the whole record unchanged; `RuntimeDiagnostics leases` and `scopes` show
  live leases and structured operations by kind (K).
- **One writer per log.** An append to a `SharedStorage` log is three cell accesses, and a
  compound operation over several cells is not atomic before M5's transactions: children or
  callbacks that may run at once log into logs of their own, which the owner merges once they
  have settled (round 2, from WS-F3's runs under the parallel executor).
- **Cancel an owner where the order says.** A test that cancels an owner "while it joins" waits
  until the owner has passed `#scopeJoinParked` and waits on `#scope` before it cancels: a
  request delivered in the body before the join is the body's accepted cancellation, which
  §10.8 settles another way (F-34.3-012's and F-34.3-022's join orders).
- **Faults that must skip before a scope opens.** A fault-injection test that opens a scope
  checks for the hook first (`requireFaultInjection`): a skip inside the scope's body is a body
  failure, which the exit delivers as a `ScopeFailure` (§10.8).

### The stage-4 gate

ADR-018 M.5, after round 2:

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --coverage -o build/results.json
./target/fi/release/manytalk test --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o build/results-fi.json
# 2. The Rust rows and companions
MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows
# 3. The soak (parallel executor)
./target/release/manytalk test --parallel --seeds 1..1000 --filter Conformance- \
    --filter Examples-ProgrammingModel --filter SchedulerTest --filter ConcurrencyFacilitiesTest \
    --filter HandOverTest --filter SharedCellLitmusTest --filter TaskSchedulingTest \
    --filter RuntimeTablesTest --filter ReferenceFreeValueTest --filter ExportProjectionTest \
    --filter ActorTest --filter PrimitiveBarrierTest --filter TranscriptServiceTest \
    --filter SystemChangeNotifierTest --filter BorrowTest --filter AllocationLeaseTest \
    --filter TaskScopeTest --filter ParallelCollectionTest --filter ReductionTest \
    --filter StructuredPlanTest --filter StructuredTurnTest --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 --filter Conformance-Exhaustion \
    --filter ExportProjectionTest --filter ActorTest --filter Example29 \
    --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance \
    --test ledger_rows --test lease_rows
# 4. Both executors, every row of stages 1 to 4 (173), every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 4 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage_plan.py --stage 4 --check   # and --stage 3, --stage 2
python3 tools/conformance_sync.py --check
```

The interleaving rows also run over reference seeds 1..300 (`--filter Conformance-Borrowing
--filter Conformance-Allocation --filter Conformance-Structured`): a fully constrained script is
seed-independent. The soak selection is stage 3's with the runtime suites of M4 —
`TaskScopeTest`, `ParallelCollectionTest`, `ReductionTest`, `BorrowTest`, `AllocationLeaseTest`,
`StructuredPlanTest` and `StructuredTurnTest` — beside the `Conformance-*` packages, whose
stage-4 additions `Conformance-` already selects; `Example29` names WS-C5's fault-injection
example.

**Round 2** (WS-D4, 2026-10-18; main 942cbf5 with WS-D4's round-2 changes; 16-core Apple
Silicon, other streams building meanwhile). The whole suite is 866 tests, 838 passing and 28
skipped (27 without `--features fault-injection` and F-34.3-137's), under each executor; the
fault-injection build passes 865 and skips F-34.3-137's. WS-D4's 84 skeleton tests ran over 1000
reference and 300 parallel seeds (73 passing, the 10 fault-injection tests and F-34.3-137's
skipped), and those 10 over 300 seeds of each executor in the fault-injection build. The gate
over 100 seeds — the selection above, 481 tests (453 passing, 28 skipped), in 95 s under 15
workers; the fault-injection build's 77 in 10 s; the Rust rows and the companion with
`MT_SOAK_SEEDS=100` — reported `stage gate 4 FAILED: 159 of 173 row(s) passing` and `soak gate
passed`: the 14 rows missing are WS-C5's 13 examples and patterns (written in its round 2) and
F-34.3-137 (WS-A8's A8.5). Those files were ingested (`conformance_results.py … --require-mode
reference,parallel --require-soak 100`): 61 stage-4 rows `passing`, F-34.3-137 `planned`, the 13
`missing`. Round 3 runs the gate at `--require-soak 1000`.

**WS-C5's round 2** (on main d9ff12b, with WS-A8.5) linked the 13 example and pattern rows
(`planned`). The gate above at 100 seeds, as a dry run — 892 tests in the reference run, the
fault-injection build's 18, the soaks' 499 and 78 — reported `stage gate 4 passed: all 173 row(s)
passing` and `soak gate passed`; nothing was ingested (ADR-018 "Implementation notes (WS-C5)").

**At M4's close** (integrator, 2026-10-19; main 49d9a9a on a quiet machine). The whole suite is
897 tests, 869 passing and 28 skipped, under each executor (2 s each), all 897 passing in the
fault-injection build. The gate above: the reference runs' 897 tests and the fault-injection
build's 18; the Rust rows and the companion; the soak selection — 500 tests, 472 passing and 28
skipped — over 1000 parallel seeds under 15 workers in 818 s with a peak resident size of 233 MB;
the fault-injection build's 78 tests over 1000 seeds in 47 s; the Rust rows again with
`MT_SOAK_SEEDS=1000`. The gate passed with all 173 rows of stages 1 to 4 at `--require-soak 1000`
and was ingested: 14 rows went from `planned` to `passing` (F-34.3-137, the eleven examples and
the two corpus patterns). A first run on 2026-10-18, on a machine loaded by two concurrent
reproductions, failed one test outside the matrix — `RuntimeTablesTest >>
testDefinitionsAndInterningInterleave` at 3 of 1000 seeds — and those reproductions found four
more problems, fixed before this run (ADR-018 "Implementation notes (integrator, M4 close)"):
`manytalk test` now cancels what a test that did not settle leaves running ("Preemption and
deadlock" above), the handshake's waits yield after spinning, a second retirement batch may run
beside one whose worker was descheduled, and one mailbox test raced its own message.

**After the specification's revision of 2026-10-19** (integrator; the editorial revision of
`foundation_specification.md`, CHANGELOG "Specification"). The revision added eleven bullets to
§34.3, F-34.3-189 to F-34.3-199 (see "Identifiers never change meaning" above); four of them
belong to stages 1–4 and have tests: F-34.3-189 and F-34.3-190 in `ValueEqualityTest`,
F-34.3-193 and F-34.3-197 in `ConformanceScopeTest`. The gate above, run again on the changed
corpus: the reference runs' 900 tests, the soak selection — now 503 tests — over 1000 parallel
seeds in 813 s with a 234 MB peak, the fault-injection build's 78 tests over 1000 seeds in 46 s;
it passed with all 177 rows of stages 1 to 4 and was ingested (the four rows `passing`). In that
soak two tests outside the matrix, `ParallelCollectionTest >>
testCollectTransferHandsEveryUnitToTheInvoker` and `testAFailedTransferCollectionDiscardsEverySuccessfulUnit`,
failed at every seed: they assert that no endpoint record is live at all, and one was left by an
earlier test at some seed. Every test that runs before them passed 1000 seeds again without
leaving one (in four separate runs), and a second soak of the whole selection passed every test
(503, 475 passing and 28 skipped, in 866 s). The leak is rare and not yet explained; the two
tests' assertion now names the live records' states (pending, ready, abandoned) for the run that
meets it again.

**Slice A9: default allocation leases** (integrator, 2026-10-19; the Foundation revision of that
day, ADR-018 amendment A9). The revision added F-34.3-202 to F-34.3-209 and E-33.6-30 (stage 4)
and R-4.22.11-02 (stage 6) and withdrew F-34.3-095, F-34.3-140, F-34.3-141, F-34.3-158,
F-34.3-159, E-33.6-13, E-33.6-27, E-33.6-28, R-4.22.11-01 and R-4.22.12.5-01, which keep their
identifiers with the status `withdrawn` (`spec_matrix.py`'s `stabilize`); the stage-4 plan has 86
entries, nine of them withdrawn rows without tests, and a tool test pins the counts. The new rows'
tests are `ConformanceDefaultAllocationTest` (F-34.3-203, F-34.3-204's interleaving
`ownerReadsInstalledDefaultNode`, F-34.3-207), new tests in `ConformanceAllocationLeaseTest`
(F-34.3-202, F-34.3-205) and `ConformanceRedelegationTest` (F-34.3-206, F-34.3-208,
F-34.3-209), `Example30DefaultAllocationGrowth` and the rewritten `Example12RecursiveConstruction`
(R-4.22.11-02); the tests of F-34.3-092 and F-34.3-096 and example 1 ask for private allocation.
The whole suite is 903 tests, 875 passing and 28 skipped, under each executor, all 903 passing in
the fault-injection build. The gate above — the soak selection, with `CapturePlanTest` added, now
515 tests (487 passing, 28 skipped) over 1000 parallel seeds in 860 s with a 230 MB peak, the
fault-injection build's 78 tests over 1000 seeds in 46 s, the Rust rows and companion with
`MT_SOAK_SEEDS=1000` — passed with all 179 rows of stages 1 to 4 and was ingested (the ten new
rows `passing`). The packages of the slice pass under `MANYTALK_GC_STRESS` 3 in reference mode and
over 20 parallel seeds at 3 and 7, and the seed-7 scheduler trace is unchanged. The run was
repeated after two contention fixes that ADR-018's notes on A9.6 record (the default lease ended
under the read lock, no sealed lookup for a live lease's storage); both runs passed.

**Slice A10: scoped results observed per fork** (integrator, 2026-10-19; the Foundation revision
of that day, ADR-018's amendment of E.7). §34.3 gained F-34.3-210 to F-34.3-212 (stage 4), whose
tests are in `ConformanceScopeTest`; F-34.3-193's test and F-34.3-166's builder now expect a
result request before the join to wait for its fork. The stage-4 plan has 89 entries. The whole
suite is 906 tests, 878 passing and 28 skipped, under each executor, all 906 passing in the
fault-injection build. The gate above — the soak selection now 518 tests (490 passing, 28
skipped) over 1000 parallel seeds in 864 s with a 230 MB peak, the fault-injection build's 78
tests over 1000 seeds in 47 s, the Rust rows and companion with `MT_SOAK_SEEDS=1000` — passed
with all 182 rows of stages 1 to 4 and was ingested; the changed suites pass under
`MANYTALK_GC_STRESS` 3 and 7, and the seed-7 scheduler trace is unchanged.

**Slice A11: observing a cancelled producer** (integrator, 2026-10-19; the Foundation revision of
that day, ADR-011's amendment). §34.3 gained F-34.3-213 and F-34.3-214 (stage 2), whose tests
are in `ConformanceConcurrencyTest`; the stage-2 plan has 61 entries. F-34.3-067's test expects
a failed operation and an invoker that is not cancelled, and the cancellation-only rows
(F-34.3-068 to F-34.3-070, F-34.3-077) cancel the invoker itself while a callback holds. The
whole suite is 909 tests, 881 passing and 28 skipped, under each executor, all 909 passing in the
fault-injection build. The gate — the soak selection, 520 tests (492 passing, 28 skipped), over
1000 parallel seeds in 854 s, the fault-injection build's 78 tests over 1000 seeds in 46 s, the
Rust rows with `MT_SOAK_SEEDS=1000` — passed with all 184 rows of stages 1 to 4 and was ingested.
A first run met F-34.3-211's start race (fixed) and the rare leaked endpoint record; two soaks
since, one with `MANYTALK_LEDGER_WATCH`, met neither. The leak was most likely the window slice
WS-K11 closed in M8 (ADR-011's "Fix notes (WS-K11, M8)", ADR-024's notes of slice K11): a recipient
whose termination swept between a transfer-mode producer's endpoint step and the settlement of the
producer's child record abandoned the `Ready` record, found the child still live and kept it for a
late offer the producer, past its step, never made — one `Abandoned` record for good. A thousand
seeds rarely meet it: the four tests that end a recipient as its producer publishes met it at
10,000 seeds, on 15 workers and on 63.

**Slice A14: default-bounded mailboxes** (integrator, 2026-10-19; the Foundation and Companion
revision of that day, ADR-017's amendment). Foundation §15.10 and Companion §3 give a mailbox
spawned without a capacity declaration the published default capacity with rejecting admission
and make runtime admission exhaustion a resource failure under both admission behaviours. Stage 3
gained C-6-017 to C-6-019 and X-27.6.10-08 (the plan has 15 entries; `Conformance-Exhaustion` is
a stage-3 package now). The whole suite is 915 tests, 885 passing and 30 skipped, under each
executor, all 915 passing in the fault-injection build. The gate — the soak selection, 525 tests
(495 passing, 30 skipped), over 1000 parallel seeds in 872 s, the fault-injection build's 80 tests
over 1000 seeds in 49 s, the Rust rows with `MT_SOAK_SEEDS=1000` — passed with all 188 rows of
stages 1 to 4 and was ingested.

**Slice A12: no parallel sequential fold** (integrator, 2026-10-19; the Foundation revision of
that day, ADR-018's amendment). §12.2 withdrew the sequential fold; no §34.3 bullet changed.
F-34.3-070 keeps its tree test — the fixed tree's and the associative contract's node (2, 3)
held and cancelled with the invoker — and loses the fold's. The whole suite is 907 tests, 879
passing and 28 skipped, under each executor, all 907 passing in the fault-injection build. The
gate — the soak selection, 518 tests (490 passing, 28 skipped), over 1000 parallel seeds in
855 s, the fault-injection build's 78 tests over 1000 seeds in 46 s, the Rust rows with
`MT_SOAK_SEEDS=1000` — passed with all 184 rows of stages 1 to 4 (dry run; the rows are
unchanged).

## Stage 5 plan

Milestone M5 turns the 39 stage-5 rows green (ADR-019 Q.1): the 37 that stayed
at stage 5 when the administrator re-staged the twelve transaction-local-grant rows to stage 6 (F's
option (a), decision D32) and the two that the revision of §18.1 added (F-34.3-229, F-34.3-230; D33)
— the transactional-state bullets of §34.3 (F-34.3-002, F-34.3-008 to F-34.3-010, F-34.3-014,
F-34.3-195, F-34.3-196, F-34.3-198, F-34.3-229, F-34.3-230), internal conflict recovery
(F-34.3-090), D23's suspended and waiting access (F-34.3-215 to F-34.3-218), D25's shared regions
(F-34.3-224 to F-34.3-228), outcome observation, value evolution and safe callables inside
transactions (F-34.3-111, F-34.3-124, F-34.3-154 to F-34.3-156), the escape-schema rows at the abort
boundary (F-34.3-055 to F-34.3-057, F-34.3-180, F-34.3-181, F-34.3-184, F-34.3-187), §27.6.10 row 3
(X-27.6.10-03), the §33.6 examples 16 to 19 and the normative statements R-17.2-01 (§17.2's example)
and R-3.4.1-01 (instrumentation follows authority) — every row of stages 1 to 4 staying green,
under both executors and over the 1000-seed soak (ADR-019 Q.6). `conformance/stage5-plan.toml` is
the machine-readable plan, one `[[row]]` per row with its full assertion sketch and the stance on
every ambiguous row, and `python3 tools/stage_plan.py --stage 5 --check` keeps it in step with the
matrix; a tool test pins Q.1's counts. The rows' tests are WS-D5's: the new packages
`Conformance-Transactions` and `Conformance-SharedAccess`, additions to `Conformance-Schemas`,
`Conformance-Exhaustion`, `Conformance-SafeCallables` and `Conformance-ValueEvolution`, and the Rust
row `mt-conformance/tests/tx_rows.rs`; the four examples are WS-C6's, whose round-2 slice WS-C6.1
wrote their tests and narratives. One stage-2 row gains legs (Q.3): F-34.3-017, a shared-region and
a region-0 leg in `Conformance-Transfer`. Every row passes under both executors since WS-A9.4
(main 7231293); WS-D5's round 2 ran them under `MANYTALK_GC_STRESS` and over the soak's seeds and
wrote the gate as one command (`scripts/stage5-gate.sh`, "The stage-5 gate" below).

**Skeletons first, then the slices.** In round 1 no attempt ran, so every test of a stage-5 row — and
the two legs — was written as the specification demands, with the assertions it would make, and
called `self skip: 'needs <slices> (ADR-019 R)'` as its first statement, naming the slices of
ADR-019 R's slice table it waited for (`WS-T1.1` to `WS-T1.3`, `WS-T2.1`, `WS-T2.2`, `WS-X1.1`,
`WS-A9.1`, `WS-A9.2`, `WS-A9.4`): a stream removed the one line when its slices had merged, without
touching the test. `manytalk test` reported such a test `skipped` with that reason in both
executors; `conformance_sync.py --sync` linked it, so its row was `planned`, and
`tools/conformance_results.py` never counts a skip as passing. A row whose legs waited for different
slices has a test per leg, each naming its own. The Rust row recorded its skip through the adapter
(`RowTest::record`) before it built anything. No test skips with a slice's name any more (`grep -rn
"needs WS-" corpus crates` finds none): the only skips left are the fault-injection tests' `needs
feature fault-injection` in a build without the cargo feature, which the fault-injection build's
results outrank.

### Vocabulary

Facilities (`STAGES[5]` of `tools/stage_plan.py`, ADR-019 Q.5): `attempts` (§16.1, §18; B, L.1),
`rollback-coverage` (§16.2, §17; C), `cancellation` (§16.5, §17.3, §8.7; B.6–B.7), `effects` (§16.6;
H), `shared-memory` (§3.3–3.4, §16.3, §17.2; D), `failure-export` (§19, §19.11; L), `exhaustion`
(§27.6.10 row 3; L.7), `suspended-access` (§4.14.2, §4.15.6; I), `shared-regions` (§4.5, §4.14.5;
J), `safe-callables` (§6.9.10; C.8), `value-evolution` (§28.6.4; C.8) and `instrumentation`
(§3.4.1; C.10). Forms: 26 `sunit` (four of them examples), 10 `interleaving`, 2 `fault-injection`, 1
`rust-harness`. Packages: Conformance-Transactions 13, Conformance-SharedAccess 9,
Conformance-Schemas 6, Examples-ProgrammingModel 4, Conformance-SafeCallables 3,
Conformance-Exhaustion 2, Conformance-ValueEvolution 1, mt-conformance 1. Primary streams — the
stream whose code makes the row pass: WS-T1 15, WS-X1 9, WS-A9 8, WS-C6 4, WS-T2 3; WS-D5 writes the
conformance packages' tests, the others a row also waits for follow the primary. An `interleaving`
row names the runtime-internal checkpoints of ADR-019 P its scripts bind — `atomicEntered`,
`atomicBeforeCommit`, `atomicCommitted`, `atomicRetrying`, `awaitParked`, `awaitBeforeAccess` — and
ADR-018 I's `leaseReturned`; `atomicAbortIntercepted`, `atomicRolledBack`,
`sharedRegionCreateBeforeAcceptance`, `sharedWriteBeforeAcceptance` and `scopeForkAccepted` belong to
the vocabulary and no row's script binds them (`TransactionTest`'s scripts bind the first two).

### Rows

The tests are those `conformance_sync.py` links (the count per class); "runs since" names the
slices whose merge removed each test's round-1 skip.

| ID | Facility | Form (orders; checkpoints) | Tests | Runs since |
|---|---|---|---|---|
| F-34.3-002 | rollback-coverage | sunit | `ConformanceRollbackTest` (1) | WS-T1.1 |
| F-34.3-008 | rollback-coverage | sunit | `ConformanceRollbackTest` (2) | WS-T1.1; the retry leg WS-T1.2, WS-T2.1 |
| F-34.3-009 | cancellation | interleaving (`cancelDuringRetry`, `cancelBeforeConflict`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceRetryTest` (2) | WS-T1.2, WS-T2.1 |
| F-34.3-010 | rollback-coverage | sunit | `ConformanceRollbackTest` (1) | WS-T1.1 |
| F-34.3-014 | rollback-coverage | interleaving (`allocationDomainAcrossRetry`; `#atomicRetrying`, `#atomicEntered`) | `ConformanceRollbackTest` (3) | WS-T1.1; the retry leg WS-T1.2, WS-T2.1 |
| F-34.3-090 | shared-memory | interleaving (`conflictRecoveryIsSilent`; `#atomicBeforeCommit`, `#atomicCommitted`, `#atomicEntered`) | `ConformanceRetryTest` (1) | WS-T1.2, WS-T2.1 |
| F-34.3-111 | effects | sunit | `ConformanceTransactionEffectTest` (1) | WS-T1.3 |
| F-34.3-195 | cancellation | interleaving (`cancelAtRetryPoint`, `cancelInRetriedBody`; `#atomicRetrying`) | `ConformanceRetryTest` (2) | WS-T1.2, WS-T2.1 |
| F-34.3-196 | attempts | sunit | `ConformanceAbortBoundaryTest` (1) | WS-X1.1 |
| F-34.3-198 | shared-memory | interleaving (`otherWriterBeforeAbort`) | `ConformanceRetryTest` (2) | WS-T1.2, WS-T2.1; the lexical leg WS-T1.1 |
| R-17.2-01 | rollback-coverage | interleaving (`retryRestartsFromZero`; `#atomicBeforeCommit`, `#atomicEntered`) | `ConformanceRollbackTest` (3) | WS-T1.1; the retry leg WS-T1.2, WS-T2.1 |
| F-34.3-229 | attempts | sunit | `ConformanceAbortBoundaryTest` (2) | WS-T1.3 |
| F-34.3-230 | attempts | sunit | `ConformanceAbortBoundaryTest` (3) | WS-T1.3, WS-X1.1 |
| F-34.3-215 | suspended-access | sunit | `ConformanceSuspendedAccessTest` (2) | WS-A9.1 |
| F-34.3-216 | suspended-access | interleaving (`waitingWritersInOrder`, `waiterRevalidates`; `#awaitParked`, `#awaitBeforeAccess`, `#leaseReturned`) | `ConformanceSuspendedAccessTest` (2) | WS-A9.2 |
| F-34.3-217 | suspended-access | sunit | `ConformanceSuspendedAccessTest` (1) | WS-A9.2 |
| F-34.3-218 | suspended-access | interleaving (`cancelWaitingWrite`; `#awaitParked`) | `ConformanceSuspendedAccessTest` (1) | WS-A9.2 |
| F-34.3-224 | shared-regions | sunit | `ConformanceSharedRegionTest` (1) | WS-A9.4 |
| F-34.3-225 | shared-regions | sunit | `ConformanceSharedRegionTest` (1) | WS-A9.4 |
| F-34.3-226 | shared-regions | interleaving (`writesDuringReadOnlyRegionBorrow`; `#leaseReturned`) | `ConformanceSharedRegionTest` (1) | WS-A9.4 |
| F-34.3-227 | shared-regions | sunit | `ConformanceSharedRegionTest` (1) | WS-T1.2, WS-T2.2, WS-A9.4 |
| F-34.3-228 | shared-regions | sunit | `ConformanceSharedRegionTest` (1) | WS-A9.4 |
| F-34.3-055 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-X1.1 |
| F-34.3-056 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-X1.1 |
| F-34.3-057 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-X1.1 |
| F-34.3-180 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-X1.1 |
| F-34.3-181 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-X1.1 |
| F-34.3-187 | failure-export | sunit | `ConformanceTransactionExportTest` (1) | WS-T1.3 (the effect gate), WS-X1.1 |
| F-34.3-184 | exhaustion | fault-injection (`#duringFailureEncoding`, `#reporting`; the entry leg at `#beforeCompoundAcceptance`, `#reporting`) | `ConformanceTransactionExhaustionTest` (3) | WS-X1.1, WS-T1.2; the entry leg WS-X1.1 |
| X-27.6.10-03 | exhaustion | fault-injection (`#duringFailureEncoding`, `#reporting`) | `ConformanceTransactionExhaustionTest` (2) | WS-X1.1, WS-T1.2 |
| F-34.3-154 | safe-callables | sunit | `ConformanceTransactionalCallableTest` (1) | WS-T1.3 |
| F-34.3-155 | safe-callables | interleaving (`callableAcrossRetry`; `#atomicBeforeCommit`, `#atomicEntered`) | `ConformanceTransactionalCallableTest` (2) | WS-T1.2, WS-T2.1; the abort leg WS-T1.1 |
| F-34.3-156 | safe-callables | sunit | `ConformanceTransactionalCallableTest` (1) | WS-X1.1 |
| F-34.3-124 | value-evolution | sunit | `ValueEvolutionTest` (1) | WS-T1.2, WS-T2.1 |
| E-33.6-16 | failure-export | sunit | `Example16DomainExceptionKeepsItsClass` (2; WS-C6.1, round 2) | WS-C6.1, written then (none waits for WS-X1.2) |
| E-33.6-17 | failure-export | sunit | `Example17OmittedWorkingObject` (3; WS-C6.1) | WS-C6.1 |
| E-33.6-18 | failure-export | sunit | `Example18DiscardedIdentityInValue` (3; WS-C6.1) | WS-C6.1 |
| E-33.6-19 | failure-export | sunit | `Example19DescriptiveDomainTag` (2; WS-C6.1) | WS-C6.1 |
| R-3.4.1-01 | instrumentation | rust-harness | `mt-conformance::tx_rows::owner_only_access_records_rollback_state_only`, over `ConformanceInstrumentationProbe` | WS-T1.2, WS-T2.1, WS-T2.2, WS-A9.4 |

Stage-2 rows with an M5 leg (Q.3), skeletons in round 1 (a skip leaves a `passing` row as it is):
F-34.3-017 (`Conformance-Transfer.ConformanceTransferTest>>testSharedRegionWritesRejectOwnedReferencesBeforeMutation`
and `>>testRegionZeroWritesRejectOwnedReferencesBeforeMutation`): a process-owned Array stored into
a shared region's object, or into the `var` class variable of the fixture `ConformanceSharedBinding`,
is `BoundaryViolation` before the location changes, outside a transaction and inside one, which
handles it and commits its other writes (J.4, D.7, D.4); the region-0 leg runs since WS-T2.2, the
shared region's since WS-A9.4. The stage-4 comparisons that I.1 moves to `#AccessSuspended`
are WS-A9.1's.

Counts: 51 SUnit tests of WS-D5 (24 in `Conformance-Transactions`, 11 in `Conformance-SharedAccess`,
6 in `Conformance-Schemas`, 4 in `Conformance-SafeCallables`, 3 in `Conformance-Exhaustion`, 1 in
`Conformance-ValueEvolution`, 2 in `Conformance-Transfer`) and the Rust row; with WS-C6.1's ten
example tests the 39 rows list 60 distinct tests. By the slices they waited for: WS-T1.1 9, WS-T1.2
with WS-T2.1 11, WS-T1.3 4, WS-T1.3 with WS-X1.1 3, WS-X1.1 9, WS-X1.1 with WS-T1.2 2, WS-A9.1 2,
WS-A9.2 4, WS-A9.4 5, WS-T2.2 1, WS-T1.2 with WS-T2.2 and WS-A9.4 1.

### Rows ambiguous or only partly testable as written

The plan's `ambiguity` fields carry each stance in full. WS-D5's round 2 reviewed every one of the 25
against what the slices built: 20 are settled — each now states the stance the code takes and the
slice whose notes say so —, and five keep an open question for a later milestone. In short, with
the departures from ADR-019 Q.1 marked:

- **Settled by the slices.** F-34.3-009's delivery point: a hold of the boundary frame is no
  cancellation point, so a request recorded at `#atomicBeforeCommit` is delivered at
  `#atomicRetrying` (WS-T1.2); the tasks that a commit must retry write back the cell they read,
  since a read-only attempt commits at its read version without validation (D.5; F-34.3-009,
  F-34.3-155, WS-T1.2); F-34.3-010's `CannotReturn` leg is `mt-interp`'s executor test
  `a_return_through_an_activation_the_abort_discarded_is_cannot_return` (WS-T1.1); F-34.3-180's
  collection assertion is B.7's session-wide debug assertion (WS-T1.1); F-34.3-198's abort exports
  without revalidating the read set (WS-X1.1); F-34.3-215's reading of I.1's rule (WS-A9.1);
  F-34.3-216's and F-34.3-218's queue as built (WS-A9.2); F-34.3-229's `Transcript` deferred to the
  commit (WS-T1.3); R-3.4.1-01's slices, completed by WS-A9.4.
- **Open.** F-34.3-090's leg over a transaction-local grant, F-34.3-181's child-abort leg and the
  settlement of children under exhaustion (F-34.3-184, X-27.6.10-03) wait for M6's closed children
  (G, L.8; WS-A9.3 left the holder's family accesses and the older attempt's precedence to M6);
  F-34.3-187's declaration route for an exception class waits for M7's code-modification protocol.
  *All settled since*: the four by M6 (below, "Stage 6 plan"), F-34.3-187 by M7 (ADR-021 I; slice
  WS-D7.2 over WS-A11.1's `classDefine`): `ConformanceTransactionExportTest >>
  testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists` declares an exception class at run
  time with `Behavior primDefine:` — its schema validated completely before the class exists
  (seven invalid schemas, among them a field that is no instance variable, an unaccounted instance
  variable, an unknown kind, a runtime-handled field as payload and a schema on a class that is no
  `Exception`, each `InvalidDeclaration` with no class bound, `Error`'s subclasses and the
  code-modification epoch unchanged), the declaration refused inside `Transaction atomic:` with
  `TransactionEffectError`, the established schema immutable afterwards (`instVarAt:put:`
  `ImmutableError`, `primUpdate:` refusing `#escapeSchema`, the descriptor and its version
  unchanged) and governing the export of the class's failures across an abort boundary. The row's
  first test keeps the M5 routes' refusals; the row stays at stage 5.
- **Legs as tests.** Where a row's legs wait for different slices, each leg is a test of its own:
  F-34.3-008 (the retry leg, WS-T1.2, though the slice table lists the row under WS-T1.1),
  F-34.3-014 (exception and cancellation legs before the scripted retry), F-34.3-155 (the abort
  leg), F-34.3-198 (the lexical leg), R-17.2-01 (success and abort before the scripted retries).
- **An added order** (departure): F-34.3-009's second leg, 'a request recorded before the conflict
  survives the retry the same way', is the order `cancelBeforeConflict`. ADR-019 P names
  `#atomicRetrying` a cancellation point but not `#atomicBeforeCommit`; the order records the request
  while the attempt is held there and asserts what either delivery point gives.
- **Retries inside the body.** F-34.3-014 and F-34.3-195 need the retry while a selection or an
  in-scope `ensure:` is active, so the attempt re-reads a cell the test wrote and the read-version
  extension fails (D.3); a commit-time retry would follow the block's normal exit.
- **What cannot be observed directly.** A discarded attempt's hashes and `ensure:` runs are read
  from checkpoint arrivals (notes); 'two attempts' fresh objects are distinct' is two different hash
  sequences, the identifiers' non-reuse being mt-heap's property tests, which are not plan
  companions (F-34.3-008); no conflict-callback protocol exists, so F-34.3-090's 'no callback' is
  nothing reaching the other execution; F-34.3-180's 'the next collection clearing none' is the
  runtime's debug assertion (B.7), the test checking that its failure survives a collection; the
  order of two waiting writes is the cell's final value, `#awaitBeforeAccess` being declarable for
  one role only (F-34.3-216); F-34.3-224's linearizability is per-slot coherence and read-your-writes.
- **Not constructible in M5.** F-34.3-010's `CannotReturn` leg is an mt-interp executor test (L.3);
  F-34.3-181's child-abort leg and the settlement of children under exhaustion (F-34.3-184,
  X-27.6.10-03) are M6's (L.8); no run-time protocol declares an exception class before M7, so
  F-34.3-187 refuses the schema-establishing routes that exist (`ValueClass named:…` with and without
  an export projection, `Compiler evaluate:`) — M7's declaration route joined the row as its second
  test (above, "All settled since").
- **Fixtures and readings.** F-34.3-057's `ConformanceCountingValue` counts its constructor's calls
  through checkpoint arrivals, since a shared counter's increment would be rolled back with the
  attempt; F-34.3-229's 'at the commit' is the Transcript holding the text after the commit and never
  after an abort, its texts carrying a token unique to the run; F-34.3-218's 'the slot unchanged' is
  the cancelled write never happening; F-34.3-184 claims the entry leg, X-27.6.10-03 the encoding and
  reconstruction legs only.
- **The Rust row's slices** (departure from the round's brief, which named WS-T1.2 and WS-T2.2):
  C.10's scenario writes a shared region's object and a `var` class variable, so R-3.4.1-01 names
  WS-T1.2, WS-T2.1, WS-T2.2 and WS-A9.4, the slice table completing the row at A9.4.

### The transactional harness

The stage-5 packages keep the habits of stages 3 and 4 — `SharedStorage` logs, polling waits that
yield, one test method per scripted order named after its script, processes that name themselves
for their roles, class-side bodies so that no block sent to a boundary operation captures the test
case — and add ADR-019 Q.5's patterns (`ConformanceTransactionCase`, `ConformanceSharedAccessCase`):

- **Logs are written outside attempts.** A write inside an attempt is tentative and leaves with an
  abort or a retry, so a process logs after its transaction, or in an `ensure:` block that runs
  below the boundary, after the rollback — which is also how a test sees the restored state. A
  committed transaction's own results are its answer or outer cells it assigned.
- **Notes survive rollback.** `ConformanceTransactionCase class >> note:` arrives at a checkpoint
  named after its argument. Arrivals are recorded and never rolled back (B.8, P), so what a
  discarded attempt saw — a domain, a hash, an `ensure:` run — is read from
  `RuntimeDiagnostics checkpointTrace` (`arrivalsAt:`, `notesBeginningWith:`). Runtime-internal
  checkpoints count the same way: one `#atomicEntered` per attempt, one `#atomicRetrying` per retry.
  The trace keeps the last 4 096 passes (`TRACE_LIMIT`), and every `at:put:` on a `SharedReference`
  passes `#sharedWriteBeforeAcceptance`, so a count over a long workload is a count over its end;
  a Rust test counts the attempts of a long one from the attempt ids the session issued (one per
  attempt, retries included: `tm_support::ExecSession::attempts_since`, WS-T1.2).
- **Forcing a retry.** Either a script holds an attempt at `#atomicBeforeCommit` while the test (or a
  committing transaction) writes a cell the attempt read, so the commit fails validation (D.5) — the
  retry follows the body's normal exit —; or the attempt reads a cell again after the test wrote it,
  so the read-version extension fails (D.3) and the attempt retries at once, inside its body; the
  unscripted form polls a flag the test sets (F-34.3-008). The first form needs an attempt that
  writes a shared location: a read-only attempt — no redo entry — commits at its read version without
  lock, tick or validation (D.5), serialized before the conflicting write, and does not retry; so
  F-34.3-009's and F-34.3-155's held attempts write back the cell they read (a change WS-T1.2 made
  to WS-D5's tasks). A code change under an attempt retries it too (B.10; WS-T1.3's
  `TransactionTest`): a script holds the attempt at a checkpoint while the test replaces a method
  (`addSelector:withMethod:`) or rebinds a global (`Smalltalk at:put:`), and the attempt's next
  comparison — the hold's own re-send, a later send, a backward jump, a read of a sealed global —
  retries it. The hold is a script's, not a polled shared flag: reading the flag inside the
  attempt after the test wrote it retries the attempt as well (D.3), and under the parallel
  executor it may do so once more after the code change's retry, so a count of retries would
  depend on timing.
- **Where a held attempt's cancellation is delivered.** A hold of the boundary frame
  (`#atomicBeforeCommit`, `#atomicRetrying`, …) is no cancellation point: the request wakes the held
  process, which arrives again and holds again until its release. The retry point delivers a
  request once its arrival at `#atomicRetrying` has passed, and at every later step of it (the
  backoff's, the wait's): a request recorded while the attempt is held at `#atomicBeforeCommit` is
  delivered there after the failed commit, no second attempt starting (F-34.3-009, order
  `cancelBeforeConflict`; WS-T1.2).
- **Occurrence-qualified bindings for retried attempts.** A retried attempt arrives again at every
  checkpoint, so a script binds one attempt's arrival with `checkpoint:for:occurrence:` (ADR-018 I);
  a name is declared once with one occurrence, so a second hold in a later attempt uses a name only
  that attempt reaches (R-17.2-01, F-34.3-195). A declared occurrence without constraints is a proof:
  `runSchedule:during:` fails unless the n-th attempt arrived (`#atomicEntered for: ... occurrence:
  2`).
- **Waiting for a held arrival.** A held arrival enters the trace only once it passes, and
  `Checkpoint await:` answers at a name's first arrival, so a test waits for a later, held
  occurrence through `RuntimeDiagnostics processes` (the process waiting on `#checkpoint`), and for a
  queued waiting access through its wait kind `#access` (I.4). Since WS-T1.3 `RuntimeDiagnostics
  attempts` shows where a transaction is (N): a process held inside its attempt is `#parked`, one
  held at `#atomicBeforeCommit` `#committing`, one at its retry point `#retrying`, each with the
  wait kind; `RuntimeDiagnostics processes` marks every process that runs a transaction (its
  eighth field). `#awaitParked`, `#awaitBeforeAccess`
  and `#sharedRegionCreateBeforeAcceptance` precede their effect and resume by re-send (P), so a
  waiting access released from `#awaitBeforeAccess` revalidates from its start (F-34.3-216).
- **Refusals inside an attempt are handled there.** A test records an expected refusal
  (`TransactionEffectError`, `BoundaryViolation`) with `faultOf:` inside the attempt and lets the
  transaction commit. Since WS-T1.3 a failed assertion inside an attempt crosses the boundary as
  itself (SUnit's `TestFailure` and `TestSkipped` declare typed schemas; L.1), aborting the
  transaction and failing the test as outside; the stage-5 tests still assert after their
  transactions, where the state they check is the committed or the restored one. The effect gate
  refuses every forbidden primitive whatever its state (H.1), so a refusal a test expects needs no
  state set up for it; a `Warning` a test signals inside an attempt stays inside unless a handler
  there forwards it, and its text reaches the `Transcript` only at the commit (L.1, H.4): a test
  that reads the `Transcript` writes a token unique to the run.
- **The Rust row** boots the kernel image as `mt-interp/tests/image.rs` does and runs
  `ConformanceInstrumentationProbe runScenario`, whose script holds the instrumented child at
  `#atomicBeforeCommit`, `#atomicCommitted` and `#outsideAttempt341` until the harness arrives at
  their releases; at each hold it reads the child's record through `Scheduler::with_process`
  (`Attempt::census`, C.10), under the reference executor and a four-worker parallel one, over 64
  seeds (`MT_SOAK_SEEDS` in a soak). The row's own test runs since WS-A9.4 (under M5.0 the driver
  ran as far as `SharedRegion create`, which failed into its body); its companions run the earlier
  legs alone over 32 seeds of each executor and record no result: `cell_legs_record_rollback_state_only`
  (since WS-T1.2) the probe's `runCellScenario` — C.10's cell legs without the shared region and
  the `var` binding —, `binding_legs_record_rollback_state_only` (since WS-T2.2) its
  `runBindingScenario` — the cell legs and the `var` class variable, whose read and write are a
  read-set entry of the binding and a redo entry. The test binary's peak resident size is about
  4 GB per test running and does not grow with the seeds (1, 10, 30: 4.2 GB for the row's test
  alone; 12.5 GB for the three together, measured in WS-D5's round 2).
- **Region 0 in the tests** (since WS-T2.2; ADR-019 D.1, D.7). A `var` class variable, a class-side
  `var` slot and a region-0 object's slot are shared locations under their orecs, so a test
  exercises them as it exercises a `SharedStorage`'s cells. In the image the `Kernel-Tests` fixtures
  `TransactionRegionZeroBindings` (three `var` class variables), `TransactionRegionZeroClassSide`
  (three class-side `var` slots) and `TransactionRegionZeroMixed` (`slots`, an Array the boot
  process allocated; and a binding, a stripe and a cell together) answer `at:` and `at:put:` as a
  `SharedReference` does, so `TransactionLitmusTest`'s shapes run over them unchanged; each test
  resets them first (`reset`, ordinary writes), since the fixtures outlive it. In the Rust harness
  `tm_support::Session::location` makes a cell, a binding or a region-0 object (`Kind`), `orec_of`
  reads its orec, and `ExecSession::booted` runs the boot phase first so that the executor-level
  workloads reach the fixtures; `tx_stress` and `shared_cells` run their cases over
  `REGION_ZERO_PAIRS`, bindings, stripes and their mixes with cells.
- **Shared regions in the tests** (since WS-A9.4; ADR-019 J). A shared region's slots are shared
  locations under their stripes, open to every process: a test allocates its storage fresh with
  `SharedRegion create allocateDuring: [ ... ]` — no reset needed — and hands it to futures, which
  may capture a shared region's object. `TransactionSharedRegionCells` (`Kernel-Tests`) is slot 1
  of three objects of one region answering `at:` and `at:put:`, so the litmus shapes run over it
  and over a region's `Array`; `tm_support::Kind::Region` is slot 0 of an object the corpus
  allocates in a fresh region, and `SHARED_REGION_PAIRS` mixes it with a stripe and a cell. A
  region lives as long as the session (none retires in M5), so a build whose boot phase creates one
  refuses to save the image.

### The stage-5 gate

ADR-019 Q.6: stage 4's gate with `--stage 5`, the Rust row `tx_rows` beside `ledger_rows` and
`lease_rows`, the soak selection extended by M5's runtime suites (`TransactionTest`,
`TransactionLitmusTest`, `SharedRegionTest`, `AwaitAccessTest`), and the exit tests that are not
rows (`cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test
tx_grants`). The interleaving rows also run over reference seeds 1..300 (`--filter
Conformance-Transactions --filter Conformance-SharedAccess --filter Conformance-SafeCallables`), and
the new tests under `MANYTALK_GC_STRESS` in both executors before their streams merge.

**The model check of closed children** (M6's first exit test that is not a row; ADR-020 C.8, R.4;
slice WS-T4.0). `mt-conformance/tests/family_model.rs` checks ADR-020's family protocol as recorded
— members reading through their family's view, the owner's acceptor, the family extension, doom,
the fold and the outer commit, beside an ordinary writer and another transaction — with `stateright`
(a dev-dependency of `mt-conformance` only, ADR-007): (I), (O), (E), (S) and (V) in every
reachable state, and (L) under weak fairness by a search for fair cycles over the same model. Its
bounded configuration (two members over two locations, 77 478 states) runs in `cargo test` and so
in `scripts/check.sh`, beside a test that finds a counterexample for each of 16 seeded defects and
prints it in ADR-020's terms (`-- --nocapture`); the full bound (16 354 478 states, 17.8 s and a
2.6 GB peak in a release build on a quiet machine) is an ignored test the stage-6 gate runs with
`cargo test --release -p mt-conformance --test family_model -- --include-ignored`.

**One command** (WS-D5's round 2). `scripts/stage5-gate.sh` runs the whole gate:

```sh
scripts/stage5-gate.sh --seeds 1000                 # the gate (the default seed count)
scripts/stage5-gate.sh --seeds 100 --dry-run --out DIR   # a rehearsal that writes no matrix
```

`--test-threads N` runs the Rust rows and the exit tests on N test threads, by default bounded by
the machine's memory (`tools/machine.py test-threads`; ADR-024 G.3, slice WS-N1.2).

It builds the release binaries — plain, and with the cargo feature `fault-injection` in
`target/fi` (`--no-build` skips the builds) — and a fresh image from `corpus/` into its output
directory (default `build/stage5-gate`; `--image` names it on every run, so a stale
`build/kernel.mtimage` is never used), then runs Q.6's commands with every file in that directory,
in this order:

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --image $OUT/kernel.mtimage --coverage -o $OUT/results.json
./target/fi/release/manytalk test --image ... --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o $OUT/results-fi.json
# 2. The Rust rows and companions
MT_RESULTS=$OUT/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows \
    --test tx_rows
# 3. The soaks (parallel executor): Q.6's selection with TransactionFailureTest,
#    SharedDictionaryTest and SharedQueueTest; the fault-injection build's over every suite that
#    injects; the Rust rows over N seeds into the soak's file
./target/release/manytalk test --image ... --parallel --seeds 1..$N <Q.6's filters> \
    --filter TransactionFailureTest --filter SharedDictionaryTest --filter SharedQueueTest \
    --coverage -o $OUT/results-soak.json
./target/fi/release/manytalk test --image ... --parallel --seeds 1..$N --filter Conformance-Exhaustion \
    --filter ExportProjectionTest --filter ActorTest --filter Example29 --filter TransactionFailureTest \
    --filter TaskScopeTest --filter ParallelCollectionTest --filter StructuredPlanTest \
    --filter NestedTransactionTest --filter ChildFailureExportTest --filter FailedChildrenTest \
    --filter ProjectionAtFurtherBoundariesTest --coverage -o $OUT/results-fi-soak.json
MT_RESULTS=$OUT/results-soak.json MT_SOAK_SEEDS=$N cargo test -p mt-conformance --test ledger_rows \
    --test lease_rows --test tx_rows
# 5. The exit tests that are not rows, release build
cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test tx_grants
# The interleaving rows over reference seeds 1..300
./target/release/manytalk test --image ... --seeds 1..300 --filter Conformance-Transactions \
    --filter Conformance-SharedAccess --filter Conformance-SafeCallables \
    --coverage -o $OUT/results-interleavings.json
python3 tools/stage_plan.py --stage 5 --check      # and --stage 4, 3, 2
python3 tools/conformance_sync.py --check
# 4. Both executors, every row of stages 1 to 5 (227), every test over N seeds: stage 4's count
#    (188) as a dry run, then the gate, which writes the matrix only when every step before passed
python3 tools/conformance_results.py $OUT/results.json $OUT/results-fi.json $OUT/rust.json \
    $OUT/results-soak.json $OUT/results-fi-soak.json --stage 4 --require-mode reference,parallel \
    --require-soak $N --dry-run
python3 tools/conformance_results.py <the same files> --stage 5 --require-mode reference,parallel \
    --require-soak $N
```

Each step runs under a wall-clock limit (a soak's grows with N) in a process group of its own,
which is stopped whole when the limit passes — a hung `cargo test` binary with its cargo —, so a
hang ends as a failure (exit 124); a hang in a parallel Rust test usually hides a panic in the
thread that led a world stop, which the test run alone with `--nocapture` shows. Every step runs
whatever an earlier one answered; each writes its log into the output directory, and the summary
lists every step with its outcome, wall time and peak resident size (`/usr/bin/time`); the exit
status is 1 when any step failed, and a failed step turns the stage-5 ingestion into a dry run,
so a failed gate never writes `conformance/matrix.toml` or `docs/maintain/coverage.md`. The departures from
Q.6 as written: the selections (below), the order — the exit tests, the interleavings and the
checks before step 4, so that the ingestion comes last —, the fresh image and the limits.
`tools/tests/test_stage5_gate.py` checks, with every run of `scripts/check.sh`, that the soak
selects every test a row of stages 1 to 5 lists and M5's runtime suites, and that the
fault-injection soak selects every test class that skips without the cargo feature.

**The selection** (WS-D5's round 2, for Q.6). The packages that hold stage-5 tests are all selected
by `Conformance-` and `Examples-ProgrammingModel`, and Q.4's suites by name. The soak adds
`TransactionFailureTest` (WS-X1's failure export, which WS-X1.2 extends) and `SharedDictionaryTest`
and `SharedQueueTest` (WS-C6.1's compound updates as transactions, with writers in parallel); the
fault-injection soak adds `TransactionFailureTest` and M4's `TaskScopeTest`,
`ParallelCollectionTest` and `StructuredPlanTest`, whose injection tests (3, 3, 3 and 2) no
earlier soak ran in the fault-injection build — 157 tests in that build, 11 s over 100 seeds.
Slice WS-T3.1 adds M6's `NestedTransactionTest` to the fault-injection soak, whose three
reservation legs inject (ADR-020 R.6 soaks it in stage 6's gate as well), and slice WS-X2.1
`ChildFailureExportTest`, whose reservation leg injects. Since 2026-12-26 the soak also selects
`ProjectionAtFurtherBoundariesTest`: every allocation of a report that a second abort boundary makes
again fails once there (§27.6.4). With D245 it selects `FailedChildrenTest`, in which a child loses the
description of its failure to a shortage.

**Round 1** (WS-D5, 2026-10-20; base 37405c2). The whole suite is 966 tests, 885 passing and 81
skipped — the 30 of before and the 51 new tests, each with the slices it names —, under each
executor, every earlier test's outcome unchanged; in the fault-injection build 915 pass and the 51
skip, and `--filter Conformance-Exhaustion` runs 22 tests, 19 passing and the 3 new ones skipped,
under each executor. `cargo test -p mt-conformance --test tx_rows` records the Rust row `skipped`.
`stage_plan.py --stage 5 --check` passes with 39 rows, 35 of them `planned`, the four examples
`missing`.

**Round 2** (WS-D5, 2026-10-21; main 7231293, every row passing since WS-A9.4; the 16-core
machine shared with two other streams, load 3 to 22). The whole suite is 1106 tests, 1070 passing
and 36 skipped (the injection tests' `needs feature fault-injection`), under each executor with
identical per-test outcomes, and all 1106 pass in the fault-injection build under each executor.
The gate over 100 seeds — the reference runs, the Rust rows, the soak selection above (723 tests,
687 passing and the 36 injection tests skipped, in 105 s under 15 workers with a peak resident
size of 123 MB), the fault-injection build's 157 tests (11 s) and the Rust rows with
`MT_SOAK_SEEDS=100` — answered `stage gate 5 passed: all 227 row(s) passing` and `soak gate
passed` at `--require-mode reference,parallel --require-soak 100`, and the stage-4 count all 188
rows; nothing was ingested. Beside it: the 208 tests of the stage-5 rows and of M5's runtime
suites (the stage-5 packages' tests and F-34.3-017's legs, the examples 16 to 19,
`TransactionTest`, `TransactionLitmusTest`, `SharedRegionTest`, `AwaitAccessTest`,
`HandOverTest`'s attempt case, `SharedCellLitmusTest`, `TransactionFailureTest`,
`SharedDictionaryTest`, `SharedQueueTest`) under `MANYTALK_GC_STRESS` 7 and 1 in debug builds of
both executors (at stress 1 the parallel executor with four workers for the Kernel suites from
`SharedDictionaryTest` on: with 15, a world stop at every allocation spent ten times its wall
time in system calls), the injection tests of `ConformanceTransactionExhaustionTest` and
`TransactionFailureTest` under both stresses in a debug fault-injection build; the interleaving
packages' 53 tests and those 208 over reference seeds 1..300; the 208 over 1000 parallel seeds
(489 s) and the injection tests among them over 1000 parallel seeds of the fault-injection build;
the exit tests 20
release runs in 20; the Rust rows in release over 100 soak seeds. No test failed. After merging
main at b8a7a33 (WS-X1.2; 1112 tests, 1076 passing and 36 skipped under each executor, 1112 in the
fault-injection build) the script passed every step over 100 seeds as a dry run (the soak 729
tests in 111 s, 139 MB; the fault-injection soak 163), `scripts/check.sh` is green, and the export
tests with WS-X1.2's ran under both stresses and over 1000 parallel seeds of the fault-injection
build. Outside the stage-5 tests one test failed once, only under load (30 to 57, in
`scripts/check.sh`): `mt-interp`'s `invocations_run_on_their_drivers_worker_and_leave_nothing_behind`
asserts that every driver retired as soon as the owner has its last result, while a driver retires
only on its next step that finds nothing ready (ADR-018 G.1) — reported, not weakened (ADR-019
notes "WS-D5 round 2").

**The soak's growth.** Shared regions never retire in M5 (ADR-019 notes "WS-A9.4"): each `SharedRegion
create` keeps its region record, root tag and `RegionControl` for the session, and the
shared-region tests create 32 per seed (17 in `SharedRegionTest`, 5 in
`ConformanceSharedRegionTest`, the 9 litmus legs and F-34.3-017's), about 32 000 over a 1000-seed
soak, which sets most of the 16 384 bits of the lock-free filter of shared tags. Those 30 tests
take 2.5 s over 100 parallel seeds (peak 70 MB), 7.8 s over 300 (74 MB) and 25.7 s over 1000 (80
MB): linear in the seeds, about 330 bytes resident per region. Tests run one after another in name
order, so the Kernel suites from `SharedRegionTest` on meet the filter mostly set:
`TransactionTest` over 1000 seeds took 254 s and 258 s alone and 270 s and 273 s after the
shared-region tests' 1000 seeds (two pairs, in both orders, their 26 s taken off), 5 to 7 % more
— the tables' read lock that `is_shared_tag` takes for a tag the filter may hold. The soak pays a
few per cent and a few megabytes; the gate needs nothing for it — no batches of seeds.

In 0.10.0 it is more. The merge of the Foundation change added tests that make shared regions and
ask shared storages for footprints, whose records stay as well, and every batch that retires a
region walks the records of all footprints (`AuthorityTables::retire`). Over 1000 seeds the simple
tests at the soak's end cost 2 to 3 ms a seed more than at its start, where 0.9.3's cost up to 0.9 ms
more; over 100 seeds hardly anything shows. The 1 116 tests both releases have took 4 837 s of the soak's
7 325 s on the release machine (3 267 s in 0.9.3), and 7 374 s of 11 428 s on Windows (3 759 s),
where the three soaks reached 82 to 88 % of their limits. So the soaks' limits are 24 s a seed, and
28 s under Level 0, since then, and the gates' around them follow.

**At M5's close** (integrator, 2026-10-21; main cd3eea2, on a quiet machine). `scripts/stage5-gate.sh
--seeds 1000` passed every step in 38 minutes and ingested without changing a row:
- the reference runs, 1117 tests in the plain build (1081 passing, the 36 fault-injection tests
  skipped) and the fault-injection rows' 23;
- the Rust rows and companions;
- the soak, 729 tests over 1000 parallel seeds in 1459 s with a 302 MB peak, beside the 5 Rust
  rows with `MT_SOAK_SEEDS=1000` (645 s);
- the fault-injection build's 163 tests over 1000 seeds in 101 s;
- the exit tests in a release build (9 s; 58 GB peak resident size, which the machine must have
  free);
- the interleaving packages' 53 tests over reference seeds 1..300 (15 s);
- the stage plans of stages 2 to 5 and the matrix against the corpus.

The gate passed with all 188 rows of stages 1 to 4 and all 227 of stages 1 to 5, every test of
stages 1 to 5 over 1000 seeds. `manytalk test --parallel --timeout 120` gives the counts of
`manytalk test`. `tools/browser_check.py` passes against a server of its own on a throw-away port:
single, `--two-tabs` (the second tab answered in 5 ms while the first evaluated for 3.6 s),
`--actor-cycle`, `--regions` and `--attempts`.

## Stage 6 plan

Milestone M6 turns the 50 live stage-6 rows green (ADR-020 R.1), every row of
stages 1 to 5 staying green, under both executors and over the 1000-seed soak (R.6): the general
§34.3 bullets of closed children (F-34.3-003, 004, 025, 043, 078, 102, 103, 105, 135, 138, 139,
168, 169, 194), the witness-model group (F-34.3-058 to F-34.3-066), `atomicNested:` (D24;
F-34.3-219 to F-34.3-223), the transaction-local-grant rows the administrator re-staged from stage 5
(D32; F-34.3-080 to F-34.3-089, F-34.3-091, R-34.3-01), Companion §6's callback identity (C-6-005,
C-6-006), the §33.6 examples 4, 15 and 24 to 26, and the normative statements R-20.11-01 (§20.11's
stale-failure example), R-20.13.2-01 (§20.13.2's counterexample) and R-4.22.11-02 (§4.22.11's
recursive pattern); R-4.22.11-01 is withdrawn and keeps its entry. `conformance/stage6-plan.toml` is
the machine-readable plan — one `[[row]]` per row with its full assertion sketch, the stance on
every ambiguous row and, for J.5's nine rows, the flag `m6b` — and `python3 tools/stage_plan.py
--stage 6 --check` keeps it in step with the matrix; a tool test pins R.1's counts. The rows'
tests are WS-D6's: the new packages `Conformance-ClosedChildren` (24 rows) and
`Conformance-TransactionLocal` (14), additions to `Conformance-Allocation` (6), and the Rust
companion of F-34.3-059 in `mt-conformance/tests/tx_rows.rs`; the six example rows are WS-C7's
(slice M6.0 committed E-33.6-15's skipping skeleton, which kept R-4.22.11-02 `planned` until
WS-C7.1 filled it, R.2).
Four rows of stage 5 gain legs (R.3), and `ConformanceRetryTest`, `ConformanceTransactionExportTest`
and `ConformanceTransactionExhaustionTest` hold them. Every row's tests run since round 2's WS-F4.2
(main fe1c53c), the M6b rows' under a speculation window wide enough for their orders; WS-D6's
round 2 (WS-D6.2) ran them under both executors, under `MANYTALK_GC_STRESS` and over reference
seeds 1..300, reviewed every ambiguity against the slices' notes and wrote the gate as one command
(`scripts/stage6-gate.sh`, "The stage-6 gate" below), whose run over 100 seeds turned the 44 rows
still `planned` `passing`.

**Skeletons first, then the slices** (WS-D6's round 1, 2026-10-22). No closed child runs before
WS-T3.1 and WS-F4.1, so every test of a stage-6 row and every M6 leg is written as the
specification demands, with the assertions it will make, and calls `self skip: 'needs <slices>
(ADR-020 S)'` as its first statement, on one line, naming the slices of ADR-020 S's slice table it
waits for; the stream that merges the last of them removes the line without touching the test.
`manytalk test` reports such a test `skipped` with that reason in both executors,
`conformance_sync.py --sync` links it — its row is `planned` —, and `tools/conformance_results.py`
never counts a skip as passing; a skipped leg leaves a `passing` row of stage 5 as it is. A test
names the slice that verifies its row in S's table and, where that slice builds on another
stream's slice for the row's own mechanism, that one too: WS-T4's rows name WS-T4.1 beside
WS-F4.1, which runs them with members, and A10.2's rows WS-F4.1 beside WS-A10.2; M6b's rows name
round 2's WS-T4.2 and WS-F4.2. The Rust companion records its skip through the adapter
(`RowTest::record`) before it boots anything. No test skips with a slice's name any more (`grep -rn
"needs WS-" corpus crates` finds none): the skips left are the fault-injection tests' `needs feature
fault-injection` in a build without the cargo feature, which the fault-injection build's results
outrank, and the M6b orders' `needs a speculation window of at least N` under a window too small
for them. The skip reasons and their tests, as round 1 wrote them:

| Skip reason (`needs … (ADR-020 S)`) | Tests | Rows |
|---|---|---|
| `WS-T3.1` | 6 | F-34.3-219, 220, 221 (2), 222 (the resumption leg), 223 — removed by WS-T3.1, under which all six pass in both executors |
| `WS-T3.1, WS-X2.1` | 5 | F-34.3-222 (the placement leg); M6 legs of F-34.3-181, F-34.3-184 and X-27.6.10-03 at a layer's boundary (3 tests: encoding, reconstruction, the entry) — removed by WS-X2.1, under which all five pass in both executors (the three exhaustion legs in the fault-injection build) |
| `WS-F4.1` | 13 | F-34.3-004, 043 (2), 062, 063, 065 (2), 168, 169, 194 (2), C-6-005 (2) |
| `WS-T4.1, WS-F4.1` | 6 | F-34.3-059, 060, 061, 066 (3); and the Rust companion of F-34.3-059 |
| `WS-F4.1, WS-X2.1` | 2 | F-34.3-103, C-6-006 — removed by WS-X2.1, under which both pass in both executors |
| `WS-F4.1, WS-A10.2` | 19 | F-34.3-025, 080 to 089, 091, 102, 105, 135, R-34.3-01 (2), R-20.13.2-01; the M6 leg of F-34.3-090 — removed by WS-A10.2, under which all 19 pass in both executors, F-34.3-084 and 105 asserting the error their constructions meet (ADR-020 R.2) |
| `WS-F4.1, WS-A10.2, WS-X2.1` | 1 | the member's exhaustion leg of F-34.3-184 and X-27.6.10-03 — removed by WS-A10.2, which merged after WS-X2.1; it passes in the fault-injection build under both executors |
| `WS-T4.2, WS-F4.2` | 8 | F-34.3-003, 058, 064, 138, 139 (2), R-20.11-01 (2) — removed by WS-F4.2, under which all eight pass in both executors |
| `WS-A10.2, WS-T4.2, WS-F4.2` | 1 | F-34.3-078 — removed by WS-F4.2, under which it passes in both executors |

**Running members ahead** (WS-F4.2, 2026-10-22; ADR-020 J.2, K.2). An M6b row's order needs
members executed before their predecessors' establishment: its script holds C0 at a checkpoint it
reaches after its naming until each later member it needs has arrived where the order needs it —
at `#childCompleted`, or at a note it passes before a hold of its own (`#c3Started139`,
`#c2Started2011`), so that it has started ahead as a candidate whatever the seed or the executor.
`ConformanceClosedChildCase >> skipUnlessAhead:` skips the test when the session's window
(`RuntimeDiagnostics speculationWindow`, `manytalk --speculation-window`) is smaller than the
number of members the order runs ahead — 1 for F-34.3-003, 058 and the stale-failure order of
R-20.11-01, 2 for 064, 138 and the contrasting order, 3 for 078 and both orders of 139 —, so the
rows run under the default window, 16, and skip under 0, M6a's serial readiness. Two orders compare
with an event the establishment's step takes before its last effect, the owner's arrival at
`#childEstablished`, since a member that step wakes may pass its own note first under the parallel
executor: F-34.3-078's writer writes after the third `#leaseReturned` (C2's grant returning), and
the contrasting order's C2 is cancelled after the first `#childEstablished` (C0's, at which C1's
turn came).

**The examples** (WS-C7.1, 2026-10-22). `Examples-ProgrammingModel` gains examples 4
(`Example04TransactionDiscardsInsertedNode`, 2 tests), 15 (`Example15TransactionalRollback`, the
skeleton filled and a second test, the construction through explicit leases) and 26
(`Example26TransactionOrderIsNotAuthority`, 3 tests, over its own fixture `ExampleTwoSlotStorage`
— the plan's ambiguity entry records the choice). Their runs — the package over reference seeds
1..300 and parallel seeds 1..30, `--coverage` — were ingested with `--require-mode
reference,parallel`: E-33.6-04, E-33.6-15, E-33.6-26 and R-4.22.11-02 went from `planned` to
`passing`, and no other row changed, since every other row lists a test outside those runs or was
`passing` already. The other stage-6 rows keep the statuses they have until the stage-6 gate
ingests every package (ADR-020 R.6).

**Examples 24 and 25** (WS-C7.2, 2026-10-22), M6b's examples, each scripted and each test beside
the conformance tests of the same behaviour: `Example24FailureAwaitsPredecessor` (2 tests:
§20.12.2's long C0 and immediately failing C1 inside a transaction, provisional detection read
from `RuntimeDiagnostics attempts` by a watcher task, the failure established and answered only
after C0's establishment — beside F-34.3-138 and R-20.11-01's contrasting order —; and the same
invocations outside a transaction, answered at once) and `Example25ScheduleDependentFailures` (2
tests: one batch, two schedules, two sets of established failures in one position order — beside
F-34.3-139), over their common protocol `ExampleCandidateCase`. The scripted tests skip under a
speculation window below 2, naming it (`skipUnlessAhead:`, as `ConformanceClosedChildCase`'s);
example 24's outside order runs under every window. The package's runs — reference seeds 1..300
and parallel seeds 1..100, `--coverage` — were ingested with `--require-mode reference,parallel`:
E-33.6-24 and E-33.6-25 went from `planned` to `passing`, and no other row changed.

### Vocabulary

Facilities (`STAGES[6]` of `tools/stage_plan.py`, ADR-020 R.5): `nested-transactions` (§20.14; B.2,
G), `closed-children` (§20.1; H.6), `ordered-establishment` (§20.2, §20.5, §20.11; D, J),
`witnesses` (§16.7; C, D.2–D.3), `recovery` (§16.7.10–16.7.11; E.1–E.3), `derived-cancellation`
(§16.7.12, §20.7; E.4–E.5), `structured-outcomes` (§20.8, §20.10, §20.12; E.6, H.4),
`transaction-local-grants` (§4.11.6, §4.16.5–4.16.7, §20.13; H.2, I), `transactional-allocation`
(§4.21.10, §4.22.9, §4.23.8; H.5) and `callback-identity` (Companion §2.3–2.6; B.5). Forms: 21
`sunit` (the withdrawn row among them), 30 `interleaving`, no `fault-injection` and no
`rust-harness` row: the fault-injection legs belong to stage-5 rows (R.3) and F-34.3-059 has a Rust
companion. Packages: Conformance-ClosedChildren 24, Conformance-TransactionLocal 14,
Examples-ProgrammingModel 7 (the withdrawn row among them), Conformance-Allocation 6. Primary
streams: WS-F4 17, WS-A10 16, WS-C7 7, WS-T3 5, WS-T4 4, WS-X2 2; WS-D6 writes the conformance
packages' tests, WS-E7 contributes F-34.3-091's browser leg. An `interleaving` row names the
runtime-internal checkpoints its scripts bind or whose passes its orders read from the trace — P's
`#nestedMerged`, `#childCompleted`, `#childEstablished`, `#childInvalidated` and `#familyDoomed`, and
`#collectionAdmitted`, `#leaseReturned`, `#awaitBeforeAccess`, `#atomicEntered`,
`#atomicBeforeCommit`, `#atomicRetrying` and `#atomicRolledBack`; `#nestedEntered`,
`#nestedRolledBack`, `#childPromoted`, `#callbackStarted`, `#leaseGranted`, `#scopeJoinParked`,
`#sharedWriteBeforeAcceptance`, `#atomicCommitted` and `#atomicAbortIntercepted` belong to the
vocabulary and no row's script binds them. WS-A10.2 added `#awaitBeforeAccess` (R.5): a queued
`SharedStorage` access passes `#awaitParked` and `#awaitBeforeAccess`, not
`#sharedWriteBeforeAcceptance` (ADR-019's notes of WS-A9.2), so the rows of delayed writes that
named the latter — F-34.3-080, 083 and 088 — read the writer's performing arrival at the former. The vocabulary's one flag, `m6b` (true or absent), marks J.5's rows: F-34.3-003, 058, 064,
078, 138, 139, R-20.11-01, E-33.6-24 and E-33.6-25.

### Rows

The tests are those `conformance_sync.py` links (the count per class).

| ID | Facility | Form (orders; checkpoints) | Tests | Runs since |
|---|---|---|---|---|
| F-34.3-219 | nested-transactions | sunit | `ConformanceNestedTransactionTest` (1) | WS-T3.1 |
| F-34.3-220 | nested-transactions | sunit | `ConformanceNestedTransactionTest` (1) | WS-T3.1 |
| F-34.3-221 | nested-transactions | interleaving (`nestedUnpublishedUntilCommit`, `nestedDiscardedByOuterAbort`; `#nestedMerged`, `#atomicBeforeCommit`, `#atomicRolledBack`) | `ConformanceNestedTransactionTest` (2) | WS-T3.1 |
| F-34.3-222 | nested-transactions | sunit | `ConformanceNestedTransactionTest` (2) | WS-T3.1; the placement leg WS-X2.1 |
| F-34.3-223 | nested-transactions | sunit | `ConformanceNestedTransactionTest` (1) | WS-T3.1 |
| F-34.3-004 | structured-outcomes | sunit | `ConformanceChildOutcomeTest` (1) | WS-F4.1 |
| F-34.3-194 | closed-children | sunit | `ConformanceChildOutcomeTest` (2) | WS-F4.1 |
| F-34.3-043 | recovery | interleaving (`retryDiscardsImportedEnvironments`, `reexecutionRestoresPrivateCells`; `#atomicBeforeCommit`, `#atomicRetrying`, `#atomicEntered`, `#childInvalidated`) | `ConformanceChildRecoveryTest` (2) | WS-F4.1 |
| F-34.3-059 | witnesses | interleaving (`mixedVersionsRejected`; `#childEstablished`, `#familyDoomed`) | `ConformanceWitnessTest` (1), `mt-conformance::tx_rows::members_never_see_mixed_versions` | WS-F4.1 (after WS-T4.1) |
| F-34.3-060 | witnesses | sunit | `ConformanceWitnessTest` (1) | WS-F4.1 (after WS-T4.1) |
| F-34.3-061 | witnesses | interleaving (`failurePayloadDependency`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceWitnessTest` (1) | WS-F4.1 (after WS-T4.1) |
| F-34.3-062 | recovery | interleaving (`recoveryInvalidated`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceChildRecoveryTest` (1) | WS-F4.1 |
| F-34.3-063 | recovery | interleaving (`laterOutcomeInvalidated`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceChildRecoveryTest` (1) | WS-F4.1 |
| F-34.3-065 | derived-cancellation | interleaving (`derivedCancellationDiscardedOnRetry`, `externalRequestSurvivesRetry`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceChildRecoveryTest` (2) | WS-F4.1; strengthened by WS-D6.2 |
| F-34.3-066 | witnesses | interleaving (`jointValidationSuccess`, `jointValidationFailure`, `jointValidationRecovery`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceWitnessTest` (3) | WS-F4.1 (after WS-T4.1) |
| C-6-005 | callback-identity | interleaving (`identityAcrossChildRetry`, `identityAcrossParentRetry`; `#childInvalidated`, `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceCallbackIdentityTest` (2) | WS-F4.1 |
| C-6-006 | callback-identity | sunit | `ConformanceCallbackIdentityTest` (1) | WS-X2.1 |
| F-34.3-003 | ordered-establishment | interleaving, M6b (`staleCandidateFailure`; `#childCompleted`, `#childInvalidated`) | `ConformanceOrderedEstablishmentTest` (1) | WS-F4.2 (after WS-T4.2) |
| F-34.3-058 | witnesses | interleaving, M6b (`summaryContradicted`; `#childCompleted`, `#childInvalidated`) | `ConformanceWitnessTest` (1) | WS-F4.2 (after WS-T4.2) |
| F-34.3-064 | ordered-establishment | interleaving, M6b (`staleCandidateDisappears`; `#childCompleted`, `#childInvalidated`) | `ConformanceOrderedEstablishmentTest` (1) | WS-F4.2 (after WS-T4.2) |
| F-34.3-078 | derived-cancellation | interleaving, M6b (`candidateCancellationDeterminesNothing`; `#childCompleted`, `#collectionAdmitted`, `#childEstablished`) | `ConformanceOrderedEstablishmentTest` (1) | WS-F4.2 (after WS-A10.2, WS-T4.2) |
| F-34.3-138 | ordered-establishment | interleaving, M6b (`noEarlySiblingCancellation`; `#childCompleted`, `#childEstablished`) | `ConformanceOrderedEstablishmentTest` (1) | WS-F4.2 (after WS-T4.2) |
| F-34.3-139 | structured-outcomes | interleaving, M6b (`membershipWithLateFailure`, `membershipWithCancelledFailure`; `#childCompleted`) | `ConformanceOrderedEstablishmentTest` (2) | WS-F4.2 (after WS-T4.2) |
| R-20.11-01 | ordered-establishment | interleaving, M6b (`staleFailureExample`, `contrastingValidFailure`; `#childCompleted`, `#childInvalidated`, `#childEstablished`) | `ConformanceOrderedEstablishmentTest` (2) | WS-F4.2 (after WS-T4.2) |
| F-34.3-080 | transaction-local-grants | interleaving (`readOnlyBorrowDelaysWrite`; `#childEstablished`, `#leaseReturned`, `#awaitBeforeAccess`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-081 | transaction-local-grants | interleaving (`delayedWriteAcrossRetry`; `#familyDoomed`, `#leaseReturned`, `#collectionAdmitted`, `#awaitBeforeAccess`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-082 | transaction-local-grants | interleaving (`delayedWriteAcrossAbort`; `#childEstablished`, `#leaseReturned`, `#atomicRolledBack`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-083 | transaction-local-grants | interleaving (`writeAfterDescendantsSettle`; `#collectionAdmitted`, `#childCompleted`, `#childEstablished`, `#leaseReturned`, `#awaitBeforeAccess`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-084 | transaction-local-grants | interleaving (`externalBorrowCoordinates`; asserting the error, R.2) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-085 | transaction-local-grants | sunit | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-086 | transaction-local-grants | sunit | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-087 | transaction-local-grants | interleaving (`cancelSuspendedWrite`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-088 | transaction-local-grants | interleaving (`revalidationAfterSuspension`; `#awaitBeforeAccess`) | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-089 | transaction-local-grants | sunit | `ConformanceLocalGrantTest` (1) | WS-A10.2 |
| F-34.3-091 | transaction-local-grants | sunit | `ConformanceLocalGrantTest` (1) | WS-A10.2; the browser's leg WS-E7.1 |
| R-34.3-01 | transaction-local-grants | interleaving (`illustrativeOutcomeRetry`, `illustrativeOutcomeAbort`; `#familyDoomed`, `#leaseReturned`, `#childEstablished`) | `ConformanceIllustrativeOutcomeTest` (2) | WS-A10.2 |
| R-20.13.2-01 | transaction-local-grants | sunit | `ConformanceAuthorityPlanTest` (1), over `ConformanceAuthorityPlanFixture` | WS-A10.2 |
| F-34.3-025 | transaction-local-grants | interleaving (`retrySettlesChildrenFirst`; `#familyDoomed`, `#leaseReturned`, `#collectionAdmitted`, `#awaitBeforeAccess`) | `ConformanceIllustrativeOutcomeTest` (1) | WS-A10.2 |
| F-34.3-102 | transactional-allocation | sunit | `ConformanceTransactionalAllocationTest` (1) | WS-A10.2 |
| F-34.3-103 | transactional-allocation | sunit | `ConformanceTransactionalAllocationTest` (1) | WS-X2.1 |
| F-34.3-105 | transactional-allocation | interleaving (`allocationExclusionCoordinates`; asserting the error, R.2) | `ConformanceTransactionalAllocationTest` (1) | WS-A10.2 |
| F-34.3-135 | transactional-allocation | interleaving (`temporaryFootprintsAcrossRetry`; `#familyDoomed`) | `ConformanceTransactionalAllocationTest` (1) | WS-A10.2 |
| F-34.3-168 | transactional-allocation | sunit | `ConformanceTransactionalAllocationTest` (1), with `ConformanceTreeBuilder` | WS-F4.1 |
| F-34.3-169 | transactional-allocation | interleaving (`retryDiscardsRecursiveGraph`; `#atomicBeforeCommit`, `#atomicRetrying`) | `ConformanceTransactionalAllocationTest` (1), with `ConformanceTreeBuilder` | WS-F4.1 |
| E-33.6-04 | transactional-allocation | sunit | `Example04TransactionDiscardsInsertedNode` (2) | WS-C7.1 |
| E-33.6-15 | transactional-allocation | sunit | `Example15TransactionalRollback` (2; WS-C7.1 filled slice M6.0's skeleton) | WS-C7.1 |
| E-33.6-24 | ordered-establishment | interleaving, M6b (`laterFailureAwaitsPredecessor`, `ordinaryFailureRespondsAtOnce`; `#childEstablished`) | `Example24FailureAwaitsPredecessor` (2) | WS-C7.2 |
| E-33.6-25 | structured-outcomes | interleaving, M6b (`laterFailureFinishesFirst`, `laterFailureCancelledFirst`; `#childCompleted`, `#childEstablished`) | `Example25ScheduleDependentFailures` (2) | WS-C7.2 |
| E-33.6-26 | transaction-local-grants | sunit | `Example26TransactionOrderIsNotAuthority` (3), over its own fixture `ExampleTwoSlotStorage` | WS-C7.1 |
| R-4.22.11-02 | transactional-allocation | sunit | `Example12RecursiveConstruction` (2), `Example14PartialProgress` (1), `Example15TransactionalRollback` (2) | WS-C7.1 (`passing` again, R.2) |
| R-4.22.11-01 | transactional-allocation | sunit | withdrawn | — (withdrawn) |

Rows of earlier stages with an M6 leg (R.3), each a test beside the existing ones, skipping until
its slices merge; the four `stage5-plan.toml` ambiguity entries that WS-D5 left open for M6 are
settled with them, F-34.3-187's staying open until M7 (settled there by WS-D7.2, "Stage 5 plan"):

- F-34.3-090, `Conformance-Transactions.ConformanceRetryTest>>testConflictRecoveryAcrossALocalGrantIsSilent`
  (order `conflictRecoveryAcrossALocalGrant`): a second transaction meeting a member's exclusive
  transaction-local grant retries (`#atomicRetrying`), waits for the grant's return and commits (its
  second `#atomicEntered`), neither transaction seeing an exception, a cancellation or a callback
  (I.4, I.5; WS-F4.1, WS-A10.2).
- F-34.3-181, `Conformance-Schemas.ConformanceTransactionExportTest>>testAParentAllocationSurvivesALayersAbort`:
  an Array the outer attempt allocated survives an `atomicNested:` layer's abort with its identity
  as a `#survivingReference`, one the layer allocated is refused (F.2, G.4; WS-T3.1, WS-X2.1).
- F-34.3-184 and X-27.6.10-03, `Conformance-Exhaustion.ConformanceTransactionExhaustionTest`: the
  encoding and the reconstruction failing at a layer's boundary deliver the layer's own reservation
  in the enclosing attempt, which commits (both rows); a member's exhausted encoding leaves a
  `#minimal` aggregate entry, its contribution discarded and its grant returned (both rows); a
  layer's entry without its reservation (`#nestedEntry`) is `ResourceExhausted` before effect
  (F-34.3-184) (F.5, F.6; WS-T3.1 or WS-F4.1 and WS-A10.2, with WS-X2.1).

Counts: 61 SUnit tests of WS-D6 — 34 in `Conformance-ClosedChildren`, 15 in
`Conformance-TransactionLocal`, 6 in `Conformance-Allocation` and the 6 legs (1 in
`Conformance-Transactions`, 1 in `Conformance-Schemas`, 4 in `Conformance-Exhaustion`) — and the
Rust companion; with M6.0's skeleton and R-4.22.11-02's three tests of stage 4 the stage-6 rows
list 59 distinct corpus tests and the companion, and 46 of the 50 live rows are `planned` — the 44
of the conformance packages, E-33.6-15 and R-4.22.11-02 —, the four examples WS-C7 has still to
write `missing`.

### Rows ambiguous or only partly testable as written

The plan's `ambiguity` fields carry each stance in full (43 rows). WS-D6's round 2 reviewed every
one against what the slices built and their departures, as WS-D5's round 2 did for stage 5: 42 are
settled — each begins "Settled" and names the notes that say so, and states what a test asserts
less than R.1 where it does —, and one stays open; `blocked_by` names no slice any more, every one
having merged, and the orders and checkpoints are the tests'. In short, with the departures from
ADR-020 R.1 and S marked:

- **Open.** F-34.3-083's writer begins only once the member's nested operation is admitted: a
  transaction-local establishment over a footprint an ordinary waiter waits for — the nested plan's
  delegated sub-borrow beneath the transaction's own grant included — dooms the transaction (I.5's
  count); an exemption for establishments beneath a grant the transaction already holds would let
  the writer begin earlier without that retry (WS-A10.2's departure 7, which WS-F4.2 left open, its
  departure 9) — the integrator's and the administrator's to decide.
- **What a test asserts less than R.1, and why** (round 2). The owner returns a member's grants
  inside its establishment's step and wakes their waiters there, before the step's last effect, its
  arrival at `#childEstablished` (I.6, P), and a decision derived from an establishment wakes the
  member it cancels before that arrival too; under the parallel executor the woken process may pass
  its note first (WS-F4.2's departure 10, WS-C7.2's departure 4). So F-34.3-078 orders the writer's
  write after the third `#leaseReturned` (C2's grant returning) instead of the third
  `#childEstablished`; R-20.11-01's contrasting order orders C2's cancellation after the first
  `#childEstablished` (C0's, at which C1's turn came) instead of the second; F-34.3-083 orders the
  member's `#leaseReturned`, not its own `#childEstablished`, before the write (the nested members'
  two precede it); E-33.6-24 orders C2's cancellation after C0's establishment, the first.
  F-34.3-058's 'note of its frontier' is the notes' order of C1's start and read before C0's
  write: N.1's frontier field exists since WS-E7.1 and would add a snapshot, not an ordering (0
  while C0 is held unestablished). F-34.3-088 holds the writer at its first `#awaitBeforeAccess`
  where R.1 names the second `#sharedWriteBeforeAcceptance` (WS-A10.2's departure 6).
- **Races in tests, fixed** (WS-D6.2, found over 1000 parallel seeds of the stage-6 tests and M6's
  suites; the runtime's behaviour correct in each). An establishment's step wakes the processes it
  releases before its own arrival, so a later member held at a second checkpoint released by an
  establishment — after a start note that releases C0 — could be cancelled by the derived decision
  before it arrived there, and the script failed as incomplete: R-20.11-01's contrasting order (at
  one seed of 1000) and, by the same pattern, F-34.3-139's second order now let the member work on
  until the cancellation reaches it, its `ifCurtailed:` block covering its start note; E-33.6-25's
  second order releases record 2's check only once record 4's is held at work, which a watcher task
  sees (as example 24's does). `TransactionalCollectionTest`'s promotion legs (WS-F4.2's) yield
  after their hold, so that a candidate that passed it after its predecessor's establishment polls
  for its turn before it reads (at one seed of 1000 it read and completed as a candidate first,
  invalidated by the owner where the test expected its promotion).
- **A test made to assert what its row claims** (WS-D6.2). F-34.3-065's first order showed the
  discard of an attempt-local derived cancellation only when the first attempt's decision cancelled
  something: under the default window C1 and C2 could complete before C0's failure was established
  and keep their own outcomes (stream default 13) — under the reference executor's seed 2 both ran
  before C0 —, so that the decision cancelled nothing. They now read the gate and, while it is
  closed, wait for the derived cancellation, and the handler notes that the aggregate retained it,
  which both orders assert, under every window.
- **The M6b rows' windows.** Each M6b order skips under a speculation window smaller than the
  members it runs ahead (`skipUnlessAhead:`): F-34.3-003, F-34.3-058 and R-20.11-01's stale-failure
  order need 1, F-34.3-064, F-34.3-138, R-20.11-01's contrasting order and the scripted orders of
  E-33.6-24 and E-33.6-25 need 2, F-34.3-078 and both orders of F-34.3-139 need 3; the gate runs the
  default window, 16. R-20.13.2-01's answer does not depend on the physical order: the reference
  executor claims C0 first, and a seed's preemption may run C1's write before C0's denied one.
- **The administrator's decisions (D35).** Question 6: F-34.3-194 is tested unconditionally, its
  condition 'once §3.1 item 3 is resolved' naming nothing in the specification. Question 8:
  F-34.3-135's temporary footprints lie over the transaction's own lease, as
  `leaseTemporaryFootprints` must inside a transaction. Question 9, a member's explicit return deferred to its establishment, is withdrawn with the
  Foundation's 0.10.0: the return is refused (§4.16.1, F-34.3-239), so the write lands only then.
  Question 10: R-20.13.2-01's denial is decided by C1's grant, active in C0's entry state, so its
  verdict entry holds; F-34.3-085's independent ordinary grant is an external verdict that holds as
  recorded (the administrator's clarification); F-34.3-078's members meet no preceding position's
  grant, the disjoint plan giving each its own cell.
- **Not constructible as R.1 writes it** (departures, reported): F-34.3-084's external borrow of
  'the lent footprint' needs an external issuer with authority over a footprint the transaction's
  parent lent — the parent is that issuer and is inside the transaction, and a lease letting an
  external execution issue a conflicting borrow conflicts with the transaction's grant first (an
  independent reason, which F-34.3-085 tests) —, so the test uses the one transaction-local
  exclusion an external execution can meet alone, a member's fresh storage in a shared region,
  against the manager's read-only whole-region borrow; F-34.3-105 (exclusive) and F-34.3-084 then
  both need an allocation lease into a shared region, which §4.21.2 makes ineligible. The
  administrator decided on 2026-10-22: the rows unchanged, each test keeping its construction and
  asserting the error it meets — `OwnershipError` naming §4.21.2 at the admission, and for R.1's 084
  `OwnershipError` for the issuer's authority (§4.15.2) — at once and before effect (R.2; WS-A10.2's
  departure 8). R-20.13.2-01's 'read-write shared reference' is a `SharedStorage`'s
  `SharedReference`, whose two slots the fixture registers as singleton ranges (§4.14.1). Until
  0.10.0 a storage was lent only whole, and the fixture took two slots of a shared region's Array.
- **The slices a test names** (departures from S's table): F-34.3-102 names WS-A10.2 beside
  WS-F4.1, its plan lending slots and an explicit allocation lease inside the transaction (H.2,
  H.5); F-34.3-168 and F-34.3-169 name WS-F4.1 as the table does, where M6.0's E-33.6-15 skeleton
  names WS-A10.2 for the same construction; R.3 gives the layer's entry leg of F-34.3-184 to
  WS-X2, although WS-T3.1 already reserves under `#nestedEntry`. F-34.3-220 and F-34.3-223 would
  have run before WS-T3.1 (flattening is M5's; M6.0's fallback body gave the outside behaviour)
  and skipped until WS-T3.1, which verifies them with F-34.3-219.
- **Legs as tests.** F-34.3-222's placement leg (WS-X2.1) apart from its resumption leg (WS-T3.1),
  F-34.3-194's commit and abort, R.3's legs of earlier rows.
- **What cannot be observed directly.** A member's pid is read from `RuntimeDiagnostics processes`
  (C-6-005); F-34.3-135's first attempt's descriptors are
  unreachable after the retry, so their death is the live count of temporary footprints in
  `ledgerCounts`; a layer's reconstruction's placement shows only at a later boundary (F-34.3-222);
  F-34.3-091's ordinary inspection belongs to the manager, who cannot inspect inside its own
  transaction, so an ordinary fork lends onward. F-34.3-078 follows R.2's stance: the provisional
  cancellation it observes is a member's acceptance of a derived decision before its own
  establishment, which determines nothing until then.
- **Fixtures and readings.** CollectionFailure's positions are 1-based input positions where R.1
  numbers from 0 (F-34.3-004, F-34.3-139); `ConformanceLayerFailure` is a resumable Error, so that
  resumability is observable (F-34.3-220, F-34.3-222); `ConformanceTreeBuilder` builds each child in
  a collection of its own, so that a handled failure keeps its siblings' results, and counts its
  nodes in a shared cell (F-34.3-168); WS-C7.2 kept E-33.6-24's order name and added a second
  order, the same invocations outside a transaction (`ordinaryFailureRespondsAtOnce`, §20.12.2's
  contrast, which needs no window), and renamed E-33.6-25's two (`laterFailureFinishesFirst`,
  `laterFailureCancelledFirst`); example 24 reads provisional detection from `RuntimeDiagnostics
  attempts` in a watcher task, the transaction's owner being parked in the operation's join. M6a's
  tests are written to hold with members run ahead as well (F-34.3-004, 043, 059, and since WS-D6.2
  065), since the default window opens with WS-F4.2; with members run ahead F-34.3-063's C1 may
  first read the base as a candidate and re-execute as the head at its turn, the committed values
  the same.

### The closed-child harness

The stage-6 packages keep the habits of stage 5 — logs written outside attempts, notes that
survive rollback, one test method per scripted order named after its script, processes named for
their roles, class-side bodies so that no block sent to a boundary operation captures the test
case — and add ADR-020 R.5's patterns (`ConformanceClosedChildCase`,
`ConformanceTransactionLocalCase`):

- **Naming members for their roles.** A callback names its process first — `'C0'`, `'C1'`, … by
  logical position, 0-based as §20.11 numbers them (`memberAt:`) —, so that a script binds the
  checkpoints it reaches by role. The name is transactional process state, restored from the
  member's entry checkpoint: a re-executed member names itself again, and a retried parent's
  members are new processes with the same roles, so scripts bind occurrences
  (`checkpoint:for:occurrence:`); a plain role binding would fail the run at the second process of
  the role. `#callbackStarted` comes before the callback's first statement, so a script binds it by
  occurrence alone, if at all.
- **Holding a member at a checkpoint by occurrence.** A member arrives at a checkpoint of the test
  after its naming or after a read (`#c0Read043`, `#c1Starts059`, `#memberRead081`), bound for its
  role and occurrence 1 and ordered after the arrival that releases it; the transaction runs in a
  task named after its role, so that the test process stays free to wait for the arrival
  (`Checkpoint await:` answers at it) and to write. Where the test process must be the
  transaction's parent — it manages the storage the plan lends (`Conformance-TransactionLocal`) —,
  another member's arrival or a driver task releases the hold, and a member waits for an
  external writer's park inside its attempt by polling `RuntimeDiagnostics processes` with
  `Processor yield`, diagnostics an attempt runs and never rolls back.
- **Forcing a re-execution.** A script holds a member after its read while the test writes the
  location it read: released, the member completes, its establishment finds its base read stale
  (D.2 item 1), and the owner discards it and re-executes it with the same `Process`
  (`#childInvalidated`).
- **The trigger that dooms a family while it lives.** The parent reads a trigger cell before the
  operation; a script holds a member after a read while the test — or a driver — writes the
  trigger; released, the member reads it, whose version exceeds the member's read version, so its
  extension finds the parent's retained read stale and dooms the transaction (C.4, E.3;
  `#familyDoomed`), which stops its members, returns the operation's grants and retries from its
  outermost attempt. An established member's stale read alone dooms nothing before the outer
  commit, since an establishment revalidates the retained reads only when the member's read version
  exceeds the family's (D.1, step 1); a whole retry at the commit is forced instead by holding a
  parent that writes a shared cell at `#atomicBeforeCommit` while the test writes a location some
  retained read covers (§16.7.13's joint validation).
- **Reading a re-executed member's notes by occurrence.** Notes are checkpoint arrivals, recorded
  and never rolled back, so every execution's notes stay in the trace in pass order:
  `notesBeginningWith:` answers them, the first execution's first, `indexOf:occurrence:` places an
  arrival and `assertPassOf:occurrence:before:occurrence:` orders two; a parent notes each attempt's
  start, so that notes are attributed to attempts.
- **Counting establishments through `#childEstablished`**, the owner's arrival after each
  position's establishment — merged or discarded, its grants returned, its aggregate entry
  recorded, the derived decision taken —, invalidations through `#childInvalidated` and dooms
  through `#familyDoomed` (P). A grant's return passes `#leaseReturned`, in the owner's name as it
  returns a member's grants at the establishment, the operation's at its end or an abandoned
  operation's (ADR-020 I.6), and an external writer's performing access is its last
  `#awaitBeforeAccess` before its own note, the woken access's arrival before it performs (a queued
  `SharedStorage` access parks at `#awaitParked` and passes `#awaitBeforeAccess` when woken, not
  `#sharedWriteBeforeAcceptance`: WS-A10.2's correction).
- **External executions in `Conformance-TransactionLocal`** are tasks: the ordinary writer, which
  arrives at a checkpoint the script holds until the grant is live and writes with the plain
  `at:put:` (a transaction-local grant suspends it transparently, §4.14.2), a driver of the
  trigger, and a canceller handed the writer's `CancellationCapability` (§16.6 refuses a
  cancellation request inside a transaction). A footprint a child lends onward is its own lease's
  (`BorrowLease >> footprint`), a descriptor registered for a shared region being process-owned.
- **The Rust companion** (`tx_rows.rs`) boots the kernel image as R-3.4.1-01 does and runs
  `ConformanceMixedVersionProbe runUnscripted: 8` — a writer task moving a pair together while
  transactions of four members read it — under the reference executor (seeded) and a four-worker
  parallel executor over 64 seeds, expecting no torn pair. Since WS-F4.1 the writer moves the pair
  at most 16 times a round: unbounded, it starved the rounds it raced (ADR-019 B.9: no progress
  under indefinite contention, §36) and stopped only after the last.

**Round 1** (WS-D6, 2026-10-22; base main 588b3f4). The whole suite is 1179 tests, 1081 passing and
98 skipped — the base's 1118 (1081, 37) and the 61 new tests, each skipped with the slices it
names —, under each executor, every earlier test's outcome unchanged; the fault-injection build
passes 1117 and skips 62 under each executor, and its `--filter Conformance-Exhaustion` runs 26
tests, 22 passing and the 4 new legs skipped. `cargo test -p mt-conformance --test tx_rows
members_never_see_mixed_versions` records the companion `skipped`. `stage_plan.py --stage 6
--check` passes with 51 rows, 46 of them `planned`; R-4.22.11-02 stays `planned` after an ingest.
Each test was also run once without its skip line, in a scratch copy of the corpus: every one stops
at a facility M6.0 stages (`TransactionEffectError` for `atomicNested:` inside a transaction or a
collection inside one) or waits for an arrival that facility would have made, none on a selector
of its own; F-34.3-220's and F-34.3-223's, which need nothing staged, pass.

### The stage-6 gate

ADR-020 R.6: stage 5's gate with `--stage 6`, F-34.3-059's Rust companion in `tx_rows` beside the
rows of stages 2 to 5, the soak selection extended by M6's runtime suites, and the exit tests that
are not rows — `tx_families` beside stage 5's, and the model check of closed children at its full
bound. **One command** (WS-D6's round 2), derived from `scripts/stage5-gate.sh`:

```sh
scripts/stage6-gate.sh --seeds 1000                 # the gate and M6's exit (the default count)
scripts/stage6-gate.sh --seeds 100 --dry-run --out DIR   # a rehearsal that writes no matrix
```

`--test-threads N` runs the Rust rows and the exit tests on N test threads, by default bounded by
the machine's memory (`tools/machine.py test-threads`; ADR-024 G.3, slice WS-N1.2); the model check
keeps cargo's own.

It builds the release binaries — plain, and with the cargo feature `fault-injection` in `target/fi`
(`--no-build` skips the builds) — and a fresh image from `corpus/` into its output directory
(default `build/stage6-gate`), then runs R.6's commands with every file in that directory, in this
order, every run under the default speculation window (16; an M6b row's tests skip under a window
too small for their orders, and a skipped test never turns a row `passing`):

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --image $OUT/kernel.mtimage --coverage -o $OUT/results.json
./target/fi/release/manytalk test --image ... --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o $OUT/results-fi.json
# 2. The Rust rows and companions (F-34.3-059's members_never_see_mixed_versions in tx_rows)
MT_RESULTS=$OUT/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows \
    --test tx_rows
# 3. The soaks (parallel executor): stage 5's selection with M6's runtime suites (and since M7
#    SharedCacheTest, WriteOnceTest and PackageManagerTest); the fault-injection build's over every
#    suite that injects and TransactionalCollectionTest; the Rust rows over N seeds into the soak's
#    file
./target/release/manytalk test --image ... --parallel --seeds 1..$N <stage 5's filters> \
    --filter NestedTransactionTest --filter TransactionalCollectionTest --filter FamilyLitmusTest \
    --filter ChildFailureExportTest --filter TransactionLocalGrantTest \
    --filter FamilyDiagnosticsTest <ToolSessionTest's two family legs> \
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest \
    --coverage -o $OUT/results-soak.json
./target/fi/release/manytalk test --image ... --parallel --seeds 1..$N <stage 5's fi filters> \
    --filter TransactionalCollectionTest --coverage -o $OUT/results-fi-soak.json
MT_RESULTS=$OUT/results-soak.json MT_SOAK_SEEDS=$N cargo test -p mt-conformance --test ledger_rows \
    --test lease_rows --test tx_rows
# 5. The exit tests that are not rows, release build, and the model check at its full bound
cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test tx_grants \
    --test tx_families
cargo test --release -p mt-conformance --test family_model -- --include-ignored
# The interleaving rows of stages 5 and 6 over reference seeds 1..300
./target/release/manytalk test --image ... --seeds 1..300 --filter Conformance-Transactions \
    --filter Conformance-SharedAccess --filter Conformance-SafeCallables \
    --filter Conformance-ClosedChildren --filter Conformance-TransactionLocal \
    --filter Conformance-Allocation --filter Example24 --filter Example25 \
    --coverage -o $OUT/results-interleavings.json
python3 tools/stage_plan.py --stage 6 --check      # and --stage 5, 4, 3, 2
python3 tools/conformance_sync.py --check
# 4. Both executors, every row of stages 1 to 6 (277), every test over N seeds: stage 5's count
#    (227) as a dry run, then the gate, which writes the matrix only when every step before passed
python3 tools/conformance_results.py $OUT/results.json $OUT/results-fi.json $OUT/rust.json \
    $OUT/results-soak.json $OUT/results-fi-soak.json --stage 5 --require-mode reference,parallel \
    --require-soak $N --dry-run
python3 tools/conformance_results.py <the same files> --stage 6 --require-mode reference,parallel \
    --require-soak $N
```

Each step runs under a wall-clock limit (a soak's grows with N) in a process group of its own,
stopped whole when the limit passes, writes its log into the output directory, and the summary
lists every step with its outcome, wall time and peak resident size; the exit status is 1 when any
step failed, and a failed step turns the stage-6 ingestion into a dry run, as in the stage-5 gate.
**The soak's budget** (slice WS-D8.1; "Reference mode"): the main soak runs under `--test-budget
100`, 1000 s a test, not `manytalk test`'s default of 200 s, because two tests of
`PackageManagerTest` — `testTheClassesOfAPackageAreItsBoundClasses` and
`testAMethodChangeNamingNoBoundClassIsRefusedBeforeEffect`, whose walks over every linked class
WS-K8 recorded — meet the 20 000 to 29 000 classes the soak's earlier seeds link (K8's figures):
run with the class-defining tests of the selection over parallel seeds 1..1000 they spent the
default at seeds 731 and 617 (about 0.27 and 0.32 s a seed: some 270 and 320 s projected for the
1000), every other test of that run under 52 s; the fault-injection soaks have the same budget since 0.11,
whose `ProjectionAtFurtherBoundariesTest` fills two payloads to their limit in every seed. A
runaway test now stops within 1000 s rather than at the step's limit, 1800 + 12·N s, and its soak
line says where the time went.
The departures from R.6 as written: the selections (below); step 5 as two steps, the model check
with `-- --include-ignored` alone (no other test binary has an ignored test, but its summary line
gives the full bound's time and size apart); the interleavings step with E-33.6-24's and
E-33.6-25's examples, the M6b interleaving rows outside the six packages; the order, the fresh
image and the limits, as stage 5's. `tools/tests/test_stage6_gate.py` checks, with every run of
`scripts/check.sh`, that the soak selects every test a row of stages 1 to 6 lists, M6's and M5's
runtime suites and `ToolSessionTest`'s family legs; that the fault-injection soak selects every
class with a test that skips without the cargo feature, and the fault-injection reference run
every row test in such a class; that the interleavings step selects every interleaving row of
stages 5 and 6; that every filter selects a test the corpus defines — a renamed or missing suite
fails there instead of passing the soak unrun —; and that the script checks every stage's plan
and ingests stage 6 after stage 5's dry run.

**The selection** (WS-D6's round 2, for R.6). `Conformance-` selects the two new packages and
`Examples-ProgrammingModel` the examples; R.4's runtime suites are `NestedTransactionTest`
(WS-T3.1), `TransactionalCollectionTest` (WS-F4.1, WS-F4.2) and `FamilyLitmusTest`, which S gives to
WS-T4 and no slice had written: WS-D6's round 2 wrote it (R.4's family opacity in the image — a head
and a candidate that read `x`, are held while a commit moves the pair and re-execute before they
could see `x + y ≠ 0`, and families of four members checking the sum against two writers,
unscripted). The soak adds the other suites of M6: `ChildFailureExportTest` (WS-X2.1),
`TransactionLocalGrantTest` (WS-A10.2), `FamilyDiagnosticsTest` (WS-E7.1) and the two family legs
WS-E7.1 added to `ToolSessionTest` (`testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics`,
`testOrdersTheAttemptsAsTheirFamiliesTree`, 2.8 s over 100 seeds); the class's other tests —
the web tools' session, which stage 5's soak did not select either, 47 of them since M7's editing
legs — stay outside (34 s for the class's 40 over 100 seeds, run alone, in M6). The fault-injection
soak is stage 5's, which already selects `NestedTransactionTest` (WS-T3.1),
`ChildFailureExportTest` (WS-X2.1) and `ProjectionAtFurtherBoundariesTest`, with `TransactionalCollectionTest` (R.6), which injects
nothing: its members run with the build's hooks. **Since M7** (ADR-021 K; WS-C8.1's suites, added by
slice WS-D7.2 to the gate the release gate runs as its step 1): `SharedCacheTest` (9 tests),
`WriteOnceTest` (10) and `PackageManagerTest` (12) — the shared cache, the write-once binding of the
`once` form and the one writer of code modification, each passing 100 parallel seeds when C8.1
merged —; `Conformance-` already selects `Conformance-Statement` and every M7 leg of the
conformance packages.

**Round 2** (WS-D6, 2026-10-23; base main f62c655, every slice of rounds 1 and 2 merged; a quiet
machine). The whole suite is 1266 tests — main's 1263 and `FamilyLitmusTest`'s three —, 1222
passing and 44 skipped (`needs feature fault-injection`) under each executor, test by test alike,
1198 and 68 under `--speculation-window 0`; the fault-injection build passes all 1266 under each.
`scripts/stage6-gate.sh --seeds 100` passed every step and recorded the 44 stage-6 rows still
`planned` as `passing` — `stage gate 6 passed: all 277 row(s) passing`, the stage-5 count all 227,
`soak gate passed` at `--require-soak 100` —; what each step cost, wall time and peak resident size:

| Step | What runs | Wall time | Peak resident size |
|---|---|---:|---:|
| `reference` | the whole suite, plain build (1266 tests) | 3 s | 70 MB |
| `reference-fi` | the fault-injection rows' classes (27 tests) | 0 s | 30 MB |
| `rust-rows` | `ledger_rows`, `lease_rows`, `tx_rows` (64 seeds of each executor) | 48 s | 16.8 GB |
| `soak` | 878 tests over parallel seeds 1..100 (834 passing, 44 injection tests skipped) | 137 s | 167 MB |
| `soak-fi` | 234 tests over parallel seeds 1..100, fault-injection build | 23 s | 133 MB |
| `soak-rust` | the Rust rows with `MT_SOAK_SEEDS=100` | 77 s | 16.8 GB |
| `exit-tests` | `tx_stress` (26), `shared_cells` (18), `tx_grants` (18), `tx_families` (8), release | 24 s | 64.4 GB |
| `model-check` | `family_model` with its full bound (16 354 478 states), release | 18 s | 2.4 GB |
| `interleavings` | 152 tests over reference seeds 1..300 | 46 s | 91 MB |
| plans, sync, ingestion | `stage_plan.py` for stages 6 to 2, `conformance_sync.py --check`, the two gates | 1 s | 25 MB |

Six minutes in all, the builds done. The soak, the fault-injection soak and the Rust rows' soak
grow with the seeds, the rest does not: at 1000 seeds expect about 25 minutes of soak (more for the
shared regions a soak accumulates, "The soak's growth" above), 4 of fault-injection soak and 13 of
Rust rows, under an hour for the gate; the exit tests need 64 GB of memory free. Selecting
`ToolSessionTest` whole doubled the soak (274 s over 100 seeds): its other tests stay out.
Beside the gate: under `MANYTALK_GC_STRESS=17` in debug builds the stage-6 tests and M6's runtime
suites (153 tests: `Conformance-ClosedChildren`, `Conformance-TransactionLocal`,
`ConformanceTransactionalAllocationTest`, F-34.3-090's and F-34.3-181's legs,
`ConformanceTransactionExhaustionTest`, the examples 4, 12, 14, 15, 24, 25 and 26,
`NestedTransactionTest`, `TransactionalCollectionTest`, `FamilyLitmusTest`,
`ChildFailureExportTest`, `FamilyDiagnosticsTest` and `TransactionLocalGrantTest`) pass under both
executors, 142 passing and
the 11 injection tests skipped (187 s; 203 s for the parallel executor with `--timeout 120`), and
the 55 tests of the suites that inject pass in a debug fault-injection build under both (18 s);
the same selection in release (148 tests, `ToolSessionTest`'s family legs in place of the
injection-only class) passes over 2000 parallel seeds (709 s) and over reference seeds 1..1000
(323 s), and the injecting suites over 1000 parallel seeds of the fault-injection build (51 s).
The first run over 1000 parallel seeds found two races in tests, fixed with two more of the same
pattern ("Rows ambiguous or only partly testable as written").

**At M6's close** (integrator, 2026-10-23; main 653e49e). `scripts/stage6-gate.sh --seeds 1000`
passed every step in 53 minutes: the reference runs (1266 tests, 1222 passing, the 44 injection
tests skipped; the fault-injection rows' 27), the Rust rows, the soak (878 tests over 1000 parallel
seeds in 2017 s, 371 MB peak), the fault-injection soak (234 tests in 244 s), the Rust rows' soak
(754 s), the exit tests (60 GB peak), the model check at its full bound, the interleavings (152
tests over reference seeds 1..300), the stage plans of stages 2 to 6 and the matrix against the
corpus. The gate passed with all 227 rows of stages 1 to 5 and all 277 of stages 1 to 6, every test
over 1000 seeds; the ingest changed no row, WS-D6.2's run over 100 seeds having recorded them all. A
first run had failed its soak once, a race in `FamilyDiagnosticsTest` (a member's settlement waking
its held owner for a moment in which a snapshot does not list it), whose snapshots now wait for the
rows they assert on. `manytalk test --parallel --timeout 120` gives the counts of `manytalk test`.
`tools/browser_check.py` passes against a server of its own on a throw-away port: single,
`--two-tabs`, `--actor-cycle`, `--regions` and `--attempts`, whose family leg checks a live
candidate's marking under the default window (and M6a's expectations under `--speculation-window
0`).

**The soak's classes** (slice WS-K8, 2026-10-28). A class a test removes or replaces stays linked,
retired, its instances working (§28.6.6; ADR-021 C.5, C.6), so the soak's session keeps every
class its tests' seeds define: before `PackageManagerTest`'s two-process tests `ValueEvolutionTest`
leaves 10 a seed, `ValueEqualityTest` 4, `ConformanceSchemasTest` 2, `ExportProjectionTest` and
`Example07ValueVersions` one each and the class's earlier tests 11 — 29 a seed, counted by a probe
over a seed of the selection —, some 29 000 linked classes after 1000 seeds. A test that walks
every class pays for them at every seed: at 28 000 linked classes `Smalltalk allClasses`, the walk
sorted by name, takes 3.4 s, `Object withAllSubclasses` 0.3 s, and counting a name among
`IdentityObject subclasses`, all 28 000 of them there, 30 ms (the soak's are some 10 000). The
release gate's first run spent about four seconds a seed in
`testTwoProcessesClassDefinitionsNeverInterleaveInTheManager`, whose check that one class bears a
name sorted them all; it now counts among `IdentityObject`'s subclasses, where both of its
definitions link a class (ADR-021's notes of slice K8). A soaked test's check over the image's
classes reads the smallest population the change it checks could reach.

## Stage 7 plan

Milestone M8 (ADR-022) builds restricted Level 0, specification stage 7, as a
flagged experiment: its two rows, F-34.3-191 and F-34.3-192, run only under the session flag
`--level0`, under both executors, and turn `passing` in the stage-7 gate (ADR-022 K.4, WS-D8.2's),
every row of stages 1 to 6 staying green with the flag off (A.4). `conformance/stage7-plan.toml` is
the machine-readable plan — one `[[row]]` per row with its assertion sketch, the slices it waits
for, its orders and the checkpoints its scripts bind, the flags `level0` and `deterministic` and
the stance on the row — and `python3 tools/stage_plan.py --stage 7 --check` keeps it in step with
the matrix. Slice M8.0 committed the plan empty with its vocabulary; WS-D8.1 (M8's round 1)
planned both rows and wrote their tests in the new package `Conformance-LevelZero` with the
stage-7 gate's checks beside the matrix (K.3), every one a skeleton.

**Skeletons first** (ADR-022 K.2; ADR-020 S's practice). Nothing speculates before WS-L1.1, so
every test of the package is written as the specification and ADR-022 F demand, with the
assertions it will make, and its first statement skips, on one line, naming the slices it waits
for; the slice that merges the last of them removes the line without touching the test, and
WS-D8.2 completes what the mechanism as built asks of a script and runs the rows in the gate.
`manytalk test` reports each such test `skipped` with that reason under both executors, with and
without the flag; `conformance_sync.py --sync` linked the rows' tests, so both rows are `planned`.
Without the flag every test skips in any case, once its first line is gone (`Level0Case >>
requireLevelZero`), as a test the plan flags `level0` may in the oracle's run (K.4):

| Skip reason (`needs … (ADR-022 L)`) | Tests | Of |
|---|---:|---|
| `WS-L1.1` | 32 | F-34.3-191's legs (a) and (c), F-34.3-192's leg (b); 13 of `Level0OperandTest`, 14 of `Level0BarrierTest` (every row but 13), `Level0ProgressTest`'s helping path, `Level0DiagnosticsTest`'s record |
| `WS-L1.1, WS-L1.2` | 8 | the legs that hold a helper's checkpoint — F-34.3-191's (b) and (d), F-34.3-192's (a) and (c), `Level0BarrierTest`'s row 13 —, the thrash workload (the predictor), `Level0DiagnosticsTest`'s attempts listing and `withoutLevelZeroDo:` |
| `WS-L1.1, WS-L1.2, WS-D8.2` | 3 | `Level0WorkloadTest` (2) and `Level0ProgressTest`'s one worker: the workloads and `withoutLevelZeroDo:` |

Slice WS-L1.1 removed the 32 lines that named it alone and slice WS-L1.2 the 8 that named it beside
WS-L1.1 (five of those tests adjusted where the skeleton assumed a mechanism built otherwise,
ADR-022 "Implementation notes of slice L1.2"); slice WS-D8.2 removed the 3 that named it once
WS-L1.2's `withoutLevelZeroDo:` had merged (Round 2, below), so no skip line is left.

### Vocabulary

`STAGES[7]` of `tools/stage_plan.py` (ADR-022 K.1): facilities `speculative-attempts` (§22.1,
§23.7.3), `deferred-references` (§25), `level0-barriers` (§22.3–22.6, §25.4), `level0-oracle`
(§21.2–21.4, §34.2), `level0-progress` (§26), `level0-hashes` (§2.2–2.5) and `level0-statement`
(§21.1); forms `sunit`, `interleaving`, `rust-harness` and `differential` (a test that runs its
workload with and without Level 0 and compares, F.2), no `fault-injection` row; packages
`Conformance-LevelZero`, `Conformance-Statement` and `mt-conformance`; streams `WS-L`, `WS-D8` and
`WS-P2`; the flags `level0` (the row runs only under the session flag) and `deterministic` (an
interleaving leg holds a helper's checkpoint, the deterministic form's hold, validated under
`--reference --level0` and honoured by the parallel executor too, A.2, F.4); and the
runtime-internal checkpoints of N.2 — `#level0Issued` (the continuation after the hand-off),
`#level0Started` and `#level0Completed` (the helper before the attempt's first instruction and
with its result computed, before the slot publishes it), `#level0Resolving` (the continuation at
an observation or a barrier), `#level0Accepted`, `#level0Dropped` and `#level0Rewound` — with the
earlier ones the interleavings reuse, `#childAccepted`, `#leaseGranted`, `#leaseReturned`,
`#atomicEntered`, `#scopeJoinParked`, `#awaitOutcomeParked`, `#sharedWriteBeforeAcceptance` and,
added by WS-D8.1, `#scopeForkBeforeAcceptance` (ADR-018 I: the forking owner's arrival just before
a fork's acceptance, where a fork's grant takes effect; `#leaseGranted` is a sequential-lending
grant's). Both rows are interleaving rows with an `sunit` leg each, flagged `level0` and
`deterministic`; their primary stream is WS-L, WS-D8 writing the tests.

### Rows

| ID | Facility | Form (orders; checkpoints) | Tests | Waits for |
|---|---|---|---|---|
| F-34.3-191 | level0-hashes | interleaving, level0, deterministic (`hashSurvivesAcceptance`, `droppedHashIsGone`, `codeChangeDropsAtAcceptance`; `#level0Completed`, `#level0Accepted`, `#level0Dropped`, `#level0Rewound`) | `LevelZeroHashTest` (4) | WS-L1.1; WS-L1.2's holds for (b) and (d); WS-D8.2's gate |
| F-34.3-192 | level0-barriers | interleaving, level0, deterministic (`revocationDuringAttempt`, `grantAfterInFlightAttempt`; `#level0Resolving`, `#level0Completed`, `#level0Accepted`, `#level0Dropped`, `#level0Rewound`, `#leaseReturned`, `#scopeForkBeforeAcceptance`) | `LevelZeroRevocationTest` (3) | WS-L1.1; WS-L1.2's holds for (a) and (c); WS-D8.2's gate |

- **F-34.3-191**, "identity hash observed inside a speculative attempt, then validated at
  acceptance" (F.5): (a) a pure send allocates 64 identity keys and an `IdentitySet` and an
  `IdentityDictionary` keyed by them and answers them with the hashes it observed; accepted, every
  key is found in both, each key's `identityHash` is the hash observed inside, the structures hold
  exactly the keys (§2.2, §2.4); (b) the attempt held at `#level0Completed` while a watcher forces
  a full collection, then accepted, the hashes unchanged; (c) the computation reads an ordinary
  object's field after allocating, a guard: the attempt is dropped, the frame rewound and the send
  re-executed inline, whose note follows the rewind once — the keys answered are the
  re-execution's (§2.3); (d) a new method installed through `PackageManager apply:` while the
  attempt holds: at acceptance the epoch differs, the result is dropped and the inline
  re-execution answers the new code's result.
- **F-34.3-192**, "borrow revocation racing an in-flight speculative access" (F.5): (a) a borrower
  holding a read-only borrow waits on its in-flight attempt when a sibling's failure cancels it:
  the attempt is dropped (cause cancellation) and the frame rewound before the cancellation
  unwinds the borrower and before its lease returns; (b) a pure method taking the lent Array as
  its argument is never accepted and reads the datum inline under the grant; (c) an owner's
  in-flight attempt is accepted before its fork under an exclusive borrow is accepted, so no
  speculative work of the owner is live when the grant takes effect (§4.15.6).

**The rows that are not rows** (F.6, K.3), the gate's checks beside the matrix, each a class of the
package: `Level0OperandTest` (§25.2's operand kinds, one test each — a receiver, an argument, a
primitive operand, `==`, `identityHash`, a store, an outer-temporary store, a block capture, a
return, a non-local return, `thisContext`, `printOn:`, a conditional jump and, since slice WS-K90,
`== nil` and an inlined `ifNil:ifNotNil:`: the operation resolves first and sees the value where
it stands), `Level0BarrierTest` (one test per row of E.1's
fifteen: the live attempt resolved before the operation's effect, before `#childAccepted`,
`#atomicEntered`, `#sharedWriteBeforeAcceptance` or a note where the operation passes one; row 13
the cancellation's drop and rewind, row 14 an actor turn's end), `Level0ProgressTest` (a thrashing
workload completing with its method suppressed, observations that help rather than wait, one
worker), `Level0WorkloadTest` (the `differential` form: `Level0Workload`'s digest under the flag
equal to its digest inside `RuntimeDiagnostics withoutLevelZeroDo:`, the flagged run having
attempted) and `Level0DiagnosticsTest` (the `levelZero` record and its invariants, a held Level 0
attempt listed by `attempts`, `withoutLevelZeroDo:`). `Level0Workload` is a value class, `seed:`,
`run` and `digest`, whose runs WS-D8.2 filled with F.3's workloads ("The workloads", below).

### The Level 0 harness

`Level0Case` keeps the earlier packages' habits — one test method per scripted order, processes
named for their roles, class-side bodies so that no block sent to a boundary operation captures the
test case — and adds what speculation needs:

- **The flag and the predictor.** `requireLevelZero` skips a test unless `RuntimeDiagnostics
  levelZeroMode` is `#restricted`; `forgetPredictions` moves the code-modification epoch (a method
  installed into `Level0Fixture` and removed again), with which the predictor's per-method records
  are reset (H.2), so a send a test needs as an attempt is a candidate in every seed whatever an
  earlier test or seed taught the predictor; it then waits until every actor is idle
  (`waitForIdleActors`, WS-L1.2's), so that the `SystemChangeNotifier`'s turns the two changes start
  — which speculate under the flag too — have ended before the test goes on: WS-L1.2 and the
  stage-7 gate's 300 reference seeds (WS-D8.2) each found such a turn's attempt among a region's
  passes, ahead of the body's `#level0Issued`.
- **The counts.** `RuntimeDiagnostics levelZero` is read directly around the measured operation — a
  diagnostics primitive, a barrier that resolves the reader's live attempts first — and
  `delta:from:to:` tells a count's growth by its field's name (N.1's order, `Level0Case class >>
  fields`). The counts are the session's, so a test asserts that a count grew, or that one did not
  where nothing could have made it, never a total.
- **The issuing process.** Under the flag any process may issue attempts, the test process
  included, and the checkpoint trace records names, not processes: a script binds an attempt's
  checkpoints by the role of the process that issued it (`checkpoint:for:occurrence:`), the
  helper's `#level0Started` and `#level0Completed` too — the skeletons assume a shell arrives under
  its owner's name (C.2: its pid is the owner's) —, and a process names itself just before its
  candidate send, its operands computed first, so that its first resolution is the one the leg
  orders. `run:as:` runs a class-side body in a task named for the role; `begin:` and `end:`
  bracket its region with two notes named after the role — `begin:` makes both names before the
  region and answers the end note, so that no send of the harness, a concatenation, can issue an
  attempt inside it —, and `passesOf:` answers the passes between them, while the test process
  waits. `isProcessNamed:waitingOn: #level0` tells that a process waits on its attempt.
- **Orders as assertions.** Two checkpoints one process arrives at are ordered in the script where
  the leg asserts their order — `#level0Rewound` before a note in an `ensure:` block,
  `#level0Accepted` before `#scopeForkBeforeAcceptance`, `#level0Resolving` before
  `#actorTurnEnded` —: a wrong order holds the process for ever, a deadlock the runner reports.
  Across processes an order holds the later one, as a hold keeps an attempt in flight.
- **Results across boundaries.** A task's result is a value or a read-only Array (`asReadOnlyCopy`):
  the legs whose structures must stay identity objects issue their sends in the test process
  itself, a watcher task acting while the attempt is held.
- **Notes are barriers** (E.1 row 4): a body notes only where a resolution there blurs nothing.

The stances, each in full in the plan's `ambiguity` fields: F-34.3-191's "validated at acceptance"
is the code epoch, the one validation acceptance makes (C.5) — a hash needs none, being definitive
at allocation (ADR-001), which legs (a) and (b) show; F.5 (a)'s "accepted in at least one seed" is
asserted in every seed, the predictor forgotten first; F.5 (c)'s "nothing the dropped attempt
allocated is reachable" is what the continuation holds — the re-execution's keys, no attempt left
live —, the discarded chunks themselves being `level0_rows.rs`'s (K.3). F-34.3-192 is tested at the
boundaries the restricted form draws, borrowed storage out (B.2): F.5 (a)'s "the owner cancels the
scope" is a sibling's failure, which cancels the unfinished children (§10.5), a `TaskScope`
exposing no cancel; F.5 (b)'s "never a candidate" against C.1's admission of an argument of any
kind is asserted as what both give, no attempt accepted and the datum read inline; F.5 (c)'s
`#leaseGranted` is a sequential-lending grant's, so the leg binds `#scopeForkBeforeAcceptance`.

**Round 1** (WS-D8.1, 2026-10-29; base main 366a70a). Both rows `planned` and the package's 43
tests skeletons: under either executor, with and without `--level0`, the suite counts 1649 tests,
1562 passing and 87 skipped — main's 44, the fault-injection tests a release build skips, and the
package's 43 —, the fault-injection build 1606 passing and the 43 skipped. Against main's run only
`StagedConformanceTest`'s two flag legs differ: under `--level0` main's asserted `#disabled` and
failed, the rewritten legs pass.

**Round 2** (2026-10-30). WS-L1.1 un-skipped the 32 tests that named it alone, WS-L1.2 the 8 that
named it too. WS-D8.2 filled the workloads and added `Level0WorkloadTest`'s four family tests, and
once WS-L1.2's `withoutLevelZeroDo:` had merged removed the last seven lines — the table's third
row and the four new tests —: all 47 tests run under `--level0` on both executors, 47 passing each.
On main 4af8938 with WS-D8.2 the suite counts 1764 tests under either executor, 1673 passing and 91
skipped without the flag and 1720 passing and 44 skipped with it; the fault-injection build 1717
and 47, and with the flag 1764 passing.

### The workloads

`Level0Workload seed: N` (ADR-022 F.3) is a value; its `run` answers one Array per family of F.3,
headed by the family's name, and its `digest` their `printString`s, space-separated — the committed
projection's visible content of a run: values, the hash facts of the pairs a family compares and the
class names of the exceptions it handled, never a hash value or a bucket order, which two executions
draw differently (§21.4 preserves observed hashes within an execution). A run is a
`Level0WorkloadRun`, the driver: an ordinary object whose every method reads one of its fields, so
that none of its sends is ever a candidate (C.1) and each family issues its kernels —
`Level0Kernels`' and `Level0Fixture`'s pure methods, class-side and instance-side (both receiver
shapes) — before it observes any of their results, its seeded draws made first (a store into its
field is a barrier).
`run` and `digest` of the workload send two messages and loop nowhere, so neither is a candidate
itself (H.2's cost hint), and a test sending them runs them inline.

| Family | Kernels | Exercises |
|---|---|---|
| `numeric` | two to eight independent sends, the width drawn, of `sumTo:`, `harmonic:`, `digitSumOfFactorial:`, `gcdSumTo:`, `floatSeries:`, `collatzLongestBelow:`, about 10 to 1 000 µs | Integer and LargeInteger arithmetic, `gcd:`, Fraction reduction, Float loops; a class receiver and an ordinary one under `NO_RECEIVER_READ` |
| `sequences` | `pipeline:` and `map:over:` over an Interval and a read-only Array; the corpus's `collect:` and `inject:into:` | pure blocks over immutable sequences; a block argument admitted by its manifest (capturing nothing, or a plain binding) and one refused (capturing a `var` cell: the send runs inline, B.2) |
| `strings` | `numbersJoined:`, `shout:times:`, `symbolFor:suffix:`; the corpus's `reversed` and `asUppercase` | `,` and `printString` in loops; a new Symbol, interned only inline (`asSymbol` a guard) |
| `hashes` | `Level0Fixture hashedStructuresOf:` (F-34.3-191's identity keys with their `IdentitySet` and `IdentityDictionary`), `Level0Kernels valueFactsOf:` (Sets and Dictionaries of Strings) | every key found, each key's `identityHash` the hash observed inside, the equal pairs' hash facts |
| `signals` | `quotientsTo:by:`, `element:afterSumTo:of:`, `unknownAfterSumTo:`, each after a loop | `ZeroDivide`, `SubscriptOutOfBounds`, `MessageNotUnderstood` handled in the issuing frame: the attempt dropped with the cause exception, the send re-executed inline into the handler (§25.4) |
| `prefix` | `sumTo:thenDatumOf:` (an ordinary object's field) and `tallyAfterSumTo:` (the shared cell `Tally`, a `var` class variable), then a long prefix of the continuation that reads the field and a `SharedStorage` and computes, then a pure send | C.7: every drop rewinds the frame to its send, discarding the prefix's reads, which the replay makes again (§23.7.4) |
| `thrash` | twelve sends of `sumTo:thenDatumOf:`, each observed at once | attempts that never pay, which the predictor suppresses after a guard's drop (H.2, §27.5) |
| `corpus` | one of four pairs of the corpus's own pure methods by the draw (`factorial`, `gcd:`, `bitShift:` and `printString`, `hex`; `asUppercase`, `substrings`, `reversed`, `asArray`), `inject:into:`, `select:`, `isPowerOfTwo` | the corpus's own protocols, sampled by their selectors |

`Level0WorkloadTest` compares, in one process, a seed's digest — or one family's result — under the
flag with the same inside `RuntimeDiagnostics withoutLevelZeroDo:`, the oracle, and asserts that
the flagged run attempted: every seed 1 to 8 (`testEverySeedsDigestUnderTheFlagIsTheOraclesDigest`),
a seed of both receiver shapes, and the families that show what they are for — the thrash workload
suppressed after a guard's drop, the signalling kernels dropped with the cause exception, the
guarded kernels rewinding the long prefix, the corpus methods over their four pairs of sites.
`Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigest` is the same comparison on one worker
(the gate runs it under `--workers 1`). They run since WS-L1.2's `withoutLevelZeroDo:` merged;
across sessions, `tools/level0_diff.py workloads` compares the same digests.

**Broader Level 0's kinds** (ADR-028 K.3; slice WS-D9.2). `Level0Workload seed: N kinds: anArray`
runs the chain kinds the Array names, in its order, in place of F.3's families (`seed:` alone keeps
them, its digest unchanged): `#stores` — four independent pure sends, the segments between them
storing into an ordinary object's instance variable, a `var` cell through its block and an Array the
family made, owned stores in place under the undo log, each segment released —, `#shared` — three
sends, the segments between them reading a `SharedStorage` cell the family made and writing others,
one process, every release succeeding — and `#recovered` — `Level0Kernels sumTo:thenDatumOf:`,
whose attempt a guard drops, with its segment storing into an ordinary object and an Array and
buffering a shared write, so that the recovery replays the undo log and truncates the redo buffer
and the read set. Each family makes no block of its own, so that its frame stays unmaterialised and
its temporaries are the segments' rewind points (C.1). `Level0WorkloadTest` compares each kind's
digest with `withoutLevelZeroDo:`'s and asserts that segments opened, and
`Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigestOverTheChainsKinds` the three on one
worker; across sessions `level0_diff.py workloads --form broad --expression '(Level0Workload seed:
{seed} kinds: #(#stores #shared #recovered)) digest'`.

**The interfering workload** (K.3; corpus choice). `Level0InterferenceWorkload seed: N` is a value
whose `violations` runs chains and writers — each a `Task` named for its role — over three or four
cells, each a `SharedStorage` of its own, every written value a unique SmallInteger encoding the
writer, the program point and the iteration (never the cells' initial 0), and answers the
violations of four invariants every reference execution keeps whatever its interleaving: every
value read was written to that location, or is its initial 0, and no read finds the 0 again after a
written value; a process's successive reads of one location never go back in one writer's sequence
of writes to it (coherence); no value is written twice; and every location's final value is the
last value its writer wrote to it. Its outcomes differ legally from run to run (§21.5), so no digest
is compared: `Level0WorkloadTest >> testTheInterferingWorkloadKeepsItsInvariants` runs seeds 1 to 4
under either executor and over the runner's seeds — the stage-8 gate's broad soak over 1..N —, and
the trace check (K.2) checks the same run's log under the deterministic form.

### The differential check

`tools/level0_diff.py` (ADR-022 F.2–F.4, K.4; slice WS-D8.2) compares a program's or a test's
visible outcome under `--level0` with the oracle's, `--reference` without the flag; a difference is
a defect of Level 0 by definition (§21.4), never of the oracle:

```sh
python3 tools/level0_diff.py results --pair ORACLE[,ORACLE...] FLAGGED[,FLAGGED...] [--pair ...] \
    [--traces] [--trace-tests FILE] [--require-passing TEXT]...   # results files (the gate's step 4)
python3 tools/level0_diff.py tests [--filter TEXT]... [--seed N | --seeds A..B] [--traces] ...
                                   # runs the oracle, --reference --level0, --parallel --level0
python3 tools/level0_diff.py workloads [--seeds A..B] [--workers N]... [--expression TEMPLATE]
                                   # (Level0Workload seed: N) digest under manytalk run per seed
python3 tools/level0_diff.py trace [LOG...] [--manytalk BIN] [--image IMG] [--seeds A..B] \
    [--filter TEXT]... [--out DIR]   # broader Level 0's trace check (ADR-028 K.2)
```

Since slice WS-D9.2 `tests` and `workloads` take `--form restricted|broad`, repeatable — the flagged
runs under `--level0` or `--level0=broad`, each against the one oracle; `restricted` alone by
default, so the stage-7 gate compares what it compared — and `results` takes the broad runs'
files as pairs like any other (a test that runs only under `--level0=broad` skips in the oracle
with "needs manytalk --level0=broad …", which does not bind).

Since slice WS-J1c the same oracle judges the JIT (ADR-036 B.8: the reference executor stays the
interpreter and the oracle, so a difference under `--jit on` is the JIT's defect), as
`scripts/check.sh`'s JIT gates run it:

```sh
python3 tools/level0_diff.py results --complete-pair ORACLE FLAGGED [--pair ...] \
    [--selected-pair ORACLE FLAGGED --selection TEXT...] [--jit-stats FILE]... \
    [--jit-count FILE COUNT MIN]... [--jit-ratio FILE NUM DEN MIN]...
python3 tools/level0_diff.py workloads --form jit [--seeds A..B] [--expression TEMPLATE]
python3 tools/level0_diff.py rows [--iterations N] [--row NAME]...
```

- **`--complete-pair`** is `--pair` with every test of the oracle's files run in the flagged files
  (a whole suite against a whole suite, so that a run that stopped early agrees with nothing);
  **`--selected-pair`** with every test of the oracle's that the run's selection selects
  (`--selection`, each text a `manytalk test --filter`), the soak's. **`--jit-stats`** names the
  `MANYTALK_JIT_STATS` file of a flagged run with the JIT on, each of whose lines must count methods
  compiled and entries into compiled code (`compiled`, `entries`), so that a run that ran
  interpreted — a flag lost, a system without executable memory, a quantum that compiles and then
  steps the interpreter — is no vacuous agreement; **`--jit-count FILE COUNT MIN`** asks each line
  for at least MIN of a count the run's settings move — `flushes` for a code budget, `exit_stress`
  for the exit stress, `gc_stress` (the collections `MANYTALK_GC_STRESS` forced) for GC stress —, so
  that a setting dropped or refused is no agreement either, and **`--jit-ratio FILE NUM DEN MIN`**
  asks a setting's reach, NUM at least MIN times DEN (the exit stress's exits at least 0.9 of the
  entries; the independent reviews of slice WS-J1c).
- **`workloads --form jit`** runs the workload under `--workers 1 --jit on` and `--parallel --jit
  on` against the oracle: never under `--reference`, which runs no compiled code, and with no
  attempt asked of a flagged run, which runs no Level 0 (ADR-036 D.4 (b)); each flagged run must
  compile and enter compiled code instead. Its runs, the oracle's included, start without the JIT's
  and the collector's settings (`MANYTALK_JIT`, `MANYTALK_JIT_STRESS`, `MANYTALK_JIT_CODE_BUDGET`,
  `MANYTALK_GC_STRESS`, `MANYTALK_GC_FROZEN_CODE`), and a run whose binary reports a setting ignored
  (`manytalk: MANYTALK_… ignored`) disagrees.
- **`rows`** runs ADR-036 E.5's rows — `platform_costs`' `interp` rows, `Plain` `tx_costs`' loop
  verbatim (`tools/tests/test_level0_diff.py` compares them with the bench), and WS-J0A's `block`
  row — as untimed doits at 20 000 iterations by default (`garbage` a fortieth), each checking its
  result as the timed doit does and answering its final state: `Plain`, whose timed doit checks
  nothing (WS-J0C's review), checks its maximum, its `OrderedCollection` and every slot of its
  `Array` against their closed forms and answers all three. Each row runs under `--reference` and
  under five configurations — `--workers 1 --jit on`, `--parallel --jit on`, and on one worker the
  exit stress (`MANYTALK_JIT_STRESS=exit`), the smallest code budget
  (`MANYTALK_JIT_CODE_BUDGET=16K`) and GC stress without the frozen code region —, each with its own
  settings alone; every answer must be the oracle's, every flagged run must compile and enter
  compiled code, every exit-stress run must count stress exits, the `16K` runs together must flush
  (only the rows with sends do), and no run's binary may ignore a setting.

- **Outcomes.** Every test of a pair's flagged files has the status of the oracle files' worst
  outcome and, the seed prefix `[seed N]` dropped, its failure's or skip's message. Two oracle skips
  do not bind: a test that runs only under the flag ("needs manytalk --level0 …") and one that needs
  the build's feature ("needs feature fault-injection") may pass under the flag and must not fail. A
  flagged test the oracle never ran is reported.
- **Traces** (`--traces`). The scripted tests whose scripts fix every arrival keep their pass trace
  under the flag, the runtime-internal `#level0…` names left out (L1.1's departure 10). Since
  WS-D8.2 the runner writes a passing single-seed scripted test's trace (`checkpoints`, "Results
  schema"); the traces compared are between single-seed runs of one executor and one seed. The
  results file names no process and no role, so the tests are F.2's explicit list,
  `conformance/level0-trace-tests.toml`: the 65 scripted tests with one status and one trace over
  WS-D8.2's survey of 120 runs (the scripted tests alone at seeds 1..40, the whole suite at 1..20,
  each without the flag and with it). The other 122 reorder between seeds or the flag's settings —
  two processes' arrivals, a legal difference (§21.5) —, and a whole suite's earlier tests change
  the session the later ones run in, so a test is listed only when it held still in both kinds of
  run.
- **Required passes** (`--require-passing Level0WorkloadTest`): K.4's "every Level0WorkloadTest
  passing", their digests compared inside them — every one the file's form runs: a leg flagged
  `broad` skips under `--level0` with "needs manytalk --level0=broad …" and is not required there
  (slice WS-D9.2).
- **Workloads.** The digest under the flag — `--reference --level0` and, on `--workers 1` and the
  default count, `--parallel --level0`, and with `--form broad` the same under `--level0=broad` —
  is the oracle's for every seed; every flagged run accepted or dropped an attempt, and under
  `--level0=broad` opened a segment (never vacuous), and the oracle considered no candidate (F.6).
- **The trace check** (`trace`; ADR-028 K.2, slice WS-D9.2). The never-shipped build `cargo build
  --release --features level0-trace -p manytalk` (`mt_interp::level0_trace`) records, under the
  reference executor — one worker, so the recording order is the execution's —, every access of the
  cells of each `SharedStorage` created during the command, in projection order: the cells' `init`
  at the creation; an ordinary read or write at its execution, by every process; a chain's read
  before its first buffered write at its execution too (D.3 step 2), and every later read and every
  write of a segment at its release, in program order; nothing of a recovered segment. Each event
  is a line `PID SEQ KIND LOCATION VALUE AT` of the file `MANYTALK_LEVEL0_TRACE` names — the
  sequence a per-process counter taken at the access and carried to the release, so that a
  recovered segment's numbers are skipped; the location the storage's identity hash and the cell's
  index; the value a SmallInteger's, another immediate's bits or a referent's identity hash; `AT`
  `exec` or `release`. The check: every read returns the latest earlier `write` or `init` of its
  location (a read of a location without one is an error, not "initial"); every process's sequence
  numbers increase through the log (program order, §23.7.2); no value is written twice to a
  location (the trace workloads write unique values, so a repeated write shows); a `final` value is
  its location's last write; and some event was placed at a release (never vacuous). Without `LOG`
  the command runs the trace selection — `LevelZeroPrefixTest`, `Example20Level0SuffixRecovery`
  and the interfering workload's leg — under the binary (`target/l0t/release/manytalk` by default)
  with `--reference --level0=broad` over the seeds and checks its log; its last line is
  `level0_diff: trace check passed: …` or `… FAILED: …`. Under the parallel executor nothing is
  recorded and the log says so: there the interfering workload checks its own invariants. Seeded
  for the slice (never committed), a release without its validation — the whole-chain validation
  and the release's own both skipped — failed five scripted tests of the selection and the trace
  check, 317 events over seeds 1..5, most of them the interfering workload's, whose own invariants
  held: the log sees a stale read that no value-level invariant does. With the release's own
  validation alone skipped every check passed: the resolution re-executed after a held
  `#level0Published` validates the whole chain again (D.1 as built) and recovered the segment.

Exit 0 when nothing disagrees, 1 on a disagreement (each printed `level0_diff: DISAGREEMENT …`),
2 on invalid input. `tools/tests/test_level0_diff.py` runs it over the fixture
`tools/tests/fixtures/level0_diff` — an oracle's file and a flagged run's with seeded
disagreements it must catch (an outcome, a message, a flag-only test failing, a test the oracle
never ran, a reordered trace, a workload test skipped), and an agreeing soak — and over stand-in
binaries for `tests` and `workloads`, one answering a different digest under the flag for one seed.

### The stage-7 gate

ADR-022 K.4: the stage-6 gate inside with the flag off, the suite and the stage-6 soak's selection
with the flag on under both executors, the differential check, the exit tests of Level 0 and the
model check of its slot protocol, then the rows. **One command** (slice WS-D8.2), derived from
`scripts/stage6-gate.sh`:

```sh
scripts/stage7-gate.sh --seeds 1000                 # the gate (the default count)
scripts/stage7-gate.sh --seeds 100 --out DIR        # a rehearsal: below 1000 seeds nothing is recorded
scripts/stage7-gate.sh --skip-stage6 --stage6-out DIR/stage6 ...  # the release gate's step 1b
```

`[--seeds N] [--out DIR] [--dry-run] [--no-build]`
`[--skip-stage6] [--stage6-out DIR] [--test-threads N]`: the output directory defaults to
`build/stage7-gate`; `--dry-run` makes step 6 write no matrix, as it writes none below 1000 seeds or
after a failed step anyway; `--skip-stage6` runs no step 1 and reads the stage-6 gate's results
files from `--stage6-out` (default `DIR/stage6`). Each step runs in a process group of its own under
a wall-clock limit, its log, wall time and peak resident size in the summary; the exit status is 1
when any step failed. The steps (the results files in `$OUT`, the stage-6 gate's in `$OUT/stage6`):
`--test-threads N` runs the Rust rows and the exit tests on N test threads, by default bounded by
the machine's memory (`tools/machine.py test-threads`; ADR-024 G.3, slice WS-N1.2), and the gate
passes it to the stage-6 gate inside; the model check keeps cargo's own.

```sh
# 0. The release binaries (plain, and fault-injection in target/fi) and a fresh image
# 1. The flag off: every row of stages 1 to 6 under both executors (a dry run below 1000 seeds)
scripts/stage6-gate.sh --seeds $N --out $OUT/stage6 --no-build
# 2. The flag on, reference (the deterministic form): the suite and the fault-injection selection
#    at seed 1, the package over seeds 1..300, the package under GC stress
manytalk test --level0 --coverage -o $OUT/results-level0.json
manytalk-fi test --level0 --filter Conformance-Exhaustion --filter Example29 --coverage ...
manytalk test --level0 --seeds 1..300 --filter Conformance-LevelZero --coverage ...
MANYTALK_GC_STRESS=97 manytalk test --level0 --seeds 1..10 --filter Conformance-LevelZero ...
# 3. The flag on, parallel: the stage-6 soak's selection verbatim (Conformance- selects
#    Conformance-LevelZero) at the stage-6 soak's budget, the fault-injection soak, the package on
#    one worker (every attempt helped, F.6) and under GC stress
manytalk test --parallel --level0 --seeds 1..$N --test-budget 100 <stage 6's soak filters> ...
manytalk-fi test --parallel --level0 --seeds 1..$N <stage 6's fault-injection soak filters> ...
manytalk test --workers 1 --level0 --seeds 1..min(N,100) --filter Conformance-LevelZero ...
MANYTALK_GC_STRESS=97 manytalk test --parallel --level0 --seeds 1..10 --filter Conformance-LevelZero ...
# 4. The differential check: every flagged file against the stage-6 gate's reference runs (the
#    plain build's, and the fault-injection build's for the fault-injection runs), the workload
#    tests passing, the listed traces at seed 1; then the workloads' digests
python3 tools/level0_diff.py results --traces --require-passing Level0WorkloadTest \
    --pair $OUT/stage6/results.json $OUT/results-level0.json --pair ...
python3 tools/level0_diff.py workloads --seeds 1..min(N,100)
# 5. The exit tests under GC stress, and the model check of H10's slot protocol at its full bound
MANYTALK_GC_STRESS=61 cargo test --release -p mt-conformance --test level0_rows --test level0_model \
    --test tx_grants
cargo test --release -p mt-conformance --test level0_model -- --include-ignored
# 6. The plans 7 to 2, the matrix, then the rows over steps 1 to 3's files: the stage-6 count as a
#    dry run, then stage 7, which records the rows only over 1000 seeds and when every step passed
python3 tools/stage_plan.py --stage 7 --check       # and 6, 5, 4, 3, 2
python3 tools/conformance_sync.py --check
python3 tools/spec_matrix.py --check
python3 tools/conformance_results.py <steps 1 to 3's files> --stage 7 --require-mode reference,parallel \
    --require-soak $N
```

The soak's `--test-budget 100` is the stage-6 soak's (WS-D8.1's departure 12: `PackageManagerTest`'s
two walks over every linked class). `tools/tests/test_stage7_gate.py` keeps the flagged soak's and
the fault-injection selections equal to the stage-6 gate's, checks that every flagged run carries
`--level0` and writes a file the differential check pairs with the oracle and the ingestion reads,
the steps' order, commands and limits, and that every filter selects a test of the corpus. Should
ADR-022 G.5's rule remove the flag, the gate goes with it, and the release gate's step 1b (A.4).

**Slice D8.2's rehearsal** (2026-10-30; `--seeds 100`, 22 min 46 s on a machine other slices kept
busy). Every step ran; the stage-6 gate inside passed every step of its own (stage gate 6, all 286
rows). The gate failed on four steps: two found defects in tests — `forgetPredictions`'s
`SystemChangeNotifier` turns speculating inside a region (the harness now waits for every actor to
be idle, as WS-L1.2 had it wait too), and `TaskSchedulingTest`'s helper reading the processes'
snapshot twice (one snapshot per look now) —, and two said that WS-L1.2 had not merged: the
workload tests skip, so the required passes fail, and the rows' scripted legs skip, so the rows stay
`planned`. The 65 traces compared were all equal, and the workloads' 400 runs answered the oracle's
digests. After WS-L1.2's merge (main 4af8938) the rehearsal passed every step in 25 min 23 s:
stage gate 7 with all 288 rows passing as a dry run, both stage-7 rows `passing` there, 3193
outcomes and 65 traces the oracle's (ADR-022's notes of slice D8.2).

## Stage 8 plan

Milestone M9 (ADR-028) builds broader Level 0, specification stage 8, as a
flagged experiment beside restricted Level 0: its eight rows run only under `--level0=broad`, under
both executors, and turn `passing` in the stage-8 gate (ADR-028 N.4, WS-D9.3's), every row of
stages 1 to 6 staying green with the flag off and the stage-7 rows behind `--level0` (A.5).
`conformance/stage8-plan.toml` is the machine-readable plan — one `[[row]]` per row with its
assertion sketch, the slices it waits for, its orders and the checkpoints its scripts bind or its
injection table, the flags `level0`, `broad` and `deterministic` and the stance on four rows — and
`python3 tools/stage_plan.py --stage 8 --check` keeps it in step with the matrix. Slice M9.0
committed the plan empty with its vocabulary; WS-D9.1 (M9's round 1, merged before WS-L2.1)
planned the eight rows and wrote their tests and the stage-8 gate's checks beside the matrix (K.5,
N.3), every one a skeleton.

The Foundation revision of 2026-12-24 adds a ninth row, `F-34.3-432`: a transaction that nothing else
disturbs publishes although speculative execution accesses its storage (§16.8). It is `missing`; its
test comes with the bound on retries. `F-34.3-142` is `planned` again, since §27.6.10 has two more
rows. The text below is that of the eight rows.

**Skeletons first** (ADR-028 N.2; ADR-022 K.2's practice). Nothing of the chain exists before
WS-L2.1, so every test is written as the specification and ADR-028 demand, with the assertions it
will make, and its first statement skips, on one line, naming the slices it waits for in merge
order; the slice that merges the last of them removes the line — WS-L2.1 those of `F-34.3-127` to
`-130` and `R-23.7.5-01`, WS-L2.4 those of `X-27.6.10-06` and `F-34.3-142`, WS-D9.2 those of
`E-33.6-20` and of the not-rows —, adjusting what the mechanism as built asks of a script.
`manytalk test` reports each such test `skipped` with that reason under both executors, with and
without the flag; `conformance_sync.py --sync` linked the rows' tests, so all eight rows are
`planned`. Once its first line is gone a test skips in every session but `--level0=broad`
(`Level0Case >> requireBroadLevelZero`, the row's flag `broad`; restricted Level 0's
`requireLevelZero` admits both forms since slice M9.0, so a stage-8 test checks for its own), as a
test the plan flags `broad` may in the oracle's run. No such line is left since WS-L2.3.

WS-L2.1 removed the nine lines `needs WS-L2.1` of `LevelZeroPrefixTest` — F-34.3-127 (1),
F-34.3-128 (2), F-34.3-129 (1), F-34.3-130 (4), R-23.7.5-01 (1) —, and WS-D9.2 the twenty-six
`needs WS-L2.1, WS-D9.2` of `Example20Level0SuffixRecovery` (2) and of the not-rows:
`Level0SegmentTest` (17), `Level0ProgressTest`'s handshake and one worker (2),
`Level0WorkloadTest`'s chain kinds and interfering workload (4), `Level0DiagnosticsTest`'s chain
counts (1); WS-L2.4 the two `needs WS-L2.1, WS-L2.4` of `ConformanceLevel0ExhaustionTest`,
X-27.6.10-06's legs, which F-34.3-142 lists with the seven other rows' tests; and WS-L2.3 the last
two, `needs WS-L2.3` of `Level0DiagnosticsTest`'s `resetLevelZeroPredictor` (J.4 item 3, R.1) and
`needs WS-L2.1, WS-L2.3, WS-D9.2` of `Level0ProgressTest`'s busy writer (J.4 item 2).

The Rust legs began as ignored tests naming WS-L2.1, each recording what it asserts; WS-L2.1 wrote
their bodies and removed the `ignore`s: `crates/mt-conformance/tests/level0_rows.rs`' five chain
legs and `level0_chain_model.rs`, the model of N.3, whose full bound alone stays ignored, the
stage-8 gate's step 5 running it with `--include-ignored`. `tools/tests/test_stage_plan.py` pins the
skip lines' counts, which each slice that removed lines updated: none is left since WS-L2.3.

### Vocabulary

`STAGES[8]` of `tools/stage_plan.py` (ADR-028 N.1, slice M9.0): facilities `level0-segments`
(§23.1–23.2), `level0-tracking` (§23.3–23.5), `level0-recovery` (§23.6), `level0-prefix`
(§23.7.1–23.7.5), `level0-coordination` (§23.7.6), `level0-resources` (§23.7.7, §27.6.10),
`level0-views` (§24), `level0-fallback` (§26) and `level0-statement` (§21.1); forms `sunit`,
`interleaving`, `rust-harness`, `fault-injection` (with its `injection = { point, class }` table),
`differential` and `trace` (a test whose verdict is the trace check's, K.2); packages
`Conformance-LevelZero`, `Conformance-Exhaustion`, `Examples-ProgrammingModel`,
`Conformance-Statement` and `mt-conformance`; streams `WS-L`, `WS-D9` and `WS-P6`; the flags
`level0`, `broad` (the row runs only under `--level0=broad`) and `deterministic` (an interleaving
leg of the deterministic form, `--reference --level0=broad`, honoured by the parallel executor too:
both executors honour an installed script, K.4); and stage 7's fifteen runtime-internal
checkpoints with R.2's three of the chain — `#level0Validated` (the owner, after the whole-chain
validation, before the first slot's resolution), `#level0Published` (the owner, after a segment's
release, before the next slot's resolution; where F.2 injects) and `#level0Recovered` (the owner,
after a recovery's discard and restoration, before the re-execution). Six rows are interleaving
rows and two fault-injection rows; all eight are flagged `level0` and `broad`, the six interleaving
ones `deterministic`; their primary stream is WS-L, WS-D9 writing the tests.

### Rows

| ID | Facility | Form (orders; checkpoints) | Tests | Waits for |
|---|---|---|---|---|
| F-34.3-127 | level0-prefix | interleaving (`interferenceAfterValidation`; `#level0Validated`, `#level0Published`, `#level0Recovered`) | `LevelZeroPrefixTest` (1) | WS-L2.1; WS-D9.3's gate |
| F-34.3-128 | level0-prefix | interleaving (`interferenceAfterRelease`, `dropAfterRelease`; `#level0Published`, `#level0Recovered`, `#level0Rewound`) | `LevelZeroPrefixTest` (2) | WS-L2.1; WS-D9.3's gate |
| F-34.3-129 | level0-prefix | interleaving (`writeAfterEstablishedRead`; `#level0Published`, `#level0Recovered`) | `LevelZeroPrefixTest` (1) | WS-L2.1; WS-D9.3's gate |
| F-34.3-130 | level0-coordination | interleaving (`cancellationDuringResolution`; `#level0Issued`, `#level0Published`, `#level0Recovered`) | `LevelZeroPrefixTest` (4) | WS-L2.1; WS-D9.3's gate |
| F-34.3-142 | level0-resources | fault-injection (`afterLevel0EffectPublished`, `admission`) | the eight rows' tests of §27.6.10 (19) and row 5's Rust companion | WS-L2.1, WS-L2.4; WS-D9.3's gate |
| X-27.6.10-06 | level0-resources | fault-injection (`afterLevel0EffectPublished`, `admission`) | `ConformanceLevel0ExhaustionTest` (2) | WS-L2.1, WS-L2.4; WS-D9.3's gate |
| E-33.6-20 | level0-recovery | interleaving (`depositAfterPublishedBalance`; `#level0Published`, `#level0Recovered`) | `Example20Level0SuffixRecovery` (2) | WS-L2.1, WS-D9.2 |
| R-23.7.5-01 | level0-prefix | interleaving (`normativeTransition`; `#level0Validated`, `#level0Accepted`, `#level0Published`, `#level0Recovered`) | `LevelZeroPrefixTest` (1) | WS-L2.1; WS-D9.3's gate, the trace check (K.2) |

The program of the prefix rows is §23.7.5's as ADR-028 D.7 runs it — a pure send (slot 1), a read
of `input`, a write of `x`, a second pure send (slot 2), a read of `anotherInput`, a write of `y :=
r * 100 + s` —, every location a `SharedStorage` of its own so that no two share an orec, and
another process writing while the owner is held at `#level0Validated` or `#level0Published`:

- **F-34.3-127**, "whole-candidate validation followed by interference before suffix publication":
  the chain validated whole, then `anotherInput := 20`; segment 1 released, segment 2's release
  failing at its own validation and the segment recovered, never released with its stale read —
  `y` 420, never 410 (D.2).
- **F-34.3-128**, "recovery preserving an already published ordinary prefix": `x` written as an
  increment, so that a repetition would show; after segment 1's release (a) an interference and (b)
  a guard's drop of slot 2's callee each recover segment 2, `x` 4 — written once, a watcher reading
  it after `#level0Published` and again after `#level0Recovered` —, the suffix re-executed (D.4,
  D.5).
- **F-34.3-129**, "an already established read remaining valid despite a later write": after segment
  1's release another process writes `input := 99` and `anotherInput := 20`; segment 2 is recovered
  and the re-executed suffix combines the established 4, `y` 420, not 9920 (D.6).
- **F-34.3-130**, "segment-wide coordination preserving ordinary exception semantics", E.2's legs:
  a released write standing after a `ZeroDivide`, its handler and an `ensure:` block reading it; a
  cancellation during the resolution delivered after the release, recovering only the unreleased
  segment; the same writes inside `Transaction atomic:` rolled back by the exception; and,
  unordered over seeds, an ordinary writer of a released location completing with no
  `OwnershipError`.
- **F-34.3-142**, "every exhaustion scenario in §27.6.10": the eight rows' tests, each carrying
  `<conforms: 'F-34.3-142'>` beside its own row's pragma, with row 5's Rust companion
  `lease_rows::nested_return_allocates_nothing` (F.3).
- **X-27.6.10-06**, "after an ordinary Level 0 effect is published": the governor armed at
  `afterLevel0EffectPublished` — (a) the admission class: the chain's next bookkeeping request
  failing after segment 1's release, the unreleased segment recovered and the suffix re-executed
  inline, both writes made once and the reference result answered; (b) the application class: the
  resumed continuation's next allocation failing, `ResourceExhausted` signalled after the published
  prefix (F.2).
- **E-33.6-20**, §33.6 item 20: a bookkeeper's closing run in standard Smalltalk — the balance
  published, an interfering deposit, the statement recomputed after the recovery — and the same
  answer without Level 0 (`docs/understand/programming-model/20-level0-suffix-recovery.md`).
- **R-23.7.5-01**, the normative transition example: D.7's six steps on the checkpoint trace in
  order — validated, accepted and released, B's write, the second acceptance, the recovery, the
  re-executed suffix — and its values, `x` 4 and `y` 420, under both executors.

### Rows ambiguous or only partly testable as written

ADR-028 N.2's four stances, each in its row's `ambiguity` field; none blocks a row:

- **R-23.7.5-01** realised with a segment boundary at a candidate send between the first write and
  the second read: ManyTalk's segments end at its candidate sends, and the row tests the transition
  sequence and its outcome, not where an implementation draws its boundaries (§21.2's last line;
  D.7; the administrator's decision D74 item 8). D.9's per-write checkpoints are the remedy should
  the example be read as one segment.
- **F-34.3-142** a row over rows, recorded `passing` by the stage-8 gate once all eight rows pass —
  rows 1 to 5, 7 and 8 without the flag, row 6 behind `--level0=broad` (F.3).
- **X-27.6.10-06**'s "resource failure" read as the frontier's bookkeeping after a release — a
  release allocates nothing —, both allocation classes tested so that application failure is told
  from admission bookkeeping (F.2; the review's finding 12).
- **F-34.3-130** read as coordination used at every release (E.1; D74 item 7); its progress leg's
  order — a writer waiting for the release and then proceeding — is `level0_chain_model`'s
  property, since no checkpoint lies inside the one-step release (the review's finding 14).

### The rows that are not rows

K.5 and N.3, the stage-8 gate's checks beside the matrix, each a test class of
`Conformance-LevelZero` or a Rust test: `Level0SegmentTest` (the tracking — an instance variable, an
outer temporary, a `var` cell, an Array's slot and a byte object's unit undone by a recovery; a
shared read and write recorded and released; a store into the segment's own allocation taking no
entry —, G.1's safety list — no irrevocable effect, exception, context, torn view or authority
bypass from a segment —, I.1's barriers under `broad` — a store into a materialised frame's
temporary, a block's creation, `SharedRegion allocateDuring:`, `basicResize` — and B.4's bound, a
full chain log making the access a barrier); `Level0ProgressTest`'s new legs (a busy writer
invalidating every segment, B.7's handshake resolved by the chain's step bound, one worker over the
chain kinds); `Level0WorkloadTest` over K.3's kinds — stores, shared, recovered — and the
interfering workload's invariants (`Level0InterferenceWorkload`, WS-D9.2's);
`Level0DiagnosticsTest`'s chain counts and `resetLevelZeroPredictor`; and in the Rust harness
`level0_rows.rs`' chain legs and the model `level0_chain_model.rs`. Beside them the whole suite
under `--level0=broad` on both executors over seeds, every outcome the oracle's, `restricted`
unchanged but for WS-L2.3's predictor, and the flag off unchanged (K.5). `scripts/check.sh` runs
`Conformance-LevelZero` under `--level0=broad` on both executors since slice WS-D9.1 (N.5), beside
`--level0`'s run, and since slice WS-D9.2 lints the `level0-trace` build.

WS-D9.2 filled them against the chain as built (ADR-028's notes of slice WS-D9.2): every leg binds
its checkpoints to its issuing process's role and reads its order from the role's region
(`passesOf:`), never a Level 0 name's global occurrences or `Checkpoint await:` of one — under
`--level0=broad` every process's resolutions arrive at the chain's checkpoints (WS-L2.1's finding
2) —, starts another process by a note the script orders after the owner's checkpoint, and asserts
the session's counts as growth only. A handler's protected block keeps the callee's result in its
own temporary: a deferred result stored into a heap `Context` is a barrier that resolves the chain
at once (WS-L2.1's finding 9). The torn-view leg asserts what every reference execution keeps — a
reading of the second cell never older than the first's —, since outside a transaction two reads
are two ordinary events between which a commit may fall; where a released segment's reads stand is
the trace check's.

### The stage-8 gate

ADR-028 N.4: the stage-7 gate inside — the flag off and restricted Level 0, the stage-6 gate inside
that —, the suite and the stage-6 soak's selection under `--level0=broad` on both executors, the
differential and trace checks, the exit tests of Level 0 and the model check of the chain's
protocol, then the rows. **One command** (slice WS-D9.3), derived from `scripts/stage7-gate.sh`:

```sh
scripts/stage8-gate.sh --seeds 1000                 # the gate (the default count)
scripts/stage8-gate.sh --seeds 100 --out DIR        # a rehearsal: below 1000 seeds nothing is recorded
scripts/stage8-gate.sh --skip-stage7 --stage7-out DIR/stage7 --stage6-out DIR/stage6 ...
                                                    # the release gate's step 1c
```

`[--seeds N] [--out DIR] [--dry-run] [--no-build] [--test-threads N]`
`[--skip-stage7] [--stage7-out DIR] [--stage6-out DIR]`: the output directory defaults to
`build/stage8-gate`; `--dry-run` makes step 6 write no matrix, as it writes none below 1000 seeds or
after a failed step anyway; `--skip-stage7` runs no step 1 and reads the stage-7 gate's results
files from `--stage7-out` (default `DIR/stage7`) and the stage-6 gate's, the oracle's, from
`--stage6-out` (default the stage-7 gate's own, `DIR/stage7/stage6`; the release gate passes its
`DIR/stage6`). Each step runs in a process group of its own under a wall-clock limit, on Windows as
a Job Object (`tools/proctree.py`), its log, wall time and peak resident size in the summary; the
exit status is 1 when any step failed. `--test-threads N` runs the Rust rows and the exit tests on N
test threads, by default bounded by the machine's memory (`tools/machine.py test-threads`), passed
to the stage-7 gate inside, which passes it to the stage-6 gate; the model checks keep cargo's own.
The steps (the results files in `$OUT`):

```sh
# 0. The release binaries — plain, fault-injection in target/fi, the recorder level0-trace in
#    target/l0t (K.2) — and a fresh image
# 1. The flag off and restricted: every row of stages 1 to 7 (a dry run below 1000 seeds)
scripts/stage7-gate.sh --seeds $N --out $OUT/stage7 --stage6-out $OUT/stage7/stage6 --no-build
# 2. Broad, reference (the deterministic form): the suite and the fault-injection selection at
#    seed 1, the package and E-33.6-20's example over seeds 1..300, the same under GC stress
manytalk test --level0=broad --coverage -o $OUT/results-broad.json
manytalk-fi test --level0=broad --filter Conformance-Exhaustion --filter Example29 --coverage ...
manytalk test --level0=broad --seeds 1..300 --filter Conformance-LevelZero \
    --filter Example20Level0SuffixRecovery --coverage ...
MANYTALK_GC_STRESS=97 manytalk test --level0=broad --seeds 1..10 <the same two filters> ...
# 3. Broad, parallel: the stage-6 soak's selection verbatim (Conformance- selects
#    Conformance-LevelZero, the interfering workload's invariants among it) at the stage-6 soak's
#    budget, the fault-injection soak (ConformanceLevel0ExhaustionTest among it), the package and
#    the example on one worker and under GC stress
manytalk test --parallel --level0=broad --seeds 1..$N --test-budget 100 <stage 6's soak filters> ...
manytalk-fi test --parallel --level0=broad --seeds 1..$N <stage 6's fault-injection soak filters> ...
manytalk test --workers 1 --level0=broad --seeds 1..min(N,100) <the two filters> ...
MANYTALK_GC_STRESS=97 manytalk test --parallel --level0=broad --seeds 1..10 <the two filters> ...
# 4. The differential and trace checks: every broad file against the stage-6 gate's reference runs,
#    the workload tests passing, the listed traces at seed 1; the workloads' digests under broad,
#    the stage-7 kinds and the chain's; the recorder's logs over the deterministic form's seeds
python3 tools/level0_diff.py results --traces --require-passing Level0WorkloadTest \
    --pair $OUT/stage7/stage6/results.json $OUT/results-broad.json --pair ...
python3 tools/level0_diff.py workloads --seeds 1..min(N,100) --form broad
python3 tools/level0_diff.py workloads --seeds 1..min(N,100) --form broad \
    --expression '(Level0Workload seed: {seed} kinds: #(#stores #shared #recovered)) digest'
python3 tools/level0_diff.py trace --manytalk target/l0t/release/manytalk --seeds 1..300 ...
# 5. The exit tests under GC stress, and the model check of the chain's protocol at its full bound
MANYTALK_GC_STRESS=61 cargo test --release -p mt-conformance --test level0_rows --test level0_model \
    --test level0_chain_model --test tx_grants
cargo test --release -p mt-conformance --test level0_chain_model -- --include-ignored
# 6. The plans 8 to 2, the matrix, then the rows over steps 1 to 3's files: the stage-7 count as a
#    dry run, then stage 8, which records the rows only over 1000 seeds and when every step passed
python3 tools/stage_plan.py --stage 8 --check       # and 7, 6, 5, 4, 3, 2
python3 tools/conformance_sync.py --check
python3 tools/spec_matrix.py --check
python3 tools/conformance_results.py <steps 1 to 3's files> --stage 8 --require-mode reference,parallel \
    --require-soak $N
```

The trace check's command (`tools/level0_diff.py trace`, slice WS-D9.2's) runs `manytalk test
--reference --level0=broad` over the prefix rows, the example and the interfering workload with the
recorder's log named by `MANYTALK_LEVEL0_TRACE`, then checks every log (K.2).
`tools/tests/test_stage8_gate.py` keeps the broad soak's and the fault-injection selections equal to
the stage-6 gate's, checks that they select every row test of stages 1 to 8 (the fault-injection
rows' in the fault-injection runs), that the package filter selects `Conformance-LevelZero` and the
example alone, that every broad run carries `--level0=broad` and writes a file the differential
check pairs with the oracle and the ingestion reads, that the stage-7 files read are the ones the
stage-7 gate writes, the steps' order, commands and limits, and that every filter selects a test of
the corpus. Should ADR-028 L.5's rule remove `broad`, the gate goes with it, and the release gate's
step 1c (A.5; slice WS-L2.6).

**Slice D9.3's rehearsal** (2026-11-08; `--seeds 100`, 15 workers, on a merge of WS-L2.4's and
WS-D9.2's tests; 39 min). Every step passed: the stage-6 gate inside in 869 s, the stage-7 gate's
own steps in 581 s, the stage-8 gate's own in 836 s — the soak's 1033 tests, 984 passing and 49
skipped, in 310 s —, 3 493 outcomes and 65 traces the oracle's, 800 workload runs, the recorder's
386 614 events checked, and stage gate 8 with all 300 rows of stages 1 to 8 passing as a dry run
(ADR-028's notes of slice WS-D9.3, with the estimates for 1000 seeds and the administrator's Windows
machine).

## The staged-conformance statement of ManyTalk 0.11

ADR-021 A.2 as ADR-022 A.3 and ADR-028 A.4 change it (§21.1, §21.4, §21.6, §34.1, §34.2; slices
WS-D7.1, WS-D8.1, WS-D8.2, WS-H2.2, WS-D9.1, WS-H5.2, WS-H6.1, WS-RCH, WS-FCH, WS-MCH,
WS-J5a and WS-R090; the Foundation revision of 2026-12-24). ManyTalk 0.11 is a staged implementation of
the reference language. It does not claim full baseline conformance. Of what the revision of 2026-12-24
requires and a test of §34.3 asks for, nothing is known to be missing: "The known deviations (stage 10)"
below is empty. But two refusals are stricter than the text and meant to stay ("Stricter than §28.3's table"),
and nobody has held against the code each sentence of the specification that no row tests. Every
execution without `--level0` is a reference execution, as 0.1's to 0.8's were, with the JIT as
without it (ADR-036 B). With `--level0` (`--level0=restricted`) it runs
**restricted Level 0** (stage 7): speculative pure prefetch with deferred references, off by
default, under which the committed projection of an execution refines the reference language
(§21.4), checked by the differential oracle over seeds (ADR-022 F) and by the stage-7 rows. With
`--level0=broad` it runs **broader Level 0** (stage 8; ADR-028, milestone M9's): segments over the
continuation with private-storage tracking, coordinated release and recovery that preserve the
irrevocable prefix, and fallback by inline execution — off by default, under which the committed
projection of an execution refines the reference language (§21.4), checked by the differential
oracle, the trace check over seeds (ADR-028 K) and the stage-7 and stage-8 rows.

The **reference language** is ManyTalk with Level 0 disabled (§21.1), which retains explicit
concurrency, transactions, ownership, cancellation, logical reflection and external-effect
semantics. For an execution without the flag §21.4's refinement obligation is met by construction:
the committed projection of the execution is the execution. The speculation such an execution does
perform — members of a closed-child family running ahead of their turn as candidates within the
speculation window (ADR-020 J) — is §16.7's and §20's, inside transactions, and is not Level 0
(§21–26). Diagnostics (`RuntimeDiagnostics`, the `diag.*` operations) are implementation
observations outside the lifecycle APIs (§21.6, §31), and an application that depends on them is
outside the whole-execution guarantee, which 0.9 states; `RuntimeDiagnostics levelZero`,
`levelZeroMode` and `withoutLevelZeroDo:` are diagnostics like the others: an application that
reads them, or turns candidacy off with the third, is outside the whole-execution refinement
guarantee (§21.6). So are the chain's counts in the same record and `resetLevelZeroPredictor`
(ADR-028 R.1, R.3; built with its façade by WS-L2.3), which forgets the predictor's lessons and
changes no reference semantics, candidacy being no part of the reference language.

**Restricted Level 0 behind the flag** (ADR-022 A to F; slices WS-L1.1 to WS-L1.4). The flag is the
one entry point — no class, no application primitive —, for `run`, `test`, `serve` and `verify
--fixpoint` under either executor; under `--reference` it is the deterministic form, a test form
and never the oracle ("Reference mode"). A send of a method whose static candidacy summary admits
it, its operands resolved and admissible, outside every transaction, may run ahead as a speculative
attempt on a helper worker, guarded so that it reads only immutable data and its own allocations,
publishes nothing and performs no effect; its result is a deferred reference on the issuing
frame's stack, accepted at the first observation or barrier after the code epoch's check, or
dropped, the frame rewound and the send executed inline at its own position. The oracle is the
reference executor without the flag: the stage-7 gate compares with it every test's outcome and
failure message under the flag, the pass traces of 65 scripted tests and the digests of seeded
workloads of pure sends ("The differential check", "The stage-7 gate"), and the two stage-7 rows
pass behind the flag under both executors in its rehearsals over 100 seeds (slice WS-D8.2) — the
gate over 1000 seeds, the release gate's step 1b, records them `passing`.

**Broader Level 0 behind `--level0=broad`** (ADR-028 A to K; slices WS-L2.1 to WS-L2.4). The same
flag's second value, accepted by the same four commands and refused by `build`; bare `--level0`
stays restricted (A.2; the administrator's decision D74 item 1). Restricted Level 0 with **mutable
continuations**: while a process has live speculative attempts its continuation runs on as a chain
of segments, one per attempt (B), its owned stores made in place under an undo log, its shared
reads recorded under a coherent read version and its shared writes buffered (C); at the
resolution the chain is validated whole — which publishes nothing (§23.7.1) — and released segment
by segment in issue order, each under segment-wide coordination (D.3, E), and a segment that can no
longer be justified is recovered to its issue's rewind point and re-executed inline, never
published, while every segment released before it stays published (the irrevocable prefix,
§23.7.3, D.5). The speculative callee is restricted Level 0's, unchanged. Its rows are the eight of
stage 8, `planned` since slice WS-D9.1 linked their tests ("Stage 8 plan") and `passing` since
the stage-8 gate over 1000 seeds ingested their runs under `--level0=broad`, both executors (the
release gate's step 1c, ADR-028 N.4); the oracle stays the reference executor without the flag
(§34.2), `--reference --level0=broad` its deterministic form, and the committed projection is also
checked on a trace recorder's log (K.2).

The statement lists every facility 0.11 leaves out, how it is **rejected before effect**, and the
test that proves the rejection: `corpus/Conformance-Statement`, the class `StagedConformanceTest`,
every test under both executors, without the flag, with `--level0` (slice WS-D8.1) and with
`--level0=broad` (slice WS-D9.1), and in the stage-6 gate's soak (`Conformance-` selects the
package), beside the cargo tests of `crates/manytalk/tests/statement.rs` and `cli.rs` for the
command line's refusals. The rows it carries are `R-21.1-01` to `R-21.1-11`, hand-selected
normative statements of §21.1 ("Level 0 disabled", since slice WS-D8.1 "Level 0 off by default,
behind `--level0`", since slice WS-D9.1 naming both its forms, the same meaning) and
of the sections named, which `tools/spec_matrix.py` seeds as `R-` rows at **stage 1** — the
reference language is §34.2's reference core, Level 0 disabled from the first stage on, so every
`--stage N` gate from 1 on, the stage-6 gate among them, requires them; the rows name their cargo
tests in their notes.

| Left out of 0.11 | Specification | Rejected before effect | Test | Expected in |
|---|---|---|---|---|
| Level 0 without the flag: restricted Level 0 (stage 7, deferred references) and broader Level 0 (stage 8 — segments, conditional views, the irrevocable prefix, fallback) | §21–26, §16.7.14 | off by default; one entry point, the session flag, in two forms; no class, no application primitive (ADR-022 A.3, slice WS-D8.1; ADR-028 A.2, A.4, slice WS-D9.1). The flag is `--level0` (`--level0=restricted`; A.1), accepted by `run`, `test`, `serve` and `verify`, under which the session runs restricted Level 0 (slices WS-L1.1 to WS-L1.4), and `--level0=broad`, accepted by the same commands, under which it runs broader Level 0 (ADR-028; slice M9.0 the value, slice WS-L2.1 the chain), while any other value of it (`--level0=wide`, `--level0=Broad`, `--level0=`), `--level-0` and `build --level0` in either form are usage errors (exit status 2); none of Level 0's classes is a global, a deferred reference never being an object and a segment an execution strategy; its only primitives are diagnostics, `RuntimeDiagnostics levelZeroMode`, `levelZero` and `withoutLevelZeroDo:` (slice WS-L1.2), the session's mode and counts — since slice M9.0 with the chain's fourteen (ADR-028 R.1) — and a block's extent without candidacy, and `level0ResetPredictor`, the predictor's reset (slice M9.0's placeholder, built with its façade `resetLevelZeroPredictor` by WS-L2.3); `StagedConformance current levelZero` answers `#disabled` without the flag, `#restricted` with `--level0` and `#broad` with `--level0=broad`; without the flag every count is 0 (F.6), and under restricted Level 0 every count of the chain is 0 (ADR-028 C.6); the stage-7 rows are restricted Level 0's, the stage-8 rows broader Level 0's, both passing behind the flag (listed below) | `R-21.1-01` ("Level 0 off by default, behind `--level0`", naming both forms): `StagedConformanceTest` (the record and its `printOn:` against the session's mode, the namespace's readers and the predictor's reset, no class and no primitive of Level 0 in the classes an application reaches, the counts without the flag and the chain's under restricted) and `statement.rs` (the flag's two forms and refusals, `run`, `test`, `serve` and `verify` under each form and both executors, the help naming `--level0=broad`, the record's version against `manytalk --version`, every primitive of Level 0 a diagnostic) | M8 (stage 7, behind `--level0`), M9 (stage 8, behind `--level0=broad`) |
| Replay (§32) | §32.1–32.7, F-34.3-199 | no manifest, no recording: `manytalk run --replay` and `--record` are usage errors (exit status 2); no replay class or selector exists; `StagedConformance current replay` answers `#absent` | `R-21.1-02`: `StagedConformanceTest` and `statement.rs` | M10 |
| Public `become:` | §28.5, compatibility row 6 | `Object >> become:` is defined and refuses before effect — `shouldNotImplement`, an `Error` that is not `MessageNotUnderstood` —, its comment citing §28.5 (an optional facility ManyTalk does not provide; a parcel may, under its own ADR); the receiver and the argument are as they were | `R-21.1-03`: `StagedConformanceTest` (the method was added by D7.1 in WS-C8.1's form) | M10 (if ever) |
| Unrestricted native integration | §30.1–30.3, §33.4 | the native surface is the primitive table alone (the rows of `corpus/PRIMITIVES.md`, each with an effect category); the external-effect primitives are sockets, the clock, entropy, `fileRead` under `--assets-dir` only, `fileWrite` under `--sources-dir` only — the opt-in grant of one directory to `manytalk serve` (D37, question 9), into which the browser's edits write the Tonel files of the loaded packages and nothing else —, and since 0.11, for `manytalk run` alone, a directory for data (`--data-dir`) and signatures and secured connections with the keys that the command line names ([ADR-T01](adr/ADR-T01-tessera-remote-objects.md), H5 and H8); no foreign-function call exists, and a method declaring an unknown `<primitive:>` runs its fallback body | `R-21.1-04`: `StagedConformanceTest` (a method compiled at run time with a primitive no table knows runs its body; no foreign-function surface) and `statement.rs` (every primitive `manytalk inspect` reports the image using is an implemented entry of the binary's registry, not a placeholder) | M10 (broader native integration) |
| Describers (ADR-016 §4) | §19.11, ADR-016 §4 | a class may declare the header key `#exportDescriber`, which the Tonel reader and `ClassDefinitionReader` keep as data since slices WS-B7.1 and WS-B6.1 (ADR-016's amendment) and nothing runs; a field declared `#described` is exported through its class's projection and a describer method is never sent; `StagedConformance current describers` answers `#notRun`. As A.2 says, the key is read and kept as data; the test's header leg — a class declaring the key, its describer never sent — is still to be added (WS-D7) | `R-21.1-05`: a `#described` field crosses a future's boundary as its class's projection, the would-be describer — counting its runs in a shared probe cell — never sent | when projections prove insufficient (ADR-016 §4) |
| Persisted non-quiescent images (A7) | §29, ADR-005 "Images are saved only at quiescence through stage 6" | the only image save is `manytalk build`'s at the end of the boot phase; it fails when an actor is not idle (`persist_actors`) or a shared region is live; no run-time save protocol exists (`Smalltalk` understands no snapshot or save selector, no image writer is a global); `StagedConformance current persistedImages` answers `#quiescentOnly` | `R-21.1-06`: `StagedConformanceTest` (no save protocol) and `cli.rs`'s `a_build_whose_boot_phase_leaves_a_shared_region_writes_no_image` (the refusal, cited as the row's test) | M10 |
| Condition waits | §16.9 | `Transaction atomicWaiting:`, the entry of a waiting transaction, signals `CapabilityUnavailable` inside a transaction and outside one, and does not evaluate its block. The error category is §4.11.4's. The other forms of §16.9, a wait request and `orElse:`, are not defined | `R-21.1-09`: `StagedConformanceTest` | open |
| Finalizers | §28.4 | `Object >> whenUnreachableDo:`, the registration, signals `CapabilityUnavailable` whatever its receiver and its argument are, inside a transaction and outside one, and registers nothing. There is no registration handle | `R-21.1-11`: `StagedConformanceTest` | open |
| Parcels | §4.17–4.20 as a load mechanism, decision D9 | `manytalk pack` is refused with exit status 2 and the message "not implemented yet"; no parcel class or loader exists, and `PackageManager` (WS-C8.1) loads no parcel; `StagedConformance current parcels` answers `#absent` | `R-21.1-07`: `StagedConformanceTest` and `cli.rs`'s `usage_and_unimplemented_commands` | M10 |
| A debugger (edit and restart) | §31 ("Debugger mutation requires its own authority and synchronization protocol") | no `<mt-debugger>`, no `DebugAuthority`; 0.9 ships the error-report viewer of ADR-021 D.5 and the cancellation of a connection or of an evaluation (D.5; since slice WS-E9.0 `server.cancelEvaluation`, the administrator's decision D42), which grant no context inspection or mutation (§28.2): `inspect.*`, `server.cancelConnection` and `server.cancelEvaluation` reach no other process's context — since WS-E8.3 `inspect.*` reads under the session's own authority (since WS-E9.0 in its evaluator actor's turns), where another principal's object answers `notReadable` with the reason `OwnershipError` and never its contents, since WS-E9.2 `inspect.elements`' pages too (cut from 0.1, `unavailable` until then) —; since WS-E8.4 `server.cancelConnection` is a control of the listener over the connection tasks' cancellation capabilities — a session without a listener answers `unavailable`, and the listener's table answers `#notFound` for a pid it does not hold, reading nothing of that process —, and `server.cancelEvaluation` cancels an evaluation through the session that started it, reading nothing of it; `StagedConformance current debugger` answers `#absent` | `R-21.1-08`: `StagedConformanceTest` over a `ToolSession` on a `RecordingConnection` (the inspector's `notReadable` answers since E8.3 and `inspect.elements`' since E9.2, `server.cancelConnection`'s since E8.4) | M10 |
| Linux and every platform but macOS on Apple Silicon and Windows on x86_64 (ARM64 Windows builds from source and is not tested; Linux builds from source and has no JIT); remote access to the tools and the MCP server | mission statement ("More Virtual Machines" later); ADR-008, ADR-024 | `serve` and `mcp` listen on loopback alone, and no option changes that; since 0.11 `manytalk run` reaches the other addresses that `--listen` and `--connect` name, one by one, and no byte passes there before the connection is secured (ADR-008); the release archives are arm64 macOS's and, since 0.2 (ADR-024; the administrator's decision D52), x86_64 Windows's, one image format on both; `StagedConformance current platforms` answers `#(#'macos-arm64' #'windows-x86_64')` | the existing `mt-net` tests, `SECURITY.md` | M10 (Linux); when remote development is requested (ADR-008) |

**The implementation paths of §34.3** (row `R-21.1-10`). An implementation states which paths and
which of their variants it uses; the implementation-path tests of those apply to it.

| Path | Used | Variants |
|---|---|---|
| Internal retry | yes | unattributed discard: used, since cells that share an ownership record can make an attempt retry that no event disturbed. Kept waiting attempt: not used; an attempt that has to wait for a grant is rolled back and waits at its retry point (ADR-019 I.3, ADR-020 E.3) |
| Provisional execution | yes | hypothetical summary: used. Nested operations in a candidate: not used; a candidate that reaches one waits there for its turn (ADR-020 H.6) |
| Level 0 | behind `--level0` and `--level0=broad` only | unprotected release and segment-wide coordination: both used, by broader Level 0 |
| Inlining and helping | yes | |
| Collection timing | yes | transactional retention: used, a weak structure holding strongly while its owner is inside an attempt (ADR-023). Transactional clearing: not used. Actor collection: used, for single actors and for groups (below). Unendable-wait detection: not provided, there being no condition waits |
| Resource-failure injection | yes, in the fault-injection build | |

**The arrangements that the actor collection covers** (§4.12.4, "Collection of actors"): every one that
the section's table lets an implementation take. A collection finds, in its one trace of the whole
program, an idle actor to which nothing holds a reference or a control handle, one that holds only its
own reference, and a group of any size whose references lead only to one another, in a chain or a ring.
It takes such a group in one event (ADR-023 D.4; `ActorCollectionTest` in `Conformance-Actors`, with
pairs, chains and rings of three). When a collection runs is not fixed.

`StagedConformance current` answers the same as `paths`, with `leftOut` and `deviations`, the names in
the two lists below.

Four things the statement also says: (1) **Of §27.6.10's exhaustion scenarios**, row 6 ("After an
ordinary Level 0 effect is published", `X-27.6.10-06`) is broader Level 0's, behind `--level0=broad`
(ADR-028 F.2); rows 1 to 5, 7 and 8 pass at their stages, and `F-34.3-142` ("every exhaustion
scenario"), whose tests are the rows' (F.3), therefore stays at stage 8. It was `passing` with the
first eight rows and is `planned` again since the revision of 2026-12-24, which added two:
`X-27.6.10-09` (a known deviation) and `X-27.6.10-10`, neither tested yet. (2) **The withdrawn
rows** are listed below by identifier with the revision that withdrew them. (3) **Classes defined in
the image** (ADR-021 C.3, C.8; D37, question 16): their `local`, `dynamic` and `once` bindings are
served by facilities the declaration path allocates; their other class-side bindings hold only
shareable data, and a class-side `initialize` that stores a fresh identity object — which passes at
boot, in region 0 — is refused at run time with `BoundaryViolation` (ADR-011 E.3). (4) **Weak
references** (§28.4) are ADR-023's, part of the reference language and no facility left out (its
E.4): `WeakArray`, `WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary` hold identity
objects without keeping them alive, a collection clearing an entry nothing else reaches (slices
WS-W2.1 and WS-W2.2), and a weak position refuses a value at the store (the administrator's decision
D47); in 0.11 their structures hold strongly in region 0 and shared storage, in lent regions and
while their owner is inside a transaction attempt; and ManyTalk has no finalizers and no
instance enumeration (both left out), which §28.4 names beside them. Their rows are
`R-28.4-01` to `R-28.4-04`, hand-selected at stage 1 as the statement's are and passing under both
executors (`Conformance-Execution.WeakReferencesTest`).

**Known limits** beside the facilities left out — the tag budget (ADR-021 E.4 h; ADR-018 G.3; D37,
question 10), since slice WS-A12.3 a bound on the tags held at once (ADR-022 J row 5; its notes of
slice A12.3, Hold A, give the rates): *an image lineage holds at most 2³² − 3 region tags at once:
since M8 every full collection returns the retired tags no live object carries, and they are issued
again before the lineage's high-water mark grows (ADR-022 J row 5). A workload exhausts the budget
only by spending it between two full collections — a parallel callback or a future that allocates
spends one tag, about 1.3 hours of such callbacks on 15 workers without a collection (14 on one),
while such a workload collects about every half second; compute-only callbacks and futures spend
none, the stage-6 soak about 8 500 tags a seed.* A lineage whose tags are spent refuses its next
region creation with `ResourceExhausted` before any effect. And: *the descriptor of a shared storage's
footprint, whole or a range, holds the storage until its manager has ended, though a descriptor holds
nothing (§4.12.4)*, so a supervisor that keeps an old offer with one in its summary keeps the storage as
long (ADR-018's amendment on what a footprint's descriptor holds).

**Where the statement lives.** This section is the normative text. `README.md` carries a pointer.
The image carries its own copy as data, the read-only value `StagedConformance current`
(`corpus/System/StagedConformance.class.st`, a value class with the fields `{ version. stages.
levelZero. replay. become. nativeIntegration. describers. persistedImages. parcels. debugger.
platforms. paths. leftOut. deviations }` — the release's version as `manytalk --version` prints it,
`#(1 2 3 4 5 6)`, the session's Level 0 mode (`#disabled` in the boot-time record), `#absent`,
`#refused`, `#primitiveTable`, `#notRun`, `#quiescentOnly`, `#absent`, `#absent`, `#(#'macos-arm64'
#'windows-x86_64')`, and three Arrays of Symbols —, bound in the class-side `initialize` at boot and
sealed with it), so that a program — and `StagedConformanceTest` — can ask the image what it is. Its
facts are stated, not computed: no primitive answers the binary's version in the image, so
`statement.rs` checks the record against `manytalk --version`; its one fact of the session, the
Level 0 mode, is read at `StagedConformance current` from `RuntimeDiagnostics levelZeroMode`
(ADR-022 A.3, slice M8.0). `tools/spec_matrix.py --check` (in `scripts/check.sh`) compares the four
lists below with the matrix: the first names exactly the identifiers of every row of stages 7 and 8,
each `missing`, `planned` or `passing`; the second and the third name exactly what the rows of
stages 9 and 10 await, each with its number of rows, none of them `passing`; the fourth exactly the
`withdrawn` rows; and every row `R-21.1-01` to `R-21.1-11` is in the matrix and named here. So a row
moving in or out of the statement fails `scripts/check.sh`. `tools/tests/test_spec_matrix.py` tests
the check and compares the image's `leftOut` and `deviations` with the same two lists.

### The rows of stages 7 and 8, passing behind the flag

The two rows of restricted Level 0 (stage 7), which run behind the session flag `--level0` (ADR-022
A.3, K.2; slice M8.0 split them from the later rows): `planned` since slice WS-D8.1 linked their
tests in `Conformance-LevelZero` ("Stage 7 plan"), every one of which runs under the flag since
slices WS-L1.2 and WS-D8.2, and `passing` once the stage-7 gate over 1000 seeds ingests their runs
under the flag, both executors (the release gate's step 1b; its rehearsals over 100 seeds pass
them). The eight rows of broader Level 0 (stage 8) join them, each running behind
`--level0=broad` (ADR-028 A.4; slice M9.0 moved them here from the later rows): `planned` since
slice WS-D9.1 linked their tests in `Conformance-LevelZero`, `Conformance-Exhaustion` and
`Examples-ProgrammingModel` ("Stage 8 plan"), each of which runs under the value since the slices
that built the chain removed its skip line (the last, slice WS-L2.3), and `passing` once the stage-8
gate over 1000 seeds ingests their runs under the value, both executors (the release gate's step 1c,
ADR-028 N.4).

- `F-34.3-191` (stage 7) — identity hash observed inside a speculative attempt, then validated at
  acceptance
- `F-34.3-192` (stage 7) — borrow revocation racing an in-flight speculative access
- `F-34.3-127` (stage 8, behind `--level0=broad`) — whole-candidate validation followed by
  interference before suffix publication
- `F-34.3-128` (stage 8, behind `--level0=broad`) — recovery preserving an already published
  ordinary prefix
- `F-34.3-129` (stage 8, behind `--level0=broad`) — an already established read remaining valid
  despite a later write
- `F-34.3-130` (stage 8, behind `--level0=broad`) — segment-wide coordination preserving ordinary
  exception semantics
- `F-34.3-142` (stage 8, behind `--level0=broad`) — every exhaustion scenario in §27.6.10 (row 6 is
  Level 0's; the others pass at their stages)
- `X-27.6.10-06` (stage 8, behind `--level0=broad`) — after an ordinary Level 0 effect is
  published: preserve the irrevocable prefix; do not repeat or retract the effect
- `E-33.6-20` (stage 8, behind `--level0=broad`) — nontransactional Level 0 suffix recovery after an
  ordinary effect has become irreversible (the one §33.6 example without a live class)
- `R-23.7.5-01` (stage 8, behind `--level0=broad`) — the normative transition example of §23.7.5:
  whole-candidate validation, published `x := 4` preserved, the suffix recovered
- `F-34.3-432` (stage 8, behind `--level0=broad`; `missing`, since the revision of 2026-12-24) — a
  transaction that nothing else disturbs publishing although speculative execution accesses its
  storage; its test comes with the bound on retries of §16.8

### The facilities left out (stage 9)

What the specification leaves to an implementation and ManyTalk does not provide, with the number of
rows that wait for it. `docs/maintain/coverage.md` lists the rows.

- **condition waits** (§16.9): 64 rows — a transaction that waits until what it read has changed
- **image save and restore** (§28.7): 22 rows — a save that a running program asks for; `manytalk
  build` writes the only images (`R-21.1-06`)
- **finalizers** (§28.4): 26 rows — a callable that runs after an object was reclaimed; the registration
  is refused (`R-21.1-11`)
- **instance enumeration** (§28.4): 19 rows — the instances of a class
- **replay** (§32): 1 row — a recording, and its execution again (`R-21.1-02`)
- **explicit migration** (§1.10, §28.6.4): 1 row — an extension that turns instances of an earlier
  version of a value class into new values
- **live shared lexical bindings** (§6.8.5, §17.2): 1 row — a captured variable that two processes
  write; a boundary takes a snapshot instead
- **borrowed lexical bindings** (§6.8.5): 1 row — a loan of the variable itself; the request is refused
  (`R-6.8.5-01`)
- **cancellation of a scope child** (§8.11.4, §8.11.5, §10.5): 2 rows — a capability that cancels one
  child of a scope, and through it the scope and the owner
- **nested subregions** (§4.13.1): 1 row — a subregion registered within another; there is no operation
  for it, and `registerSubregionContaining:` refuses a member of a registered subregion with
  `InvalidFootprint`
- **homes of remote objects** (§1.12, §15.13): 8 rows — the kernel image has `RemoteObject` and the
  stand-ins, with what these answer themselves (`F-34.3-889`, `F-34.3-898`, `F-34.3-901`), and no home: a
  message that a stand-in passes on signals `RemoteRouteMissing`. TESSERA (`tessera/`) brings the homes. Its
  suite, which `scripts/check.sh` runs, has the tests of all eight, and the matrix names them for each row
- **kept waiting attempt** (§4.14.2, §34.3): 2 rows — a variant of the internal retry that ManyTalk
  does not use
- **transactional clearing** (§28.4, §34.3): 2 rows — a variant of the collection's timing that
  ManyTalk does not use
- **provisional execution: nested operations in a candidate** (§16.7.15, §34.3): 1 row — a candidate
  that runs a nested operation before its predecessors are established; in ManyTalk it waits there
  for its turn (ADR-020 H.6)

### The known deviations (stage 10)

What the specification requires since the revision of 2026-12-24 and ManyTalk does not meet yet, with
the number of rows that wait for it: none. A row that a later revision brings, or that turns out not to be met,
is listed here again, and `StagedConformance current deviations` names what it waits for.

One point has no row and is open. §28.1 wants the chain of senders to show the activations of a process's methods and blocks, and a block that the compiler
merges into its method has none: the method that it calls sees the method as its sender. These are the blocks of `ifTrue:`, `and:`, `whileTrue:`, `to:do:`,
`ifNil:` and the other control messages, as in every Smalltalk (ADR-004's amendment on a literal block that is sent `value`).

Met since the revision, of those that were listed here: **a changed class layout that reaches the instances that exist** (§28.3;
F-34.3-248, F-34.3-591 to F-34.3-596 and E-33.6-59). On 2027-01-01 the tests of these eight rows passed 1,000 seeds each under the reference
executor, in parallel and with `--low-latency`. And **the waiting-access selection** (§4.14.5, §28.2; F-34.3-436 to F-34.3-445 and
F-34.3-610 to F-34.3-614), on 2027-01-01 the accesses and on 2027-01-02 the allocations and copies. And **direct shared allocation by
children** (§4.21.2; F-34.3-524, F-34.3-538, F-34.3-544, F-34.3-545, F-34.3-548 to F-34.3-550 and E-33.6-43), on 2027-01-02. And **protected runtime objects** (§28.2; F-34.3-618 to
F-34.3-621), on 2027-01-02. And **contexts of live activations only** (§28.1, §6.8.11; F-34.3-520 and F-34.3-600 to F-34.3-604), on
2027-01-02.

### Stricter than §28.3's table

Declared beside `F-34.3-596`, and meant to stay: the table performs a layout modification of every
ordinary identity class. ManyTalk refuses two kinds of them before any effect, and says so and what
to do instead:

- **the ordinary identity classes of the kernel's packages** (`Kernel-*`, `System`, `SUnit`). The
  runtime, the servers and the tools rely on their layouts, and some are read by slot number. Of these
  classes only the comment and the category change in a running image (ADR-021 C.4);
- **the subclasses of `RemoteObject`**. A class is the same at two nodes only by its name, so a home and
  its replicas would hold different layouts of one object. The sentence of the refusal is the class's or its
  extension's own (`RemoteObject class >> layoutAdvice`).

Two rows of §4.17.4 describe what cannot come about in ManyTalk, and their test shows why (F-34.3-282,
F-34.3-283; the administrator's decision of 2027-01-01). Both ask what becomes of a transaction that has read a
reference into a unit while another process publishes over the place it was in. Such a place would be one that
two processes reach at a time. Shared storage is, and a reference into an owned region is refused there; what a
child has borrowed isn't, since its owner can't write there until the loan returns
(`ConformanceUnitHoldersTest>>testNoTwoProcessesReachOneReferenceIntoAUnit`).

One thing is refused that §4.12.4 lets go: a variable of a block that the compiler has merged into its method, the
body of a loop or of an `ifTrue:`, counts until it is bound again or the method returns, and not only until the
block ends. The method doesn't say where the block ends.

### Sentences without a row

The matrix follows the lists of §34.3, §27.6.10 and Companion §6, the numbered examples of §33.6 and a few rows of our own. Much of what the chapters say stands in none
of them. On 2027-01-02 the chapters 1 to 20 and 27 to 33 were read sentence by sentence, with some 350 small programs for what no test showed. One demand was not
met, the names in a rule of a class-side variable's declaration (§4.9.3), and is met now. Of the programs, 130 are tests, in `Conformance-Sentences`: a table of
sentence, program and answer for each chapter. A sentence gets a row of the matrix when the specification lists its test, and then its program leaves that table.
What §16.7, §16.8, §§21 to 26 and the Companion say of an attempt's evidence and of Level 0 can't be seen from a program; the differential runs of the executors stand
for it.

### The withdrawn rows

Twelve rows carry the status `withdrawn`: F-34.3-326 by the Foundation revision of 2026-12-26, F-34.3-194
by that of 2026-12-24, the other ten by that of 2026-10-19 (default allocation leases, redelegation
without a depth; ADR-018 A9.5). A withdrawn row keeps its identifier (above, "Identifiers").

- `E-33.6-13` — the recursive construction with a redelegation depth
- `E-33.6-27` — redelegation depth exhausted
- `E-33.6-28` — the local fallback at depth zero
- `F-34.3-095` — unrelated child allocations retaining ordinary child ownership (rewritten as
  `F-34.3-202`)
- `F-34.3-140` — finite allocation depth not being mistaken for a memory or child-count quota
- `F-34.3-141` — explicit local fallback preserving the distinction from logical parallel callbacks
- `F-34.3-158` — depth-zero leases rejecting redelegation (its successor is `F-34.3-208`,
  nondelegable leases)
- `F-34.3-159` — descendant leases decreasing the remaining depth
- `F-34.3-194` — nested parallel collections inside a transaction (its successors are `F-34.3-380` to
  `F-34.3-385`)
- `F-34.3-326` — an idle actor that nothing refers to being kept with what it holds (its successor, with
  the outcome turned round, is `F-34.3-844`)
- `R-4.22.11-01` — the `TreeBuilder` pattern with descendant allocation leases (replaced by
  `R-4.22.11-02`)
- `R-4.22.12.5-01` — the explicit local fallback when the remaining redelegation depth is 0

## The release gate

ADR-021 J.1 (slice WS-D7.1 laid down the frame; slice WS-D7.2 completed it): M7's exit as **one
command**, derived from `scripts/stage6-gate.sh`, with ten steps numbered as J.1 numbers them; for
M8's release, 0.2.0, slice WS-D8.2 added ADR-022 K.4's step 1b (the stage-7 gate on step 1's
results), step 3's statement legs with `--level0`, WS-E9.0's four browser legs and step 8's
release version, 0.2.0 whether or not G.5 keeps the flag (the administrator's decision D47); since
slice WS-H3.1 step 8 expected 0.2.1, the platform levers' release (ADR-026 D (a), D62), and since
slice WS-H4.1 0.2.2, the levers' follow-ups' release (ADR-027 E (a), D69); for M9's release slice
WS-D9.3 added ADR-028 N.4's step 1c (the stage-8 gate on the results of steps 1 and 1b), step 0's
recorder build, step 3's legs under `--level0=broad` and step 5's unbracketed rerun, and since slice
WS-H5.3 step 8 expected 0.3.0 (ADR-028 P.1, D76); for the collector's release, 0.4.0, slice WS-H6.2
added ADR-032 G.4's step 1d (the collector's correctness checks at the machine's counts, "The
collector's checks" below) and step 0's oracle build, and step 8 expected 0.4.0 (ADR-032 H, the
administrator's decision D94, question 11); since slice WS-RC1 step 1d also runs the sliding
compaction's checks under `--gc-compact always` (ADR-034 E.4), for the sliding compaction's
release slice WS-RCH set step 8 to 0.5.0 (ADR-034 F.3, the administrator's word of 2026-11-20),
since slice WS-FC4 step 0 builds the verifying binary and step 1d runs the frozen code region's
checks (ADR-033 G.8), for stage C's release slice WS-FCH set step 8 to 0.6.0 (ADR-033 H.3, the
administrator's decisions D136 and D148), for MCP's own release slice WS-MCH set it to 0.7.0
(ADR-035 I, the administrator's decisions D136, question 4, and D153), for the JIT's release
slice WS-J5a set it to 0.8.0 (ADR-036 F, the administrator's decision D164 (2)) and added the runs
with `--jit off` and the check of the JIT's default ("The gate with the JIT on" below), for the
0.8 series' patch release slice WS-R081 set it to 0.8.1 (the administrator's decision D181), for
its second slice WS-R082 set it to 0.8.2 (the administrator's decision D198), for the
release of image format 2 slice WS-R090 set it to 0.9.0 (D198 (2), D201, D204), and for the 0.9
series' patch releases it was 0.9.1 (the administrator's decision D213) 0.9.2 (D215) and 0.9.3
(D217); for the changes to the Foundation it was 0.10.0 (D241), and for the 0.10 series' patch releases
0.10.1 (D258) and 0.10.2 (D260); it is 0.11.0 now (D262) — thirteen steps:

```sh
scripts/release-gate.sh --seeds 1000                       # the gate, a milestone's exit (the default count)
scripts/release-gate.sh --seeds 100 --out DIR              # a rehearsal: every step, the stage gates as dry runs
scripts/release-gate.sh --dry-run                          # list the thirteen steps with their commands and limits; run nothing
```

`[--seeds N] [--out DIR] [--dry-run] [--no-build]`
`[--no-browser] [--with-benches] [--test-threads N]`: the seeds are the stage-6 gate's (default
1000), the output directory (default `build/release-gate`) holds the fresh image, the stage-6 gate's
directory, the results files, the browser checks' screenshots and summaries, the archive and one log
per step, `--dry-run` lists the steps with their commands and limits and runs nothing, `--no-build`
uses the binaries in `target/release`, `target/fi/release`, `target/l0t/release` and
`target/oracle/release` as they are,
`--no-browser` skips step 4 and reports it "skipped", `--with-benches` makes step 5 rerun the
regression rows on a quiet machine under the measuring lock (`$MT_MEASURING_LOCK`), unbracketed.
Each step runs in a process group of its own under a wall-clock limit, stopped whole when the limit
passes; the summary lists every step with its outcome, wall time and peak resident size and the
lines of its log that say why (the test counts, the gates, the browser legs, the baseline's checks,
the quickstart's lines, the archive's size and digest); the exit status is 1 when any step failed, a
skipped step not counting. **A rehearsal** is any run below 1000 seeds: the stage gates then run
with `--dry-run` and write no matrix (D7.1's departure 6); everything else runs as at the gate.
The gate's count stays 1000 seeds (the administrator's decision D112, 2026-11-17): with the phases,
500 would save about 36 min of a gate on the release machine and 45 min on the administrator's
Windows machine, and would halve the chance that a gate catches a rare flake.

**The phases** (slice WS-K22, the review of the checks, R1 and R2; the administrator, 2026-11-17).
The thirteen steps keep J.1's numbers, commands, limits and files, and the summary lists them in
that order, but they run in five phases: **A** the short steps first, so that a gate failing on one
says so within minutes (0.3.0's gate met its step-4 failure 4 h 20 min in) — step 0's check of the
third-party notice's list (since slice WS-K48), its builds (five since slice WS-FC4) side by side,
each in a target directory of its own, the image, 8, 3's six runs (since slice WS-J5a eight with the
run with `--jit off` and the check of the default), 5 without `--with-benches`, 2 (since slice
WS-J5a twice), 6 and 4; **B** four lanes side by side, five since slice WS-J5a: the stage-6, stage-7
and stage-8 gates' runs (`--part runs`: every step that writes a results file or a log of its own,
each stage's in its order), step 1d and step 1's soak with `--jit off`; **C** the judging in the stage gates' order (`--part judge`: each
one's differential check, stage plans, matrix checks and ingestion over its runs' files), then 3's
matrix check; **D** step 7, after the matrix (its tools' tests read it) and alone, then step 9,
whose documents a run over 1000 seeds has just brought up to date; **E** with `--with-benches`, step
5's rerun, alone on a quiet machine. Each step's log carries the stage gate's name as before:
`DIR/1-stage6-runs.log` and `DIR/1-stage6-judge.log` beside the stage directories, whose files and
logs are what a whole stage gate writes. **The memory token**: every step of phase B that runs
cargo — the Rust rows, the exit tests and the model checks of the stage gates, step 1d's heap
tests: 16 to 71 GiB resident each on the release machine, where two do not fit in three quarters
of its memory — makes the directory `DIR/memory-token` before it starts and removes it when it ends,
waiting while another holds it; the lanes' other steps take under 1.5 GiB each. A judge whose runs
failed, or left no status (`runs.status` in the stage's directory), counts it as an earlier failed
step, as the whole gate does: it fails and writes no matrix. The soaks under each other's load see
other interleavings and longer per-test times than alone; the limits keep their headroom (10 s per
test against at most 0.32 s a seed, the budget of 1000 s against 316 s), and a test that fails only
under the load is a finding, not a reason to run alone. The browser legs, which the integrator ran
before the gate since ADR-029 K row 8, now run in phase A.

**Slice WS-K22's rehearsals** (2026-11-17, the release machine, `--seeds 20`, each under the
measuring lock and `HOLD` with no quiet start — Spotlight indexed after a reboot —, the
background, the processes outside the gate's tree, sampled once a minute). One after another, as
before the slice: 3 551 s, every step passed but step 5 (the baseline's commit, "re-measure"), the
stage gates 643, 255 and 447 s, step 1d's parts 667 s, step 7 1 401 s; background 3.4 cores on
average, 5.0 at most. In phases: 1 319 s with the same verdicts, step 5 alone failing for the same
reason, the stage gates' runs 650, 667 and 635 s side by side (the stage-7 and stage-8 gates' exit
tests waiting 396 and 155 s for the memory token, which the stage-6 model check held), their
judging 1 to 2 s, step 7 436 s; background 2.8 cores on average, 4.4 at most. Every stage gate ran
the same steps with the same verdicts (18, 23 and 26), and 28 of the 29 results files hold the same
tests, outcomes and seeds and, under the reference executor, the same orders and checkpoints; the
29th's one difference, the checkpoints of
`PackageManagerTest>>testTwoProcessesClassDefinitionsNeverInterleaveInTheManager` in the stage-6
reference run, differs between serial gates as well (55 against 56 at 0.4.0's), and the test
passed in all.

**The rehearsal on the administrator's Windows machine** (the integrator, 2026-11-17, 22:18 to
23:51, the same two commits, `--seeds 20`, each gate in a fresh clone, one after the other; the
background not sampled). One after another: 3 797 s, every step passed but step 5 (the baseline's
commit, "re-measure"), the stage gates 609, 276 and 480 s, step 7 1 223 s. In phases: 1 695 s with
the same verdicts, the stage gates' runs 734, 707 and 738 s side by side (the stage-7 and stage-8
gates' exit tests waiting 393 and 191 s for the memory token), their judging 3 to 4 s, step 7 491 s.
Every stage gate ran the same steps with the same verdicts (18, 23 and 26), and 26 of the 29 results
files hold the same tests, outcomes, seeds, orders and checkpoints. In the other three, the
reference runs of the stage-6 gate, the stage-7 gate's Level 0 and the stage-8 gate's broad Level 0,
every test passed with the same seeds, and the checkpoints of four tests differ:
`PackageManagerTest`'s two `testTwoProcesses…NeverInterleaveInTheManager`,
`TransactionTest>>testACodeChangeRetriesTheTransactionAtItsNextSend` and
`TransactionTest>>testTheTranscriptDefersToTheCommit`. The first three's checkpoints differ between
0.4.0's serial gates on that machine as well; the fourth's had not differed before (104 in the four
serial gates, 102 in the phased one, under broad Level 0), and it passed.

**The gate with the JIT on** (slice WS-J5a; ADR-036 F, the administrator's decision D164 (2)). The
gate runs the release as it ships: the JIT on by default under the parallel executor, so that every
run under `--parallel` or `--workers N` that states no `--jit` runs compiled code where the JIT
compiles (macOS on arm64, Windows and, since slice WS-JL, Linux on x86-64) — the stage-6 gate's soak and fault-injection soak over
N seeds, step 1d's parallel suites at every count, its GC stress, its verifying binary at the cores
less one and its oversubscription soak, step 2's fixpoint, step 3's `statement-parallel`, step 4's
`--workers` leg, step 6's `test --parallel` line and step 7's `scripts/check.sh`, whose JIT lanes
state `--jit on`. The stage-7 and stage-8 gates' parallel runs are Level 0's, interpreted whatever
the setting (ADR-036 D.4 (b)); the Rust rows, the exit tests and the model checks run in process,
interpreted. Beside them four runs keep the interpreter under the parallel executor at the gate,
`--jit off` stated: **1 `stage6-soak-jit-off`**, the stage-6 soak's selection (step 1d's
`gc_soak_filters`, the stage-6 gate's verbatim) over seeds 1..min(N, 100) at `--test-budget 100`,
`DIR/stage6-soak-jit-off.json`, a lane of its own in phase B (the administrator's answer to WS-J5a's
design note: `scripts/check.sh` keeps the whole suite and the verifying binary under the parallel
interpreter, and a second soak over all N seeds would add a lane as long as the stage gates'), then
in the same lane **1 `stage6-soak-fi-jit-off`**, the stage-6 gate's fault-injection soak's
selection (`jit_off_fi_soak_filters`, its `fi_soak_filters` verbatim) in the fault-injection build
over the same seeds, `DIR/stage6-soak-fi-jit-off.json` (since the slice's review: the stage-6
gate's `soak-fi` runs with the JIT, and `scripts/check.sh` builds no fault-injection binary, so
without it no run of the gate's or the slices' would inject faults under the parallel interpreter);
**2 `fixpoint-jit-off`**; **3 `statement-parallel-jit-off`** (`statement-parallel-jit-off.json`).
And **3 `jit-default`** shows that the default ran: `manytalk run` over a loop and a loop inside an
attempt, each run's counts in a `MANYTALK_JIT_STATS` file in `DIR` (`jit-default-<run>.stats`),
without an option (since D269, 0.12) and with `--parallel` — methods compiled, entries and entries
into attempts' code above 0 where rustc's host is `aarch64-apple-darwin` or
`x86_64-pc-windows-msvc`, as `scripts/check.sh` decides, 0 elsewhere —, with `--reference` and with
`--parallel --jit off` (0 both), each answering `#(4501500 4501500)` with exit status 0 and none printing C.1's notice that the JIT is
off. The gate unsets `MANYTALK_JIT`, `MANYTALK_JIT_STRESS`, `MANYTALK_JIT_CODE_BUDGET` and
`MANYTALK_JIT_STATS` at its start, the stage gates inheriting it, so that no setting of the caller's
shell decides a run; `scripts/stage5-gate.sh` and `scripts/stage6-gate.sh` unset them too, run
alone, their soaks — stage 5's `soak` and `soak-fi`, stage 6's `soak` and `soak-fi` — running with
the JIT, the default. Step 5's rerun of the scaling rows (`--with-benches`) runs as the release
ships too since 0.9: the §34.4 checks bind with the JIT on (the administrator's decision D206;
contract item 7 below), `MANYTALK_JIT=on` stated so that the bench's header names the arm, and
none of the caller's other `MANYTALK_JIT*`, `MANYTALK_GC_STRESS`, `MANYTALK_GC_FROZEN_CODE` or
`MANYTALK_METHOD_CACHE_SETS` settings; in the 0.8 series they bound with the JIT off, the one
exception (the administrator's go/no-go, D172); since slice WS-J5b (the administrator's decision
D171) G.5's bodies are sized by their duration in the arm being read, no longer fixed iteration
counts that the JIT ran in a tenth of their nominal time, and the step guards each check's body
duration (contract item 6 below).

**The browser legs come first** (ADR-029 K row 8; ADR-028 "Verification at the release"): step 4's
legs run in no gate before the release gate, so a slice that changes what a leg relies on is found
only there, hours into a gate. The integrator runs step 4's legs, its command below, on the release
candidate before the gates start.

On Windows (ADR-024 C.2 and E.3; slice WS-N1.2) the same script runs under Git Bash. Each step runs
as a Job Object through `tools/proctree.py` — Git Bash's process groups do not reach a native
program's children, a job holds every descendant —, stopped whole at its limit with exit status 124,
the summary's peak column the tree's committed memory (on macOS the largest process's resident
size). Absolute paths are written `C:/…` (`cygpath -m`): MSYS rewrites `/c/…` only at an argument's
start, so step 1b's comma-joined oracle would otherwise reach `tools/level0_diff.py` with its second
path unconverted. `--test-threads N` sets the test threads the stage gates give the Rust rows and
the exit tests (about 4 GB each); by default `tools/machine.py test-threads` chooses: none where
cargo's default fits in three quarters of the memory — the release machine, 16 threads in 128 GiB —,
47 on the administrator's machine, whose 64 threads a process sees would ask about 256 of its 255
GiB. Step 5 names a machine that is no Mac as `tools/machine.py` describes it, "not the release
machine (D39)". Every gate's summary names `rustc --version`.

*The soaks' tests side by side* (2026-12-29). The stage gates run the tests of their soaks (`soak` and
`soak-fi`, and those of stages 7 and 8) in several sessions, `manytalk test --jobs N`, with N from
`tools/machine.py soak-jobs`: one for every 16 logical processors, so 8 on the administrator's machine, and one,
as before, on the release machine. Every test runs over every seed as in one session, in which they came one after
the other and most of a large machine stood idle: 1000 seeds took more than four hours there, in 0.10.1's gate.
The selection of stage 8's soak answers the same for each of its 2076 tests with 1, 8 and 16 sessions.

On the administrator's x86_64 Windows machine (ADR-024; slice WS-N2.1) the release gate's rehearsal
over 100 seeds with `--with-benches` ran in 4414.6 s (1 h 14 min), detached through WMI, with 47
test threads for the Rust rows and the exit tests (`tools/machine.py`'s choice there) and 63
workers: steps 0 to 3, 6 and 9 passed — the stage-6 gate in 1220 s with all 290 rows of stages 1 to
6, the stage-7 gate in 1067 s with all 292 rows and the differential check, the fixpoint in 24 s,
the quickstart in 107 s, the archive `manytalk-0.1.0-windows-x86_64.zip` in 9 s —; step 8 failed as
intended before the version's bump, step 5 on the baseline's stale commit (as on every machine until
WS-P2.3's baseline) reading "not the release machine (D39)", and steps 4 and 7 on two Windows
findings of the tools, fixed and confirmed there (all 13 browser legs, the tools' 358 tests). The
stage-6 soak costs 4.25 s a seed there, at 63 workers, against 0.86 s on the release machine at 15.
The candidate's 1000-seed run should take about 4 to 4.5 hours (ADR-024 "Implementation notes of
slice N2.1").

| Step | What runs | Covers | Limit |
|---|---|---|---:|
| 0 | `python3 -B tools/third_party_notices.py check` first, the third-party notice's list against the toolchain for the host target (slice WS-K48; D154), so that a toolchain the list is not for fails here and not at step 9; `cargo build --release -p manytalk`, the same with `--features fault-injection` into `target/fi`, with `--features level0-trace` into `target/l0t`, with `--features copier-oracle,gc-log` into `target/oracle` and with `--features barrier-verify,heap-verify,frozen-verify` into `target/barrier-verify` (unless `--no-build`); `manytalk build corpus -o DIR/kernel.mtimage` | the release binaries — the recorder's, never shipped, for step 1c's trace check (ADR-028 K.2), since slice WS-H6.2 the oracle's, never shipped, `Copier` beside the parallel copy with a record per collection, for step 1d's comparisons (ADR-032 A.2), and since slice WS-FC4 the verifying binary, never shipped, `scripts/check.sh`'s, for step 1d's verifier runs (ADR-033 B.8, G.8; ADR-034 E.4) — and a fresh image, never a stale `build/kernel.mtimage` | 3600 s each build, 600 s the image |
| 1 | `scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build`; since slice WS-J5a beside it `manytalk test --image DIR/kernel.mtimage --parallel --jit off --seeds 1..min(N, 100) --test-budget 100` over the soak's selection (`stage6-soak-jit-off`), then the fault-injection build's `manytalk test --image DIR/kernel.mtimage --parallel --jit off --seeds 1..min(N, 100)` over the fault-injection soak's selection (`stage6-soak-fi-jit-off`) | every row of stages 1 to 6 over N seeds under both executors, the exit tests, the model check ("The stage-6 gate"), its soaks with the JIT, the default; it writes the matrix only in a run over at least 1000 seeds, the gate's count, and runs with `--dry-run` below that; both soaks' selections under the interpreter ("The gate with the JIT on") | 3600 + 24·N s; 1800 + 12·min(N, 100) s the soak with `--jit off`, 1800 + 3·min(N, 100) s the fault-injection soak |
| 1b | `scripts/stage7-gate.sh --seeds N --out DIR/stage7 --no-build --skip-stage6 --stage6-out DIR/stage6` | restricted Level 0 (ADR-022 K.4, slice WS-D8.2): the suite and the stage-6 soak's selection under `--level0` on both executors, the two stage-7 rows, the differential check against step 1's runs without the flag, the exit tests and the model check of the slot protocol ("The stage-7 gate"); `--dry-run` below 1000 seeds, as step 1; should ADR-022 G.5 remove the flag, the step goes with it (A.4) | 3600 + 32·N s |
| 1c | `scripts/stage8-gate.sh --seeds N --out DIR/stage8 --no-build --skip-stage7 --stage7-out DIR/stage7 --stage6-out DIR/stage6` | broader Level 0 (ADR-028 N.4, slice WS-D9.3): the suite and the stage-6 soak's selection under `--level0=broad` on both executors, the eight stage-8 rows, the differential check against step 1's runs without the flag, the recorder's trace check, the exit tests and the model check of the chain's protocol, every row of stages 1 to 8 over the files of steps 1 to 1c ("The stage-8 gate"); `--dry-run` below 1000 seeds, as step 1; should ADR-028 L.5 remove `broad`, the step goes with it (A.5) | 3600 + 32·N s |
| 1d | `python3 tools/gc_checks.py heap-tests`, `manytalk test --gc-threads K` under both executors per count K, the same under `MANYTALK_GC_STRESS=2000`, `tools/gc_checks.py aligned` over the suite and the fixpoint, `tools/gc_checks.py determinism` under the heap rule and a fixed heap 3 MiB above the image (`--heap-fixed`, the image's bytes rounded up to a MiB and 3 MiB: 20M for 0.6.0's kernel image; 16M until slice WS-FC2b), and the oversubscription soak, at the machine's counts (`tools/gc_checks.py counts`); since slice WS-RC1 the compaction's, since slice WS-FC4 the comparisons and determinism tests at `--gc-frozen-code on` and `off` and the verifying binary's four runs | the collector's correctness checks (ADR-032 G.4, slice WS-H6.2) that steps 1 to 1c and 7 do not run: `cargo test -p mt-heap` at every count, the image suite under both executors at every count, GC stress at the cores less one, the aligned comparison against the oracle, C.3's determinism test, and an oversubscription soak with more copy threads than the machine has logical processors ("The collector's checks" below) | 1800 s the heap's tests, the comparisons and each determinism test, 900 s each suite, 1200 s each stress, 1800 + 60·min(N, 100) s the soak |
| 2 | `manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel` | the bootstrap fixpoint over the whole corpus (ADR-021 B.4, WS-B6.3), 0 differences, about 20 s; since slice WS-J5a with the JIT, the default, and again with `--jit off` (`fixpoint-jit-off`) | 1800 s each |
| 3 | `manytalk test --image DIR/kernel.mtimage --filter Conformance-Statement --coverage -o DIR/statement.json`, the same with `--parallel`, each again with `--level0` (`statement-level0.json`, `statement-parallel-level0.json`) and with `--level0=broad` (`statement-broad.json`, `statement-parallel-broad.json`), since slice WS-J5a with `--parallel --jit off` (`statement-parallel-jit-off.json`) and the check of the JIT's default (`jit-default`, above), then `python3 tools/spec_matrix.py --check` | the statement's tests under both executors without the flag and with either form (ADR-022 A.3, K.4; ADR-028 N.4), under the parallel executor with the JIT, the default, and without it, and the statement's rows against the matrix (above) | 600 s each, 120 s `jit-default` |
| 4 | `python3 tools/browser_legs.py --manytalk ./target/release/manytalk --image DIR/kernel.mtimage --out DIR/browser --leg-limit 600 -- '' --two-tabs --actor-cycle --regions --attempts --edit --inspect --reload --busy --cancel-evaluation --takeover --cancel --workers --menus --system --disk --wait --restart --agent --localhost --removing --renaming` | the browser checks (ADR-021 D.9), every leg of `tools/browser_check.py` — since WS-D8.2 with the durable sessions' four legs of slice WS-E9.0 (D42), since WS-E9.2 its `--cancel` (D37, question 6, cut for 0.1) and `--workers` (D43), since WS-E10.1 `--menus` (the browser's pane menus), since WS-E10.2 `--system` and since WS-MV5 `--disk`, and `--wait` (an evaluation that waits at its error, D243), `--restart` (a page that outlives its server), `--agent` (an agent beside the page, and a read-only second server), `--localhost` (a page opened at localhost is at 127.0.0.1), and `--removing` and `--renaming` (the questions before the variables of a class change, D274) —, each against a throw-away server of its own, below; `--no-browser` skips the step | 600 s and 600 s per leg |
| 5 | `python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md` (and `--with-benches` when the gate has it) | the §34.4 baseline present and measured on this tree, the two ratified numbers and the administrator's target as checks (ADR-021 E.1, E.3, E.6; D37, question 3), below; `--with-benches` reruns the scaling with `--brackets off` since slice WS-D9.3 (ADR-027's kit finding 7, ADR-028 M row 4d), and with the JIT's setting stated, the arm the checks bind for the tree's release: `MANYTALK_JIT=on` from 0.9 on (D206, slice WS-R090), D38's at 2.5× in the 0.9 series (D208), `MANYTALK_JIT=off` in the 0.8 series, D38's at 2.5× there (D172, slice WS-J5c); the 0.8 series' patches keep 0.8.0's baseline (the administrator's decisions D182 and D198), and so do 0.9.0 to 0.9.3 (D207, D213, D215, D217); 0.10.0 has one of its own (D241). Where a release keeps an earlier one, the commit item's "re-measure" is the step's expected failure, accepted when it is the only one and the rerun on the candidate holds every check | 120 s (3600 s with `--with-benches`) |
| 6 | `scripts/quickstart-check.sh` | the README quickstart on a clean machine (ADR-021 G.5 as amended), below | 1800 s |
| 7 | `scripts/check.sh` | fmt, build, test, clippy, doc, `lint`, the matrix with the statement's check, `docs_check.py`, `cli_doc_check.py`, `architecture_check.py`, `web/embed.py --check`, the tools' tests | 3600 s |
| 8 | the release's version, `0.11.0` (remote objects and loans of parts, the integrator's decision D262; before it `0.10.2`, D260, and `0.10.1`, D258, the 0.10 series' patch releases, `0.10.0`, the changes to the Foundation, D241, `0.9.3`, D217, `0.9.2`, D215, and `0.9.1`, D213, `0.9.0`, the release of image format 2, D198 (2), D201 and D204, `0.8.2`, the 0.8 series' second patch release, D198, `0.8.1`, the first, as the administrator's decision D181 chose it, `0.8.0`, ADR-036 F as the administrator's decision D164 (2) chose it, `0.7.0`, ADR-035 I as the administrator's decisions D136, question 4, and D153 chose it, `0.6.0`, ADR-033 H.3 as the administrator's decisions D136 and D148 chose it, `0.5.0`, ADR-034 F.3 as the administrator's word of 2026-11-20 chose it, `0.4.0`, ADR-032 H as the administrator's decision D94, question 11, chose it, `0.3.0`, ADR-028 P.1 as D74, item 9, and D76 chose it, `0.2.2`, ADR-027 E (a) as D69 chose it, `0.2.1`, ADR-026 D (a) as D62 chose it, and `0.2.0`, ADR-022 M.1 as D47 amends it), against `Cargo.toml`'s workspace version, `manytalk --version` and `grep '^## [0.10.1]' CHANGELOG.md` | the workspace version, the version line `manytalk 0.10.1 (image format 4, bytecode 2, runtime layout 16)` (format 3 and layout 14 since 0.10.0; the check reads the version, whatever the three numbers) and the CHANGELOG's `## [0.10.1]` heading — failing until the round sets the version and cuts the section (slice WS-FCH; ADR-021 G.6; D241), as J.1 intends | 60 s |
| 9 | `scripts/package.sh --out DIR/package --no-build` | the archive of step 0's binary (ADR-021 G.1, WS-H1.1) with its SHA-256, and its smoke test inside the script: unpacked, `./manytalk --version`, `./manytalk run --eval '3 + 4'` with the image found next to the executable, `./manytalk verify corpus kernel.mtimage`, since slice WS-K48 the third-party notice beside `LICENSE`, written for the binary (D154); the summary names the archive's size and digest | 1800 s |

**The browser step and the session token** (step 4, `tools/browser_legs.py`). Every leg gets a
throw-away server of its own — the release binary serving the gate's fresh image as `manytalk serve
--image DIR/kernel.mtimage --port 0`, standard input a pipe, in a process group of its own —, so
that no leg meets what another left behind (`--actor-cycle`'s deadlocked actors, `--regions`' bound
shared region, `--inspect`'s keeper actor) and no verdict depends on the legs' order; the URL is
read from the server's `serving http://127.0.0.1:<port>/?token=…` line and given to
`tools/browser_check.py` as its argument — never printed: the step's log shows `<the URL, not
shown>` where the URL would stand, every leg's output and its server's standard error
(`DIR/browser/serve-<leg>.err`) pass through a redaction of every `token=…` (and of the token
itself), the summaries saved as `DIR/browser/<leg>.json` are the redacted ones, and the gate redacts
`token=…` in every step's log once more after the step. `MT_DEVTOOLS_PORT` passes through to Chrome.
Each leg runs in a process group of its own under 600 s, its screenshot `DIR/browser/<leg>.png`, and
passes by its summary — `browser_check.py`'s exit status says nothing about the checks —: the
default leg when it connected and stayed connected, opened on the Browser, answered `3 + 4` with `7`
and the transcript's text, the **Do it** click with `42`, reported `1 / 0` as an error, and its
`actors.ok` and the system browser's definition, heading and source held; a flagged leg when its
section of the summary (`two_tabs` for `--two-tabs`) has `ok` true and, where it reports one,
`complete` true; every leg with no `error` and no console problem. A flag `browser_check.py`'s
`main` does not offer yet is **not built yet** and fails the step, as step 2's guard did while the
fixpoint was unbuilt (`--inspect` was, until WS-E8.3 merged). After its leg each server gets a
`stop` line and, should it not end within 10 s, its process group a TERM and a KILL; a TERM to the
driver — the gate's limit — stops the running leg and its server first.

### The collector's checks (step 1d)

ADR-032 G.4 names the release gate's correctness checks of the parallel copy; step 1d (slice
WS-H6.2) runs those that the stage gates (steps 1 to 1c) and `scripts/check.sh` (step 7) do not.
**The counts are the machine's**, never a constant: `tools/gc_checks.py counts` reads
`tools/machine.py`'s facts and answers the copy-thread counts — 1, 4, 8, the cores less one and,
where that is more, the logical processors less one —, the cores less one and twice the logical
processors: `1,4,8,15 15 32` on the release machine (16 cores of one thread each), `1,4,8,63,127 63
256` on the administrator's Windows machine (64 cores, 128 logical processors). Every part that
names a copy count runs with `MANYTALK_GC_EAGER=1`, the session's test knob that creates the copy
threads with the heap: below 32 MiB live they are otherwise not made, and the image's heap lies
below it. Each part is a step of its own in the summary, under its own limit, with its log, wall
time and peak; the lines `tools/gc_checks.py` prints, `gc_checks: …`, are repeated there.

| G.4's check | Where it runs |
|---|---|
| `cargo test -p mt-heap` at 1, 4, 8 and 15, and 63 and 127 on the administrator's machines | `gc-heap-tests`: `tools/gc_checks.py heap-tests --counts …`, `cargo test -p mt-heap` with `MT_COPY_COUNTS` set to the counts and the stage gates' test threads — the copy against its oracle (`copy_tests`) and `tests/properties.rs`' `at_every_count` at every count, the other tests once —, in the test profile with its debug assertions, as G.4 names it (step 7 runs the same at 1, 4, 8 and 15); since slice WS-K84's review the three tests of the shadows' run chain left out (`--run-chain skip`) and run alone after the lanes, at every count, one at a time (`gc-heap-run-chain`, `--run-chain only`): each holds a slide that had its threads side by side to n ÷ T + k + 64 and fails when no slide in 10 s ran within it, which the lanes' load may not grant at 15 threads |
| the image suite under both executors at those counts | `gc-suite-reference-K` and `gc-suite-parallel-K`: `manytalk test --gc-threads K`, the parallel executor at its default workers, whose stopped workers take the seats before any copy thread |
| GC stress at the cores less one | `gc-stress-reference` and `gc-stress-parallel`: the suite under `MANYTALK_GC_STRESS=2000` at `--gc-threads` the cores less one |
| the aligned comparison against the oracle | `gc-aligned-suite` and `gc-aligned-fixpoint`: `tools/gc_checks.py aligned`, below |
| C.3's determinism test, under the rule and under `--heap-fixed` | `gc-determinism-rule` and `gc-determinism-fixed`: `tools/gc_checks.py determinism`, below |
| the restore test | inside `gc-heap-tests`: `restore_at_a_different_base_is_identical_up_to_relocation` of `tests/properties.rs`, its save and its relocation at one thread, at every count of its heap's collections; and step 7 |
| the model check of the job slot, the seats and the phases' end | step 7: `scripts/check.sh`'s `cargo test` runs `crates/mt-conformance/tests/copy_model.rs` whole, no bound left out |
| an oversubscription soak with more copy threads than cores | `gc-oversubscribed`: the stage-6 soak's selection under the parallel executor over seeds 1..min(N, 100) at `--test-budget 100`, under `MANYTALK_GC_STRESS=2000`, at `--gc-threads` twice the logical processors — 32 copy threads on the release machine's 16 processors, 256 on the administrator's 128 —, so that copy threads holding work are preempted in every phase |
| the stage gates 6 to 8 at 1 000 seeds on both machines | steps 1, 1b and 1c at the gate's 1 000 seeds |
| an independent review of the copy and its termination | before WS-R1P.1 merged (ADR-032's notes of slice WS-R1P.1); no step |

**The aligned comparison** (`tools/gc_checks.py aligned`; A.2): the oracle build of step 0
(`target/oracle`, `copier-oracle` and `gc-log`, never shipped) runs the program twice with `Copier`
(`MANYTALK_GC_THREADS=0`) and once with the parallel copy at each count, every run at once, under
the reference executor and `MANYTALK_GC_STRESS=10000`. Each collection's record is compared: its
cause, the words the mutators carved since the last one (the first one's left out: they start at
the load's top, which the oracle's own copy lays out), the words it copied, and the weak slots,
ephemerons and Symbols it cleared. Every run must pass, the oracle must repeat every one of its
collections, and every count must give the oracle's collections, their number included. The
programs are the fixpoint over the corpus and the image suite at seed 1 **less the tests whose
allocation depends on time or on the run's own settings**: with those that read the time the
oracle's two runs and the counts' parted from run to run at collections 501 and 957 of about 1 150
on the release machine — where slices WS-R1P.1 and WS-R1P.2 compared up to the parting —, and two
runs of the oracle could agree by chance where a count's did not. Left out (`--exclude`): the two
tests that time themselves by the wall clock less the collections' pauses —
`MethodCompilerTest>>testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime` and
`ParserTest>>testLongLiteralsParseInTimeLinearInTheirLength` — and the classes `HttpServerTest` and
`ToolSessionTest`, which serve over sockets and drive the web tools' sessions in real time. Since
slice WS-K26 also the one test whose allocation depends on the run's own settings,
`InspectorPrimitivesTest>>testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange` (slice
WS-E10.2): it sets the copy threads and requests a collection only where the run copies with
threads, and sets the compaction to `always` and requests one only where the run does not start
under `never` — in the counts' runs, never in the oracle's —, so with it every count parted from
the oracle at that test's first collection in both forms, while the oracle repeated itself. Since
0.5.0's release gate also the class `McpEndpointTest` (slice WS-MC1a), whose helpers serve the
endpoint slice by slice, parking a millisecond after an idle slice and looping on the monotonic
clock: with it the oracle's two runs parted at collection 991 of 1 172 on the release machine.
Since slice WS-FC2b also the class `McpHttpTest`, whose allocations depend on wall time: 0.6.0's
gate on the administrator's Windows machine parted at 127 copy threads from collection 1159;
`testALegacyCancelEndsItsExchangeWithoutAWord` polls `serveSlice` with a 10 ms sleep (proved),
and `testALegacySessionAnswersTheEndpointsElicitationByAPost` is placed there by the collection
counts (not proved); without the class every run agreed over every collection on the release
machine (the oracle, 1 and 15 threads, the region on and off). Since 0.8.1's gate also
`RandomTest>>testNewDrawsFromTheSystemsEntropy` (slice WS-L1a): `Random new` seeds from the
operating system's entropy, so its allocation differs from run to run — the oracle's two runs
parted at collection 1117 of 1 509 in three of the gate's four aligned suites on its candidate;
without it every run agreed over every collection, three times. Since 0.10.0's rehearsal also
`Example55RuleWithAnEffect`, whose rule draws from the entropy on purpose. Since 0.11's rehearsal on a
busy Mac also the classes `NetConnectTest`, whose connections are ready at once or after a wait, and
`NetSecureTest`, whose handshakes draw random keys: the counts parted from the oracle at collection
2692 or 2693 of 2 708, at one copy thread too, and in two of six repeats the oracle from itself. Run
alone with a collection every 300 steps, each of the two parted from itself in some of 60 runs, and
their neighbours `NetSocketTest`, `SystemDataTest`, `SystemTrustTest` and `SystemClockTest` in none.
Every other test takes a
seeded `Random` or the clock, so that a seed repeats itself.
`manytalk test` selects by substring and excludes nothing, so the tool selects every other test
class of the corpus by `--filter Package.Class>>`, and the other tests of a class with an excluded
one by name;
an exclusion the corpus no longer defines is an error, so a rename is noticed. Should a new test
make the oracle's runs part again, the step says so — "the oracle does not repeat itself" — and
names the collection: a test to leave out, not a finding about the copy. A test that branches on
the run's settings shows otherwise: the oracle repeats itself and every count parts from it at the
same collection. That is a test to leave out only once runs show it — with it left out, every
collection equal in both forms —; until then it may be a finding about the copy or the compaction.

**The determinism test** (`tools/gc_checks.py determinism`; C.3): the stage gates' interleaving rows
over reference seeds 1..300 (the stage-6 gate's `interleaving_filters`), each seed a process of its
own with a gc-log and a results file, four times: at one copy thread twice, at the cores less one
and under the count-up, half the logical processors' processes at once. Every seed must repeat
itself at one thread, and give at the cores less one and under the count-up the same collections
(cause, carved, copied, weak, ephemerons, Symbols) and the same results, checkpoint traces included.
It runs under the heap rule with `MANYTALK_GC_STRESS=1000` (at the default ceiling no collection
falls in those runs, slice WS-R1P.3) and under a fixed heap of the image's bytes in KiB and 3 MiB
above (`--heap-fixed 21722K` for 0.8.1's kernel image of 19 098 512 bytes; slice WS-FC2b, in KiB
since 0.8.1's gate): small enough that every run collects once or twice a seed — twice at 20M on
0.6.0's image, as 16M did on 0.5.0's — where a constant fell behind the corpus (16M is below
0.6.0's image) or, larger, let no collection fall (24M, 32M), which `tools/gc_checks.py` refuses as
an empty comparison. Until 0.8.1 the bytes were rounded up to a MiB first, 3 to 4 MiB above the
image: 0.8.1's gate on its candidate ran at 22M, 3.79 MiB above, and no collection fell in any
seed. Where the image cannot be read the gate falls back, silently, to a 17 MiB image's size,
20480K, which a dry run, building nothing, always lists.

**The sliding compaction's checks** (ADR-034 E.4; slice WS-RC1): step 1d runs the parts above once
more with every collection compacting (`--gc-compact always`) — `gc-stress-reference-compact` and
`gc-stress-parallel-compact`; `gc-aligned-suite-compact` and `gc-aligned-fixpoint-compact`, the
counts' runs compacting while the oracle's `Copier` copies, each record a compaction (its to-space
top its live words); `gc-determinism-rule-compact` and `gc-determinism-fixed-compact`, a fifth run
of each seed copying at one thread that must fall at the compactions' collection points with
their results and traces (A.8); and `gc-determinism-restricted-compact` and
`gc-determinism-broad-compact`, `Conformance-LevelZero` under each Level 0 form, whose compactions
take the cores less one while its copies keep one thread (question 7) —, while `gc-heap-tests`
runs the compaction against the layout oracle at every count and step 7 `compact_model.rs`.

**The frozen code region's checks** (ADR-033 stage C, G.8, H.3; slice WS-FC4). The serial oracles
know the region since slice WS-FC4 — `Copier` and the layout oracle leave a reference into it as
it is, take its outward list among the roots and keep a key, a weak referent and a Symbol in it as
reached, as the parallel copy and the compaction do —, so every aligned comparison and every
determinism test above, copying and compacting, runs with the region formed (`--gc-frozen-code
on`, the setting that ships, D136), the oracle's runs too, and once more without it
(`--gc-frozen-code off`, the opt-out), the same part with `-off` after its name and its directory
(`gc-aligned-suite-off`, …, `gc-determinism-broad-compact-off`): `tools/gc_checks.py` states the
setting on every run and never lets one inherit the variable from the environment. The parts that
run the release binary without the option (the suites, GC stress, the soak) run its default. And
the verifying binary of step 0 (`target/barrier-verify`: `barrier-verify`, `heap-verify` and
`frozen-verify`, since slice WS-DV with the debug assertions, never shipped) runs `scripts/check.sh`'s verifier runs at the machine's counts,
the image suite under `MANYTALK_GC_STRESS=10000` with the region formed, its write guard in every
physical store and after every collection the region verifier, the heap verifier and the store
site's comparison: `gc-verify-reference` (the reference executor), `gc-verify-workers` (the
cores less one workers) and `gc-verify-compact` (the same under `--gc-compact always`), and
`gc-verify-compact-off` without the region; their copies at the cores less one threads.
`gc-heap-tests` runs `mt-heap`'s `frozen_tests` at every count: `Copier` against the parallel copy,
the layout oracle against `Copier` and the compaction against the layout oracle on a heap whose
load formed the region.

**Slice WS-H6.2's rehearsals** (2026-11-15, untimed: data; the step alone, through the gate's own
step runner with step 0's release and oracle builds and image, `--seeds 100`). Every part passed on
both machines. On the release machine (10:55 to 11:08, under the measuring lock) the step took
775 s: the heap's tests 28 s (133 passed, 1 ignored), each suite 27 to 29 s, GC stress 32 and 33 s,
the aligned comparison of the suite 27 s — the oracle repeating all 947 collections and every count
copying the same 1 556 869 529 words in them — and of the fixpoint 99 s (2 902 collections,
5 824 916 360 words), the determinism test 52 s under the rule (300 seeds, 13 976 collections and
18 900 traces at one thread) and 25 s under the fixed heap (600 collections), and the soak 255 s
(seeds 1..100 at 32 copy threads, 903 passed, 130 skipped). On the administrator's Windows machine
(a clone of the branch from a bundle, detached through WMI, 10:39 to 11:05; 47 test threads) the
step took 1 484 s: the heap's tests 27 s (139 passed at 1, 4, 8, 63 and 127, 1 ignored), each suite
32 to 34 s, GC stress 47 s each, the aligned comparisons 49 and 173 s — the same collections and
words as on the release machine at every count —, the determinism tests 39 and 18 s with the same
counts, and the soak 755 s at 256 copy threads. At 63 and 127 a collection was now and then copied
by one or two threads fewer than offered, a seat not taken in time, as slice WS-R1P.2 read.

### The baseline check

`tools/baseline_check.py [RESULTS.md] [--repo DIR] [--with-benches] [--bench-output FILE] [--lock
FILE] [--quiet-wait S] [--this-machine MODEL:P:E]` (step 5; ADR-021 E.1, E.3, E.6, J.1; slice
WS-D7.2; item 5 slice WS-D8.1, item 6 slice WS-J5b, item 7 slice WS-J5c) reads the §34.4 baseline
section of `crates/mt-conformance/benches/RESULTS.md` under a **contract** that P1.1's pass and
P1.3's release-candidate pass satisfy:

1. **The section** is the *last* level-2 heading whose text contains `§34.4 baseline` (P1.1's `##
   The §34.4 baseline, pass 1 (M7.0 base 4ff745d)`, E.3's `## ManyTalk 0.1: the §34.4 baseline`), up
   to the next level-2 heading; headings inside fenced code are not the document's.
2. **The commit** it was measured on: one line before the section's first `###` heading beginning
   `**Commit:**` with the hash in backticks (`` **Commit:** `4ff745d` (the M7.0 base) ``), or else
   the one hex word of 7 to 40 digits inside the heading's parentheses. It must resolve, be an
   ancestor of `HEAD`, and `git diff <commit>` against the working tree must list no change to
   `**/*.rs`, `**/Cargo.*`, `corpus/` or `web/`, Markdown excluded (`RESULTS.md` lies under
   `crates/`); otherwise the check says **re-measure** and fails. The benches' own `.rs` files
   count, so the release candidate's pass names the candidate itself. A release that keeps an
   earlier baseline by the administrator's decision — 0.8.1 and 0.8.2 (D182, D198), 0.9.0 to
   0.9.3 (D207, D213, D215, D217), 0.8.0's in each, and 0.10.1 and 0.10.2 (D258, D260), 0.10.0's — fails this item and this item alone,
   as expected, and its rerun of the three checks (`--with-benches`, item 7) must hold; the tool
   knows no exception, the gate's reader compares the one failure with the decision.
3. **The categories**: a table whose header's first cell is `§34.4 category`, one row per category
   of E.1, its first cell beginning (case aside, emphasis stripped) with `explicit scheduling
   overhead`, `context establishment`, `ownership checks`, `transaction tracking`, `speculative
   bookkeeping`, `conflict recovery`, `fallback progress`, `result and failure publication` or
   `garbage collection`. A row is **empty** — a failure — when no cell after the first holds more
   than a dash, or when a cell holds `PENDING`, `TODO` or `TBD`; the `fallback progress` row must
   say `not applicable` (Level 0 is disabled, A.2; since M8 the baseline is the one measured with
   `--level0` off, the flag's numbers in a sibling section whose heading does not name it, ADR-022
   G.1).
4. **The checks**: a table whose header's first cell is `check` with a column `measured`, with a row
   whose first cell contains `10 µs bodies outside a transaction` (at least 8× on 15 workers,
   ADR-018 G.5, ratified), one with `100 µs bodies inside one transaction` (at least 7×, ADR-020
   Q.2, ratified) and one with `10 µs bodies inside one transaction` (at least 5×: the
   administrator's target of M4 parity, 8× by D37 question 3, was not reached, and by D38 the value
   measured after slice A11.4, 6.04×, is 0.1's check, less the margin the ratified checks keep; at
   least 2.5× in the 0.8 and 0.9 series, item 7); the number is the first `N.NN×` of the `measured` cell.
   Each is reported as a check, and a missing row or a number under its criterion fails. Since slice
   WS-P2.1 (ADR-022 J row 2) a column whose header begins with `warm` — the same check measured
   warm, `family_costs --only scaling --warm`'s three operations in one process, the first discarded
   — is reported beside each check, its first `N.NN×`, and never checked: the criterion stays the
   cold number's (the administrator's decision D40, question 4; D46 kept D38's row at at least 5×
   cold).
5. **The machine** the checks bind (D39; ADR-022 J row 10): a paragraph before the section's first
   `###` heading that begins `**Machine:**` and names the release machine as the benches read it
   from `sysctl`, each key and its value in backticks — `` `hw.model` `Mac16,6` ``,
   `` `hw.perflevel0.physicalcpu` `12` `` and `` `hw.perflevel1.physicalcpu` `4` ``, the Apple M4
   Max of ADR-021 E.6 —; a section without one, with two, or with a key missing fails. The tool
   reads the same three keys where it runs (`--this-machine MODEL:P:E` stands in for them in a
   test) and says which machine it is on.
6. **The bodies' durations** (from 0.8 on; the administrator's decision D171, slice WS-J5b; §34.4,
   E.3, E.6): every checks table of a section whose heading opens with ManyTalk 0.8 or later (`##
   ManyTalk 0.8: …`; a version named later in the heading is not read), or opens with no version
   and names no milestone's base before M10, has a column whose header begins with `L` (the
   iterations per body chosen) and one, not the first, whose header begins with `body` (`body,
   µs`: the body's duration in the run whose `measured` number binds, its inline loop's ms × 1000 /
   K); a check whose `body` cell holds any number outside its nominal 10 or 100 µs ± 10 % — the
   shipped arm's and any other arm's or layout's beside it (`10.04 (9.97)`) alike, every arm being
   calibrated, and in every checks table of the section (a table per arm, in any order) —, or that
   records no L or no duration, fails, the report saying so plainly. The criteria read the last
   checks table, as before. Sections before 0.8 are read as before. Since the first hold on 0.8's
   candidate read a "10 µs" body — L fixed at 50 — at 0.51 µs under the JIT and 5.19 µs without it,
   `family_costs` chooses L per body and worker count before the timed runs, so that one body's
   median in the inline loop is the nominal duration within ±5 %, and prints L and `body, µs`
   beside each speed-up.
7. **The binding arm**, by series (ADR-036 F): the checks bind with the JIT **off** in the 0.8
   series (`MANYTALK_JIT=off`; the administrator's go/no-go, D172, slice WS-J5c: with the JIT on
   0.8.0 read G.5 at 7.20×), and with the JIT **on**, as the release ships, from 0.9 on
   (`MANYTALK_JIT=on`; the administrator's decision D206, slice WS-R090: since WS-J6 main meets all
   three with it). Two things are read, each in an arm of its own, and the report names both:
   - *the recorded section*, by the version its heading opens with (read as item 6 reads it; a
     heading without one as from 0.9 on). The criteria read the last checks table (item 4), so the
     section has one checks table, each `measured` cell with the binding arm's number first and the
     other arm's in parentheses (0.8.0's `10.19× (7.20×)`: the JIT off, then on); the criteria read
     the first `N.NN×`, and item 6 guards every number of the `body, µs` cell, both arms'. This is a
     convention the section's text states: the tool does not tell the arms apart, the column's header
     staying `measured` and a parenthesis meaning what the section says, as L1's did by D62;
   - *the bench's rerun*, by the release of the tree it runs on, the workspace version of
     `Cargo.toml` (without one the section's version): a release may keep an earlier baseline (D182),
     and its rerun binds in its own arm, not in the baseline's.

   **D38's check** is at least 5×, but for the series that `D38_BY_SERIES` in
   `tools/baseline_check.py` names, the one place that decides it, read by the same two versions: at
   least 2.5× in the 0.8 series — a heading that opens with ManyTalk 0.8 (`## ManyTalk 0.8: …`, `##
   ManyTalk 0.8.1: …`) or a tree of that version — by D172 as amended, D38's own rule: the bench row
   that `--with-benches` reruns read 2.93× with the JIT off on the candidate, its runs 2.85 to 3.08×
   (the cold doits 3.02×); less D38's margin, about 0.83 (5× under 6.04× at 0.1), that is 2.43×,
   rounded to the half: 2.5×. A known limit whose cause the CHANGELOG and ADR-021's and ADR-036's
   notes record. At least 2.5× in the 0.9 series too, read with the JIT on (the administrator's
   decision D208, slice WS-R090; WS-P15 read 3.43×), in the 0.10 series (D242) and in the 0.11
   series (D263): 5× stays an open target, bound to no release. Every other series, and headings
   without a version, keep 5×, unless a new decision says otherwise.

`--with-benches` then reruns the regression rows — `cargo build --release -p manytalk` and
`MANYTALK_JIT=on cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling
--brackets off`, unbracketed since slice WS-D9.3 as the gate's choice (ADR-027 C.2's brackets nearly
doubled the step, the kit's finding 7; ADR-028 M row 4d), the section's readings before and after
it still marking a disturbed run, and since slice WS-J5c in the binding arm of the tree's release
(item 7; `MANYTALK_JIT=off` on a tree of the 0.8 series): the bench's environment states that arm,
so that its header names it, and carries no other `MANYTALK_JIT*` setting of the caller's, nor
`MANYTALK_GC_STRESS`, `MANYTALK_GC_FROZEN_CODE` or `MANYTALK_METHOD_CACHE_SETS`, so that the shipped
settings of the collector and the method cache run — on a quiet machine (total CPU usage below 5 %, the second sample of `top -l 2 -n 0 -s 2`, waited for up to `--quiet-wait`,
1800 s) under the measuring lock: it waits while the lock file exists, polling every 2 s, creates it
with its pid inside and removes it afterwards (`--lock FILE`, else `$MT_MEASURING_LOCK`, else no
lock). The bench's 15-worker rows give the same three numbers (window 16 inside a transaction),
reported as checks against the same criteria on the release machine and as data elsewhere (item 5;
"Which machine the checks bind" below), each row's body duration guarded as item 6 says — a row
outside its nominal ± 10 %, or a table without the `L` and `body, µs` columns, fails on the release
machine —, from 0.8 on the header's JIT line (`` - JIT: `MANYTALK_JIT=on` … ``, which every
spawning bench prints since 0.8) naming the binding arm — an output naming another setting, the
unstated default among them, or without the line, fails on the release machine and is data
elsewhere —, and a run
the bench marked for its CPU readings is reported as marked; `--bench-output FILE` reads a saved
bench output instead of running it, and an output of `--warm` gives its table "The checks warm" beside the checks, never checked. Exit status 0 when
everything that binds here holds, 1 otherwise.
`tools/tests/test_baseline_check.py` runs the contract over fixtures in a temporary git repository
(both commit forms, the last section, a change under each measured path and none under Markdown, an
uncommitted change, a commit off `HEAD`'s history, every missing, empty or placeholder row, the
criteria, a heading inside a fence, the machine paragraph read across its lines, missing, doubled,
malformed or after the first `###`, the release machine and another — a different model or core
count, or keys that cannot be read — over the same saved bench output, and since slice WS-J5b each
check's body duration from 0.8 on, inside and outside ± 10 %, missing, and sections before 0.8 read
as before; since slice WS-J5c D38's row at 2.6× passing a 0.8 or 0.8.1 section and failing a 0.7,
0.9, 1.0 or unversioned one, its bounds at 2.5×, the bench's header naming the binding arm, another
or none; since slice WS-R090 each series' arm in the report and in the header, and 0.8's section on
a later tree, whose rerun binds in the tree's arm and at its criteria), parses a saved scaling
section, its rows' durations guarded, runs the rerun with the subprocess mocked to show that the
bench's environment states the arm and carries no other `MANYTALK_JIT*`, `MANYTALK_GC_STRESS`,
`MANYTALK_GC_FROZEN_CODE` or `MANYTALK_METHOD_CACHE_SETS` setting, holds the
tool's categories to E.1's table and the repository's section to the release machine.

**Which machine the checks bind** (the administrator's decision D39, 2026-10-28). The three
regression checks are the release machine's, as the baseline is (ADR-021 E.6 names the machine): on
another machine `--with-benches` reruns the rows, and what they read there is data, not the gate's
verdict. An Apple M3 Ultra reads D38's row at 4.3 to 4.9× on 15 workers, the family's serial
establishment binding it ("On a second machine" below; RESULTS.md's sections of slices WS-P1.5 and
WS-A11.6). **The rule in code** (ADR-022 J row 10, slice WS-D8.1): the last baseline section's
`**Machine:**` paragraph (contract item 5) names the release machine, and `baseline_check.py`
compares it with the machine it runs on, by the same three `sysctl` keys. On the release machine the
checks bind as items 1 to 4 say (`machine: Mac16,6, 12 performance and 4 efficiency cores (…): the
release machine, whose checks bind (D39)`). On another machine — a different model or core count, or
one whose keys cannot be read — the recorded checks still bind, being the release machine's own
numbers, while a rerun's three numbers are reported as data (`bench data …: 4.50× — data on this
machine, not the release machine (D39)`), failing nothing, and the step passes with the note "not
the release machine (D39)" on its closing line. The release gate's summary repeats the machine line
and the data.

### The quickstart check

`scripts/quickstart-check.sh [--warm] [--repo PATH|URL] [--commit REV] [--fresh-cargo-home]
[--keep]` (step 6; ADR-021 G.5 as amended at WS-H1.1's merge; slice WS-D7.2) proves the README's
quickstart on a clean machine, the README being the test's input:

1. In a fresh scratch directory (`mktemp`, under `$TMPDIR`), `git clone` the repository — a path or
   URL, by default this checkout's own — and `git checkout --detach` the commit, by default this
   checkout's `HEAD` (a commit the clone cannot see fails with that reason); a clone that already
   has a `target/` is refused. 2. The documented prerequisites: `rustup`, `cargo`, `python3` and
   `git` exist; `rustc --version` (in the clone, where `rust-toolchain.toml` chooses the toolchain)
   and `cargo --version` are recorded. 3. The recommended form of the amended G.5: `CARGO_HOME` the
   developer's (`$CARGO_HOME` or `~/.cargo`), read-only — `CARGO_NET_OFFLINE=true`,
   `CARGO_CACHE_AUTO_CLEAN_FREQUENCY=never`, and afterwards nothing new under its `registry/cache`,
   `registry/src` or `git/`: no crate downloaded or unpacked, and credentials never read —,
   `CARGO_TARGET_DIR` the clone's own fresh `target/`, `MANYTALK_IMAGE` and `RUSTFLAGS` unset.
   `--fresh-cargo-home` is G.5's alternative: a fresh `CARGO_HOME` in the scratch directory with the
   network allowed, where cargo reads the crates.io index once for the test-only `stateright`. 4.
   `tools/quickstart_check.py run` takes **the block**: the one fenced `sh` block between
   `README.md`'s `## Quickstart` and the next `## ` heading, every line not blank one command with
   its expected effect in a trailing `#` comment (a comment-only line runs nothing, a continued line
   is refused), the build a line whose program is `cargo`, the **serve line** the last line and the
   only one whose program is `manytalk` with the command word `serve`. Every line runs through
   `bash -c` in the clone — on Windows through PowerShell,
   `powershell.exe -NoProfile -NonInteractive` with the line as an encoded command, its status the
   native command's (ADR-024 C.2 item 4; slice WS-N1.2) —, in a process group of its own under its
   limit — 600 s for the build, 300 s for each `manytalk test` line (since WS-K44b, after 0.6.0's
   Windows gate: the suite takes some 140 s there), 60 s for every other line —, stopped whole
   when the limit passes, and its exit status must be 0. 5. Only the serve line's interaction is
   replaced: it starts with `--port 0` (replacing a port the line names) and a pipe as standard
   input; its `serving` line
   gives the port and the token; one `code.source` round trip (`Integer >> +` answers its source)
   and one `eval.evaluate` (`3 + 4` answers `7`) go over a WebSocket on `/ws` with the token — a
   client of the standard library, as `serve.rs`'s are of Rust's —; then `stop` is written to the
   pipe and the exit status must be 0. The URL and the token are never printed: the server's other
   output is shown with them redacted, and the token in it is a failure.

`--warm` clones nothing: the block runs in this checkout, reusing its `target/` (and writing its
`build/kernel.mtimage`), for round 3's rehearsals and for a README edit not yet committed. Exit
status 0 when every line passed, 1 otherwise, 2 for a bad argument; `--keep` keeps the scratch
directory. `tools/tests/test_quickstart_check.py` covers the block's extraction and its refusals
over fixtures (no heading, no or two `sh` blocks, a line without its comment, a continued line, no,
two or a misplaced serve line, quotes and `#` inside words), the serve line's detection and its
`--port 0`, the redaction, a line over its limit stopped with its process group, and the serve
interaction against a stand-in server speaking the WebSocket protocol — the round trips and the
stop, a wrong answer, a token leaked to standard error, a server that does not stop.

On Windows the clone, `CARGO_HOME` and `CARGO_TARGET_DIR` are handed on written `C:/…`, and `--repo`
takes the bundle the administrator's machine clones from (D52); the scratch directory is under
`$TMPDIR`.

### What `test_release_gate.py` checks

`tools/tests/test_release_gate.py` checks, with every run of `scripts/check.sh`, that the gate
parses and answers `--help`; that a dry run lists the thirteen steps, every one with its real
command and its limit, and creates nothing; that `--with-benches`, `--no-browser` and `--no-build`
change what J.1 says; that step 1b follows step 1 and reads its directory, step 1c follows step 1b
and reads both directories (slice WS-D9.3), and step 3 runs the statement without the flag and under
either form; that step 1d follows step 1c with every part at the machine's counts as
`tools/gc_checks.py counts` reads them, its oracle built in step 0, the stage gates' test threads
reaching its `cargo test`, its selections the stage-6 gate's verbatim and its soak's seeds N up to
100 (slice WS-H6.2; `tools/tests/test_gc_checks.py` checks the tool); that step 8's shell, run
against a stand-in binary, `Cargo.toml` and `CHANGELOG.md` in a scratch tree, passes on `0.11.0`
everywhere and fails on each of the three wrong; that the four runs with `--jit off`, and only
they, are listed with their commands, the fault-injection soak's selection the stage-6 gate's
verbatim, and step 3's check of the JIT's default, its shell run against a stand-in binary
and a stand-in `rustc` naming the host, passes where the default compiled on a host the JIT compiles
on and where it did not elsewhere, and fails where the default compiled nothing on such a host,
where it compiled elsewhere, where the reference executor or `--jit off` compiled, and where a run
printed C.1's notice (slice WS-J5a);
that the browser flags follow D37 with WS-E9.0's four legs and a flag `browser_check.py` does not
offer is listed as not built yet; that no stub or guard is left; that the statement's filter selects
the statement's tests; and that the session token never reaches a log — step 4's driver, run against
a stand-in server and a stand-in browser check that both print the URL, shows neither the URL nor
the token in its output, its saved summaries or the server's log, and the gate's own redaction of a
step's log turns every `token=` value into `…` —; that `--test-threads` reaches steps 1, 1b and 1c,
as the machine's choice does, and a count that is not positive is refused; that the Windows step runner
— the script's own `record` and `run_step`, run through the branch `MT_PLATFORM=windows` takes —
reports a step's status, the limit's 124 and the tree's peak and redacts the step's log (slice
WS-N1.2); that the phases run in their order, step 0's builds and phase B's five lanes side by side,
the stage gates' runs with the memory token and their judging without it, step 1d's heap tests
taking it, and the summary in J.1's order whatever order the lanes ran (slice WS-K22); and the
driver's verdicts over the summaries' shapes.

**Slice D7.1's rehearsal** (2026-10-23; base main 86f2c41 with the slice, on a quiet machine):
`scripts/release-gate.sh --seeds 1 --no-browser --no-build --out <scratch>` took 551 s and exited 1,
as the frame intends until the slices land: steps 0, 3 and 7 passed (`check.sh` in 374 s), step 1
— the stage-6 gate, 176 s — passed every step but its two ingestion gates, which met the one
unfinished stage-1 row `R-1-01` (`missing` before the merge of C8.0, `planned` after it until
WS-A11.1 builds its second leg), step 8 failed on the CHANGELOG's missing `## [0.1.0]` heading, step
4 was skipped and steps 2, 5, 6 and 9 reported "not built yet"; the numbers are in ADR-021's
"Implementation notes of slice D7.1", with the run after the merge of C8.0.

**Slice D7.2's rehearsal** (2026-10-27; the slice's final tree on main 2fbb428, `MT_DEVTOOLS_PORT`
9346, a machine other slices' runs kept busy): `scripts/release-gate.sh --seeds 100 --out
<scratch>` took 1399 s and exited 1 for the three failures the round's state predicts — step 4's
`--edit` leg, whose class-header half (`edit.complete`) is WS-E8.2's; step 5, `RESULTS.md` having no
§34.4 baseline section until P1.1's pass merges (and then "re-measure" and the administrator's
target under 8× until P1.3 measures the release candidate after A11.2); step 8, the CHANGELOG's `##
[0.1.0]` until round 3 —, every other step passed: the stage-6 gate as a dry run with every one of
its steps green (560 s, 66.5 GB peak: stage gate 5 all 236 rows, stage gate 6 all 286, the soak's
927 tests over parallel seeds 1..100 in 232 s), the fixpoint (6008 methods, 0 differences, 24 s),
the statement under both executors, six of the seven browser legs (`--inspect` and `--attempts`
among them; seven throw-away servers, each stopped by its `stop` line with status 0), the quickstart
on a fresh clone (61 s), `scripts/check.sh` (683 s) and the archive (7 506 530 bytes, its smoke test
passed). No log held a session token. The table is in ADR-021's "Implementation notes of slice
D7.2".

**At M7's close** (integrator, 2026-10-28; main 36770fa, pushed).
`scripts/release-gate.sh --seeds 1000 --with-benches` passed every step in 1 h 44 min: the stage-6
gate in 4 925 s (the soak's 931 tests over 1000 parallel seeds in 3 190 s; all 236 rows of stages 1
to 5 and all 286 of stages 1 to 6), the fixpoint (6 322 methods, 7 093 blocks, 0 differences), the
statement, the seven browser legs, the baseline with its three checks rerun (9.68×, 8.64× and
5.41×, a run marked by another slice's load), the quickstart on a fresh clone (73 s),
`scripts/check.sh` (893 s), the version and the archive (8 106 101 bytes). The first run over 1000
seeds, on 4f3c8d6, had failed two steps, each a finding fixed since: the soak's slow seeds in one
test (WS-K8) and the archive's links to `RESULTS.md` (1d87455). No log held a session token. The
table is in ADR-021's "Verification at M7's close".

**On a second machine** (2026-10-28; slice WS-P1.5, the administrator's request before the tag
`v0.1.0`): a clean installation from GitHub on the second Mac, an Apple M3 Ultra (32 cores, 24 of
them performance cores; 512 GB; macOS 27.0) that had never built ManyTalk — `git clone` of the
release tree 36770fa, then the README's Quickstart line by line as written, every line exit status 0
in 78 s (the build 9.1 s, the suite 32.9 and 34.1 s, `serve` stopped by its `stop` line) — and there
`scripts/release-gate.sh --seeds 1000 --with-benches`, with the second Mac's own Chrome on DevTools
port 9341 and its own measuring lock, in 1 h 55 min. Every step passed but step 5 — the stage-6 gate
in 5 651 s (the soak's 931 tests over 1000 seeds on 31 workers; stage gates 5 and 6 with all 236 and
286 rows), the fixpoint, the statement, the seven browser legs, the quickstart on a fresh clone,
`scripts/check.sh`, the version and the archive with its smoke test —, and step 5 failed: the
baseline's section and its recorded checks pass, but its rerun of the regression rows on the second
Mac reads D38's row, G.5's 10 µs bodies inside one transaction on 15 workers, at 4.50×, under its
5×, the ratified rows at 11.10× and 11.35×. D38's check is the release machine's measured value less
a margin (ADR-021 E.3), and the same binary reads the row at 4.27 to 4.78× on 15 workers on the M3
Ultra; the section "ManyTalk 0.1 on a second machine" of `crates/mt-conformance/benches/RESULTS.md`
in the repository says what the numbers tell of why. The browser legs also ran from the release
machine's Chrome against servers on the second Mac through an SSH tunnel — SECURITY.md's remote
configuration —, all seven passing. The steps' table is in ADR-021's "Implementation notes of slice
P1.5".

**At M8's close** (integrator, 2026-11-02; main 32857e12, pushed).
`scripts/release-gate.sh --seeds 1000 --with-benches` passed every step on the release machine in 3
h 22 min: the stage-6 gate in 5 324 s (the soak's 993 tests over 1000 parallel seeds on 15 workers
in 3 541 s; all 240 rows of stages 1 to 5 and all 290 of stages 1 to 6), the stage-7 gate in 4 725 s
(the differential check of 3 259 test outcomes, 65 traces and 400 workload runs, none disagreeing
with the oracle; the soak under `--level0` in 4 196 s; all 292 rows of stages 1 to 7), the fixpoint
(6 964 methods, 7 861 blocks, 0 differences), the statement with and without `--level0`, the
thirteen browser legs, the baseline with its three checks rerun (9.79×, 8.86× and 5.63×), the
quickstart on a fresh clone (67 s), `scripts/check.sh` (1 626 s), the version and the archive (9 375
818 bytes). On the administrator's x86_64 Windows machine a `git clone` of the same commit and the
same command, at 63 workers and 47 test threads, passed every step but step 4 in 5 h 47 min — the
stage-6 gate in 9 556 s and the stage-7 gate in 9 127 s, every soak test passing over 1000 seeds —;
step 4's `--cancel` leg passed its checks while the page logged one console error
(`net::ERR_NO_BUFFER_SPACE`, a passing shortage of socket resources), and step 4, rerun alone on the
same clone, passed all thirteen legs; the administrator counts D52's "verified" as met (D53). The
first runs over 1000 seeds, on 4fe50c8b, had failed on both machines, each a finding fixed since: on
the release machine step 7 alone, on two tool tests that pinned the stage-7 rows at `planned`, which
step 1b had just recorded `passing` (36c8d8e2); on the administrator's machine steps 1 and 1b, on
endpoint records left `Abandoned` for good at 63 workers (slice WS-K11). No log held a session
token. The tables are in ADR-022's "Verification at M8's close" and ADR-024's "Verification on the
administrator's machine".

**At 0.6.0's cut** (slice WS-FCH, 2026-11-26; the tree proposed for the tag, ws-fxd d3c22e8e).
`scripts/release-gate.sh --seeds 1000`, without `--with-benches` since 0.6.0's §34.4 baseline is
measured after the gate (slice WS-P12.1), passed every step on the release machine but step 5's
"re-measure" in 2 h 27 min: the stage-6 gate (runs 6 095 s; the soak's 1 053 tests over 1000
parallel seeds on 15 workers; 300 of the 311 rows passing, none failing), the stage-7 gate (6 090 s;
the differential check of 3 760 test outcomes, 65 traces and 400 workload runs, none disagreeing
with the oracle) and the stage-8 gate (6 188 s; 3 768 test outcomes, the trace check over 381 690
events), side by side; all 47 parts of step 1d, the frozen code region's among them (ADR-033 G.8:
every comparison with the oracle and every determinism test with the region formed and at `off`,
the verifying binary's four runs); the fixpoint (9 107 methods, 10 255 blocks, 0 differences), the
statement in its six legs and the matrix, the 16 browser legs, the quickstart on a fresh clone
(227 s), `scripts/check.sh` (2 207 s), the version and the archive (13 236 016 bytes). The first
gate, on e4f05b34 on the administrator's Windows machine (at 63 workers and 47 test threads, 2 h 59
min, its times data), had failed beside step 5 on five findings, each fixed since on the release
machine and none machine-specific but the last: the quickstart's test lines over 60 s (slice
WS-K44b: cheaper table tests, 300 s), the aligned comparisons of the suite parting at one count
(`Mcp-Server.McpHttpTest`'s wall-time allocations, left out by slice WS-FC2b), the fixed-heap
determinism legs refused at the load (the 17 MiB image above 16M; WS-FC2b sizes the heap from the
image, 20M), one test of the three stage soaks spending its budget
(`SystemChangeNotifierTest>>testRecordsNameTheirPackageAndTheirWriter`, a registry another test
grew by one name a seed; 2c287938) and on Windows alone `tools/plugin_check.py`'s scratch check
(the files' order; d3c22e8e). On that machine the fix tree ws-fx (2da7fc54) passed steps 0, 8, 6,
the four fixed-heap legs, the three aligned comparisons and 9, and ws-fxd passed the plugin's check
and its tests, 8 and 9; the stage soaks were not run again there. The archives of d3c22e8e:
`manytalk-0.6.0-macos-arm64.tar.gz` (SHA-256 `77846d6f…2156446`) and
`manytalk-0.6.0-windows-x86_64.zip` (13 828 964 bytes, SHA-256 `6d7bc629…f42f18`). No log held a
session token. The details are in ADR-033's "Implementation notes of slice WS-FCH".

**At 0.7.0's cut** (slice WS-MCH, 2026-11-28 and 29; the release tree ws-p13 7bf580be, the candidate
88b60ca9 with 0.7.0's §34.4 baseline and its records, documents only).
`scripts/release-gate.sh --seeds 1000 --with-benches` passed every step on the release machine in
2 h 38 min: the stage-6 gate (runs 6 557 s; the soak's 1 055 tests over 1000 parallel seeds on 15
workers; all 290 rows of stages 1 to 6), the stage-7 gate (6 553 s; the differential check of 3 792
test outcomes, 65 traces and 400 workload runs, none disagreeing with the oracle; all 292 rows) and
the stage-8 gate (6 587 s; 3 784 test outcomes, the trace check over 381 690 events; all 300 rows),
side by side; all 47 parts of step 1d; the fixpoint (9 208 methods, 10 517 blocks, 0 differences),
the statement in its six legs and the matrix, the 16 browser legs, the baseline of slice WS-P13 with
its three checks rerun (10.70×, 9.10× and 5.95×), the quickstart on a fresh clone (256 s),
`scripts/check.sh` (2 203 s), the version and the archive (13 491 255 bytes). On the administrator's
Windows machine, at 63 workers and 47 test threads, its times data, the same command without
`--with-benches` ran three times, each in a fresh work directory: on 5cdf4452 it failed beside step
5's "re-measure" in step 1c, Example 20's suffix recovery failing under `--level0=broad` (E-33.6-20;
its harness's recompile filled the predictor's sets at some layouts, slice WS-K50, which also runs
it in `scripts/check.sh` under the flag); on e2f8c3a1 in one run of step 1d,
`McpEndpointTest>>testABrowserTabsCancelReachesTheWorkspacesSession` (a race in the test, not seen
when the step ran again; slice WS-K51); on 88b60ca9 every step passed but step 5, the baseline not
yet measured (3 h 26 min: the stage gates' soaks over 1000 seeds at 63 workers, all 300 rows of
stages 1 to 8, all 47 parts of 1d at 1, 4, 8, 63 and 127 copy threads). The archives of 7bf580be,
whose documents alone differ from 88b60ca9: `manytalk-0.7.0-macos-arm64.tar.gz` (SHA-256
`87525553…3cacc51`) and `manytalk-0.7.0-windows-x86_64.zip` (14 120 183 bytes, SHA-256
`01794ea5…62601e3`, built by `scripts/package.sh` there). No log held a session token. The details
are in ADR-035's "Implementation notes of slice WS-MCH".

**At 0.8.0's cut** (slice WS-JH, 2026-12-06 and 07; the release commit 9b070e68: the candidate
3449b5df with slices WS-J5b and WS-J5c, D171 to D173, 0.8.0's §34.4 baseline of slice WS-P14 and
the acceptance's records). The JIT is on by default under the parallel executor (ADR-036 F, D164
(2), D172), so the gate ran as the release ships, beside its own runs under `--jit off`.
`scripts/release-gate.sh --seeds 1000 --with-benches` passed every step on the release machine in
2 h 15 min: the stage-6 gate (runs 4 453 s; the soak's 1 055 tests over 1000 parallel seeds on 15
workers with the JIT on, and since slice WS-J5a the soak and the fault-injection soak's selection
under the parallel interpreter over seeds 1 to 100; all 290 rows of stages 1 to 6), the stage-7
gate (5 053 s; the differential check of 3 790 test outcomes, 65 traces and 400 workload runs, none
disagreeing with the oracle; all 292 rows) and the stage-8 gate (5 425 s; 3 798 test outcomes, the
trace check over 381 690 events; all 300 rows), side by side; all 38 parts of step 1d; the
fixpoint (9 227 methods, 10 560 blocks, 0 differences) with the JIT and with `--jit off`, the
statement in its seven legs, the check of the JIT's default (compiled code under the parallel
executor, none under the reference executor or with `--jit off`) and the matrix, the 16 browser
legs, the baseline of slice WS-P14 with its three checks rerun in the arm that binds, the JIT off
(D172: 9.95×, 8.80× and 3.04×), the quickstart on a fresh clone (150 s), `scripts/check.sh`
(2 023 s), the version and the archive (19 235 442 bytes). On the administrator's Windows machine,
at 63 workers and 47 test threads, its times data, the same command without `--with-benches` on
the candidate 3449b5df passed every step but step 5, the baseline not yet measured (3 h 08 min: the
stage gates' soaks over 1000 seeds, all 300 rows of stages 1 to 8, all 40 parts of 1d at 1, 4, 8,
63 and 127 copy threads, the runs under `--jit off`, and the JIT's default compiling on x86-64).
What 9b070e68 adds to 3449b5df is the benches, `tools/baseline_check.py`, documents and records;
on that machine WS-J5b's tree df19e2d0 passed clippy, the release build, `family_costs`' scaling
and conflict sections with the JIT on and off (every body sized within ±5 %) and the tool's tests.
9b070e68 is the release commit, tagged `v0.8.0` and released on 2026-12-07 with both archives and
their `.sha256` files: `manytalk-0.8.0-macos-arm64.tar.gz` (19 235 442 bytes, SHA-256
`87e65e26715bd63d0e9f191176f2b142f3ed069780998973446753e47ed728d1`, step 9's) and
`manytalk-0.8.0-windows-x86_64.zip` (19 860 521 bytes, SHA-256
`d1a6ff7c8463195313a7fcd97d716b4cbe0d3fad88223f6d68c724a9c137590b`, built by `scripts/package.sh`
alone on the Windows machine). No log held a session token. The details are in ADR-036's
"Implementation notes of slice WS-JH".

**At 0.8.1's cut** (the integrator, 2026-12-09; the release commit 81cd0b02: main since 0.8.0 at
cc393754 with the fixes of the gate's findings, D181 to D184). The Mac gate ran three times. On
cc393754 (15:42 to 18:13) it found an invalid family member woken before its owner's
`#childInvalidated` (F-34.3-058's witness), seven Level 0 traces moved by `TestCase`'s per-test
store of `Random`'s default, the fixed-heap legs' rounding to a MiB, `RandomTest`'s entropy test in
the aligned suite and a link the archive cannot resolve; on d83b2263 (18:41 to 20:07), those fixed,
a change-notifier turn left by `TransactionTest`'s code-change tests in a traced test's trace and a
race in `manytalk test`'s probe of a turn's Task, both fixed in 81cd0b02, and an `ActorTest` race at
seed 834 of the broad soak (fixed after the tag). On 81cd0b02 `scripts/release-gate.sh --seeds 1000
--with-benches` (20:20 to 22:12, 1 h 52 min) passed every step but step 5's commit item, as D182
provides, and step 4's `--attempts` leg, a race in `tools/browser_check.py` itself, waived by D183
and fixed after the tag: the stage-6 gate (runs 4 227 s; all 293 rows), the stage-7 gate (4 250 s;
4 101 test outcomes and 65 traces, none disagreeing with the oracle; all 295 rows) and the stage-8
gate (4 287 s; 4 109 test outcomes, the trace check over 381 651 events; all 303 rows); all 38 parts
of step 1d; the fixpoint (10 070 methods, 11 320 blocks, 0 differences) with the JIT and with `--jit
off`; the statement's legs, the JIT's default and the matrix; 15 of the 16 browser legs; step 5's
rerun of the three checks in the arm that binds, the JIT off (D172: 10.14×, 8.74× and 3.01×); the
quickstart (129 s), `scripts/check.sh` (1 905 s), the version and the archive. On the
administrator's Windows machine the same command without `--with-benches` (20:23 to 23:05, 2 h 42
min) passed every step but step 5's commit item: the stage gates (runs 6 404 s, 6 777 s and 7 029 s;
the differential checks over 4 101 and 4 109 test outcomes and 65 traces each, none disagreeing),
all 40 parts of 1d, all 16 browser legs and `scripts/check.sh` (2 303 s). The §34.4 baseline stays
0.8.0's (D182). 81cd0b02 is tagged `v0.8.1` and released on 2026-12-09 with both archives and their
`.sha256` files: `manytalk-0.8.1-macos-arm64.tar.gz` (19 852 262 bytes, SHA-256
`202ad1f049e67e2bc7a0b5645211230b2f770764ee3f40fe676070e2b3b2040f`, step 9's) and
`manytalk-0.8.1-windows-x86_64.zip` (20 502 855 bytes, SHA-256
`06680e0c1ea4d28a88cd24264be50d496b2a7dcac400012adba68cd7b1d40e29`, step 9's on the Windows
machine). No log of the Mac gate held a session token.

## Adding a requirement test

1. Find the identifier in `conformance/matrix.toml` (or run the generator if the bullet is new).
2. Write the test with the `<conforms: 'ID'>` pragma (ManyTalk) or a `// conforms: ID` comment
   (Rust).
3. `python3 tools/conformance_sync.py --sync` links the corpus test and sets `planned`.
4. Run the suite with `--coverage` and `python3 tools/conformance_results.py` to record the
   outcome; `scripts/check.sh` must pass.
