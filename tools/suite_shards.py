#!/usr/bin/env python3
"""A run of the image suite split into shards, side by side (slice WS-K85): ``scripts/check.sh``'s
JIT exit stress in two, and since 2026-12-31 its ``--low-latency`` leg of the reference executor. Standard
library only.

``manytalk test`` runs its tests one at a time, about a core, and the exit stress's run is the
longest of the check's suites (WS-PF2: 156 s against 56 s for the reference form). This tool plans
N shards of it as ``--filter`` arguments, one per test class — ``Package.Class>>``, which selects
that class's tests and nothing else, since a class's name is unique —, and the check runs the
shards side by side, each with the run's options, each into a results file and a stats file of its
own; ``tools/level0_diff.py results`` takes the shards' results files as the one flagged side of
the pairing (``--complete-pair ORACLE A.json,B.json``: every test of the oracle's ran in one of
them) and checks their JIT counts per shard, a process each, as it checks a whole run's.

- **The tests** are the classes of ``--tests``, a results file of the whole suite (check.sh's
  reference run, which runs before): each of its classes in exactly one shard. A class whose filter
  would also select another class's test (a name inside another's) is refused, so that the shards
  stay a partition.
- **The plan** is longest-processing-time first by class, by each class's summed ``duration_ms``
  in ``--tests``: the longest class to the shard with the least, ties to the shard with fewer
  classes, then to the lower shard, so that durations all zero deal the classes round. The
  reference run's durations balance the exit stress's shards within 4 % (WS-PF2's runs: 79.0 and
  76.3 s of the stress run's 155.3). Fewer classes than shards is refused: a shard without a
  filter would run the whole suite.
- **The output**: ``OUT/shard-N.args``, one argument per line (``--filter`` then the class's text),
  and a line per shard on standard output with its classes, tests and planned milliseconds.

Exit status 0, or 2 for a bad argument or input.

Usage::

    tools/suite_shards.py plan --tests RESULTS.json --shards N --out DIR
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


class InputError(Exception):
    pass


def tests_of(path: Path) -> list[dict]:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise InputError(f"{path}: {exc}") from exc
    results = data.get("results") if isinstance(data, dict) else None
    if not isinstance(results, list) or not all(isinstance(r, dict) and isinstance(r.get("test"), str)
                                                for r in results):
        raise InputError(f"{path}: not a results file (an object with 'results', each entry a 'test')")
    return results


def class_of(test: str) -> str:
    """``Package.Class`` of ``Package.Class>>selector``."""
    return test.partition(">>")[0]


def durations(entries: list[dict]) -> dict[str, float]:
    """Each class's summed ``duration_ms``."""
    out: dict[str, float] = {}
    for r in entries:
        ms = r.get("duration_ms")
        out[class_of(r["test"])] = out.get(class_of(r["test"]), 0.0) + (ms if isinstance(ms, (int, float)) else 0)
    return out


def plan(tests: list[str], known: dict[str, float], shards: int) -> list[list[str]]:
    """The classes of ``tests`` in ``shards`` lists, longest first to the least loaded."""
    classes = sorted({class_of(t) for t in tests})
    for c in classes:
        text = c + ">>"
        others = [t for t in tests if text in t and class_of(t) != c]
        if others:
            raise InputError(f"the filter {text!r} would also select {others[0]}: the shards would overlap")
    if len(classes) < shards:
        raise InputError(f"{len(classes)} class(es) for {shards} shards: a shard would have no filter "
                         "and run the whole suite")
    loads = [0.0] * shards
    out: list[list[str]] = [[] for _ in range(shards)]
    for c in sorted(classes, key=lambda c: (-known.get(c, 0.0), c)):
        i = min(range(shards), key=lambda i: (loads[i], len(out[i]), i))
        out[i].append(c)
        loads[i] += known.get(c, 0.0)
    assert all(out), out
    return out


def cmd_plan(args: argparse.Namespace) -> int:
    entries = tests_of(args.tests)
    tests = [r["test"] for r in entries]
    if not tests:
        raise InputError(f"{args.tests}: no test")
    known = durations(entries)
    shards = plan(tests, known, args.shards)
    args.out.mkdir(parents=True, exist_ok=True)
    for old in args.out.glob("shard-*.args"):
        old.unlink()
    for i, shard in enumerate(shards, 1):
        with open(args.out / f"shard-{i}.args", "w", encoding="utf-8", newline="\n") as f:
            for c in shard:
                f.write(f"--filter\n{c}>>\n")
        count = sum(1 for t in tests if class_of(t) in shard)
        print(f"suite_shards: shard {i}: {len(shard)} classes, {count} tests, "
              f"{sum(known.get(c, 0.0) for c in shard):.0f} ms planned")
    return 0


def shard_count(text: str) -> int:
    if not text.isdigit() or int(text) < 1:
        raise argparse.ArgumentTypeError(f"{text!r} is not a positive count")
    return int(text)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Plan the image suite's shards (slice WS-K85).")
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("plan", help="write each shard's --filter arguments")
    p.add_argument("--tests", type=Path, required=True, metavar="RESULTS",
                   help="a results file of the whole suite: the classes to split, by their durations")
    p.add_argument("--shards", type=shard_count, required=True, metavar="N")
    p.add_argument("--out", type=Path, required=True, metavar="DIR")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    try:
        return cmd_plan(args)
    except InputError as exc:
        print(f"suite_shards: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
