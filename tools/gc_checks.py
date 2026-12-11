#!/usr/bin/env python3
"""The collector's correctness checks in the release gate (ADR-032 G.4; slice WS-H6.2): the
release gate's step 1d (``scripts/release-gate.sh``) runs G.4's checks that steps 1 to 1c and
``scripts/check.sh`` do not run, at **the machine's copy-thread counts**, through this tool and the
release binaries. Standard library only; macOS, Windows and Linux. Untimed: every check reads
outcomes and counts, never a time.

Commands::

    tools/gc_checks.py counts [--explain]
        the machine's counts (tools/machine.py's facts) as one line of three words, ``1,4,8,15 15
        32`` on the release machine and ``1,4,8,63,127 63 256`` on the owner's Windows machine:
        the copy-thread counts — 1, 4, 8, the cores less one and, where that is more, the logical
        processors less one —, the cores less one (GC stress and the determinism test), and the
        oversubscription soak's count, twice the logical processors (--explain: why, on standard
        error)
    tools/gc_checks.py heap-tests --counts LIST [--run-chain skip|only] [--test-threads N] [--limit S]
        cargo test -p mt-heap with MT_COPY_COUNTS=LIST, as G.4 names it (the test profile, its
        debug assertions on): the copy against its oracle (copy_tests) and tests/properties.rs'
        at_every_count — the restore test among them — at every count, every other test once;
        --run-chain skip leaves out the three tests of the shadows' run chain (RUN_CHAIN_TESTS),
        --run-chain only runs them alone, one at a time, and fails unless all three passed (the
        release gate: the lanes, then alone)
    tools/gc_checks.py aligned --manytalk ORACLE --image IMAGE --out DIR --counts LIST
        --program suite|fixpoint [--corpus DIR] [--stress N] [--gc-compact never|always]
        [--gc-frozen-code on|off] [--jobs N] [--limit S]
        the aligned comparison against the oracle (A.2): the oracle build (copier-oracle and
        gc-log) running Copier twice (MANYTALK_GC_THREADS=0) and the parallel copy at each count,
        its copy threads with the heap (MANYTALK_GC_EAGER=1), the reference executor, under
        MANYTALK_GC_STRESS (10000 by default); the program is the image suite at seed 1 or the
        fixpoint over the corpus; every run must pass, and over the collections the oracle repeats
        every count's collections must be the oracle's. With ``--gc-compact always`` (ADR-034
        E.4; slice WS-RC1) each count's run compacts every collection (MANYTALK_GC_COMPACT=always)
        while the oracle still copies: the same collections, live words and weak, ephemeron and
        Symbol counts (A.8), and every collection of a count's run a compaction
    tools/gc_checks.py determinism --manytalk BIN --image IMAGE --out DIR --threads N
        [--seeds A..B] [--stress N | --heap-fixed SIZE] [--gc-compact never|always]
        [--level0 restricted|broad] [--gc-frozen-code on|off] [--jobs N] [--limit S] -- FILTER...
        C.3's determinism test: the selection (the stage gates' interleaving rows) under the
        reference executor, each seed in a process of its own with a gc-log and a results file,
        at one copy thread twice, at N threads and under the count-up, the copy threads with the
        heap; every seed must repeat itself at one thread and give the same collections, results
        and checkpoint traces at N threads and under the count-up; with ``--gc-compact always``
        (ADR-034 E.4) every run compacting every collection and, flag off, a fifth run of each seed
        copying at one thread whose collections, results and traces must be the compactions' (A.8:
        the same collection points with the copy and with ``always``); with ``--level0`` every run
        under that Level 0 form (``--level0``, ``--level0=broad``), whose copies keep one thread
        while a compaction takes the collection's (ADR-034 question 7)

**The frozen code region** (ADR-033 stage C, G.8, H.3; slice WS-FC4): ``--gc-frozen-code on`` or
``off`` states ``MANYTALK_GC_FROZEN_CODE`` on every run of a check — the oracle's, which knows the
region since slice WS-FC4, as the counts' —, so that the release gate runs each check with the
region formed, the default that ships (D136), and beside it without; left out, every run takes the
binary's default, the variable never inherited from the environment.

**A compaction** (ADR-034; ``--gc-compact always``): since slice WS-RC2 its gc-log record says
``method=compact`` (a copy's ``method=copy``), which ``Log.compacted`` reads; a record without the
field, an earlier build's, is read as before: its to-space top the live words — a compaction leaves
no chunk tails —, so a record whose ``to_top_words`` is not its ``copied_words`` copied, and a copy
that left no tail would pass for a compaction, never the other way round.

**A collection compared** (``gc-log``'s record, ``mt_heap::gc_log::line``): its cause, the words
the mutators carved since the last collection (``used_words`` less the last record's
``to_top_words``), the words it copied, and the weak slots, ephemerons and Symbols it cleared —
WS-R1P.1's comparison (ADR-032's notes of slice WS-R1P.1, "The checks G.4 names for this slice").
The aligned comparison leaves the first collection's carved words out: they start from the load's
top, which the oracle's own copy lays out. **A result compared**: every entry of the results file
but its ``duration_ms``, the checkpoint traces included.

**The prefix the oracle repeats** (the aligned comparison): the image suite runs tests whose
collections depend on time — its two oracle runs agreed on 501 of 1 150 collections on the
release machine and on 957 of 1 153 on the owner's Windows machine (slices WS-R1P.1 and WS-R1P.2) —,
so every count is compared over the first collections on which the two oracle runs agree, and over
all of them, their number included, where the oracle repeats every collection (the fixpoint). A
prefix of no collection fails: the comparison would be empty.

Each command prints its verdict on lines beginning ``gc_checks: `` (the release gate's summary
repeats them) and exits 0 when the check passed, 1 when it failed and 2 on a bad argument or an
input it cannot read.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

import conformance_sync
import machine
import proctree

# The test knob of mt-heap's copy_tests and tests/properties.rs (the test code's own; the library
# reads none, ADR-032 A.6; slice WS-R1P.2).
COUNTS_KNOB = "MT_COPY_COUNTS"
# G.4's counts on every machine, before the machine's own (the cores less one, the logical
# processors less one).
BASE_COUNTS = (1, 4, 8)
# The session's test knobs (crates/manytalk/src/session.rs): the copy threads created with the heap
# instead of after the first collection past 32 MiB live, so a small heap copies at N threads.
EAGER = {"MANYTALK_GC_EAGER": "1"}
GC_LOG = "MANYTALK_GC_LOG"
GC_THREADS = "MANYTALK_GC_THREADS"
GC_STRESS = "MANYTALK_GC_STRESS"
# The session's setting of the compaction (ADR-034 B.1; slice WS-RC1).
GC_COMPACT = "MANYTALK_GC_COMPACT"
# The session's setting of the frozen code region (ADR-033 H.1; slice WS-FC1), stated by a check or
# never inherited (slice WS-FC4).
GC_FROZEN_CODE = "MANYTALK_GC_FROZEN_CODE"
# The aligned comparison's stress (WS-R1P.1 and WS-R1P.2) and the determinism test's (C.3's runs
# of WS-R1P.1, WS-R1P.3 and WS-R1P.4).
ALIGNED_STRESS = 10000
TEST_LINE = re.compile(r"^\d+ tests: ")
CARGO_RESULT = re.compile(r"^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored")
SHOWN_PROBLEMS = 10


class InputError(Exception):
    """An argument or an input the check cannot use (exit status 2)."""


def say(text: str) -> None:
    print(f"gc_checks: {text}", flush=True)


# --- the counts --------------------------------------------------------------------------------

@dataclass(frozen=True)
class Counts:
    """The machine's counts (module documentation)."""
    copies: tuple[int, ...]
    cores_less_one: int
    oversubscribed: int
    why: str

    def words(self) -> str:
        return f"{','.join(str(n) for n in self.copies)} {self.cores_less_one} {self.oversubscribed}"


