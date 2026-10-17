#!/usr/bin/env python3
"""Validate the stage-2 conformance plan against the conformance matrix.

``conformance/stage2-plan.toml`` (docs/conformance.md, "Stage 2 plan") has one ``[[row]]`` per
stage-2 requirement of ``conformance/matrix.toml``: the facility the row exercises, the test
form, the corpus package, what blocks it, the streams that unblock it (primary first, as ADR-011
section I assigns them) and a sketch of the assertion. This tool checks that the two files agree
and that every entry is well formed; a ``rust-harness`` row with tests must be linked by hand to
an ``mt-conformance::<module>::<test>`` in the matrix, and no other row may list one (``--check``)::

    tools/stage2_plan.py            report counts per form, package, facility and stream
    tools/stage2_plan.py --check    exit 1 when the plan and the matrix disagree or an entry is
                                    malformed (gate in tools/tests)

``--matrix`` and ``--plan`` override the repository paths. Standard library only (Python 3.11+
for ``tomllib``).
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from collections import Counter
from pathlib import Path

from matrixlib import MATRIX, ROOT, display_path, load_matrix

PLAN = ROOT / "conformance" / "stage2-plan.toml"
STAGE = 2

FACILITIES = (
    "futures-tasks", "outcome-observation", "handles", "shared-storage", "transfer",
    "capture-boundary", "safe-callables", "failure-encoding", "ledger-admission", "process-lifecycle",
)
FORMS = ("sunit", "interleaving", "rust-harness", "fault-injection")
RUST_PACKAGE = "mt-conformance"
PACKAGES = (
    "Conformance-Concurrency", "Conformance-Transfer", "Conformance-Closures", "Conformance-SafeCallables",
    "Conformance-Schemas", "Conformance-Exhaustion", "Examples-ProgrammingModel", RUST_PACKAGE,
)
STREAMS = ("WS-A", "WS-B", "WS-C", "WS-D", "WS-E", "WS-F", "WS-G", "WS-H")
# Mirrors mt_conformance::fault::InjectionPoint::symbol and AllocationClass::symbol.
INJECTION_POINTS = (
    "beforeCompoundAcceptance", "afterChildAcceptance", "duringFailureEncoding",
    "duringTransferCollectionAssembly", "duringNestedLeaseReturn", "afterLevel0EffectPublished",
    "duringAggregateConstruction",
)
ALLOCATION_CLASSES = ("application", "admission", "settlement", "reporting")
REQUIRED = ("id", "facility", "form", "package", "blocked_by", "streams", "assertion")
OPTIONAL = ("orders", "injection", "ambiguity")


def load_plan(path: Path = PLAN) -> list[dict]:
    """The ``[[row]]`` tables of the plan in file order. Raises ``OSError``/``ValueError``."""
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    rows = data.get("row", [])
    if not isinstance(rows, list):
        raise ValueError("'row' must be an array of tables")
    return rows


def _is_str_list(value, allow_empty: bool = False) -> bool:
    return isinstance(value, list) and (allow_empty or value) and all(isinstance(v, str) and v for v in value)


def check_row(row: dict) -> list[str]:
    """Problems of one plan entry (field presence, enumerations, form-specific rules)."""
    rid = row.get("id", "?")
    problems = [f"{rid}: missing field {name!r}" for name in REQUIRED if name not in row]
    for name in row:
        if name not in REQUIRED + OPTIONAL:
            problems.append(f"{rid}: unknown field {name!r}")
    if problems:
        return problems
    if row["facility"] not in FACILITIES:
        problems.append(f"{rid}: facility {row['facility']!r} is not one of {', '.join(FACILITIES)}")
    form, package = row["form"], row["package"]
    if form not in FORMS:
        problems.append(f"{rid}: form {form!r} is not one of {', '.join(FORMS)}")
    if package not in PACKAGES:
        problems.append(f"{rid}: package {package!r} is not one of {', '.join(PACKAGES)}")
    if form == "rust-harness" and package != RUST_PACKAGE:
        problems.append(f"{rid}: a rust-harness row lives in {RUST_PACKAGE}, not {package!r}")
    if form != "rust-harness" and package == RUST_PACKAGE:
        problems.append(f"{rid}: only rust-harness rows live in {RUST_PACKAGE}")
    if not _is_str_list(row["blocked_by"]):
        problems.append(f"{rid}: blocked_by must be a non-empty array of strings")
    if not _is_str_list(row["streams"]) or any(s not in STREAMS for s in row["streams"]):
        problems.append(f"{rid}: streams must be a non-empty array drawn from {', '.join(STREAMS)}")
    if not isinstance(row["assertion"], str) or not row["assertion"].strip():
        problems.append(f"{rid}: assertion must be a non-empty string")
    orders = row.get("orders")
    if form == "interleaving":
        if not _is_str_list(orders) or len(set(orders)) != len(orders):
            problems.append(f"{rid}: an interleaving row needs a non-empty array of distinct orders")
    elif orders is not None:
        problems.append(f"{rid}: only interleaving rows declare orders")
    injection = row.get("injection")
    if form == "fault-injection":
        if not isinstance(injection, dict) or set(injection) != {"point", "class"}:
            problems.append(f"{rid}: a fault-injection row needs injection = {{ point = ..., class = ... }}")
        else:
            if injection["point"] not in INJECTION_POINTS:
                problems.append(f"{rid}: injection point {injection['point']!r} is not one of the seven §27.6.10 points")
            if injection["class"] not in ALLOCATION_CLASSES:
                problems.append(f"{rid}: allocation class {injection['class']!r} is not one of {', '.join(ALLOCATION_CLASSES)}")
    elif injection is not None:
        problems.append(f"{rid}: only fault-injection rows declare an injection")
    if "ambiguity" in row and (not isinstance(row["ambiguity"], str) or not row["ambiguity"].strip()):
        problems.append(f"{rid}: ambiguity, when present, is a non-empty string")
    return problems


RUST_TEST_PREFIX = f"{RUST_PACKAGE}::"


def check_plan(rows: list[dict], stage_ids: list[str], tests_by_id: dict[str, list[str]] | None = None) -> list[str]:
    """Problems that make ``--check`` fail: malformed entries, duplicates, rows missing from
    either side, plan entries that are not stage-2 matrix rows and, when ``tests_by_id`` (the
    matrix's ``tests`` per row) is given, rust-harness rows whose tests include no
    ``mt-conformance::`` name and other rows that list one."""
    problems: list[str] = []
    seen: Counter[str] = Counter()
    for row in rows:
        row_problems = check_row(row)
        problems += row_problems
        rid = row.get("id")
        if isinstance(rid, str):
            seen[rid] += 1
        if tests_by_id is not None and isinstance(rid, str) and rid in tests_by_id and not row_problems:
            rust = [t for t in tests_by_id[rid] if t.startswith(RUST_TEST_PREFIX)]
            if row["form"] == "rust-harness" and tests_by_id[rid] and not rust:
                problems.append(f"{rid}: a rust-harness row with tests must list an {RUST_TEST_PREFIX}module::test")
            if row["form"] != "rust-harness" and rust:
                problems.append(f"{rid}: only rust-harness rows list {RUST_TEST_PREFIX} tests ({', '.join(rust)})")
    for rid, n in sorted(seen.items()):
        if n > 1:
            problems.append(f"{rid}: planned {n} times")
    expected = set(stage_ids)
    for rid in sorted(set(seen) - expected):
        problems.append(f"{rid}: planned but not a stage-{STAGE} row of the matrix")
    for rid in stage_ids:
        if rid not in seen:
            problems.append(f"{rid}: stage-{STAGE} row without a plan entry")
    return problems


def render_report(rows: list[dict]) -> str:
    """Counts per form, package, facility and stream, plus the ambiguous rows."""
    out = [f"{len(rows)} stage-{STAGE} rows planned", ""]
    for title, key in (("form", "form"), ("package", "package"), ("facility", "facility")):
        counts = Counter(str(r.get(key, "?")) for r in rows)
        out.append(f"By {title}:")
        out += [f"  {name:<28} {n:>3}" for name, n in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))]
        out.append("")
    streams = Counter(s for r in rows for s in r.get("streams", []) if isinstance(s, str))
    primary = Counter(r["streams"][0] for r in rows if _is_str_list(r.get("streams")))
    out.append("By stream (rows the stream unblocks; primary in parentheses):")
    out += [f"  {name:<28} {streams[name]:>3} ({primary.get(name, 0)})" for name in sorted(streams)]
    ambiguous = [r["id"] for r in rows if r.get("ambiguity")]
    out += ["", f"Ambiguous or partly testable as written: {len(ambiguous)}"]
    out += [f"  {rid}" for rid in ambiguous]
    return "\n".join(out)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="stage2_plan.py",
        description=f"Validate conformance/stage2-plan.toml against the stage-{STAGE} rows of the matrix.")
    parser.add_argument("--check", action="store_true", help="exit 1 on any problem instead of reporting")
    parser.add_argument("--matrix", type=Path, default=MATRIX, metavar="FILE",
                        help="matrix file (default: conformance/matrix.toml)")
    parser.add_argument("--plan", type=Path, default=PLAN, metavar="FILE",
                        help="plan file (default: conformance/stage2-plan.toml)")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    try:
        reqs = load_matrix(args.matrix)
    except (OSError, ValueError, KeyError) as exc:
        print(f"stage2_plan: cannot read matrix {args.matrix}: {exc}", file=sys.stderr)
        return 2
    try:
        rows = load_plan(args.plan)
    except (OSError, ValueError) as exc:
        print(f"stage2_plan: cannot read plan {args.plan}: {exc}", file=sys.stderr)
        return 2
    stage_ids = [r.id for r in reqs if r.stage == STAGE]
    problems = check_plan(rows, stage_ids, {r.id: list(r.tests) for r in reqs if r.stage == STAGE})
    for p in problems:
        print(f"stage2_plan: {p}", file=sys.stderr)
    if args.check:
        if problems:
            print(f"stage2_plan: {len(problems)} problem(s)", file=sys.stderr)
            return 1
        print(f"stage2_plan: {len(rows)} plan entries match the {len(stage_ids)} stage-{STAGE} rows of "
              f"{display_path(args.matrix)}")
        return 0
    print(render_report(rows))
    if problems:
        print(f"stage2_plan: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
