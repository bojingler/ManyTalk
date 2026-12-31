#!/usr/bin/env python3
"""Validate a stage's conformance plan against the conformance matrix.

``conformance/stage<N>-plan.toml`` has one ``[[row]]`` per stage-N requirement of
``conformance/matrix.toml``: the facility the row exercises, the test form, the corpus package,
what blocks it, the streams that unblock it (primary first) and a sketch of the assertion
(docs/maintain/conformance.md, "Stage 2 plan" and "Stage 3 plan"; stage 4's from ADR-018 M, stage 5's from
ADR-019 Q, stage 6's from ADR-020 R, stage 7's from ADR-022 K, stage 8's from ADR-028 N). This tool
checks that the two files agree and that every entry is well formed against the stage's
vocabulary (``STAGES``)::

    tools/stage_plan.py --stage 3            report counts per form, package, facility, stream
                                             and runtime checkpoint
    tools/stage_plan.py --stage 3 --check    exit 1 when the plan and the matrix disagree or an
                                             entry is malformed (gate in tools/tests)

Rules for every stage: an ``interleaving`` row declares its scripted orders and lists at least
one matrix test per order (one test method per order); only ``interleaving`` rows declare orders
and runtime checkpoints, only ``fault-injection`` rows an injection; a ``rust-harness`` row with
tests must be linked by hand to an ``mt-conformance::<module>::<test>`` in the matrix, and another
row may list one only as a *companion* its plan entry declares (``companions``, the Rust tests
linked by hand beside its corpus tests: X-27.6.10-05's proof that a nested return allocates
nothing, ADR-018 M.1) — every declared companion listed in the matrix, every listed one
declared. A stage that names runtime-internal checkpoints (stage 3: the actor
checkpoints of ADR-017 G with ADR-018's ``actorClosed``; stage 4: those of ADR-018 I; stage 5:
those of ADR-019 P; stage 6: those of ADR-020 P with the earlier ones its interleavings bind;
stage 7: those of ADR-022 N.2 with the earlier ones its interleavings bind; stage 8: stage 7's with
ADR-028 R.2's three) accepts only those in ``checkpoints``. A stage's vocabulary may also name
boolean flags an entry carries when true (``flags``; stage 6: ``m6b``, ADR-020 J.5's nine rows that
need a member executed before its predecessor's establishment, which round 2 makes pass; stage 7:
``level0``, a row that runs only under the session flag, and ``deterministic``, an interleaving leg
that needs ``--reference --level0``, ADR-022 K.1; stage 8: those two and ``broad``, a row that runs
only under ``--level0=broad``, ADR-028 N.1); any other value is malformed. A stage's ``forms`` are
the four of ``FORMS`` unless its vocabulary says otherwise (stage 7: ``sunit``, ``interleaving``,
``rust-harness`` and ``differential``, a test that runs its workload with and without Level 0 and
compares, ADR-022 F.2; stage 8: the four of ``FORMS``, ``differential`` and ``trace``, a test whose
verdict is the trace check's, ADR-028 K.2).
The stage-4 plan was committed empty by slice M4.0 (ADR-018 N); WS-D4 planned every row in round
1, with the test skeletons of the conformance packages. The stage-5 plan was committed empty by
slice M5.0 (ADR-019 A.7, Q.5), for WS-D5 to fill in M5's round 1; the stage-6 plan by slice M6.0
(ADR-020 A.7, R.5), and WS-D6 planned its 51 rows in M6's round 1, with every row's test written
to skip until the slices of ADR-020 S it names had merged — all of them run since WS-F4.2, and
WS-D6's round 2 reviewed every ambiguity entry, each now "Settled" or "Open". The stage-7 plan was
committed empty by slice M8.0 (ADR-022 K.1, K.2, L.3); WS-D8.1 planned its two rows in M8's round
1, with the skeletons of Conformance-LevelZero, each test skipping until the slices it names have
merged. The stage-8 plan was committed empty by slice M9.0 (ADR-028 N.1, N.2, O.3); WS-D9.1 planned
its eight rows in M9's round 1, with the skeletons of LevelZeroPrefixTest,
ConformanceLevel0ExhaustionTest and Example20Level0SuffixRecovery and the not-rows' (N.3), each
test skipping until the slices it names have merged.

``--matrix`` and ``--plan`` override the repository paths (the plan defaults to
``conformance/stage<N>-plan.toml``). ``tools/stage2_plan.py`` is this tool with ``--stage 2``.
Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

from matrixlib import MATRIX, ROOT, display_path, load_matrix

RUST_PACKAGE = "mt-conformance"
RUST_TEST_PREFIX = f"{RUST_PACKAGE}::"
FORMS = ("sunit", "interleaving", "rust-harness", "fault-injection")
# Mirrors mt_conformance::fault::InjectionPoint::symbol and AllocationClass::symbol.
INJECTION_POINTS = (
    "beforeCompoundAcceptance", "afterChildAcceptance", "duringFailureEncoding",
    "duringTransferCollectionAssembly", "duringNestedLeaseReturn", "afterLevel0EffectPublished",
    "duringAggregateConstruction",
)
ALLOCATION_CLASSES = ("application", "admission", "settlement", "reporting")
REQUIRED = ("id", "facility", "form", "package", "blocked_by", "streams", "assertion")
OPTIONAL = ("orders", "checkpoints", "injection", "companions", "ambiguity")


@dataclass(frozen=True)
class Vocabulary:
    """What a stage's plan entries may name: ``flags`` are the stage's boolean fields, present
    only when true (stage 6's ``m6b``, stage 7's ``level0`` and ``deterministic``, stage 8's those
    two and ``broad``); ``forms`` the test forms its rows may take (``FORMS`` unless the stage says
    otherwise)."""

    stage: int
    facilities: tuple[str, ...]
    packages: tuple[str, ...]
    streams: tuple[str, ...]
    checkpoints: tuple[str, ...] = ()
    flags: tuple[str, ...] = ()
    forms: tuple[str, ...] = FORMS


STAGES: dict[int, Vocabulary] = {
    2: Vocabulary(
        stage=2,
        facilities=(
            "futures-tasks", "outcome-observation", "handles", "shared-storage", "transfer",
            "capture-boundary", "safe-callables", "failure-encoding", "ledger-admission",
            "process-lifecycle",
        ),
        packages=(
            "Conformance-Concurrency", "Conformance-Transfer", "Conformance-Closures",
            "Conformance-SafeCallables", "Conformance-Schemas", "Conformance-Exhaustion",
            "Examples-ProgrammingModel", RUST_PACKAGE,
        ),
        streams=("WS-A", "WS-B", "WS-C", "WS-D", "WS-E", "WS-F", "WS-G", "WS-H"),
    ),
    # ADR-017 L and M: the actor rows of M3, the work streams of its rounds, and the
    # runtime-internal checkpoints of ADR-017 G that the scripted interleavings bind, with
    # actorClosed, which ADR-018 I adds after the closing transition (C-6-009's release point
    # since M4).
    3: Vocabulary(
        stage=3,
        facilities=(
            "actor-exclusion", "turn-initialization", "actor-isolation", "actor-composition",
            "actor-diagnostics", "mailbox-admission", "actor-lifecycle",
        ),
        packages=(
            "Conformance-Actors", "Conformance-Exhaustion", "Examples-ProgrammingModel",
            RUST_PACKAGE,
        ),
        streams=("WS-A4", "WS-D3", "WS-E4", "WS-V"),
        checkpoints=(
            "actorSendBeforeAcceptance", "actorAccepted", "actorTurnStarted", "actorTurnEnded",
            "actorClosing", "actorClosed",
        ),
    ),
    # ADR-018 M.4: the structured-execution rows of M4, the work streams of its rounds (N), and
    # the runtime-internal checkpoints of ADR-018 I (with the actor checkpoint it adds).
    4: Vocabulary(
        stage=4,
        facilities=(
            "borrowing", "disjoint-plans", "capture-boundary", "allocation-leases",
            "temporary-footprints", "redelegation", "task-scopes", "parallel-collections",
            "transfer-collections", "reductions", "structured-admission", "exhaustion",
        ),
        packages=(
            "Conformance-Borrowing", "Conformance-Allocation", "Conformance-Structured",
            "Conformance-Closures", "Conformance-Exhaustion", "Examples-ProgrammingModel",
            RUST_PACKAGE,
        ),
        streams=("WS-A6", "WS-A7", "WS-A8", "WS-C5", "WS-D4", "WS-E5", "WS-F3"),
        checkpoints=(
            "scopeForkBeforeAcceptance", "scopeForkAccepted", "scopeJoinParked",
            "collectionBeforeAdmission", "collectionAdmitted", "callbackStarted", "leaseGranted",
            "leaseReturnBeforeAcceptance", "leaseReturned", "collectionHandoffBeforeAcceptance",
            "collectionHandoffAccepted", "actorClosed",
        ),
    ),
    # ADR-019 Q.5 (slice M5.0): the transaction rows of M5, the work streams of its rounds (R),
    # and the runtime-internal checkpoints of ADR-019 P with the three earlier ones its
    # interleavings bind (a shared write's acceptance, a borrow's return, a fork's acceptance).
    5: Vocabulary(
        stage=5,
        facilities=(
            "attempts", "rollback-coverage", "cancellation", "effects", "shared-memory",
            "failure-export", "exhaustion", "suspended-access", "shared-regions", "safe-callables",
            "value-evolution", "instrumentation",
        ),
        packages=(
            "Conformance-Transactions", "Conformance-SharedAccess", "Conformance-Schemas",
            "Conformance-Exhaustion", "Conformance-SafeCallables", "Conformance-ValueEvolution",
            "Examples-ProgrammingModel", RUST_PACKAGE,
        ),
        streams=("WS-T1", "WS-T2", "WS-X1", "WS-A9", "WS-C6", "WS-D5", "WS-E6"),
        checkpoints=(
            "atomicEntered", "atomicBeforeCommit", "atomicCommitted", "atomicRetrying",
            "atomicAbortIntercepted", "atomicRolledBack", "awaitParked", "awaitBeforeAccess",
            "sharedRegionCreateBeforeAcceptance", "sharedWriteBeforeAcceptance", "leaseReturned",
            "scopeForkAccepted",
        ),
    ),
    # ADR-020 R.5 (slice M6.0): the closed-child rows of M6, the work streams of its rounds (S),
    # and the runtime-internal checkpoints of ADR-020 P with the earlier ones its interleavings
    # bind (a callback's start, a collection's admission, a lease's grant and return, a join's
    # park, a shared write's acceptance, the transaction's). WS-D6's round 1 added the flag m6b,
    # J.5's rows that need a member run ahead of its predecessor's establishment (round 2);
    # WS-A10.2 added awaitBeforeAccess, the arrival a queued shared-storage access passes before
    # it performs (ADR-019 P), which the rows of delayed writes read from the trace.
    6: Vocabulary(
        stage=6,
        facilities=(
            "nested-transactions", "closed-children", "ordered-establishment", "witnesses",
            "recovery", "derived-cancellation", "structured-outcomes", "transaction-local-grants",
            "transactional-allocation", "callback-identity",
        ),
        packages=(
            "Conformance-ClosedChildren", "Conformance-TransactionLocal", "Conformance-Allocation",
            "Examples-ProgrammingModel", RUST_PACKAGE,
        ),
        streams=("WS-T3", "WS-T4", "WS-F4", "WS-A10", "WS-X2", "WS-C7", "WS-D6", "WS-E7"),
        checkpoints=(
            "nestedEntered", "nestedMerged", "nestedRolledBack", "childCompleted",
            "childEstablished", "childInvalidated", "childPromoted", "familyDoomed",
            "callbackStarted", "collectionAdmitted", "leaseGranted", "leaseReturned",
            "scopeJoinParked", "sharedWriteBeforeAcceptance", "awaitBeforeAccess", "atomicEntered",
            "atomicBeforeCommit", "atomicCommitted", "atomicRetrying", "atomicAbortIntercepted",
            "atomicRolledBack",
        ),
        flags=("m6b",),
    ),
    # ADR-022 K.1, K.2 (slice M8.0): the restricted Level 0 rows of M8 (stage 7), the work streams
    # of its rounds (L.2), the runtime-internal checkpoints of N.2 with the earlier ones its
    # interleavings bind (a child's acceptance, a lease's grant and return, a transaction's entry,
    # a join's park, an outcome's await, a shared write's acceptance), the flags `level0` (the
    # row runs only under the session flag) and `deterministic` (an interleaving leg that needs
    # `--reference --level0`), and the form `differential` beside three of the four (F.2). Slice
    # M8.0 committed the plan empty; WS-D8.1 planned the two rows with their skeletons in M8's round
    # 1 and added `scopeForkBeforeAcceptance` (ADR-018 I: the forking owner's arrival just before a
    # fork's acceptance, where a fork's grant takes effect — F-34.3-192's grant leg; `leaseGranted`
    # is a sequential-lending grant's).
    7: Vocabulary(
        stage=7,
        facilities=(
            "speculative-attempts", "deferred-references", "level0-barriers", "level0-oracle",
            "level0-progress", "level0-hashes", "level0-statement",
        ),
        packages=("Conformance-LevelZero", "Conformance-Statement", RUST_PACKAGE),
        streams=("WS-L", "WS-D8", "WS-P2"),
        checkpoints=(
            "level0Issued", "level0Started", "level0Completed", "level0Resolving",
            "level0Accepted", "level0Dropped", "level0Rewound", "childAccepted", "leaseGranted",
            "leaseReturned", "atomicEntered", "scopeJoinParked", "awaitOutcomeParked",
            "sharedWriteBeforeAcceptance", "scopeForkBeforeAcceptance",
        ),
        flags=("level0", "deterministic"),
        forms=("sunit", "interleaving", "rust-harness", "differential"),
    ),
    # ADR-028 N.1 (slice M9.0): the broader Level 0 rows of M9 (stage 8), the work streams of its
    # rounds (O.2), stage 7's fifteen checkpoints with R.2's three of the chain, the flags `level0`
    # and `deterministic` with `broad` (the row runs only under `--level0=broad`), and the forms
    # of FORMS — `fault-injection` among them, which row 6 of §27.6.10 needs (X-27.6.10-06,
    # F-34.3-142) — with stage 7's `differential` and the new `trace`, a test whose verdict is
    # the trace check's (K.2). Slice M9.0 committed the plan empty; WS-D9.1 planned the eight rows
    # with their skeletons in M9's round 1 (six interleaving rows, two fault-injection rows).
    8: Vocabulary(
        stage=8,
        facilities=(
            "level0-segments", "level0-tracking", "level0-recovery", "level0-prefix",
            "level0-coordination", "level0-resources", "level0-views", "level0-fallback",
            "level0-statement",
        ),
        packages=(
            "Conformance-LevelZero", "Conformance-Exhaustion", "Examples-ProgrammingModel",
            "Conformance-Statement", RUST_PACKAGE,
        ),
        streams=("WS-L", "WS-D9", "WS-P6"),
        checkpoints=(
            "level0Issued", "level0Started", "level0Completed", "level0Resolving",
            "level0Accepted", "level0Dropped", "level0Rewound", "childAccepted", "leaseGranted",
            "leaseReturned", "atomicEntered", "scopeJoinParked", "awaitOutcomeParked",
            "sharedWriteBeforeAcceptance", "scopeForkBeforeAcceptance", "level0Validated",
            "level0Published", "level0Recovered",
        ),
        flags=("level0", "deterministic", "broad"),
        forms=FORMS + ("differential", "trace"),
    ),
}


def plan_path(stage: int) -> Path:
    """The repository's plan file of ``stage``."""
    return ROOT / "conformance" / f"stage{stage}-plan.toml"