def counts_of(facts: machine.Facts) -> Counts:
    """G.4's counts on a machine: 1, 4, 8, the cores less one and, where that is more, the logical
    processors less one (63 and 127 on the owner's Windows machine, 15 on the release machine,
    whose 16 cores have no second thread); the cores less one for GC stress and the determinism
    test; twice the logical processors for the oversubscription soak. A machine whose cores cannot
    be read counts its logical processors as cores."""
    cores = facts.cores or facts.logical
    cores_less_one = max(1, cores - 1)
    logical_less_one = max(1, facts.logical - 1)
    copies = set(BASE_COUNTS) | {cores_less_one}
    if logical_less_one > cores_less_one:
        copies.add(logical_less_one)
    oversubscribed = 2 * max(facts.logical, cores)
    why = (f"{cores} cores and {facts.logical} logical processors ({facts.processor}, {facts.system}): "
           f"copy threads {', '.join(str(n) for n in sorted(copies))}; GC stress and the determinism test "
           f"at {cores_less_one}; the oversubscription soak at {oversubscribed}")
    return Counts(tuple(sorted(copies)), cores_less_one, oversubscribed, why)


def parse_counts(text: str) -> list[int]:
    try:
        counts = [int(part) for part in text.split(",")]
    except ValueError:
        raise argparse.ArgumentTypeError(f"{text!r} is not a comma-separated list of thread counts") from None
    if not counts or any(n < 1 or n > 4096 for n in counts):
        raise argparse.ArgumentTypeError(f"{text!r}: every count lies between 1 and 4096")
    return counts


def cmd_counts(args: argparse.Namespace) -> int:
    counts = counts_of(machine.facts())
    if args.explain:
        print(f"gc_checks: {counts.why}", file=sys.stderr)
    print(counts.words())
    return 0


# --- heap-tests --------------------------------------------------------------------------------

