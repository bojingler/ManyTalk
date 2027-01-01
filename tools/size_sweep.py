#!/usr/bin/env python3
"""The size sweep of the size-sensitivity audit (slice WS-K70; docs/maintain/archive/size-sensitivity-audit.md).

A cross-check, not the proof: the audit's forcing tests force each size-sensitive condition
directly; this tool looks for any outcome that moves with the corpus's size or layout, as WS-K69's
Level 0 deadlock did at exactly 654 classes. For every point it copies the corpus, adds a package
of generated padding classes, methods or selectors (``Sweep-Padding``, requiring only
``Kernel-Objects``: the load order puts it after the ``Kernel-*`` packages and before ``System``,
so that the index of every class of ``System``, ``SUnit``, the tests and the tools, and of every
metaclass, moves by the padding), builds an image (optionally with another hash salt), records
the build's time, the image's size and the time to open it, runs the size-sensitive legs and
compares every test's outcome with a baseline: the first point of the same salt, or — for a
salt with one point, the salt sweep — the first salt's run of that point. Four commands::

    tools/size_sweep.py run --manytalk BIN --out DIR [--corpus DIR] [--points SPEC]
        [--salts LIST] [--legs LIST] [--filter TEXT]... [--jobs N] [--workers N]
        [--timeout S] [--leg-limit S] [--probes] [--keep] [--resume] [--rerun] [--repeat N]
                     build and run every point, writing DIR/<salt>/<point>/ and DIR/summary.json;
                     --resume keeps the points whose legs an earlier run finished (it does not
                     compare the binary, the corpus or the options with that run's); with
                     --rerun, then ``rerun DIR``
    tools/size_sweep.py rerun DIR [--manytalk BIN] [--corpus DIR] [--jobs N] [--repeat N]
        [--workers N] [--timeout S]
                     run every test whose outcome differs from its baseline again alone, under
                     its own salt and point and under its baseline's: DIR/reruns.json
    tools/size_sweep.py report DIR
                     print the summary table and every outcome that differs from its baseline
                     (and the reruns, where ``rerun`` ran)
    tools/size_sweep.py padding --out DIR --point SPEC
                     write the padding package of one point into DIR (for a hand-built corpus)

A point is ``c<N>`` (N padding classes, each with ``--methods`` methods of selectors of its own),
``c<N>m<K>`` (K methods each), ``s<S>`` (one class with S methods of distinct selectors: the
selector-heavy case, S more symbols) or ``base`` (no padding package at all). ``--points``
takes points and ranges separated by commas: ``c0..32`` is ``c0`` to ``c32`` one by one,
``c64,c1000m4,s5000``. ``--salts`` takes ``default``, integers (``manytalk build --salt``) and
ranges ``A..B``, separated by commas (``default,1..32``): another salt moves every Symbol's hash
and every identity hash without changing the corpus, the corpus-independent forcing run of the
audit's finding F11 (tests that pass by a lucky order).

The suite's salt sweep (slice WS-K83; the audit's section 7), the form a release gate runs::

    tools/size_sweep.py run --manytalk target/release/manytalk --out DIR --points base \
        --salts default,1..32 --legs suite-ref,suite-par-jit-off,suite-par-jit-on \
        --workers 4 --jobs 3 --rerun

``rerun`` (or ``run --rerun``) tells a lucky hash order from load: every test whose outcome
differs from its baseline runs again alone (``--filter`` its name, a session of its own, the
leg's executor and options), ``--repeat`` times, under its salt and point and under the
baseline's. ``--filter`` matches a substring of ``Package.Class>>selector``, so a test whose name
contains the test's runs beside it; only the named test's outcome is read. A difference is
*load* when every run alone, under both, shows the baseline's outcome (a timeout beside the
other jobs, a knock-on); *reproduces alone* when the runs under its salt differ from the
baseline's (an order dependence or a runtime defect, which its message tells apart); *context*
when they agree with each other but not with the baseline's outcome (the outcome hangs on what
ran before it in the sweep's session); *missing* when one of the two legs, though it ran to its
end, did not report the test at all. Every class but load fails the sweep.

A leg that fails as a run — its wall limit (``--leg-limit``) reached, an exit status other than 0
or 1, no outcome in its results file — and a point that ran no leg (its build failed, it raised,
``--manytalk`` is not the binary) fail the sweep too, with or without ``--rerun``: their tests'
outcomes are absent, not moved, and none of them runs again alone. ``run`` exits 1 on any
difference or such failure; ``run --rerun`` and ``rerun`` exit 1 on such a failure or a
difference that is not load. ``run`` drops an earlier run's ``reruns.json``, and ``report`` uses
one only if it holds every test difference of the summary.

The legs (``--legs``, comma-separated; all six by default):

    lz-ref-restricted   test --filter Conformance-LevelZero --level0            (reference)
    lz-ref-broad        test --filter Conformance-LevelZero --level0=broad      (reference)
    lz-par-restricted   test --filter Conformance-LevelZero --parallel --level0
    lz-par-broad        test --filter Conformance-LevelZero --parallel --level0=broad
    suite-par-jit-off   test --parallel --jit off   (the suite, or --filter's selection)
    suite-par-jit-on    test --parallel --jit on
    suite-ref           test                        (the reference executor; not by default)

The JIT compiles on macOS on arm64, Windows and Linux on x86-64 only; elsewhere ``--jit on`` runs
interpreted with a notice, and ``suite-par-jit-on`` is a second ``suite-par-jit-off``.

``--workers N`` runs the parallel legs with ``--workers N`` instead of ``--parallel``, so that
several points side by side (``--jobs``) do not oversubscribe the machine (``--jobs`` above 1 with
``--parallel`` legs warns: shared cores make the wall-clock per-test limit fail tests that pass
alone); ``--timeout S`` is passed to every leg (the per-test limit; the runtime's default
otherwise). ``--probes`` times a few walks the audit names (findings F7, F8, F16, F17) inside
the image: ``Smalltalk allClasses``, the selector index's first ``implementorsOf:`` and a
``sendersOf:``, a thousand
lookups of a global that is absent, ``classNamed:`` of an absent class, the walk ``Smalltalk keys
do: [ … Smalltalk at: … ]`` (the selector index's and Find class's) and the interning of two
thousand new Symbols that sort before every other (each shifts the whole sorted table). Times
are wall-clock and untimed in the project's sense: recorded, never compared against a threshold.

Standard library only (ADR-007).
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

PACKAGE = "Sweep-Padding"
CLASS_PREFIX = "SweepPad"
SELECTOR_PREFIX = "sweepPad"

LEGS = {
    "lz-ref-restricted": ["--filter", "Conformance-LevelZero", "--level0"],
    "lz-ref-broad": ["--filter", "Conformance-LevelZero", "--level0=broad"],
    "lz-par-restricted": ["--filter", "Conformance-LevelZero", "PARALLEL", "--level0"],
    "lz-par-broad": ["--filter", "Conformance-LevelZero", "PARALLEL", "--level0=broad"],
    "suite-par-jit-off": ["SUITE", "PARALLEL", "--jit", "off"],
    "suite-par-jit-on": ["SUITE", "PARALLEL", "--jit", "on"],
    "suite-ref": ["SUITE"],
}
DEFAULT_LEGS = [leg for leg in LEGS if leg != "suite-ref"]

PROBES = r"""| clock t |
clock := [ :aBlock | | start | start := SystemClock monotonicMillis. aBlock value. SystemClock monotonicMillis - start ].
t := OrderedCollection new.
t add: 'allClasses' -> (clock value: [ Smalltalk allClasses size ]).
t add: 'implementorsFirst' -> (clock value: [ PackageManager implementorsOf: #printOn: ]).
t add: 'implementorsAgain' -> (clock value: [ PackageManager implementorsOf: #printOn: ]).
t add: 'senders' -> (clock value: [ PackageManager sendersOf: #printOn: ]).
t add: 'absentGlobal1000' -> (clock value: [ 1 to: 1000 do: [ :i | Smalltalk at: #SweepNoSuchGlobal ifAbsent: [ nil ] ] ]).
t add: 'classNamedAbsent' -> (clock value: [ Smalltalk classNamed: #SweepNoSuchClass ]).
t add: 'globalsWalk' -> (clock value: [ | absent | absent := [ nil ]. Smalltalk keys do: [ :k | Smalltalk at: k ifAbsent: absent ] ]).
t add: 'intern2000' -> (clock value: [ 1 to: 2000 do: [ :i | ('AAAsweepProbe', i printString) asSymbol ] ]).
(t collect: [ :each | each key , '=' , each value printString ]) asArray"""


# ---------------------------------------------------------------------------------------------
# Points and the padding package


def parse_point(text: str) -> tuple[str, int, int]:
    """``(kind, count, methods)`` of a point: ``("c", N, K)``, ``("s", S, 0)`` or ``("base", 0,
    0)``; ``methods`` is -1 where ``--methods`` decides."""
    if text == "base":
        return ("base", 0, 0)
    m = re.fullmatch(r"c(\d+)(?:m(\d+))?", text)
    if m:
        return ("c", int(m.group(1)), int(m.group(2)) if m.group(2) is not None else -1)
    m = re.fullmatch(r"s(\d+)", text)
    if m:
        return ("s", int(m.group(1)), 0)
    raise ValueError(f"not a point: {text!r} (c<N>, c<N>m<K>, s<S> or base)")


def expand_points(spec: str) -> list[str]:
    """The points of ``--points``: entries separated by commas, a range ``c<A>..<B>`` standing
    for its plain ``c`` points one by one; duplicates dropped, order kept."""
    points: list[str] = []
    for entry in (e.strip() for e in spec.split(",")):
        if not entry:
            continue
        m = re.fullmatch(r"c(\d+)\.\.(\d+)", entry)
        if m:
            a, b = int(m.group(1)), int(m.group(2))
            if b < a:
                raise ValueError(f"empty range: {entry!r}")
            points.extend(f"c{n}" for n in range(a, b + 1))
            continue
        parse_point(entry)
        points.append(entry)
    seen: set[str] = set()
    return [p for p in points if not (p in seen or seen.add(p))]


def expand_salts(spec: str) -> list[str]:
    """The salts of ``--salts``: ``default``, decimal integers and ranges ``A..B`` (each salt of
    the range one by one), separated by commas; duplicates dropped, order kept."""
    salts: list[str] = []
    for entry in (e.strip() for e in spec.split(",")):
        if not entry:
            continue
        m = re.fullmatch(r"(\d+)\.\.(\d+)", entry)
        if m:
            a, b = int(m.group(1)), int(m.group(2))
            if b < a:
                raise ValueError(f"empty range of salts: {entry!r}")
            salts.extend(str(n) for n in range(a, b + 1))
        elif entry == "default" or entry.isdigit():
            salts.append(entry)
        else:
            raise ValueError(f"not a salt: {entry!r} (default, an integer or A..B)")
    seen: set[str] = set()
    return [s for s in salts if not (s in seen or seen.add(s))]


def class_name(i: int) -> str:
    return f"{CLASS_PREFIX}{i:05d}"


def padding_files(point: str, methods: int) -> dict[str, str]:
    """The padding package of ``point`` as ``{file name: text}``; empty for ``base``. Classes are
    ``IdentityObject`` subclasses; every method answers a literal, and every selector is the
    class's own, so that each method adds one Symbol."""
    kind, count, k = parse_point(point)
    if kind == "base":
        return {}
    per_class = methods if k < 0 else k
    files = {
        "package.st": (
            f'"Padding generated by tools/size_sweep.py for point {point}: classes, methods and\n'
            'selectors no program sends, which move the class indices, the symbol table and the\n'
            "image's size (the size-sensitivity audit, slice WS-K70)."
            f"\"\nPackage {{ #name : #'{PACKAGE}', #requires : [ #'Kernel-Objects' ] }}\n"
        )
    }
    if kind == "c":
        classes = [(class_name(i), per_class) for i in range(1, count + 1)]
    else:
        classes = [(class_name(1), count)]
    for name, n in classes:
        lines = [
            f'"Padding class of the size sweep (point {point})."',
            "Class {",
            f"\t#name : #{name},",
            "\t#superclass : #IdentityObject,",
            f"\t#category : '{PACKAGE}'",
            "}",
        ]
        for j in range(1, n + 1):
            selector = f"{SELECTOR_PREFIX}{name[len(CLASS_PREFIX):]}m{j}"
            lines += ["", "{ #category : #padding }", f"{name} >> {selector} [", f"\t^ {j}", "]"]
        files[f"{name}.class.st"] = "\n".join(lines) + "\n"
    return files


def write_padding(directory: Path, point: str, methods: int) -> int:
    """Writes the padding package of ``point`` into ``directory`` (created); answers the files
    written."""
    files = padding_files(point, methods)
    if not files:
        return 0
    directory.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        (directory / name).write_text(text, encoding="utf-8")
    return len(files)


# ---------------------------------------------------------------------------------------------
# Running a point


def run_timed(argv: list[str], log: Path, limit: float | None, cwd: Path | None = None) -> dict:
    """Runs ``argv`` with its output in ``log``: its exit status (``None`` past ``limit``) and its
    wall time."""
    started = time.monotonic()
    with open(log, "wb") as out:
        try:
            proc = subprocess.run(
                argv, stdout=out, stderr=subprocess.STDOUT, timeout=limit, cwd=cwd
            )
            status = proc.returncode
        except subprocess.TimeoutExpired:
            status = None
    return {"status": status, "seconds": round(time.monotonic() - started, 3)}


BUILD_STATS = re.compile(
    r"(?P<packages>\d+) packages, (?P<classes>\d+) classes .*?, (?P<methods>\d+) methods"
)
IMAGE_STATS = re.compile(
    r": (?P<bytes>\d+) bytes \((?P<words>\d+) heap words.*?(?P<symbols>\d+) symbols"
)


BUILT_IN = re.compile(r"built in (?P<built>[0-9.]+) s")


def parse_build_log(text: str) -> dict:
    stats: dict = {}
    m = BUILT_IN.search(text)
    if m:
        stats["built_seconds"] = float(m.group("built"))
    m = BUILD_STATS.search(text)
    if m:
        stats.update({k: int(v) for k, v in m.groupdict().items()})
    m = IMAGE_STATS.search(text)
    if m:
        stats.update({k: int(v) for k, v in m.groupdict().items()})
    return stats


def leg_argv(args, leg: str, image: Path, results: Path, only: str | None = None) -> list[str]:
    """The leg's ``manytalk test`` command; with ``only``, the one test of that name alone (its
    ``--filter`` in place of the leg's selection)."""
    argv = [str(args.manytalk), "test", "--image", str(image)]
    parts = iter(LEGS[leg])
    for part in parts:
        if part == "PARALLEL":
            argv += ["--workers", str(args.workers)] if args.workers else ["--parallel"]
        elif part == "SUITE":
            for f in [] if only else args.filter or []:
                argv += ["--filter", f]
        elif part == "--filter" and only:
            next(parts)
        else:
            argv.append(part)
    if only:
        argv += ["--filter", only]
    if args.timeout:
        argv += ["--timeout", str(args.timeout)]
    return argv + ["--coverage", "-o", str(results)]


def read_outcomes(results: Path) -> dict[str, str]:
    """``{test: status}`` of a results file (the worst status of a test's seeds)."""
    order = ["passed", "skipped", "failed", "error"]
    outcomes: dict[str, str] = {}
    try:
        data = json.loads(results.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return outcomes
    for r in data.get("results", []):
        test, status = r.get("test"), r.get("status", "?")
        old = outcomes.get(test)
        if old is None or (order.index(status) if status in order else 9) > (
            order.index(old) if old in order else 9
        ):
            outcomes[test] = status
    return outcomes


def counts(outcomes: dict[str, str]) -> dict[str, int]:
    c: dict[str, int] = {}
    for status in outcomes.values():
        c[status] = c.get(status, 0) + 1
    return dict(sorted(c.items()))


def build_image(args, salt: str, point: str, work: Path) -> tuple[Path, Path, dict]:
    """Copies the corpus into ``work``, adds the point's padding and builds the image under the
    salt: ``(corpus, image, build record)``, the build's log ``work/build.log``. The caller
    removes the corpus and the image."""
    corpus = work / "corpus"
    image = work / "image.mtimage"
    build = [str(args.manytalk), "build", str(corpus), "-o", str(image)]
    if salt != "default":
        build += ["--salt", salt]
    shutil.copytree(args.corpus, corpus)
    files = write_padding(corpus / PACKAGE, point, args.methods)
    record = run_timed(build, work / "build.log", args.leg_limit)
    record.update(parse_build_log((work / "build.log").read_text(errors="replace")))
    record["padding_files"] = files
    return corpus, image, record


def run_point(args, salt: str, point: str) -> dict:
    """Builds and runs one point; answers its record (also written as ``point.json``). With
    ``--resume``, a point whose ``point.json`` an earlier run wrote is taken as it is when every
    leg asked for ran to its end ([`leg_trouble`]: exit 0 or 1, outcomes read); a leg killed by
    an interrupt or a hold, or one that failed as a run, runs the point again. The binary, the
    corpus and the options are not compared with the earlier run's."""
    work = args.out / salt / point
    if getattr(args, "resume", False) and (work / "point.json").is_file():
        record = json.loads((work / "point.json").read_text(encoding="utf-8"))
        legs = record.get("legs") or {}
        if all(leg_trouble(legs.get(leg)) is None for leg in args.legs):
            return record
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    corpus = work / "corpus"
    image = work / "image.mtimage"
    record: dict = {"salt": salt, "point": point}
    try:
        corpus, image, record["build"] = build_image(args, salt, point, work)
        record["padding_files"] = record["build"].pop("padding_files")
        if record["build"]["status"] == 0 and image.exists():
            record["image_bytes"] = image.stat().st_size
            opens = [
                run_timed(
                    [str(args.manytalk), "run", "--reference", "--image", str(image), "--eval", "0"],
                    work / "open.log",
                    args.leg_limit,
                )
                for _ in range(3)
            ]
            record["open_seconds"] = min(o["seconds"] for o in opens)
            if args.probes:
                probe = run_timed(
                    [str(args.manytalk), "run", "--reference", "--image", str(image), "--eval", PROBES],
                    work / "probes.log",
                    args.leg_limit,
                )
                text = (work / "probes.log").read_text(errors="replace")
                record["probes"] = dict(re.findall(r"(\w+)=(\d+)", text))
                record["probes_status"] = probe["status"]
            record["legs"] = {}
            for leg in args.legs:
                results = work / f"{leg}.json"
                argv = leg_argv(args, leg, image, results)
                run = run_timed(argv, work / f"{leg}.log", args.leg_limit)
                outcomes = read_outcomes(results)
                run["counts"] = counts(outcomes)
                record["legs"][leg] = run
                (work / f"{leg}.outcomes.json").write_text(
                    json.dumps(outcomes, indent=0, sort_keys=True), encoding="utf-8"
                )
    finally:
        # The corpus and the image go even when a leg fails (100 MB at a large point).
        if not args.keep:
            shutil.rmtree(corpus, ignore_errors=True)
            if image.exists():
                image.unlink()
    (work / "point.json").write_text(json.dumps(record, indent=1), encoding="utf-8")
    return record


def leg_trouble(run: dict | None) -> str | None:
    """Why a leg's run failed as a run, ``None`` when it ran to its end: not run, its wall limit
    reached (status ``None``), an exit status other than 0 (every test passed) or 1 (a test
    failed) — a crash, a usage error —, or no outcome read from its results file."""
    if run is None:
        return "not run"
    status = run.get("status")
    if status is None:
        return "its limit reached"
    if status not in (0, 1):
        return f"exit {status}"
    if not run.get("counts"):
        return "no outcome in its results file"
    return None


def leg_failures(records: list[dict], legs: list[str]) -> list[dict]:
    """Every point that ran no leg (its build failed, it raised, the binary is not one) and every
    leg of a point that failed as a run ([`leg_trouble`]). Their tests' outcomes are absent, not
    moved: such a failure fails the sweep, with or without ``--rerun``, and nothing of it is run
    again alone."""
    found = []
    for r in records:
        if not r.get("legs"):
            build = r.get("build") or {}
            if r.get("error"):
                why = r["error"]
            elif build.get("status") != 0:
                status = build.get("status")
                why = "its build: " + ("its limit reached" if status is None else f"exit {status}")
            else:
                why = "no image"
            found.append({"salt": r["salt"], "point": r["point"], "leg": "(the point)", "why": why})
            continue
        for leg in legs:
            why = leg_trouble(r["legs"].get(leg))
            if why:
                found.append({"salt": r["salt"], "point": r["point"], "leg": leg, "why": why})
    return found


def failure_lines(failures: list[dict]) -> list[str]:
    lines = [f"Legs that failed as runs: {len(failures)}"]
    lines += [f"- {f['salt']} {f['point']} {f['leg']}: {f['why']}" for f in failures]
    return lines


def outcomes_of(out: Path, salt: str, point: str, leg: str) -> dict[str, str]:
    path = out / salt / point / f"{leg}.outcomes.json"
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def baselines(records: list[dict]) -> list[dict | None]:
    """Each record's baseline: the first point of its salt when the salt has several points (the
    size sweep), else the first salt's record of the same point (the salt sweep); ``None`` for a
    baseline itself."""
    points: dict[str, list[dict]] = {}
    by_point: dict[str, dict] = {}
    for r in records:
        points.setdefault(r["salt"], []).append(r)
        by_point.setdefault(r["point"], r)
    chosen: list[dict | None] = []
    for r in records:
        mine = points[r["salt"]]
        base = mine[0] if len(mine) > 1 else by_point[r["point"]]
        chosen.append(None if base is r else base)
    return chosen


def differences(out: Path, records: list[dict]) -> list[dict]:
    """Every test whose outcome differs from its record's baseline ([`baselines`]). A leg that
    failed as a run, here or in the baseline ([`leg_trouble`]), gives one entry, ``(the leg)``,
    in place of its tests' absent outcomes."""
    found = []
    for r, base in zip(records, baselines(records)):
        if base is None or "legs" not in base:
            continue
        for leg, run in (r.get("legs") or {}).items():
            if leg not in (base.get("legs") or {}):
                continue
            mine_trouble, base_trouble = leg_trouble(run), leg_trouble(base["legs"][leg])
            if mine_trouble or base_trouble:
                found.append(
                    {
                        "salt": r["salt"],
                        "point": r["point"],
                        "leg": leg,
                        "test": "(the leg)",
                        "baseline": base_trouble or f"exit {base['legs'][leg].get('status')}",
                        "here": mine_trouble or f"exit {run.get('status')}",
                        "baseline_salt": base["salt"],
                        "baseline_point": base["point"],
                    }
                )
                continue
            mine = outcomes_of(out, r["salt"], r["point"], leg)
            theirs = outcomes_of(out, base["salt"], base["point"], leg)
            for test in sorted(set(mine) | set(theirs)):
                if mine.get(test) != theirs.get(test):
                    found.append(
                        {
                            "salt": r["salt"],
                            "point": r["point"],
                            "leg": leg,
                            "test": test,
                            "baseline": theirs.get(test, "absent"),
                            "here": mine.get(test, "absent"),
                            "baseline_salt": base["salt"],
                            "baseline_point": base["point"],
                        }
                    )
    return found


def read_result(results: Path, test: str) -> tuple[str, str]:
    """``(status, message)`` of ``test`` in a results file, the worst of its seeds; ``("absent",
    "")`` where the file or the test is missing."""
    order = ["passed", "skipped", "failed", "error"]
    found = ("absent", "")
    try:
        data = json.loads(results.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return found
    for r in data.get("results", []):
        if r.get("test") != test:
            continue
        status = r.get("status", "?")
        rank = order.index(status) if status in order else 9
        old = order.index(found[0]) if found[0] in order else -1
        if found[0] == "absent" or rank > old:
            found = (status, r.get("message", ""))
    return found


def rerun_group(args, salt: str, point: str, wanted: list[tuple[str, str]]) -> dict:
    """Builds the image of ``salt`` and ``point`` again and runs each ``(leg, test)`` of
    ``wanted`` alone ``args.repeat`` times: ``{(leg, test): [(status, message), …]}`` (keyed by
    ``leg + "\\t" + test`` so that it serialises)."""
    work = args.out / salt / point / "rerun"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    corpus, image = work / "corpus", work / "image.mtimage"
    found: dict = {}
    try:
        corpus, image, build = build_image(args, salt, point, work)
        for n, (leg, test) in enumerate(wanted):
            runs = []
            for k in range(max(1, args.repeat)):
                results = work / f"{n}-{k}.json"
                if build["status"] == 0 and image.exists():
                    run_timed(
                        leg_argv(args, leg, image, results, only=test),
                        work / f"{n}-{k}.log",
                        args.leg_limit,
                    )
                runs.append(read_result(results, test))
            found[f"{leg}\t{test}"] = runs
    finally:
        shutil.rmtree(corpus, ignore_errors=True)
        if image.exists():
            image.unlink()
    return found


def classify(here_alone: list, base_alone: list, baseline: str) -> str:
    """A difference's class from its runs alone (the statuses under its salt and point and under
    its baseline's) and the baseline's outcome in the sweep:

    - ``load``: every run alone, under both, shows the baseline's outcome — the difference was
      the sweep's (a timeout beside the other jobs, a knock-on);
    - ``reproduces alone``: the runs under its salt and point differ from the baseline's — an
      order dependence or a runtime defect, which the message tells apart;
    - ``context``: the runs alone agree under both but not with the baseline's outcome — the
      test's outcome hangs on what ran before it in the sweep's session, or on chance;
    - ``not run alone``: a run alone read no outcome of the test.

    Every class but ``load`` fails the sweep. A test that one side's leg did not report at all is
    never load ([`reruns`] classes it ``missing``): a leg that ran to its end left it out."""
    here = {s for s, _ in here_alone}
    base = {s for s, _ in base_alone}
    if "absent" in here or "absent" in base:
        return "not run alone"
    if here != base:
        return "reproduces alone"
    return "load" if here == {baseline} else "context"


def reruns(args, records: list[dict]) -> list[dict]:
    """Every test difference ([`differences`]) run again alone under its salt and point and under
    its baseline's ([`rerun_group`]), classified ([`classify`])."""
    diffs = [d for d in differences(args.out, records) if d["test"] != "(the leg)"]
    groups: dict[tuple[str, str], list[tuple[str, str]]] = {}
    for d in diffs:
        for key in [(d["salt"], d["point"]), (d["baseline_salt"], d["baseline_point"])]:
            if (d["leg"], d["test"]) not in groups.setdefault(key, []):
                groups[key].append((d["leg"], d["test"]))
    alone: dict[tuple[str, str], dict] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        futures = {pool.submit(rerun_group, args, s, p, w): (s, p) for (s, p), w in groups.items()}
        for f in concurrent.futures.as_completed(futures):
            alone[futures[f]] = f.result()
    found = []
    for d in diffs:
        key = f"{d['leg']}\t{d['test']}"
        here = alone[(d["salt"], d["point"])][key]
        base = alone[(d["baseline_salt"], d["baseline_point"])][key]
        # A test one leg left out, where the other reported it: never load, whatever it does alone.
        missing = "absent" in (d["here"], d["baseline"])
        kind = "missing" if missing else classify(here, base, d["baseline"])
        found.append({**d, "alone": here, "baseline_alone": base, "class": kind})
    return found


def rerun_lines(found: list[dict]) -> list[str]:
    lines = [f"Reruns alone: {len(found)}"]
    for d in found:
        here = ", ".join(s for s, _ in d["alone"])
        base = ", ".join(s for s, _ in d["baseline_alone"])
        lines.append(
            f"- {d['salt']} {d['point']} {d['leg']}: {d['test']} {d['baseline']} -> {d['here']}; "
            f"alone {here} (baseline {d['baseline_salt']} {d['baseline_point']}: {base}): "
            f"{d['class']}"
        )
        for status, message in d["alone"]:
            if message and status != "passed":
                lines.append(f"    {status}: {message[:300]}")
                break
    return lines


def summary_lines(summary: dict) -> list[str]:
    lines = [
        "| salt | point | classes | methods | symbols | image MB | build s | open s | "
        + " | ".join(summary["legs"])
        + " |",
        "|" + "---|" * (8 + len(summary["legs"])),
    ]
    for r in summary["records"]:
        b = r.get("build", {})
        cells = [
            r["salt"],
            r["point"],
            str(b.get("classes", "?")),
            str(b.get("methods", "?")),
            str(b.get("symbols", "?")),
            f"{r['image_bytes'] / 1e6:.1f}" if "image_bytes" in r else "?",
            str(b.get("seconds", "?")),
            str(r.get("open_seconds", "?")),
        ]
        for leg in summary["legs"]:
            run = (r.get("legs") or {}).get(leg)
            if run is None:
                cells.append("-")
            else:
                c = run.get("counts", {})
                bad = c.get("failed", 0) + c.get("error", 0)
                cells.append(f"{c.get('passed', 0)}/{bad} ({run['seconds']:.0f} s)")
        lines.append("| " + " | ".join(cells) + " |")
    if any("probes" in r for r in summary["records"]):
        lines += ["", "Probes (ms):", ""]
        names = sorted({k for r in summary["records"] for k in r.get("probes", {})})
        lines.append("| salt | point | " + " | ".join(names) + " |")
        lines.append("|" + "---|" * (2 + len(names)))
        for r in summary["records"]:
            p = r.get("probes", {})
            lines.append(
                f"| {r['salt']} | {r['point']} | "
                + " | ".join(str(p.get(n, "?")) for n in names)
                + " |"
            )
    lines += ["", f"Differences from the baselines: {len(summary['differences'])}"]
    for d in summary["differences"]:
        lines.append(
            f"- {d['salt']} {d['point']} {d['leg']}: {d['test']} "
            f"{d['baseline']} -> {d['here']}"
        )
    return lines


def command_run(args) -> int:
    args.manytalk = Path(args.manytalk).resolve()
    args.corpus = Path(args.corpus).resolve()
    args.out = Path(args.out).resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    # An earlier run's reruns are not this run's: `report` would take its exit status from them.
    (args.out / "reruns.json").unlink(missing_ok=True)
    points = expand_points(args.points)
    try:
        salts = expand_salts(args.salts)
    except ValueError as e:
        raise SystemExit(f"size_sweep: {e}") from None
    args.legs = [leg.strip() for leg in args.legs.split(",") if leg.strip()]
    for leg in args.legs:
        if leg not in LEGS:
            raise SystemExit(f"size_sweep: unknown leg {leg!r} (one of {', '.join(LEGS)})")
    parallel_legs = [leg for leg in args.legs if "PARALLEL" in LEGS[leg]]
    if args.jobs > 1 and parallel_legs and not args.workers:
        # Each --parallel leg takes a worker per core: two points side by side share the cores,
        # and the per-test time limit (wall-clock) then fails tests that pass alone.
        print(
            f"size_sweep: warning: --jobs {args.jobs} with --parallel legs "
            f"({', '.join(parallel_legs)}) oversubscribes the machine; pass --workers N "
            "so that jobs × N stays within the cores, or --jobs 1",
            file=sys.stderr,
        )
    jobs = [(salt, point) for salt in salts for point in points]
    records: dict[tuple[str, str], dict] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        futures = {pool.submit(run_point, args, s, p): (s, p) for s, p in jobs}
        for f in concurrent.futures.as_completed(futures):
            s, p = futures[f]
            try:
                records[(s, p)] = f.result()
            except Exception as e:  # noqa: BLE001 - a point's failure is recorded, not fatal
                records[(s, p)] = {"salt": s, "point": p, "error": repr(e)}
            r = records[(s, p)]
            legs = {k: v.get("counts") for k, v in (r.get("legs") or {}).items()}
            print(f"[{time.strftime('%H:%M:%S')}] {s} {p}: {legs or r.get('error')}", flush=True)
    ordered = [records[j] for j in jobs]
    summary = {
        "points": points,
        "salts": salts,
        "legs": args.legs,
        "options": {name: getattr(args, name) for name in OPTIONS},
        "records": ordered,
        "differences": differences(args.out, ordered),
    }
    summary["options"].update(manytalk=str(args.manytalk), corpus=str(args.corpus))
    failures = leg_failures(ordered, args.legs)
    (args.out / "summary.json").write_text(json.dumps(summary, indent=1), encoding="utf-8")
    print("\n".join(summary_lines(summary) + ["", *failure_lines(failures)]))
    if not args.rerun:
        return 1 if summary["differences"] or failures else 0
    status = write_reruns(args, ordered)
    return 1 if failures else status


# The run's options that ``rerun`` takes from ``summary.json`` (a test alone runs in its leg's
# form: the workers, the per-test limit, the padding's methods).
OPTIONS = ["workers", "timeout", "methods", "leg_limit"]


def write_reruns(args, records: list[dict]) -> int:
    found = reruns(args, records)
    (args.out / "reruns.json").write_text(json.dumps(found, indent=1), encoding="utf-8")
    print("\n".join(["", *rerun_lines(found)]))
    return 1 if any(d["class"] != "load" for d in found) else 0


def reruns_cover(found: list[dict], diffs: list[dict]) -> bool:
    """Whether a ``reruns.json`` holds every test difference of the summary (it is this sweep's)."""
    done = {(d["salt"], d["point"], d["leg"], d["test"]) for d in found}
    return all(
        (d["salt"], d["point"], d["leg"], d["test"]) in done
        for d in diffs
        if d["test"] != "(the leg)"
    )


def command_rerun(args) -> int:
    args.out = Path(args.dir).resolve()
    summary = json.loads((args.out / "summary.json").read_text(encoding="utf-8"))
    options = summary.get("options", {})
    for name in OPTIONS:
        if getattr(args, name, None) is None:
            setattr(args, name, options.get(name, 0 if name != "leg_limit" else 3600))
    for name in ["manytalk", "corpus"]:
        given = getattr(args, name) or options.get(name)
        if not given:
            raise SystemExit(f"size_sweep: rerun needs --{name} (summary.json names none)")
        setattr(args, name, Path(given).resolve())
    args.filter = None
    failures = leg_failures(summary["records"], summary["legs"])
    status = write_reruns(args, summary["records"])
    if failures:
        print("\n".join(["", *failure_lines(failures)]))
    return 1 if failures else status


def command_report(args) -> int:
    summary = json.loads((Path(args.dir) / "summary.json").read_text(encoding="utf-8"))
    summary["differences"] = differences(Path(args.dir), summary["records"])
    failures = leg_failures(summary["records"], summary["legs"])
    lines = summary_lines(summary) + ["", *failure_lines(failures)]
    try:
        found = json.loads((Path(args.dir) / "reruns.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        found = None
    if found is not None and not reruns_cover(found, summary["differences"]):
        lines += ["", "reruns.json does not hold this sweep's differences: not used"]
        found = None
    if found is not None:
        lines += ["", *rerun_lines(found)]
        status = 1 if any(d["class"] != "load" for d in found) else 0
    else:
        status = 1 if summary["differences"] else 0
    print("\n".join(lines))
    return 1 if failures else status


def command_padding(args) -> int:
    n = write_padding(Path(args.out), args.point, args.methods)
    print(f"{n} files written to {args.out}")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run", help="build and run every point")
    run.add_argument("--manytalk", required=True)
    run.add_argument("--corpus", default="corpus")
    run.add_argument("--out", required=True)
    run.add_argument("--points", default="c0..32")
    run.add_argument("--methods", type=int, default=0, help="methods per padding class")
    run.add_argument("--salts", default="default")
    run.add_argument("--legs", default=",".join(DEFAULT_LEGS))
    run.add_argument("--filter", action="append", help="the suite legs' selection")
    run.add_argument("--jobs", type=int, default=1)
    run.add_argument("--workers", type=int, default=0)
    run.add_argument("--timeout", type=float, default=0)
    run.add_argument("--leg-limit", type=float, default=3600, help="wall limit of each step")
    run.add_argument("--probes", action="store_true")
    run.add_argument("--keep", action="store_true", help="keep each point's corpus and image")
    run.add_argument("--resume", action="store_true", help="keep the points a run finished")
    run.add_argument("--rerun", action="store_true", help="then run each difference alone")
    run.add_argument("--repeat", type=int, default=1, help="runs alone of each difference")
    run.set_defaults(func=command_run)
    rerun = sub.add_parser("rerun", help="run each difference of a sweep alone")
    rerun.add_argument("dir")
    rerun.add_argument("--manytalk", help="the binary (default: the run's)")
    rerun.add_argument("--corpus", help="the corpus (default: the run's)")
    rerun.add_argument("--jobs", type=int, default=1, help="images rerun side by side")
    rerun.add_argument("--repeat", type=int, default=1, help="runs alone of each difference")
    rerun.add_argument("--workers", type=int, help="the parallel legs' (default: the run's)")
    rerun.add_argument("--timeout", type=float, help="the per-test limit (default: the run's)")
    rerun.set_defaults(func=command_rerun)
    report = sub.add_parser("report", help="print a sweep's summary")
    report.add_argument("dir")
    report.set_defaults(func=command_report)
    padding = sub.add_parser("padding", help="write one point's padding package")
    padding.add_argument("--out", required=True)
    padding.add_argument("--point", required=True)
    padding.add_argument("--methods", type=int, default=0)
    padding.set_defaults(func=command_padding)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