def vocabulary(stage: int) -> Vocabulary:
    """The vocabulary of ``stage``; ``KeyError`` for a stage without one."""
    return STAGES[stage]


def load_plan(path: Path) -> list[dict]:
    """The ``[[row]]`` tables of the plan in file order. Raises ``OSError``/``ValueError``."""
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    rows = data.get("row", [])
    if not isinstance(rows, list):
        raise ValueError("'row' must be an array of tables")
    return rows


def _is_str_list(value, allow_empty: bool = False) -> bool:
    return isinstance(value, list) and (allow_empty or value) and all(isinstance(v, str) and v for v in value)


def check_row(row: dict, vocab: Vocabulary) -> list[str]:
    """Problems of one plan entry (field presence, enumerations, form-specific rules)."""
    rid = row.get("id", "?")
    problems = [f"{rid}: missing field {name!r}" for name in REQUIRED if name not in row]
    for name in row:
        if name not in REQUIRED + OPTIONAL + vocab.flags:
            problems.append(f"{rid}: unknown field {name!r}")
    for flag in vocab.flags:
        if flag in row and row[flag] is not True:
            problems.append(f"{rid}: {flag}, when present, is true")
    if problems:
        return problems
    if row["facility"] not in vocab.facilities:
        problems.append(f"{rid}: facility {row['facility']!r} is not one of {', '.join(vocab.facilities)}")
    form, package = row["form"], row["package"]
    if form not in vocab.forms:
        problems.append(f"{rid}: form {form!r} is not one of {', '.join(vocab.forms)}")
    if package not in vocab.packages:
        problems.append(f"{rid}: package {package!r} is not one of {', '.join(vocab.packages)}")
    if form == "rust-harness" and package != RUST_PACKAGE:
        problems.append(f"{rid}: a rust-harness row lives in {RUST_PACKAGE}, not {package!r}")
    if form != "rust-harness" and package == RUST_PACKAGE:
        problems.append(f"{rid}: only rust-harness rows live in {RUST_PACKAGE}")
    if not _is_str_list(row["blocked_by"]):
        problems.append(f"{rid}: blocked_by must be a non-empty array of strings")
    if not _is_str_list(row["streams"]) or any(s not in vocab.streams for s in row["streams"]):
        problems.append(f"{rid}: streams must be a non-empty array drawn from {', '.join(vocab.streams)}")
    if not isinstance(row["assertion"], str) or not row["assertion"].strip():
        problems.append(f"{rid}: assertion must be a non-empty string")
    orders = row.get("orders")
    if form == "interleaving":
        if not _is_str_list(orders) or len(set(orders)) != len(orders):
            problems.append(f"{rid}: an interleaving row needs a non-empty array of distinct orders")
    elif orders is not None:
        problems.append(f"{rid}: only interleaving rows declare orders")
    checkpoints = row.get("checkpoints")
    if checkpoints is not None:
        if form != "interleaving":
            problems.append(f"{rid}: only interleaving rows declare runtime checkpoints")
        elif not vocab.checkpoints:
            problems.append(f"{rid}: stage {vocab.stage} names no runtime checkpoints")
        elif not _is_str_list(checkpoints) or len(set(checkpoints)) != len(checkpoints) \
                or any(c not in vocab.checkpoints for c in checkpoints):
            problems.append(f"{rid}: checkpoints must be distinct names drawn from {', '.join(vocab.checkpoints)}")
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
    companions = row.get("companions")
    if companions is not None:
        if form == "rust-harness":
            problems.append(f"{rid}: a rust-harness row's Rust tests are its own, not companions")
        elif not _is_str_list(companions) or len(set(companions)) != len(companions) \
                or any(not c.startswith(RUST_TEST_PREFIX) for c in companions):
            problems.append(f"{rid}: companions must be distinct {RUST_TEST_PREFIX}module::test names")
    if "ambiguity" in row and (not isinstance(row["ambiguity"], str) or not row["ambiguity"].strip()):
        problems.append(f"{rid}: ambiguity, when present, is a non-empty string")
    return problems