def stream(argv: list[str], env: dict, limit: float) -> tuple[int, list[str]]:
    """Runs a command with its output passed through line by line, under a wall-clock limit;
    answers its status (124 at the limit) and its lines."""
    lines: list[str] = []
    with subprocess.Popen(proctree.args(argv), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          errors="replace", env=env) as child:
        assert child.stdout is not None
        try:
            for line in child.stdout:
                sys.stdout.write(line)
                lines.append(line.rstrip("\n"))
            return child.wait(timeout=limit), lines
        except subprocess.TimeoutExpired:
            child.kill()
            return 124, lines


def cargo_totals(lines: list[str]) -> tuple[int, int, int, int, bool]:
    """``cargo test``'s result lines summed: passed, failed, ignored, binaries, and whether every
    binary said ``ok``."""
    passed = failed = ignored = binaries = 0
    ok = True
    for line in lines:
        match = CARGO_RESULT.match(line.strip())
        if match:
            binaries += 1
            ok = ok and match.group(1) == "ok"
            passed += int(match.group(2))
            failed += int(match.group(3))
            ignored += int(match.group(4))
    return passed, failed, ignored, binaries, ok


# The tests of the sliding compaction's run chain (crates/mt-heap/src/shadow_tests.rs; slice WS-K84
# and its reviews): each holds a slide that had its threads side by side to n / T + k + 64 and fails
# when no slide in 10 s ran within it, which a machine busy with the gate's lanes may not grant at
# 15 threads, so they run alone, after the lanes, as scripts/check.sh runs the heap's library alone.
RUN_CHAIN_TESTS = (
    "shadow_tests::a_near_whole_slide_runs_its_chain_within_n_over_t_and_the_cap_with_a_buffer_a_thread",
    "shadow_tests::copy_threads_raised_at_run_time_find_their_buffers",
    "shadow_tests::a_pool_of_one_buffer_fails_the_run_chain_bound",
)


def heap_tests_argv(run_chain: str | None, test_threads: int | None) -> list[str]:
    """``cargo test -p mt-heap``'s command line: every test (``run_chain`` None), all but the run
    chain's (``skip``), or the run chain's alone, one at a time (``only``)."""
    argv = ["cargo", "test", "-p", "mt-heap"]
    tail: list[str] = []
    if run_chain == "skip":
        for name in RUN_CHAIN_TESTS:
            tail += ["--skip", name]
    elif run_chain == "only":
        argv.append("--lib")
        tail += [*RUN_CHAIN_TESTS, "--exact", "--test-threads", "1"]
        test_threads = None
    if test_threads:
        tail += ["--test-threads", str(test_threads)]
    return argv + (["--", *tail] if tail else [])


def cmd_heap_tests(args: argparse.Namespace) -> int:
    listed = ",".join(str(n) for n in args.counts)
    say(f"the machine: {counts_of(machine.facts()).why}")
    argv = heap_tests_argv(args.run_chain, args.test_threads)
    env = dict(os.environ, **{COUNTS_KNOB: listed})
    status, lines = stream(argv, env, args.limit)
    passed, what = heap_tests_verdict(args.run_chain, listed, status, lines)
    say(f"passed: {what}" if passed else f"FAILED: {what} (exit {status})")
    return 0 if passed else 1


def heap_tests_verdict(run_chain: str | None, listed: str, status: int, lines: list[str]) -> tuple[bool, str]:
    """Whether ``cargo test -p mt-heap`` passed, and what it ran: its status 0, every binary ``ok``
    and one at least; with ``run_chain`` ``only`` exactly the run chain's tests passed
    (RUN_CHAIN_TESTS: an ``--exact`` filter that matches none, its tests moved or renamed, runs
    nothing and passes; slice WS-K84's re-review)."""
    passed, failed, ignored, binaries, ok = cargo_totals(lines)
    part = {None: "", "skip": ", the run chain's tests left out", "only": ", the run chain's tests alone"}
    what = (f"cargo test -p mt-heap at {listed} copy threads ({COUNTS_KNOB}){part[run_chain]}: "
            f"{passed} passed, {failed} failed, {ignored} ignored in {binaries} test binaries")
    if run_chain == "only" and passed != len(RUN_CHAIN_TESTS):
        return False, f"{what}; the run chain's {len(RUN_CHAIN_TESTS)} tests must have passed"
    return status == 0 and ok and binaries > 0, what


# --- reading a run -----------------------------------------------------------------------------

Collection = tuple  # (cause, carved, copied, weak, ephemerons, symbols)


@dataclass
class Log:
    """A gc-log's collections, and the threads each copied with (``threads=``; 1 for a serial
    copy, which writes no ``threads=``)."""
    collections: list[Collection] = field(default_factory=list)
    threads: list[int] = field(default_factory=list)
    # Per collection, whether it left its to-space top at its live words: a compaction's mark.
    compacted: list[bool] = field(default_factory=list)


