#!/usr/bin/env python3
"""Restricted Level 0's differential check across sessions (ADR-022 F.2-F.4, K.4; slice WS-D8.2).

The oracle of restricted Level 0 is the reference executor without the session flag (§21.4,
§34.2; ADR-022 A.2): every program's committed projection under ``--level0`` must refine it, so a
difference in what a program or a test can tell — a workload's digest, a test's outcome or its
failure's message — is a defect of Level 0 by definition, never of the oracle (F.2). This tool
compares the two at the level of sessions; ``Conformance-LevelZero.Level0WorkloadTest`` compares
them inside one process. Three commands::

    tools/level0_diff.py results --pair ORACLE[,ORACLE...] FLAGGED[,FLAGGED...] [--pair ...]
        [--traces] [--trace-tests FILE] [--require-passing TEXT]...
                     compare results files of manytalk test --coverage (the stage-7 gate's step 4,
                     scripts/stage7-gate.sh): every test of each pair's flagged files against the
                     worst outcome of its oracle files
    tools/level0_diff.py tests [--manytalk PATH] [--image PATH] [--filter TEXT]...
        [--seed N | --seeds A..B] [--workers N] [--timeout S] [--test-budget K] [--out DIR]
        [--traces] [--trace-tests FILE] [--require-passing TEXT]...
                     run a test selection under --reference (the oracle), --reference --level0 and
                     --parallel --level0, each with --coverage into DIR, and compare them
    tools/level0_diff.py workloads [--manytalk PATH] [--image PATH] [--seeds A..B]
        [--workers N]... [--expression TEMPLATE] [--timeout S]
                     evaluate a workload program per seed — (Level0Workload seed: N) digest by
                     default — with manytalk run under --reference without the flag (the oracle)
                     and with --level0 under --reference and --parallel (each --workers count, 1
                     and the default by default), and compare the digests

The rules of a comparison (F.2, K.4):

- *Outcomes.* A test's status under the flag is its status in the oracle, and a failure's or a
  skip's message is the oracle's once the seed prefix (``[seed 7] ``) is dropped — the oracle runs
  one seed where a soak runs many. Two oracle skips do not bind: a test that runs only under the
  flag (``Level0Case >> requireLevelZero``: "needs manytalk --level0 …") and a test that needs the
  build's feature (``needs feature fault-injection``) may pass under the flag, and must not fail
  there. A flagged test the oracle's files never ran is reported: every flagged selection is
  compared with an oracle that ran it.
- *Traces* (``--traces``). For the single-process scripted tests — a script fixes the order of
  every arrival when one process makes them all, so Level 0 must leave that order alone, the
  attempts it interleaves being invisible to the program (F.2) — the pass trace the results file
  records (``checkpoints``: a failing entry's, and since WS-D8.2 a passing single-seed scripted
  test's) is compared flag on against off with the runtime-internal ``level0…`` names left out
  (ADR-022 L1.1's departure 10: every attempt's arrivals are recorded). The tests are named in
  ``conformance/level0-trace-tests.toml``: the results file names no process and no role, so the
  list is how a test is recognised as single-process (F.2's explicit list). A trace is compared in
  a pair of single-seed runs of one executor and one seed; a listed test without a trace in such a
  pair is reported. A multi-process test's arrivals may reorder under the flag — the attempt entry
  shifts the seeded draws —, a legal difference (§21.5), which is why no other trace is compared.
- *Required passes* (``--require-passing TEXT``): every flagged test whose name contains TEXT
  passed — K.4's "every Level0WorkloadTest passing", whose digests are compared inside it.
- *Workloads.* A workload's digest under the flag is the oracle's for the same seed, under every
  executor; the flagged runs attempted (accepted + dropped > 0), so that the comparison is never
  vacuous, and the oracle considered no candidate at all (F.6: the flag off never does).

Exit status: 0 when nothing disagrees, 1 on a disagreement (or a missing trace, a required test
that did not pass, a vacuous or failed run), 2 on invalid input. Every disagreement is printed as
``level0_diff: DISAGREEMENT …`` and the last line says ``level0_diff: differential check
passed: …`` or ``… FAILED: …``. Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import proctree

REPO = Path(__file__).resolve().parent.parent
TRACE_TESTS = REPO / "conformance" / "level0-trace-tests.toml"
# The skips of the oracle that do not bind (the module's docstring, "Outcomes").
LEVEL0_SKIP = "needs manytalk --level0"
FEATURE_SKIP = "needs feature fault-injection"
SEED_PREFIX = re.compile(r"^\[seed \d+\] ")
LEVEL0_CHECKPOINT = "level0"
SEVERITY = {"skipped": 0, "passed": 1, "failed": 2, "error": 3}
DEFAULT_WORKLOAD = "(Level0Workload seed: {seed}) digest"
# The program a workload's expression runs in (manytalk run --eval): the expression's digest, the
# candidates the session considered and the attempts it resolved (accepted + dropped) over it,
# RuntimeDiagnostics levelZero's fields 2, 4 and 5 (ADR-022 N.1), answered as one String,
# 'candidates attempted digest'.
WORKLOAD_PROGRAM = (
    "| before digest after candidates attempted | "
    "before := RuntimeDiagnostics levelZero. "
    "digest := [ {expression} ] value. "
    "after := RuntimeDiagnostics levelZero. "
    "candidates := (after at: 2) - (before at: 2). "
    "attempted := (after at: 4) + (after at: 5) - (before at: 4) - (before at: 5). "
    "candidates printString , ' ' , attempted printString , ' ' , "
    "(digest isString ifTrue: [ digest ] ifFalse: [ digest printString ])"
)


class InputError(Exception):
    """An unreadable or invalid input: exit status 2."""


@dataclass
class Entry:
    """A test's worst outcome over one or more results files."""

    test: str
    status: str
    message: str
    seeds_run: int | None
    checkpoints: list[str] | None
    source: str


