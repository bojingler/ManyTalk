#!/usr/bin/env python3
"""Ingest test-run results into the conformance matrix.

Reads one or more results files (the JSON schema is documented in ``docs/maintain/conformance.md``;
``manytalk test --coverage`` emits it) and sets ``passing``/``failing`` on the rows of
``conformance/matrix.toml`` whose ``tests`` were run::

    {"version": 1,
     "run": {"tool": "manytalk test --coverage", "mode": "reference", "seed": 1, ...},
     "results": [{"test": "Package.Class>>selector", "status": "passed|failed|error|skipped",
                  "message": "..."}]}

Row rule: any listed test ``failed`` or ``error`` -> ``failing``; every listed test ``passed``
-> ``passing``; otherwise (a listed test skipped or absent, none failed) the row is unverified
and keeps its status. A ``skipped`` test (``TestCase >> skip:``, for example ``needs feature
fault-injection``) is listed with its reason and never counts as passing: a row whose only tests
are skipped stays ``planned``; the same test ``passed`` in another file on the command line (the
fault-injection build's results) outranks the skip. A test reported several times (seeds, modes,
several files) counts with its worst outcome. Results for tests no row lists are ignored.
``withdrawn`` rows never change.

Usage:
    tools/conformance_results.py RESULTS.json [MORE.json ...]     apply and write the matrix
    tools/conformance_results.py RESULTS.json --stage N           additionally require every
                                                                  row of stage 1..N to be passing
                                                                  and every row that is not
                                                                  withdrawn to have a stage;
                                                                  exit 1 otherwise
    tools/conformance_results.py RESULTS.json --require-mode M    require every ingested file to
                                                                  declare run.mode M (reference or
                                                                  parallel); a comma list M,M2
                                                                  admits either and requires each
                                                                  to be declared by some file, so
                                                                  the worst-outcome rule makes a
                                                                  row pass only when both executors
                                                                  pass it (the stage-2 gate of
                                                                  docs/maintain/conformance.md: reference,
                                                                  parallel); exit 1 otherwise
    tools/conformance_results.py RESULTS.json --require-soak N    require every test listed by a
                                                                  row of the gated stages (1..N of
                                                                  --stage, every stage without it)
                                                                  to appear ``passed`` with
                                                                  ``seeds_run >= N``, or ``skipped``
                                                                  with a message (each skip is
                                                                  listed); exit 1 otherwise (the
                                                                  soak half of the stage-2 gate)
    tools/conformance_results.py RESULTS.json --dry-run           report without writing

Exit codes: 0 applied (and gates passed), 1 a gate failed, 2 unreadable or invalid input.
Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import dataclass, field
from pathlib import Path

from matrixlib import COVERAGE, DEVIATION_STAGE, MATRIX, Requirement, display_path, load_matrix, write_coverage, write_matrix

RESULT_STATUSES = ("passed", "failed", "error", "skipped")
SEVERITY = {"skipped": 0, "passed": 1, "failed": 2, "error": 3}
SCHEMA_VERSION = 1


class ResultsError(Exception):
    """A results file that does not follow the schema; ``args[0]`` lists the problems."""


@dataclass
class TestResult:
    test: str
    status: str
    message: str = ""
    seeds_run: int | None = None


@dataclass
class Applied:
    """What one ingestion did to the matrix."""

    changes: list[str] = field(default_factory=list)
    failing: dict[str, list[str]] = field(default_factory=dict)  # row id -> failure details
    skipped: list[str] = field(default_factory=list)  # "row: test skipped: reason" of rows kept for a skip
    unverified: list[str] = field(default_factory=list)
    matched_tests: int = 0


def load_results(path: Path) -> tuple[dict, list[TestResult]]:
    """``(run metadata, results)`` of one file; raises ``ResultsError`` on schema violations."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ResultsError([f"{path}: {exc}"]) from exc
    problems: list[str] = []
    if not isinstance(data, dict):
        raise ResultsError([f"{path}: top level must be an object with 'run' and 'results'"])
    version = data.get("version", SCHEMA_VERSION)
    if version != SCHEMA_VERSION:
        problems.append(f"{path}: unsupported schema version {version!r} (expected {SCHEMA_VERSION})")
    run = data.get("run")
    if not isinstance(run, dict):
        problems.append(f"{path}: 'run' must be an object (test-run metadata)")
        run = {}
    entries = data.get("results")
    if not isinstance(entries, list):
        problems.append(f"{path}: 'results' must be an array")
        entries = []
    results: list[TestResult] = []
    for i, entry in enumerate(entries):
        if not isinstance(entry, dict):
            problems.append(f"{path}: results[{i}] must be an object")
            continue
        test, status, message = entry.get("test"), entry.get("status"), entry.get("message", "")
        if not isinstance(test, str) or not test:
            problems.append(f"{path}: results[{i}].test must be a non-empty string")
            continue
        if status not in RESULT_STATUSES:
            problems.append(f"{path}: results[{i}] ({test}) has status {status!r}; "
                            f"expected one of {', '.join(RESULT_STATUSES)}")
            continue
        if message is None:
            message = ""
        if not isinstance(message, str):
            problems.append(f"{path}: results[{i}] ({test}).message must be a string")
            continue
        seeds_run = entry.get("seeds_run")
        if seeds_run is not None and (isinstance(seeds_run, bool) or not isinstance(seeds_run, int) or seeds_run < 0):
            problems.append(f"{path}: results[{i}] ({test}).seeds_run must be a non-negative integer")
            continue
        results.append(TestResult(test, status, message, seeds_run))
    if problems:
        raise ResultsError(problems)
    return run, results