def read_log(path: Path, *, first_carved: bool = True) -> Log:
    """The collections of a gc-log file (``gc-log: n=…`` lines, module documentation); with
    ``first_carved`` false the first collection's carved words are left out (``None``)."""
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        raise InputError(f"{path}: {exc}") from exc
    log = Log()
    previous_top = 0
    for line in text.splitlines():
        if not line.startswith("gc-log: n="):
            continue
        fields = dict(part.split("=", 1) for part in line.split()[1:] if "=" in part)
        try:
            used = int(fields["used_words"])
            carved = used - previous_top if (log.collections or first_carved) else None
            previous_top = int(fields["to_top_words"])
            log.collections.append((fields["cause"], carved, int(fields["copied_words"]),
                                    int(fields["weak_cleared"]), int(fields["ephemerons_cleared"]),
                                    int(fields["symbols_dropped"])))
        except (KeyError, ValueError) as exc:
            raise InputError(f"{path}: not a gc-log record: {line[:200]!r}") from exc
        log.threads.append(int(fields.get("threads", "1")))
        method = fields.get("method")
        log.compacted.append(method == "compact" if method is not None
                             else fields["to_top_words"] == fields["copied_words"])
    return log


def read_results(path: Path) -> list[dict]:
    """A results file's entries without their durations (module documentation)."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        return [{k: v for k, v in entry.items() if k != "duration_ms"} for entry in data["results"]]
    except (OSError, ValueError, KeyError, TypeError) as exc:
        raise InputError(f"{path}: not a results file: {exc}") from exc


def common_prefix(a: list, b: list) -> int:
    n = 0
    while n < min(len(a), len(b)) and a[n] == b[n]:
        n += 1
    return n


def describe_threads(threads: list[int]) -> str:
    """``15 threads for 1145, 14 for 5`` — the threads that copied, most frequent first."""
    if not threads:
        return "no collection"
    parts = [f"{n} for {k}" for n, k in Counter(threads).most_common(3)]
    first = Counter(threads).most_common(1)[0][0]
    parts[0] = parts[0].replace(" for ", " thread for " if first == 1 else " threads for ", 1)
    more = len(Counter(threads)) - 3
    return ", ".join(parts) + (f" and {more} other count(s)" if more > 0 else "")


@dataclass
class Run:
    """One manytalk process of a check: its name, command, environment and files."""
    name: str
    argv: list[str]
    env: dict[str, str]
    log: Path
    output: Path
    results: Path | None = None
    status: int | None = None
    count_line: str = ""


def frozen_code(setting: str | None) -> dict[str, str]:
    """The frozen region's setting a check states on every run, nothing where it states none."""
    return {GC_FROZEN_CODE: setting} if setting else {}


def execute(run: Run, limit: float) -> Run:
    """Runs one process under a wall-clock limit, its output into its file, its gc-log fresh; the
    frozen region's setting is the run's own or the binary's default, never the environment's."""
    run.log.unlink(missing_ok=True)
    if run.results is not None:
        run.results.unlink(missing_ok=True)
    env = {k: v for k, v in os.environ.items() if k != GC_FROZEN_CODE}
    env.update(run.env)
    env[GC_LOG] = str(run.log)
    try:
        done = subprocess.run(proctree.args(run.argv), capture_output=True, text=True, errors="replace",
                              timeout=limit, env=env)
        run.status = done.returncode
        output = done.stdout + done.stderr
    except subprocess.TimeoutExpired as exc:
        run.status = 124
        output = f"gc_checks: {run.name}: the limit of {limit:g} s passed\n" + str(exc.stdout or "")
    except OSError as exc:
        raise InputError(f"{run.argv[0]}: {exc}") from exc
    run.output.write_text(output, encoding="utf-8")
    counts = [line for line in output.splitlines() if TEST_LINE.match(line) or line.startswith("fixpoint: ")]
    run.count_line = counts[-1] if counts else ""
    return run


def execute_all(runs: list[Run], jobs: int, limit: float) -> list[Run]:
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        return list(pool.map(lambda run: execute(run, limit), runs))


# --- aligned -----------------------------------------------------------------------------------

# A class's header in a Tonel file: ``Class { #name : #X, #superclass : #Y, #category : 'P' }``.
CLASS_HEADER = re.compile(r"^Class\s*\{(.*?)\}", re.MULTILINE | re.DOTALL)


def header_field(body: str, name: str) -> str | None:
    match = re.search(rf"#{name}\s*:\s*#?'?([\w-]+)'?", body)
    return match.group(1) if match else None


def corpus_classes(corpus: Path) -> dict[str, tuple[str | None, str | None]]:
    """Every class the corpus defines: name → (superclass, package)."""
    classes: dict[str, tuple[str | None, str | None]] = {}
    for path in sorted(corpus.rglob("*.class.st")):
        match = CLASS_HEADER.search(path.read_text(encoding="utf-8", errors="replace"))
        if match:
            name = header_field(match.group(1), "name")
            if name:
                classes[name] = (header_field(match.group(1), "superclass"), header_field(match.group(1), "category"))
    return classes


def is_test_class(classes: dict, name: str) -> bool:
    seen = set()
    while name in classes and name not in seen:
        seen.add(name)
        superclass = classes[name][0]
        if superclass == "TestCase":
            return True
        name = superclass or ""
    return False


