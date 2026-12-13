#!/usr/bin/env python3
"""The tools' tests module by module, several side by side: ``scripts/check.sh``'s lane P (slice
WS-K85; WS-PF1 measured 148 s one after another, 24 s eight at once). Standard library only; macOS,
Windows and Linux.

``python3 -B -m unittest discover -s tools/tests`` runs every module of ``tools/tests`` in one
process, one test after another. This tool runs **the same modules with the same command**, each
alone in a process of its own — ``python3 -B -m unittest discover -s tools/tests -p <module>.py``,
from the repository's root, so that each module finds what it found before (``tools/tests`` first
on the path, ``helpers``) —, at most ``--jobs`` at once (default 8), the modules whose last run took
longest first (``--record``, this checkout's, never committed), and:

- **What runs:** every module discover's default pattern finds, ``test*.py`` at the top of
  ``tools/tests`` (a package there, which discover would enter, is refused: name its modules); the
  modules named on the command line instead, when any is.
- **Output:** each module's output whole when it ends, under a line naming it, its verdict, its
  count of tests and its wall time, so that no two modules' lines interleave; then every module's
  verdict in name order, the tests counted, and each failing module named again with the command
  that reruns it alone.

Exit status 0 when every module passed, 1 when any failed, 2 for a bad argument or no module. A
module is failed by its command's exit status: under Python 3.12 and later a ``test*.py`` module
without a test exits 5 (unittest's "no tests ran"), and fails here, where the whole discover run
passed it among the others.

Usage::

    tools/tool_tests.py [--jobs N] [--record FILE] [MODULE...]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TESTS = REPO / "tools" / "tests"
DEFAULT_JOBS = 8
RAN = re.compile(r"^Ran (\d+) tests? in ", re.MULTILINE)


@dataclass
class Outcome:
    module: str
    status: int
    seconds: float
    tests: int | None
    text: str


def modules_of(tests: Path) -> list[str]:
    """The modules ``unittest discover -s tests`` loads: ``test*.py`` at the top, by name. A package
    (a directory with ``__init__.py``) is refused, since this tool runs modules only."""
    packages = sorted(d.name for d in tests.iterdir() if d.is_dir() and (d / "__init__.py").is_file())
    if packages:
        raise ValueError(f"{', '.join(packages)}: a test package in {tests}, which this tool does not run")
    return sorted(p.stem for p in tests.glob("test*.py") if p.is_file())


def start_of(tests: Path) -> str:
    """The directory discover starts in, from the repository's root: ``tools/tests``; a directory
    outside the checkout (the tool's own tests' temporary one) by its absolute path, since no
    relative path leads from one drive to another on Windows (slice WS-K88: ``os.path.relpath``
    raised there with the temporary directory on another drive than the checkout)."""
    tests = Path(os.path.abspath(tests))
    try:
        return tests.relative_to(REPO).as_posix()
    except ValueError:
        return tests.as_posix()


def command(module: str, tests: Path = TESTS) -> list[str]:
    """The command that runs ``module`` alone, as ``unittest discover`` runs it in the whole suite."""
    return [sys.executable, "-B", "-m", "unittest", "discover", "-s", start_of(tests), "-p", f"{module}.py"]


def rerun(module: str, tests: Path = TESTS) -> str:
    return f"python3 -B -m unittest discover -s {start_of(tests)} -p {module}.py"


def run_one(module: str, tests: Path = TESTS) -> Outcome:
    started = time.monotonic()
    done = subprocess.run(command(module, tests), cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    text = done.stdout.decode("utf-8", errors="replace")
    ran = RAN.findall(text)
    return Outcome(module, done.returncode, time.monotonic() - started, int(ran[-1]) if ran else None, text)


def load_record(path: Path) -> dict[str, float]:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    modules = data.get("modules") if isinstance(data, dict) else None
    return {k: float(v) for k, v in (modules or {}).items() if isinstance(v, (int, float))}


def save_record(path: Path, record: dict[str, float], outcomes: list[Outcome]) -> None:
    record = dict(record)
    record.update({o.module: round(o.seconds, 2) for o in outcomes})
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"modules": dict(sorted(record.items()))}, indent=1) + "\n", encoding="utf-8")
    except OSError as error:
        print(f"tool_tests: the record {path} cannot be written: {error}", file=sys.stderr)


def report(o: Outcome, tests: Path, out) -> None:
    verdict = "passed" if o.status == 0 else f"FAILED (exit {o.status})"
    count = "?" if o.tests is None else str(o.tests)
    print(f"---- {start_of(tests)}/{o.module}.py: {verdict}, {count} tests in {o.seconds:.1f} s ----", file=out)
    out.write(o.text if o.text.endswith("\n") or not o.text else o.text + "\n")
    out.flush()


def run(modules: list[str], *, jobs: int, record_path: Path, tests: Path = TESTS, out=sys.stdout) -> int:
    record = load_record(record_path)
    # The longest first by the last run; a module without a record first of all.
    order = sorted(modules, key=lambda m: (m in record, -record.get(m, 0.0), m))
    print(f"tool_tests: {len(modules)} modules of {start_of(tests)}, at most {jobs} at once", file=out, flush=True)
    lock = threading.Lock()
    outcomes: list[Outcome] = []
    started = time.monotonic()

    def one(module: str) -> None:
        o = run_one(module, tests)
        with lock:
            outcomes.append(o)
            report(o, tests, out)

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for future in [pool.submit(one, m) for m in order]:
            future.result()
    elapsed = time.monotonic() - started
    save_record(record_path, record, outcomes)
    failed = sorted(o.module for o in outcomes if o.status != 0)
    total = sum(o.tests or 0 for o in outcomes)
    print("\ntool_tests: every module, by name:", file=out)
    for o in sorted(outcomes, key=lambda o: o.module):
        verdict = "passed" if o.status == 0 else f"FAILED (exit {o.status})"
        print(f"  {o.module}: {verdict}, {'?' if o.tests is None else o.tests} tests, {o.seconds:.1f} s", file=out)
    print(f"tool_tests: {len(outcomes)} modules, {total} tests in {elapsed:.1f} s", file=out)
    if failed:
        print(f"tool_tests: FAILED: {len(failed)} module{'' if len(failed) == 1 else 's'}; each alone:", file=out)
        for module in failed:
            print(f"  {rerun(module, tests)}    (its output printed above)", file=out)
        out.flush()
        return 1
    print("tool_tests: passed", file=out, flush=True)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Run the tools' tests module by module, several side by side "
                                                 "(slice WS-K85; check.sh's lane P).")
    parser.add_argument("--jobs", type=int, default=DEFAULT_JOBS, metavar="N",
                        help="modules at once (default %(default)s)")
    parser.add_argument("--record", default="target/tool-tests.json", metavar="FILE",
                        help="this checkout's record of each module's wall time, for the order (default %(default)s)")
    parser.add_argument("modules", nargs="*", metavar="MODULE", help="the modules to run (default: every one)")
    options = parser.parse_args(argv)
    if options.jobs < 1:
        parser.error("--jobs takes a positive count")
    try:
        found = modules_of(TESTS)
    except ValueError as error:
        print(f"tool_tests: {error}", file=sys.stderr)
        return 2
    modules = [m.removesuffix(".py") for m in options.modules] or found
    unknown = [m for m in modules if m not in found]
    if unknown or not modules:
        print(f"tool_tests: no module {', '.join(unknown) or 'at all'} in {TESTS}", file=sys.stderr)
        return 2
    record = Path(options.record)
    return run(modules, jobs=options.jobs, record_path=record if record.is_absolute() else REPO / record)


if __name__ == "__main__":
    sys.exit(main())