def aggregate(results: list[TestResult]) -> dict[str, TestResult]:
    """Worst outcome per test (``error`` > ``failed`` > ``passed`` > ``skipped``), keeping the
    message of the entry that determined it; among entries of equal severity the one that ran
    the most seeds wins (a soak file beside a single-seed file)."""
    worst: dict[str, TestResult] = {}
    for r in results:
        current = worst.get(r.test)
        if current is None or SEVERITY[r.status] > SEVERITY[current.status] or (
                SEVERITY[r.status] == SEVERITY[current.status] and (r.seeds_run or 0) > (current.seeds_run or 0)):
            worst[r.test] = r
    return worst


def row_status(tests: list[str], outcomes: dict[str, TestResult]) -> str | None:
    """``passing``, ``failing`` or ``None`` (unverified) for a row listing ``tests``."""
    seen = [outcomes.get(t) for t in tests]
    if any(s is not None and s.status in ("failed", "error") for s in seen):
        return "failing"
    if tests and all(s is not None and s.status == "passed" for s in seen):
        return "passing"
    return None


def apply_results(reqs: list[Requirement], outcomes: dict[str, TestResult]) -> Applied:
    applied = Applied()
    listed = {t for r in reqs for t in r.tests}
    applied.matched_tests = sum(1 for t in outcomes if t in listed)
    for r in reqs:
        if not r.tests or r.status == "withdrawn":
            continue
        new_status = row_status(r.tests, outcomes)
        reported = [t for t in r.tests if t in outcomes]
        if new_status is None:
            skips = [t for t in reported if outcomes[t].status == "skipped"]
            for t in skips:
                reason = outcomes[t].message or "no reason given"
                applied.skipped.append(f"{r.id}: {t} skipped: {reason}; status kept ({r.status})")
            if reported and len(reported) < len(r.tests):
                applied.unverified.append(
                    f"{r.id}: {len(reported)} of {len(r.tests)} test(s) reported, none failed; status kept")
            continue
        if new_status == "failing":
            applied.failing[r.id] = [
                f"{t} {outcomes[t].status}" + (f": {outcomes[t].message}" if outcomes[t].message else "")
                for t in r.tests if t in outcomes and outcomes[t].status in ("failed", "error")]
        if new_status != r.status:
            applied.changes.append(f"{r.id}: {r.status} -> {new_status}")
            r.status = new_status
    return applied


def stage_gate(reqs: list[Requirement], stage: int) -> list[Requirement]:
    """Rows of stage 1..``stage`` that are not ``passing`` (``withdrawn`` rows are exempt)."""
    return [r for r in reqs if 1 <= r.stage <= stage and r.status not in ("passing", "withdrawn")]


def unstaged_rows(reqs: list[Requirement]) -> list[Requirement]:
    """Rows of stage 0 that are not ``withdrawn``: a gate passes over them, so a release that had one
    would leave a requirement out without saying so."""
    return [r for r in reqs if r.stage == 0 and r.status != "withdrawn"]


def describe_run(run: dict) -> str:
    keys = ("tool", "mode", "seed", "seeds", "image", "started", "duration_ms")
    parts = [f"{k}={run[k]}" for k in keys if k in run]
    return " ".join(parts) if parts else "(no metadata)"


MODES = ("reference", "parallel")