def suite_classes(corpus: Path) -> list[str]:
    """``Package.Class`` of every TestCase subclass the corpus defines, directly or not — the
    classes ``manytalk test`` enumerates in an image built from it —, sorted."""
    classes = corpus_classes(corpus)
    return sorted(f"{classes[name][1]}.{name}" for name in classes
                  if classes[name][1] and is_test_class(classes, name))


def suite_filters(corpus: Path, excluded: list[str]) -> list[str]:
    """The aligned comparison's suite as ``--filter`` arguments (``manytalk test`` selects by
    substring and has no exclusion): every test class but those excluded, each as
    ``Package.Class>>``, and of a class with an excluded test (``Package.Class>>selector``) each of
    its other test methods by name — a direct TestCase subclass only, whose tests are its own, and
    no selector kept that begins an excluded one, which its filter would select too. An exclusion
    the corpus does not define is an input error, so a renamed test is noticed."""
    classes = corpus_classes(corpus)
    tests = suite_classes(corpus)
    if not tests:
        raise InputError(f"{corpus}: no TestCase subclass found: is it the corpus?")
    whole = {name for name in excluded if ">>" not in name}
    methods: dict[str, set[str]] = {}
    for name in excluded:
        if ">>" in name:
            owner, selector = name.split(">>", 1)
            methods.setdefault(owner, set()).add(selector)
    unknown = sorted((whole | set(methods)) - set(tests))
    if unknown:
        raise InputError(f"--exclude {', '.join(unknown)}: no such test class in {corpus}")
    own: dict[str, list[str]] = {}
    if methods:
        scan = conformance_sync.scan_corpus(corpus, corpus.parent)
        for method in scan.methods:
            owner = f"{method.package}.{method.class_name}"
            if owner in methods and not method.class_side and method.selector.startswith("test"):
                own.setdefault(owner, []).append(method.selector)
    filters = []
    for owner in tests:
        if owner in whole:
            continue
        if owner not in methods:
            filters += ["--filter", f"{owner}>>"]
            continue
        if classes[owner.split(".", 1)[1]][0] != "TestCase":
            raise InputError(f"--exclude {owner}>>…: {owner} is not a direct TestCase subclass, whose tests "
                             f"could be inherited; exclude the class")
        missing = sorted(methods[owner] - set(own.get(owner, [])))
        if missing:
            raise InputError(f"--exclude {owner}>>{', '.join(missing)}: no such test method in {corpus}")
        for selector in sorted(set(own[owner]) - methods[owner]):
            clash = [x for x in methods[owner] if x.startswith(selector)]
            if clash:
                raise InputError(f"{owner}>>{selector} would select the excluded {owner}>>{clash[0]} too")
            filters += ["--filter", f"{owner}>>{selector}"]
    return filters


def program_argv(args: argparse.Namespace) -> list[str]:
    if args.program == "suite":
        return [str(args.manytalk), "test", "--image", str(args.image), "--seed", "1",
                *suite_filters(args.corpus, args.exclude)]
    return [str(args.manytalk), "verify", str(args.corpus), str(args.image), "--fixpoint"]


def aligned_runs(args: argparse.Namespace) -> list[Run]:
    out: Path = args.out
    stress = {GC_STRESS: str(args.stress)}
    argv = program_argv(args)
    runs = []
    # The setting stated on every run, so that none inherits another from the environment: the
    # oracle copies.
    compact = {GC_COMPACT: args.gc_compact}
    copying = {GC_COMPACT: "never"}
    # The frozen region's setting, the same for the oracle's runs and the counts' (slice WS-FC4).
    frozen = frozen_code(args.gc_frozen_code)
    for name, threads, extra in ([("oracle-a", 0, copying), ("oracle-b", 0, copying)]
                                 + [(f"threads-{n}", n, {**EAGER, **compact}) for n in args.counts]):
        runs.append(Run(f"{args.program}-{name}", argv,
                        {**stress, **extra, **frozen, GC_THREADS: str(threads)},
                        out / f"{args.program}-{name}.gclog", out / f"{args.program}-{name}.out"))
    return runs