def check_plan(rows: list[dict], stage_ids: list[str], vocab: Vocabulary,
               tests_by_id: dict[str, list[str]] | None = None) -> list[str]:
    """Problems that make ``--check`` fail: malformed entries, duplicates, rows missing from
    either side, plan entries that are not stage rows of the matrix and, when ``tests_by_id``
    (the matrix's ``tests`` per row) is given, rust-harness rows whose tests include no
    ``mt-conformance::`` name, other rows that list one their plan entry does not declare as a
    companion (or declare a companion the matrix does not list), and interleaving rows with
    corpus tests but fewer than one per declared order."""
    problems: list[str] = []
    seen: Counter[str] = Counter()
    stage = vocab.stage
    for row in rows:
        row_problems = check_row(row, vocab)
        problems += row_problems
        rid = row.get("id")
        if isinstance(rid, str):
            seen[rid] += 1
        if tests_by_id is not None and isinstance(rid, str) and rid in tests_by_id and not row_problems:
            tests = tests_by_id[rid]
            rust = [t for t in tests if t.startswith(RUST_TEST_PREFIX)]
            corpus = [t for t in tests if not t.startswith(RUST_TEST_PREFIX)]
            if row["form"] == "rust-harness" and tests and not rust:
                problems.append(f"{rid}: a rust-harness row with tests must list an {RUST_TEST_PREFIX}module::test")
            if row["form"] != "rust-harness":
                companions = row.get("companions", [])
                undeclared = [t for t in rust if t not in companions]
                unlisted = [c for c in companions if c not in rust]
                if undeclared:
                    problems.append(f"{rid}: only rust-harness rows list {RUST_TEST_PREFIX} tests, other rows "
                                    f"their declared companions ({', '.join(undeclared)})")
                if unlisted:
                    problems.append(f"{rid}: declared companion(s) the matrix does not list: {', '.join(unlisted)}")
            if row["form"] == "interleaving" and corpus and len(corpus) < len(row["orders"]):
                problems.append(f"{rid}: {len(row['orders'])} orders but {len(corpus)} test(s); one test method per order")
    for rid, n in sorted(seen.items()):
        if n > 1:
            problems.append(f"{rid}: planned {n} times")
    expected = set(stage_ids)
    for rid in sorted(set(seen) - expected):
        problems.append(f"{rid}: planned but not a stage-{stage} row of the matrix")
    for rid in stage_ids:
        if rid not in seen:
            problems.append(f"{rid}: stage-{stage} row without a plan entry")
    return problems