@dataclass
class Results:
    """The entries of one or more results files, each test's worst outcome kept."""

    paths: list[Path]
    runs: list[dict]
    entries: dict[str, Entry] = field(default_factory=dict)

    def label(self) -> str:
        return ", ".join(display(p) for p in self.paths)

    def single_seed(self) -> tuple[str, int] | None:
        """``(mode, seed)`` when every file is a single-seed run of one executor and one seed."""
        keys = {(run.get("mode"), run.get("seed")) for run in self.runs if "seeds" not in run}
        if len(keys) == 1 and len(self.runs) == sum(1 for run in self.runs if "seeds" not in run):
            mode, seed = keys.pop()
            if isinstance(seed, int):
                return mode, seed
        return None


@dataclass
class Report:
    """What a comparison found: the disagreements, and what it compared."""

    problems: list[str] = field(default_factory=list)
    tests: int = 0
    traces: int = 0
    workloads: int = 0
    notes: list[str] = field(default_factory=list)

    def disagree(self, text: str) -> None:
        self.problems.append(text)
        print(f"level0_diff: DISAGREEMENT {text}")

    def merge(self, other: "Report") -> None:
        self.problems += other.problems
        self.tests += other.tests
        self.traces += other.traces
        self.workloads += other.workloads
        self.notes += other.notes