def compare_aligned(program: str, runs: list[Run], compact: bool = False) -> list[str]:
    """The aligned comparison over finished runs (oracle-a, oracle-b, then one per count): every run
    passed, the oracle repeats every collection, and every count's collections are the oracle's,
    their number included; with ``compact`` every collection of a count's run a compaction. Prints a
    line per run; answers the problems."""
    problems = []
    for run in runs:
        if run.status != 0:
            problems.append(f"{run.name} ended with exit status {run.status}: {run.count_line or 'no count line'} "
                            f"({run.output})")
    logs = {run.name: read_log(run.log, first_carved=False) if run.log.exists() else None for run in runs}
    missing = [run.name for run in runs if logs[run.name] is None]
    if missing:
        problems.append(f"no gc-log from {', '.join(missing)}: is the binary built with --features copier-oracle,gc-log?")
        return problems
    a, b = logs[runs[0].name], logs[runs[1].name]
    repeated = common_prefix(a.collections, b.collections)
    if a.collections == b.collections:
        say(f"{program}: the oracle (Copier, run twice) repeats all {len(a.collections)} collections; "
            f"{runs[0].count_line}")
    else:
        say(f"{program}: the oracle (Copier, run twice) repeats its first {repeated} of {len(a.collections)} and "
            f"{len(b.collections)} collections; {runs[0].count_line}")
        problems.append(f"{program}: the oracle does not repeat itself (collection {repeated}): the program's "
                        f"allocation depends on time — a test that reads the clock or the network, to be excluded "
                        f"(--exclude) —, so no count can be compared with it; not a finding about the copy")
    if not a.collections:
        problems.append(f"{program}: no collection fell: nothing to compare")
    for run in runs[2:]:
        log = logs[run.name]
        k = common_prefix(a.collections, log.collections)
        words = sum(c[2] for c in a.collections[:k])
        equal = k == len(a.collections) == len(log.collections)
        if not equal:
            ours = log.collections[k] if k < len(log.collections) else "none"
            theirs = a.collections[k] if k < len(a.collections) else "none"
            problems.append(f"{run.name}: collection {k} of {len(log.collections)} is {ours}, the oracle's of "
                            f"{len(a.collections)} {theirs} (cause, carved, copied, weak, ephemerons, Symbols)")
        if compact:
            copied = log.compacted.count(False)
            if copied:
                problems.append(f"{run.name}: {copied} of its {len(log.collections)} collections copied under "
                                f"--gc-compact always (a to-space top past the live words)")
            say(f"{run.name}: {'equal' if equal else 'DIFFERS'} to the oracle over {k} collections ({words} live "
                f"words) of its {len(log.collections)}, {len(log.collections) - copied} of them compacted; "
                f"{run.count_line}")
            continue
        say(f"{run.name}: {'equal' if equal else 'DIFFERS'} to the oracle over {k} collections ({words} words "
            f"copied) of its {len(log.collections)}, copied by {describe_threads(log.threads)}; {run.count_line}")
    return problems


def cmd_aligned(args: argparse.Namespace) -> int:
    args.out.mkdir(parents=True, exist_ok=True)
    runs = execute_all(aligned_runs(args), args.jobs or len(args.counts) + 2, args.limit)
    compact = args.gc_compact == "always"
    problems = compare_aligned(args.program, runs, compact)
    setting = ", --gc-compact always" if compact else ""
    if args.gc_frozen_code:
        setting += f", --gc-frozen-code {args.gc_frozen_code}"
    return verdict(f"the aligned comparison of the {args.program} against the oracle at "
                   f"{','.join(str(n) for n in args.counts)} copy threads (MANYTALK_GC_STRESS={args.stress}"
                   f"{setting})", problems)


def verdict(what: str, problems: list[str]) -> int:
    for problem in problems[:SHOWN_PROBLEMS]:
        say(f"problem: {problem}")
    if len(problems) > SHOWN_PROBLEMS:
        say(f"… {len(problems) - SHOWN_PROBLEMS} more problem(s)")
    if problems:
        say(f"FAILED: {what}: {len(problems)} problem(s)")
        return 1
    say(f"passed: {what}")
    return 0


# --- determinism -------------------------------------------------------------------------------

# The determinism test's runs of each seed: name, MANYTALK_GC_THREADS (None: the count-up's).
DETERMINISM_RUNS = (("one-a", "1"), ("one-b", "1"), ("threads", None), ("count-up", None))
# The run added under --gc-compact always, flag off (ADR-034 A.8, E.4): the copy at one thread.
COPY_RUN = ("copy", "1")


def determinism_kinds(compact: bool, level0: str | None) -> tuple[tuple[str, str | None], ...]:
    """The runs of each seed: DETERMINISM_RUNS, and the copy beside compactions flag off (under a
    Level 0 form a copy's layout reaches Level 0's decisions, so it is no oracle there)."""
    return DETERMINISM_RUNS + ((COPY_RUN,) if compact and level0 is None else ())


def seed_range(text: str) -> tuple[int, int]:
    match = re.fullmatch(r"(\d+)\.\.(\d+)", text)
    if match is None or not 1 <= int(match.group(1)) <= int(match.group(2)):
        raise argparse.ArgumentTypeError(f"{text!r} is not a seed range A..B with 1 <= A <= B")
    return int(match.group(1)), int(match.group(2))


