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

`tools/spec_matrix.py` extracts the bullets from `spec/` and merges them into the matrix,
preserving existing `stage`, `tests` and `status` fields. `tools/spec_matrix.py --check` fails
when a bullet in the specification has no entry or an entry no longer matches the specification.
`docs/coverage.md` is generated from the matrix and never hand-edited.

## Tests

- Behavioural requirements are tested in ManyTalk, in `corpus/Conformance-*` packages, with the
  SUnit framework of the corpus. Each test method carries a pragma naming the requirement it
  covers, for example `<conforms: 'F-34.3-017'>`. `manytalk test --coverage` runs the suite,
  updates statuses and fails when a row of the current milestone is not passing.
- VM internals (parser goldens, bytecode verifier, image round-trip, GC fuzzing, ledger
  invariants, scheduler stress, SC litmus tests, model checks) are Rust tests in their crates and
  in `mt-conformance`.
- The §33.6 examples are classes in `corpus/Examples-ProgrammingModel/` whose class comments
  are the documentation; `docs/programming-model/` holds the narrative form.

## Reference mode

`manytalk --reference` runs the same binary with: Level 0 off, no check elision, serialized
transactions (one global mutex on shared-domain access, eager undo), and a single-worker
deterministic seedable scheduler with named checkpoints (`Checkpoint reach: #beforeClaim`).
Race requirements are written as scripted interleavings against those checkpoints. The parallel
scheduler and production transactional memory then run the suite as an N-seed soak; both modes
must agree. From stage 7 reference mode is the differential oracle for Level 0 (§21.4).

## Fault injection

Every runtime allocation carries an `AllocationClass` (`Application`, `Admission`, `Settlement`,
`Reporting`). With the cargo feature `fault-injection`, tests can request
`RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission nth: 1 during: [...]`
at the seven injection points of §27.6.10. Debug builds additionally assert that settlement
paths never allocate.

## Adding a requirement test

1. Find the identifier in `conformance/matrix.toml` (or run the generator if the bullet is new).
2. Write the test with the `<conforms:>` pragma (ManyTalk) or a `#[conforms("…")]` doc attribute
   comment (Rust).
3. Add the test selector to the entry's `tests` and set `status = "planned"`.
4. Run `scripts/check.sh`; the status flips to `passing` through `manytalk test --coverage`.