def render_report(rows: list[dict], vocab: Vocabulary) -> str:
    """Counts per form, package, facility and stream (and runtime checkpoint where the stage
    names them), plus the ambiguous rows."""
    out = [f"{len(rows)} stage-{vocab.stage} rows planned", ""]
    for title, key in (("form", "form"), ("package", "package"), ("facility", "facility")):
        counts = Counter(str(r.get(key, "?")) for r in rows)
        out.append(f"By {title}:")
        out += [f"  {name:<28} {n:>3}" for name, n in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))]
        out.append("")
    streams = Counter(s for r in rows for s in r.get("streams", []) if isinstance(s, str))
    primary = Counter(r["streams"][0] for r in rows if _is_str_list(r.get("streams")))
    out.append("By stream (rows the stream unblocks; primary in parentheses):")
    out += [f"  {name:<28} {streams[name]:>3} ({primary.get(name, 0)})" for name in sorted(streams)]
    if vocab.checkpoints:
        bound = Counter(c for r in rows for c in (r.get("checkpoints") or []) if isinstance(c, str))
        out += ["", "By runtime checkpoint (interleaving rows that bind it):"]
        out += [f"  {name:<28} {bound.get(name, 0):>3}" for name in vocab.checkpoints]
    for flag in vocab.flags:
        flagged = [r["id"] for r in rows if r.get(flag) is True and "id" in r]
        out += ["", f"Flagged {flag}: {len(flagged)}"]
        out += [f"  {rid}" for rid in flagged]
    ambiguous = [r["id"] for r in rows if r.get("ambiguity")]
    out += ["", f"Ambiguous or partly testable as written: {len(ambiguous)}"]
    out += [f"  {rid}" for rid in ambiguous]
    return "\n".join(out)