def determinism_runs(args: argparse.Namespace) -> list[Run]:
    out: Path = args.out
    setting = ["--heap-fixed", args.heap_fixed] if args.heap_fixed else []
    stress = {GC_STRESS: str(args.stress)} if args.stress else {}
    filters = [part for text in args.filters for part in ("--filter", text)]
    level0 = {None: [], "restricted": ["--level0"], "broad": ["--level0=broad"]}[args.level0]
    runs = []
    for seed in range(args.seeds[0], args.seeds[1] + 1):
        for name, threads in determinism_kinds(args.gc_compact == "always", args.level0):
            # The setting stated on every run, so that none inherits another from the environment;
            # the frozen region's the same for every run of a seed (slice WS-FC4).
            env = {**stress, **EAGER, **frozen_code(args.gc_frozen_code),
                   GC_COMPACT: "never" if name == "copy" else args.gc_compact}
            if name == "threads":
                env[GC_THREADS] = str(args.threads)
            elif threads is not None:
                env[GC_THREADS] = threads
            prefix = out / f"seed-{seed}-{name}"
            results = prefix.with_suffix(".json")
            argv = [str(args.manytalk), "test", "--image", str(args.image), "--seed", str(seed), *setting,
                    *level0, *filters, "--coverage", "-o", str(results)]
            runs.append(Run(f"seed {seed} {name}", argv, env, prefix.with_suffix(".gclog"),
                            prefix.with_suffix(".out"), results))
    return runs


def compare_determinism(runs: list[Run], threads: int, compact: bool = False) -> tuple[list[str], dict]:
    """Seed by seed (its runs in determinism_kinds' order, the seed's runs together): every run
    passed, one-a and one-b alike, and threads, count-up and the copy alike to one-a; with
    ``compact`` every collection of every run but the copy a compaction. Answers the problems and
    the tallies."""
    problems = []
    tally = Counter()
    per_seed = len(DETERMINISM_RUNS)
    while per_seed < len(runs) and runs[per_seed].name.split()[1] == runs[0].name.split()[1]:
        per_seed += 1
    copied_with = {"threads": Counter(), "count-up": Counter()}
    for start in range(0, len(runs), per_seed):
        group = runs[start:start + per_seed]
        seed = group[0].name.split()[1]
        failed = [run for run in group if run.status != 0]
        for run in failed:
            problems.append(f"{run.name} ended with exit status {run.status}: {run.count_line or 'no count line'} "
                            f"({run.output})")
        if failed:
            continue
        seen = [(read_log(run.log) if run.log.exists() else None, read_results(run.results)) for run in group]
        if any(log is None for log, _ in seen):
            problems.append(f"seed {seed}: a run wrote no gc-log: is the binary built with --features gc-log?")
            continue
        base_log, base_results = seen[0]
        if compact:
            for run, (log, _) in zip(group, seen):
                if run.name.endswith(" copy"):
                    continue
                copied = log.compacted.count(False)
                if copied:
                    problems.append(f"{run.name}: {copied} of its {len(log.collections)} collections copied under "
                                    f"--gc-compact always (a to-space top past the live words)")
        tally["seeds"] += 1
        tally["collections"] += len(base_log.collections)
        tally["traces"] += sum(1 for entry in base_results if "checkpoints" in entry)
        for run, (log, results) in zip(group[1:], seen[1:]):
            kind = run.name.split()[2]
            if kind in copied_with:
                copied_with[kind].update(log.threads)
            what = {"one-b": "does not repeat itself at one copy thread",
                    "threads": f"differs at {threads} copy threads from one",
                    "count-up": "differs under the count-up from one copy thread",
                    "copy": "differs between the copy at one thread and the compaction"}[kind]
            k = common_prefix(base_log.collections, log.collections)
            if k < max(len(base_log.collections), len(log.collections)):
                problems.append(f"seed {seed} {what}: collection {k} of {len(base_log.collections)} and "
                                f"{len(log.collections)}: {base_log.collections[k] if k < len(base_log.collections) else 'none'}"
                                f" against {log.collections[k] if k < len(log.collections) else 'none'}")
            elif results != base_results:
                j = common_prefix(base_results, results)
                name = (base_results[j] if j < len(base_results) else results[j]).get("test", "?")
                problems.append(f"seed {seed} {what}: its results differ at entry {j} ({name})")
            else:
                tally[kind] += 1
    return problems, {"tally": tally, "copied_with": copied_with}