def display(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def load_results(paths: list[Path]) -> Results:
    """The worst outcome of every test over ``paths``, results files of ``manytalk test
    --coverage`` (``docs/conformance.md``, "Results schema"); at equal severity the entry that ran
    the most seeds wins, and a trace is kept from the entry chosen."""
    results = Results(paths=list(paths), runs=[])
    for path in paths:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise InputError(f"{path}: {exc}") from exc
        if not isinstance(data, dict) or not isinstance(data.get("results"), list):
            raise InputError(f"{path}: not a results file (an object with 'run' and 'results')")
        if data.get("version", 1) != 1:
            raise InputError(f"{path}: unsupported schema version {data.get('version')!r}")
        run = data.get("run") if isinstance(data.get("run"), dict) else {}
        results.runs.append(run)
        for i, raw in enumerate(data["results"]):
            if not isinstance(raw, dict) or not isinstance(raw.get("test"), str) \
                    or raw.get("status") not in SEVERITY:
                raise InputError(f"{path}: results[{i}] has no test name or a status outside "
                                 f"{', '.join(SEVERITY)}")
            checkpoints = raw.get("checkpoints")
            entry = Entry(raw["test"], raw["status"], raw.get("message") or "", raw.get("seeds_run"),
                          checkpoints if isinstance(checkpoints, list) else None, display(path))
            current = results.entries.get(entry.test)
            if current is None or SEVERITY[entry.status] > SEVERITY[current.status] or (
                    SEVERITY[entry.status] == SEVERITY[current.status]
                    and (entry.seeds_run or 0) > (current.seeds_run or 0)):
                results.entries[entry.test] = entry
    return results


def without_seed(message: str) -> str:
    """A message without its seed prefix, ``[seed 7] `` (manytalk test's, for a failure)."""
    return SEED_PREFIX.sub("", message, count=1)


def outcome(entry: Entry) -> str:
    return entry.status + (f": {without_seed(entry.message)}" if entry.message else "")


def compare_outcomes(oracle: Results, flagged: Results) -> Report:
    """Every flagged test against the oracle's worst outcome (the module's "Outcomes")."""
    report = Report()
    for test, entry in sorted(flagged.entries.items()):
        report.tests += 1
        reference = oracle.entries.get(test)
        if reference is None:
            report.disagree(f"{test}: ran under the flag ({entry.source}) but in none of the oracle's "
                            f"files ({oracle.label()})")
            continue
        unbound = reference.status == "skipped" and (
            reference.message.startswith(LEVEL0_SKIP) or reference.message.startswith(FEATURE_SKIP))
        if unbound:
            if entry.status in ("failed", "error"):
                report.disagree(f"{test}: the oracle skips it ({reference.message}), and under the flag "
                                f"it {outcome(entry)} ({entry.source})")
            continue
        if entry.status != reference.status or without_seed(entry.message) != without_seed(reference.message):
            report.disagree(f"{test}: the oracle {outcome(reference)} ({reference.source}), under the flag "
                            f"{outcome(entry)} ({entry.source})")
    return report


def load_trace_tests(path: Path) -> list[str]:
    """The traced tests of ``conformance/level0-trace-tests.toml``, the scripted tests whose
    scripts fix every arrival: one ``[[group]]`` per reason, each with its ``reason`` and its
    ``tests`` (``Package.Class>>selector``), a test listed once."""
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise InputError(f"{path}: {exc}") from exc
    names = []
    for i, group in enumerate(data.get("group", [])):
        if not isinstance(group, dict) or not isinstance(group.get("reason"), str) or not group["reason"].strip():
            raise InputError(f"{path}: group[{i}] needs a reason")
        tests = group.get("tests")
        if not isinstance(tests, list) or not tests or not all(isinstance(t, str) and ">>" in t for t in tests):
            raise InputError(f"{path}: group[{i}] needs tests, names Package.Class>>selector")
        names += tests
    if len(set(names)) != len(names):
        raise InputError(f"{path}: a test is listed twice")
    return names


def program_trace(checkpoints: list[str]) -> list[str]:
    """A pass trace with the runtime-internal ``level0…`` names left out (ADR-022 N.2)."""
    return [name for name in checkpoints if not name.startswith(LEVEL0_CHECKPOINT)]


def compare_traces(oracle: Results, flagged: Results, tests: list[str]) -> Report:
    """The listed tests' pass traces flag on against off (the module's "Traces")."""
    report = Report()
    pair = oracle.single_seed(), flagged.single_seed()
    if pair[0] is None or pair[0] != pair[1]:
        report.notes.append(f"no traces compared between {oracle.label()} and {flagged.label()}: not "
                            f"single-seed runs of one executor and one seed")
        return report
    for test in tests:
        if test not in flagged.entries:
            continue
        before, after = oracle.entries.get(test), flagged.entries[test]
        if before is None or before.checkpoints is None or after.checkpoints is None:
            if after.status == "skipped" or (before is not None and before.status == "skipped"):
                continue
            report.disagree(f"{test}: no pass trace to compare in {oracle.label()} and {flagged.label()} "
                            f"(a listed single-process scripted test records one, conformance/"
                            f"level0-trace-tests.toml)")
            continue
        report.traces += 1
        a, b = program_trace(before.checkpoints), program_trace(after.checkpoints)
        if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            report.disagree(f"{test}: its pass trace under the flag differs from the oracle's at position "
                            f"{at + 1} (the level0 names left out): oracle {' '.join(a[at:at + 4]) or '(end)'}, "
                            f"under the flag {' '.join(b[at:at + 4]) or '(end)'}")
    return report


def require_passing(flagged: list[Results], patterns: list[str]) -> Report:
    """Every test matching a pattern passed in every flagged file that ran it; a pattern that no
    flagged file matched is reported (a selection without the test is no disagreement)."""
    report = Report()
    for pattern in patterns:
        matched = 0
        missed: dict[str, list[Entry]] = {}
        for results in flagged:
            for test, entry in sorted(results.entries.items()):
                if pattern not in test:
                    continue
                matched += 1
                if entry.status != "passed":
                    missed.setdefault(test, []).append(entry)
        # One disagreement per test, however many flagged files ran it.
        for test, entries in sorted(missed.items()):
            first = entries[0]
            others = f" and {len(entries) - 1} more file(s)" if len(entries) > 1 else ""
            report.disagree(f"{test}: required to pass under the flag, {outcome(first)} ({first.source}{others})")
        if matched == 0:
            report.disagree(f"no test matching {pattern!r} ran under the flag "
                            f"({', '.join(r.label() for r in flagged)})")
        else:
            print(f"level0_diff: {matched} flagged result(s) of tests matching {pattern!r} checked to pass")
    return report


def compare_pair(oracle: Results, flagged: Results, traces: list[str] | None) -> Report:
    report = compare_outcomes(oracle, flagged)
    if traces is not None:
        report.merge(compare_traces(oracle, flagged, traces))
    print(f"level0_diff: {flagged.label()} against the oracle {oracle.label()}: {report.tests} test(s)"
          + (f", {report.traces} trace(s)" if traces is not None else "")
          + (f", {len(report.problems)} disagreement(s)" if report.problems else ", every outcome the oracle's"))
    for note in report.notes:
        print(f"level0_diff: note: {note}")
    return report


def finish(report: Report) -> int:
    counts = f"{report.tests} test outcome(s), {report.traces} trace(s), {report.workloads} workload run(s)"
    if report.problems:
        print(f"level0_diff: differential check FAILED: {len(report.problems)} disagreement(s) over {counts}")
        return 1
    print(f"level0_diff: differential check passed: {counts} compared, none disagreeing with the oracle")
    return 0


def paths_of(text: str) -> list[Path]:
    paths = [Path(p) for p in text.split(",") if p]
    if not paths:
        raise InputError(f"{text!r} names no results file")
    return paths


def cmd_results(args: argparse.Namespace) -> int:
    traces = load_trace_tests(args.trace_tests) if args.traces else None
    report = Report()
    flagged_files = []
    for oracle_text, flagged_text in args.pair:
        flagged = load_results(paths_of(flagged_text))
        flagged_files.append(flagged)
        report.merge(compare_pair(load_results(paths_of(oracle_text)), flagged, traces))
    report.merge(require_passing(flagged_files, args.require_passing))
    return finish(report)


def run_command(argv: list[str], timeout: float) -> subprocess.CompletedProcess:
    """Run one manytalk command under a wall-clock limit; a timeout is an input problem. On Windows
    the program is resolved as ``tools/proctree.py`` resolves it — ``target/release/manytalk`` is
    ``manytalk.exe``, a ``#!`` stand-in runs under its interpreter (ADR-024 C.2, item 3)."""
    try:
        return subprocess.run(proctree.command(argv), capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired as exc:
        raise InputError(f"{' '.join(argv)}: no answer within {timeout:g} s") from exc
    except OSError as exc:
        raise InputError(f"{argv[0]}: {exc}") from exc


def seed_range(text: str) -> tuple[int, int]:
    match = re.fullmatch(r"(\d+)\.\.(\d+)", text)
    if match is None or int(match.group(1)) > int(match.group(2)):
        raise argparse.ArgumentTypeError(f"{text!r} is not a seed range A..B with A <= B")
    return int(match.group(1)), int(match.group(2))


def cmd_tests(args: argparse.Namespace) -> int:
    traces = load_trace_tests(args.trace_tests) if args.traces else None
    if traces is not None and args.seeds is not None:
        raise InputError("--traces compares the pass traces of single-seed runs: give --seed N, not --seeds")
    args.out.mkdir(parents=True, exist_ok=True)
    common = [str(args.manytalk), "test"] + (["--image", str(args.image)] if args.image else [])
    for text in args.filter:
        common += ["--filter", text]
    seeds = ["--seeds", f"{args.seeds[0]}..{args.seeds[1]}"] if args.seeds else ["--seed", str(args.seed)]
    budget = ["--test-budget", str(args.test_budget)] if args.test_budget is not None else []
    timeout = ["--timeout", str(args.timeout)] if args.timeout is not None else []
    workers = ["--workers", str(args.workers)] if args.workers else ["--parallel"]
    runs = {
        "oracle": ["--reference"] + seeds + timeout,
        "reference-level0": ["--reference", "--level0"] + seeds + timeout,
        "parallel-level0": workers + ["--level0"] + seeds + budget + timeout,
    }
    files = {}
    for name, flags in runs.items():
        path = args.out / f"{name}.json"
        path.unlink(missing_ok=True)
        done = run_command(common + flags + ["--coverage", "-o", str(path)], args.limit)
        counts = [line for line in done.stdout.splitlines() if re.match(r"^\d+ tests: ", line)]
        print(f"level0_diff: {name}: {counts[-1] if counts else 'no count line'} (exit {done.returncode})")
        if not path.exists():
            raise InputError(f"{name}: manytalk test wrote no results file ({done.stderr.strip()[:200]})")
        files[name] = path
    oracle = load_results([files["oracle"]])
    report = Report()
    flagged_files = []
    for name in ("reference-level0", "parallel-level0"):
        flagged = load_results([files[name]])
        flagged_files.append(flagged)
        report.merge(compare_pair(oracle, flagged, traces if name == "reference-level0" else None))
    report.merge(require_passing(flagged_files, args.require_passing))
    return finish(report)


def parse_workload_line(stdout: str) -> tuple[int, int, str] | None:
    """``(candidates, attempted, digest)`` from manytalk run's printed String, or None."""
    lines = [line for line in stdout.splitlines() if line.strip()]
    if not lines:
        return None
    printed = lines[-1]
    if len(printed) < 2 or printed[0] != "'" or printed[-1] != "'":
        return None
    text = printed[1:-1].replace("''", "'")
    match = re.fullmatch(r"(-?\d+) (-?\d+) (.*)", text, re.DOTALL)
    if match is None:
        return None
    return int(match.group(1)), int(match.group(2)), match.group(3)


def cmd_workloads(args: argparse.Namespace) -> int:
    if "{seed}" not in args.expression:
        raise InputError("--expression needs {seed}, where the seed goes")
    common = [str(args.manytalk), "run"] + (["--image", str(args.image)] if args.image else [])
    report = Report()
    workers = args.workers or [1, 0]
    for seed in range(args.seeds[0], args.seeds[1] + 1):
        program = WORKLOAD_PROGRAM.replace("{expression}", args.expression.replace("{seed}", str(seed)))
        configurations = [("oracle", ["--reference", "--seed", str(seed)]),
                          ("reference --level0", ["--reference", "--level0", "--seed", str(seed)])]
        for count in workers:
            flags = ["--workers", str(count)] if count else ["--parallel"]
            configurations.append((f"{' '.join(flags)} --level0", flags + ["--level0"]))
        answers = {}
        for name, flags in configurations:
            done = run_command(common + flags + ["--eval", program], args.timeout)
            parsed = parse_workload_line(done.stdout) if done.returncode == 0 else None
            if parsed is None:
                report.disagree(f"workload seed {seed} under {name}: no digest (exit {done.returncode}: "
                                f"{(done.stderr or done.stdout).strip()[:300]})")
                continue
            answers[name] = parsed
            report.workloads += 1
        if "oracle" not in answers:
            continue
        candidates, _, digest = answers["oracle"]
        if candidates != 0:
            report.disagree(f"workload seed {seed}: the oracle considered {candidates} candidate(s); the flag "
                            f"off considers none (ADR-022 F.6)")
        for name, (_, attempted, flagged) in answers.items():
            if name == "oracle":
                continue
            if flagged != digest:
                at = next((i for i, (x, y) in enumerate(zip(digest, flagged)) if x != y),
                          min(len(digest), len(flagged)))
                report.disagree(f"workload seed {seed}: the digest under {name} differs from the oracle's at "
                                f"character {at + 1}: oracle {digest[at:at + 40]!r}, under the flag "
                                f"{flagged[at:at + 40]!r}")
            if attempted <= 0 and not args.allow_vacuous:
                report.disagree(f"workload seed {seed} under {name}: no attempt was accepted or dropped, so the "
                                f"comparison is vacuous (ADR-022 F.2)")
    print(f"level0_diff: workloads {args.seeds[0]}..{args.seeds[1]} ({args.expression}): {report.workloads} "
          f"run(s), " + (f"{len(report.problems)} disagreement(s)" if report.problems else "every digest the oracle's"))
    return finish(report)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="level0_diff.py",
        description="Restricted Level 0's differential check: a test's outcome or a workload's digest under "
                    "--level0 against the reference executor without it, the oracle (ADR-022 F.2-F.4, K.4).")
    commands = parser.add_subparsers(dest="command", required=True)
    traced = argparse.ArgumentParser(add_help=False)
    traced.add_argument("--traces", action="store_true",
                        help="also compare the pass traces of the single-process scripted tests, flag on against off")
    traced.add_argument("--trace-tests", type=Path, default=TRACE_TESTS, metavar="FILE",
                        help="the single-process scripted tests (default: conformance/level0-trace-tests.toml)")
    traced.add_argument("--require-passing", action="append", default=[], metavar="TEXT",
                        help="every flagged test whose name contains TEXT must have passed (repeatable)")
    results = commands.add_parser("results", parents=[traced],
                                  help="compare results files of manytalk test --coverage")
    results.add_argument("--pair", nargs=2, action="append", required=True, metavar=("ORACLE", "FLAGGED"),
                         help="comma lists of results files: the oracle's (flag off, --reference) and the flagged "
                              "runs' (repeatable)")
    manytalk = argparse.ArgumentParser(add_help=False)
    manytalk.add_argument("--manytalk", type=Path, default=REPO / "target" / "release" / "manytalk", metavar="PATH",
                          help="the binary (default: target/release/manytalk)")
    manytalk.add_argument("--image", type=Path, metavar="PATH", help="the image (default: the binary's lookup)")
    tests = commands.add_parser("tests", parents=[traced, manytalk],
                                help="run a test selection with and without the flag and compare")
    tests.add_argument("--filter", action="append", default=[], metavar="TEXT", help="manytalk test --filter")
    group = tests.add_mutually_exclusive_group()
    group.add_argument("--seed", type=int, default=1, metavar="N", help="a single-seed run (default 1)")
    group.add_argument("--seeds", type=seed_range, metavar="A..B", help="every seed of A..B")
    tests.add_argument("--workers", type=int, metavar="N", help="the flagged parallel run's workers (default: all)")
    tests.add_argument("--timeout", type=int, metavar="S", help="manytalk test --timeout")
    tests.add_argument("--test-budget", type=int, metavar="K", help="the parallel run's --test-budget")
    tests.add_argument("--out", type=Path, default=REPO / "build" / "level0-diff", metavar="DIR",
                       help="where the three results files go (default: build/level0-diff)")
    tests.add_argument("--limit", type=float, default=3600, metavar="S", help="each run's wall-clock limit")
    workloads = commands.add_parser("workloads", parents=[manytalk],
                                    help="compare a workload program's digest with and without the flag")
    workloads.add_argument("--seeds", type=seed_range, default=(1, 20), metavar="A..B",
                           help="the workload's seeds, one manytalk run per seed and configuration (default 1..20)")
    workloads.add_argument("--workers", type=int, action="append", metavar="N",
                           help="a parallel configuration's workers, repeatable; 0 the default count "
                                "(default: 1 and 0)")
    workloads.add_argument("--expression", default=DEFAULT_WORKLOAD, metavar="TEMPLATE",
                           help="the program's expression with {seed} (default: %(default)s)")
    workloads.add_argument("--timeout", type=float, default=120, metavar="S", help="each run's wall-clock limit")
    workloads.add_argument("--allow-vacuous", action="store_true",
                           help="do not require the flagged runs to have attempted")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    try:
        args = parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    try:
        return {"results": cmd_results, "tests": cmd_tests, "workloads": cmd_workloads}[args.command](args)
    except InputError as exc:
        print(f"level0_diff: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
