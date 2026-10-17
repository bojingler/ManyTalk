# Conformance

The specification is turned into tests through a matrix of stable requirement identifiers.

## Identifiers

| Prefix | Source | Example |
|---|---|---|
| `F-34.3-nnn` | Foundation §34.3 "Required interaction tests", one per bullet, numbered in document order | `F-34.3-017` |
| `C-6-nnn` | Companion §6 "Integration and Required Tests" bullets | `C-6-003` |
| `X-27.6.10-nn` | Foundation §27.6.10 resource-exhaustion injection rows | `X-27.6.10-04` |
| `E-33.6-nn` | Foundation §33.6 required executable programming-model examples | `E-33.6-12` |
| `R-<section>-nn` | Hand-selected normative statements elsewhere ("must", "must not") that need a direct test | `R-4.16.3-01` |

Identifiers never change meaning. If the specification is revised, a withdrawn bullet keeps its
ID with status `withdrawn`; new bullets get new numbers.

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
```

`id`, `group`, `text` and `source` belong to the specification and are written only by the
generator. `stage` is assigned by hand (0 = unassigned, 1–9 = the §34 stage whose milestone must
turn the row green). `tests` is written by `conformance_sync.py` from the corpus pragmas.
`status` moves `missing → planned` through the sync and `planned → passing | failing` through a
test run; `withdrawn` is set by hand. `notes` is free text. `docs/coverage.md` is generated from
the matrix and never hand-edited.

## Tools

All tools are Python standard library only (3.11+), live in `tools/` and share the row model and
the renderers in `tools/matrixlib.py`, so each of them rewrites the matrix in the identical
layout. Every tool answers `--help`.

| Command | Purpose |
|---|---|
| `python3 tools/spec_matrix.py` | Extract the bullets from `spec/` and merge them into the matrix, preserving `stage`, `tests`, `status`, `notes`; regenerate `docs/coverage.md` |
| `python3 tools/spec_matrix.py --check` | Fail when a bullet has no row, a row no longer matches the specification, a status is inconsistent or the coverage page is stale (gate in `scripts/check.sh`) |
| `python3 tools/conformance_sync.py` | Print the mapping requirement ID → test selectors found in `corpus/` |
| `python3 tools/conformance_sync.py --sync` | Write those selectors into the `tests` fields, flip `missing → planned` (and `planned → missing` when a row's tests all disappeared), regenerate `docs/coverage.md` |
| `python3 tools/conformance_sync.py --check` | Fail when a selector in the matrix is not defined in the corpus, a pragma names an unknown ID, a pragma is malformed, a selector is defined twice, or `--sync` would change the matrix |
| `python3 tools/conformance_sync.py --report` | Per-stage counts of rows with and without tests and their statuses |
| `python3 tools/conformance_results.py RESULTS.json [...]` | Set `passing`/`failing` from one or more results files (schema below); `--stage N` additionally fails unless every row of stage 1..N is passing; `--dry-run` reports without writing |
| `python3 -B -m unittest discover -s tools/tests` | The tools' own tests (fixtures with small corpus trees and matrices; gate in `scripts/check.sh`) |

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

### VM-internal tests

Parser goldens, bytecode verifier, image round-trip, GC fuzzing, ledger invariants, scheduler
stress, SC litmus tests and model checks are Rust tests in their crates and in `mt-conformance`.
A Rust test that covers a matrix row names it in a `// conforms: X-27.6.10-01` comment. Linking
Rust tests to rows automatically is a later increment; until then such rows are linked by hand
in `tests` and reported through the same results schema by a `cargo test` adapter.

### Programming-model examples

The §33.6 examples are classes in `corpus/Examples-ProgrammingModel/` whose class comments are
the documentation; `docs/programming-model/` holds the narrative form.

## Results schema

`manytalk test --coverage` writes one JSON document per run; `conformance_results.py` ingests it.
`conformance/samples/results-sample.json` is a complete example.

```json
{
  "version": 1,
  "run": {
    "tool": "manytalk test --coverage",
    "manytalk": "0.0.0",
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
  `image`, `mode` (`parallel` or `reference`), `seed`, `started` (ISO 8601 UTC), `duration_ms`.
- `results` (required array), one object per executed test method:
  - `test` (required): the selector in the matrix form `Package.Class>>selector`. Emit every
    test that ran; the tool ignores tests no row lists, so the runner needs no knowledge of the
    matrix.
  - `status` (required): `passed`, `failed` (an assertion failed), `error` (an unexpected
    exception) or `skipped` (not run, for example because the mode does not apply).
  - `message` (optional string or `null`): the failure reason; shown for `failed` and `error`.
  - Further keys (`duration_ms`, ...) are allowed and ignored.

The same test may appear several times (seeds, modes, several files on one command line); its
worst outcome counts (`error` > `failed` > `passed` > `skipped`). A row becomes `failing` when any
of its tests failed or errored, `passing` when every listed test passed, and keeps its status
otherwise (a listed test skipped or absent): a partial run never demotes a row silently, it warns.
`withdrawn` rows never change. Exit codes: 0, 1 when the `--stage` gate fails, 2 on an invalid
file.

## From `missing` to `passing`

```sh
# 1. The requirement exists (after a specification revision, regenerate the rows first)
python3 tools/spec_matrix.py                       # matrix rows and docs/coverage.md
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

`conformance_sync.py --sync` and `conformance_results.py` both regenerate `docs/coverage.md`, so
`spec_matrix.py --check` stays green after either.

## Reference mode

`manytalk --reference` runs the same binary with: Level 0 off, no check elision, serialized
transactions (one global mutex on shared-domain access, eager undo), and a single-worker
deterministic seedable scheduler with named checkpoints (`Checkpoint reach: #beforeClaim`).
Race requirements are written as scripted interleavings against those checkpoints. The parallel
scheduler and production transactional memory then run the suite as an N-seed soak; both modes
must agree. From stage 7 reference mode is the differential oracle for Level 0 (§21.4).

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

The corpus-facing form, with the cargo feature `fault-injection`, is
`RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission nth: 1 during: [...]`.
Debug builds additionally assert that settlement paths never allocate. `AllocationClass` is
declared in `mt-conformance` for M1 and moves to `mt-core` with the ledger's allocation plumbing.

## Adding a requirement test

1. Find the identifier in `conformance/matrix.toml` (or run the generator if the bullet is new).
2. Write the test with the `<conforms: 'ID'>` pragma (ManyTalk) or a `// conforms: ID` comment
   (Rust).
3. `python3 tools/conformance_sync.py --sync` links the corpus test and sets `planned`.
4. Run the suite with `--coverage` and `python3 tools/conformance_results.py` to record the
   outcome; `scripts/check.sh` must pass.