def cmd_determinism(args: argparse.Namespace) -> int:
    if not args.filters:
        raise InputError("the determinism test needs its selection after --, as --filter's texts")
    args.out.mkdir(parents=True, exist_ok=True)
    jobs = args.jobs or max(2, min(16, (os.cpu_count() or 4) // 2))
    runs = execute_all(determinism_runs(args), jobs, args.limit)
    compact = args.gc_compact == "always"
    problems, found = compare_determinism(runs, args.threads, compact)
    tally, copied_with = found["tally"], found["copied_with"]
    first, last = args.seeds
    setting = f"--heap-fixed {args.heap_fixed}" if args.heap_fixed else "the heap rule"
    if args.stress:
        setting += f", MANYTALK_GC_STRESS={args.stress}"
    if compact:
        setting += ", --gc-compact always"
    if args.level0:
        setting += f", --level0={args.level0}"
    if args.gc_frozen_code:
        setting += f", --gc-frozen-code {args.gc_frozen_code}"
    copy = f", {tally['copy']} alike to the copy" if any(r.name.endswith(" copy") for r in runs) else ""
    say(f"seeds {first}..{last} under {setting}: {tally['seeds']} ran, {tally['one-b']} repeated at one copy "
        f"thread, {tally['threads']} alike at {args.threads} threads, {tally['count-up']} alike under the count-up"
        f"{copy}; {tally['collections']} collections and {tally['traces']} checkpoint traces at one thread each time")
    if compact:
        say("the compactions' records name no thread count (their gc-log records are WS-RC2's)")
    else:
        say(f"copied at {args.threads} threads by {describe_threads(list(copied_with['threads'].elements()))}; "
            f"under the count-up by {describe_threads(list(copied_with['count-up'].elements()))}")
    if tally["collections"] == 0:
        problems.append("no collection fell in any seed: the comparison of the collections is empty")
    return verdict(f"C.3's determinism test over seeds {first}..{last} under {setting}", problems)


# --- the command line --------------------------------------------------------------------------

def positive(text: str) -> int:
    if not text.isdigit() or int(text) < 1:
        raise argparse.ArgumentTypeError(f"{text!r} is not a positive count")
    return int(text)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="gc_checks.py",
        description="The collector's correctness checks in the release gate's step 1d (ADR-032 G.4).")
    commands = parser.add_subparsers(dest="command", required=True)
    counts = commands.add_parser("counts", help="the machine's copy-thread counts, its cores less one and the "
                                                "oversubscription soak's count, as one line")
    counts.add_argument("--explain", action="store_true", help="why, on standard error")
    heap = commands.add_parser("heap-tests", help="cargo test -p mt-heap at the counts")
    heap.add_argument("--counts", type=parse_counts, required=True)
    heap.add_argument("--run-chain", choices=("skip", "only"),
                      help="leave out the run chain's tests (skip) or run them alone (only)")
    heap.add_argument("--test-threads", type=positive)
    heap.add_argument("--limit", type=float, default=3000.0, help="the wall-clock limit in seconds")
    run = argparse.ArgumentParser(add_help=False)
    run.add_argument("--manytalk", type=Path, required=True)
    run.add_argument("--image", type=Path, required=True)
    run.add_argument("--out", type=Path, required=True)
    run.add_argument("--limit", type=float, default=1800.0, help="each process's wall-clock limit in seconds")
    aligned = commands.add_parser("aligned", parents=[run], help="the aligned comparison against the oracle")
    aligned.add_argument("--counts", type=parse_counts, required=True)
    aligned.add_argument("--program", choices=("suite", "fixpoint"), required=True)
    aligned.add_argument("--corpus", type=Path, default=Path("corpus"))
    aligned.add_argument("--stress", type=positive, default=ALIGNED_STRESS)
    aligned.add_argument("--gc-compact", choices=("never", "always"), default="never",
                         help="always: every count's run compacts every collection (ADR-034 E.4), the oracle "
                              "copying")
    aligned.add_argument("--gc-frozen-code", choices=("on", "off"),
                         help="the frozen code region's setting on every run, the oracle's too (ADR-033 H.3); "
                              "left out, the binary's default")
    aligned.add_argument("--exclude", action="append", default=[], metavar="PACKAGE.CLASS[>>SELECTOR]",
                         help="a test class or test the suite leaves out (repeatable): one whose allocation "
                              "depends on time or on the run's own settings")
    aligned.add_argument("--jobs", type=positive, help="processes at once (default: every run at once)")
    det = commands.add_parser("determinism", parents=[run], help="C.3's determinism test")
    det.add_argument("--threads", type=positive, required=True)
    det.add_argument("--seeds", type=seed_range, default=(1, 300))
    setting = det.add_mutually_exclusive_group()
    setting.add_argument("--stress", type=positive)
    setting.add_argument("--heap-fixed")
    det.add_argument("--gc-compact", choices=("never", "always"), default="never",
                     help="always: every run compacts every collection (ADR-034 E.4) and, flag off, a copy at "
                          "one thread is compared with them")
    det.add_argument("--level0", choices=("restricted", "broad"),
                     help="every run under this Level 0 form (--level0, --level0=broad)")
    det.add_argument("--gc-frozen-code", choices=("on", "off"),
                     help="the frozen code region's setting on every run (ADR-033 H.3); left out, the "
                          "binary's default")
    det.add_argument("--jobs", type=positive, help="processes at once (default: half the logical processors, "
                                                   "from 2 to 16)")
    det.add_argument("filters", nargs="*", help="the selection, each a --filter text (after --)")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    # The determinism test's selection follows --, as --filter TEXT pairs or bare texts.
    if "--" in argv:
        at = argv.index("--")
        tail = [text for text in argv[at + 1:] if text != "--filter"]
        argv = argv[:at] + ["--"] + tail
    args = parse_args(argv)
    try:
        return {"counts": cmd_counts, "heap-tests": cmd_heap_tests, "aligned": cmd_aligned,
                "determinism": cmd_determinism}[args.command](args)
    except InputError as exc:
        print(f"gc_checks: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