def parse_modes(text: str) -> list[str]:
    """The modes of ``--require-mode``: one mode or a comma list of distinct modes."""
    modes = [m.strip() for m in text.split(",")]
    if not modes or any(m not in MODES for m in modes) or len(set(modes)) != len(modes):
        raise argparse.ArgumentTypeError(
            f"{text!r} is not a mode or a comma list of distinct modes ({', '.join(MODES)})")
    return modes


def mode_offenders(runs: list[tuple[Path, dict]], required: str | list[str]) -> list[str]:
    """One message per ingested file whose ``run.mode`` is not one of ``required``, and one per
    required mode that no file declares (the gate of several modes asks for both executors)."""
    modes = [required] if isinstance(required, str) else list(required)
    wanted = " or ".join(repr(m) for m in modes)
    offenders = []
    for path, run in runs:
        mode = run.get("mode")
        if mode not in modes:
            shown = "no run.mode" if mode is None else f"run.mode {mode!r}"
            offenders.append(f"{display_path(path)}: {shown}, {wanted} required")
    if len(modes) > 1:
        declared = {run.get("mode") for _, run in runs}
        for mode in modes:
            if mode not in declared:
                offenders.append(f"no file ran in {mode} mode")
    return offenders


def soak_gate(reqs: list[Requirement], outcomes: dict[str, TestResult], seeds: int,
              stage: int | None) -> tuple[list[str], list[str]]:
    """``(offenders, skips)`` of ``--require-soak``: every test listed by a non-withdrawn row of
    stage 1..``stage`` (every assigned stage when ``stage`` is ``None``) must appear ``passed``
    with ``seeds_run >= seeds``, or ``skipped`` with a message. Skips are reported, not failed,
    so that a fault-injection test skipped in a build without the feature stays visible."""
    offenders, skips = [], []
    top = DEVIATION_STAGE if stage is None else stage
    seen: set[str] = set()
    for r in reqs:
        if not 1 <= r.stage <= top or r.status == "withdrawn":
            continue
        for t in r.tests:
            if t in seen:
                continue
            seen.add(t)
            outcome = outcomes.get(t)
            if outcome is None:
                offenders.append(f"{r.id}: {t} is not in the results")
            elif outcome.status == "skipped":
                if outcome.message:
                    skips.append(f"{r.id}: {t} skipped: {outcome.message}")
                else:
                    offenders.append(f"{r.id}: {t} skipped without a message")
            elif outcome.status != "passed":
                offenders.append(f"{r.id}: {t} {outcome.status}" + (f": {outcome.message}" if outcome.message else ""))
            elif outcome.seeds_run is None:
                offenders.append(f"{r.id}: {t} passed but reports no seeds_run ({seeds} required)")
            elif outcome.seeds_run < seeds:
                offenders.append(f"{r.id}: {t} passed over {outcome.seeds_run} seed(s), {seeds} required")
    return offenders, skips


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="conformance_results.py",
        description="Set passing/failing on conformance/matrix.toml rows from test-run results "
                    "(JSON schema: docs/maintain/conformance.md).")
    parser.add_argument("results", nargs="+", type=Path, metavar="RESULTS.json",
                        help="results file(s); several files are merged, worst outcome per test wins")
    parser.add_argument("--stage", type=int, metavar="N",
                        help="require every row of stage 1..N to be passing afterwards; exit 1 otherwise")
    parser.add_argument("--require-mode", type=parse_modes, metavar="MODE[,MODE]",
                        help="require every ingested file to declare run.mode MODE (reference or parallel); "
                             "a comma list admits either and requires each to be declared by some file "
                             "(reference,parallel: both executors ran and must agree); exit 1 otherwise")
    parser.add_argument("--require-soak", type=int, metavar="N",
                        help="require every test of the gated stages (1..--stage, or every stage) to have passed "
                             "with seeds_run >= N, or to be skipped with a message; exit 1 otherwise")
    parser.add_argument("--dry-run", action="store_true", help="report what would change without writing")
    parser.add_argument("--matrix", type=Path, default=MATRIX, metavar="FILE",
                        help="matrix file (default: conformance/matrix.toml)")
    parser.add_argument("--coverage", type=Path, default=COVERAGE, metavar="FILE",
                        help="coverage page to regenerate (default: docs/maintain/coverage.md)")
    args = parser.parse_args(argv)
    if args.stage is not None and not 1 <= args.stage <= 9:
        parser.error("--stage must be between 1 and 9")
    if args.require_soak is not None and args.require_soak < 1:
        parser.error("--require-soak needs a positive seed count")
    return args


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    try:
        reqs = load_matrix(args.matrix)
    except (OSError, ValueError, KeyError) as exc:
        print(f"conformance_results: cannot read matrix {args.matrix}: {exc}", file=sys.stderr)
        return 2
    results: list[TestResult] = []
    runs: list[tuple[Path, dict]] = []
    for path in args.results:
        try:
            run, file_results = load_results(path)
        except ResultsError as exc:
            for p in exc.args[0]:
                print(f"conformance_results: {p}", file=sys.stderr)
            return 2
        print(f"conformance_results: {display_path(path)}: {len(file_results)} result(s); run {describe_run(run)}")
        results += file_results
        runs.append((path, run))
    gate_failed = False
    if args.require_mode is not None:
        modes = " or ".join(args.require_mode)
        offenders = mode_offenders(runs, args.require_mode)
        for o in offenders:
            print(f"conformance_results: {o}", file=sys.stderr)
        if offenders:
            print(f"conformance_results: mode gate FAILED: {len(offenders)} problem(s) with {modes} mode",
                  file=sys.stderr)
            gate_failed = True
        elif len(args.require_mode) > 1:
            print(f"conformance_results: mode gate passed: every file ran in {modes} mode and each mode ran "
                  f"(a row passes only when every mode passes its tests)")
        else:
            print(f"conformance_results: mode gate passed: every file ran in {modes} mode")
    outcomes = aggregate(results)
    applied = apply_results(reqs, outcomes)
    for c in applied.changes:
        print(f"conformance_results: {c}")
    for id_, details in sorted(applied.failing.items()):
        for d in details:
            print(f"conformance_results: {id_} failing: {d}")
    for s in applied.skipped:
        print(f"conformance_results: {s}")
    for u in applied.unverified:
        print(f"conformance_results: warning: {u}", file=sys.stderr)
    passing = sum(1 for r in reqs if r.status == "passing")
    failing = sum(1 for r in reqs if r.status == "failing")
    skipped_note = f"; {len(applied.skipped)} skip(s) kept a row's status" if applied.skipped else ""
    print(f"conformance_results: {applied.matched_tests} of {len(outcomes)} distinct test(s) belong to matrix "
          f"rows; {len(applied.changes)} row(s) changed; {passing} passing, {failing} failing of {len(reqs)}"
          f"{skipped_note}")
    if args.dry_run:
        print("conformance_results: dry run, nothing written")
    else:
        write_matrix(reqs, args.matrix)
        write_coverage(reqs, args.coverage)
        print(f"conformance_results: wrote {display_path(args.matrix)} and {display_path(args.coverage)}")
    if args.stage is not None:
        unstaged = unstaged_rows(reqs)
        for r in unstaged:
            print(f"conformance_results: row {r.id} has no stage: {r.text}", file=sys.stderr)
        if unstaged:
            print(f"conformance_results: stage gate {args.stage} FAILED: {len(unstaged)} row(s) without a stage",
                  file=sys.stderr)
            gate_failed = True
        offenders = stage_gate(reqs, args.stage)
        total = sum(1 for r in reqs if 1 <= r.stage <= args.stage and r.status != "withdrawn")
        if offenders:
            for r in offenders:
                print(f"conformance_results: stage {r.stage} row {r.id} is {r.status}: {r.text}", file=sys.stderr)
            print(f"conformance_results: stage gate {args.stage} FAILED: {total - len(offenders)} of {total} "
                  f"row(s) passing", file=sys.stderr)
            gate_failed = True
        else:
            print(f"conformance_results: stage gate {args.stage} passed: all {total} row(s) passing")
    if args.require_soak is not None:
        soak_offenders, skips = soak_gate(reqs, outcomes, args.require_soak, args.stage)
        for skip in skips:
            print(f"conformance_results: soak skip: {skip}")
        for o in soak_offenders:
            print(f"conformance_results: soak: {o}", file=sys.stderr)
        scope = f"stages 1..{args.stage}" if args.stage is not None else "every assigned stage"
        if soak_offenders:
            print(f"conformance_results: soak gate FAILED: {len(soak_offenders)} test(s) of {scope} without "
                  f"{args.require_soak} passing seed(s)", file=sys.stderr)
            gate_failed = True
        else:
            print(f"conformance_results: soak gate passed: every test of {scope} ran {args.require_soak}+ seeds"
                  + (f" ({len(skips)} skipped with a message)" if skips else ""))
    return 1 if gate_failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