def parse_args(argv: list[str], prog: str = "stage_plan.py") -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog=prog,
        description="Validate conformance/stage<N>-plan.toml against the stage-N rows of the matrix.")
    parser.add_argument("--stage", type=int, required=True, choices=sorted(STAGES), metavar="N",
                        help=f"the stage whose plan to check ({', '.join(str(s) for s in sorted(STAGES))})")
    parser.add_argument("--check", action="store_true", help="exit 1 on any problem instead of reporting")
    parser.add_argument("--matrix", type=Path, default=MATRIX, metavar="FILE",
                        help="matrix file (default: conformance/matrix.toml)")
    parser.add_argument("--plan", type=Path, default=None, metavar="FILE",
                        help="plan file (default: conformance/stage<N>-plan.toml)")
    return parser.parse_args(argv)


def main(argv: list[str], prog: str = "stage_plan.py") -> int:
    args = parse_args(argv, prog)
    name = prog.removesuffix(".py")
    vocab = vocabulary(args.stage)
    plan = args.plan if args.plan is not None else plan_path(args.stage)
    try:
        reqs = load_matrix(args.matrix)
    except (OSError, ValueError, KeyError) as exc:
        print(f"{name}: cannot read matrix {args.matrix}: {exc}", file=sys.stderr)
        return 2
    try:
        rows = load_plan(plan)
    except (OSError, ValueError) as exc:
        print(f"{name}: cannot read plan {plan}: {exc}", file=sys.stderr)
        return 2
    stage_ids = [r.id for r in reqs if r.stage == vocab.stage]
    problems = check_plan(rows, stage_ids, vocab, {r.id: list(r.tests) for r in reqs if r.stage == vocab.stage})
    for p in problems:
        print(f"{name}: {p}", file=sys.stderr)
    if args.check:
        if problems:
            print(f"{name}: {len(problems)} problem(s)", file=sys.stderr)
            return 1
        print(f"{name}: {len(rows)} plan entries match the {len(stage_ids)} stage-{vocab.stage} rows of "
              f"{display_path(args.matrix)}")
        return 0
    print(render_report(rows, vocab))
    if problems:
        print(f"{name}: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
