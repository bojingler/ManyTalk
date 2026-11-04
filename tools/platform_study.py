#!/usr/bin/env python3
"""The platform study's driver (ADR-025 B.2, C.1, D; the owner's decision D54; slice WS-P3.1):
runs a named set of the study identically on the release machine, the owner's Linux machine and
the owner's Windows machine, and records every run. Standard library only; macOS, Linux and
Windows (Git Bash's ``python3`` or the interpreter by its own path).

**The sets** (ADR-025 B.1, B.2, C.1; ``sets`` lists them with their commands):

- ``A``, the categories: ``sched_costs``, ``family_costs``, ``tx_costs``, ``tm_costs``,
  ``commit_clock``, ``gc_costs`` and ``level0_costs`` with B.1's sections at 1 and 15 workers;
- ``B``, scaling: ``family_costs --only scaling``, ``sched_costs --only futures,subdivisions``,
  ``gc_costs --only rate`` and ``level0_costs --only kernels`` at 1, 2, 4, 8, 12, 15, 31, 63 and 127
  workers, each machine up to its own size (fewer workers than logical processors);
- ``C``, the suites: ``manytalk test --coverage`` under the reference executor, at ``--workers 15``
  and at the machine's default (``available_parallelism`` − 1: 15, 127, 63; one row where it is
  15), each results file kept beside the records for each test's ``duration_ms``;
- ``additions``: ``platform_costs`` (B.2's seven sections) and ``sched_costs --only strings``;
- the variants ``V1`` to ``V6`` (C.1), each on the rows it can move, alternating with the default
  run by run, each command under the configurations it names: ``V1`` placements on Linux
  (``taskset -c`` with ``tools/machine.py topology``'s lists ``w15-cores``, ``w15-smt``,
  ``w15-spread``, ``w63-cores``, ``w63-smt``), ``V2`` the groups on Windows (15, 63 and 127 workers
  where Windows places them; at 15 ``w15-cores`` and ``w15-smt`` inside ``cmd /c start /affinity``,
  the readings taken outside the pinned process), both with the owner's addition D56 — at 8, 16, 32
  and 64 workers ``family_costs --only scaling`` and ``sched_costs --only futures`` on ``kK-cores``
  (K cores, one thread each) against ``kK-smt`` (K / 2 cores, both threads), on Windows within
  group 0, where 64 cores do not fit and ``k64-smt`` runs beside the free placement —, ``V3`` the
  build ``timer-period`` and ``V4`` the build ``zeroed-semispaces`` on Windows, ``V5`` builds with
  ``-C target-cpu=znver5`` and ``x86-64-v3`` on Linux (``native`` on a Mac), ``V6``
  ``GLIBC_TUNABLES=glibc.malloc.hugetlb=1`` on Linux. A variant's builds come from a ``git
  archive`` of ``HEAD`` in directories of one length under ``--builds DIR`` (D.2: ``b0``, ``b1``,
  …), each with its own target directory, image and bench binaries.

**The placement follow-up** (ADR-025's amendment "placement", H.2 to H.7; slice WS-P3.7), its sets
the same on every machine, each command under the configurations it names:

- ``clock``: the probe of H.2 (``platform_costs --only clock``: unpinned, the best-ranked CPU, one
  CPU of each L3 slice; on Windows the driver's sampler reads the processors' raw counters beside
  it, every 0.5 s, and matches them to the bench's ``clock-load:`` intervals) and the warm test
  (``interp`` with a warm-up of 3 s against none, five rounds); ``clock-gaps`` (Linux, the default
  EPP only): the ramp after idle gaps of 0.1 to 3 s;
- ``code`` (H.3; three rounds) over ``default``, ``meta-1``, ``meta-2``, ``fn-16`` (dropped where
  its code is ``default``'s), ``fn-32``, ``fn-64``, ``fn-128``, ``line-meta-1``, ``line-all`` and
  ``cgu-1`` — ``interp``, the reference suite on three, ``tx_costs --only rollback,plain``,
  ``family_costs --only scaling --workers 1`` and on the x86 machines ``smt``'s interpreter pair on
  five —; ``code2`` (five rounds): ``default``, the line's build, ``cgu-1`` and the first session's
  slowest and fastest builds (``--code-from DIR``, by the geometric mean of ``interp``'s rows over
  ``default``'s), ``interp`` under both executors and the reference suite;
- ``pinned-V5`` (Linux), ``pinned-V4`` and ``pinned-V3`` (Windows; five rounds): the variants' builds
  at ``fn-64`` and ``line-meta-1``, ``pinned-V4`` also over the rows V4 did not run (the owner's
  decision D59, P3.5's items 3 and 4: ``sched_costs``' futures demo, round trips and publications
  at one worker, ``tx_costs``' ``rollback`` and ``plain``, ``family_costs``' ``layers`` and
  ``tx_costs``' ``retry``, the 10 001 undo entries — three rounds, ``--runs 5`` five —, each a
  command ``pinned-V4.arm-…`` of its own for ``--only`` to split the hold);
- ``stack1`` (H.5; the measuring build ``manytalk --features placement``; on Linux under
  ``setarch -R``): ``interp``'s five rows under both executors over 36 pads, one run each;
  ``stack2`` (five rounds): the 0-byte pad, stage 1's four farthest (``--stage1 DIR``) and D.6's
  sizes on the release and Linux machines; ``stack2-chase``: the chase at 16 and 32 MiB at the three
  sizes, alternating;
- ``data-counts``, ``data-layout`` and ``data-random`` (H.4; the measuring build): the cache's counts
  (``interp`` and the reference suite, each run's report recorded), the shifts and the offsets
  (three rounds), randomization (six rounds; on Linux ``setarch -R`` against on, alternating);
- ``zero``: the measuring build at ``MT_PLACEMENT``'s defaults against ``default`` on ``interp``
  (H.4's check); ``perf-check`` (Linux): ``interp`` with ``perf stat`` against without.

The follow-up's builds lie under ``--builds DIR`` in trees of one length named by build (``p00`` …,
``git archive`` of ``HEAD``, D.2), each built with its ``RUSTFLAGS`` — on Windows prefixed by
``.cargo/config.toml``'s flags for the target, which ``RUSTFLAGS`` would drop, and each
``manytalk.exe`` checked by ``tools/pe_imports.py --check`` (the static runtime, the 8 MiB stack) —
and its Cargo variables (``cgu-1``: ``CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1``); a hold's record names
each build's flags, its binaries' hashes, its code sections' digest and its hot functions' offsets
within a page (``nm`` off Windows; with ``--map`` the linker's map on Windows), and
``--expect-default HEX`` stops the run unless the default build is S's (H.7's D.1: the file, on
Windows its code sections). On the x86 machines every hold opens with the probe's short form
(``--no-clock-probe`` leaves it out), whose peak marks a Linux bench's slow runs (``--clock-peak``;
H.2); ``--perf EVENTS`` (``default``: :data:`PERF_EVENTS`) counts every doit and every suite on
Linux (question 7, D58); ``--warm-ms N`` is the warm rule of H.2. A run's record holds what it read
beside its numbers: a suite's counts and its placement report, a bench's ``- doit:`` lines, the
Windows sampler's clocks.

**The quiet limit** (D.4 as the owner's decision D55 settles its question 2, 2026-11-02): a
machine is quiet while its total CPU usage reads below its limit, :data:`QUIET_LIMITS` — 1 % on
the owner's Linux and Windows machines, 5 % on the release machine (the owner's rule, ADR-021
E.2) —, both for a hold to begin and for every run; ``--quiet-limit P`` overrides it for one run.

**What a hold does** (D.4, D.5): the lock (``--lock FILE`` or ``$MT_MEASURING_LOCK``; created with
this process's id inside, waited for while another holds it, removed at the end; none without
either), the toolchain checked (``--rustc``, 1.99.1: should it move, the run stops, as D.1 says),
the binaries built (``cargo build --release -p manytalk``, ``cargo bench --no-run -p
mt-conformance``) and an image built from the checkout's corpus, then the hold's **idle floor**: a
reading under the limit waited for (``--quiet-wait``), then ten readings (``--floor-readings``),
their median the floor, the hold beginning only when it lies under the limit. Every reading is
``tools/machine.py``'s total CPU usage (user + sys over two seconds; on Windows every processor
group's) and is recorded in per cent and **in busy threads** (per cent × logical processors /
100). A quiet reading is taken before each command — waited for up to ``--settle`` seconds while it
is at the limit or above — and one after it, and each bench is passed ``--mark-at LIMIT`` so that
its own brackets mark and repeat a run read at the limit or above (the benches'
``support::mark_at``). A command that is one run (the suites) and read at the limit is repeated
once and kept marked when both tries read so (``--tries``). The commands run in the set's fixed order; a variant's configurations alternate
run by run, their order reversed every other round, every bench getting ``--runs 1`` there (each
command is one run, ``--runs N`` the rounds); elsewhere a bench gets ``--runs N`` (its own medians)
and the suites run N rounds. Every command runs as a process tree (``tools/proctree.py``) under
``--limit`` seconds, stopped whole at the limit, its environment grown by ``--pad`` bytes
(``MT_PAD``, D.6).

**What a run records** (D.7): one line of JSON in ``runs.jsonl`` under ``--out`` — the commit, the
binaries' SHA-256 and sizes, ``rustc --version``, the command with its workers, placement,
environment size and features, the start, the readings with the quiet limit, the tries, the exit
status and the command's output (its numbers) —; the hold's first line records ``tools/machine.py
describe --json``, the topology and the system's state as read (``state``: on Linux the governor,
EPP, boost, transparent huge pages, the clocksource, the kernel and the CPUs' frequencies; on
Windows the power plan, VBS and HVCI, Defender's real-time state; on the Mac the system's build),
the floor and the limit; the last line the hold's end. Every ``token=`` is redacted from what is
written. The records stay outside the repository (E): ``--out`` names their directory.

Usage:
    tools/platform_study.py sets [--json]               the sets and their commands on this machine
    tools/platform_study.py state [--json]              the system's state as read
    tools/platform_study.py run SET --out DIR [--runs N] [--lock FILE] [--builds DIR] [--only IDS]
                            [--pad N] [--limit S] [--settle S] [--quiet-limit P] [--floor-readings N]
                            [--tries N] [--quiet-wait S] [--rustc VERSION] [--no-hold] [--quick]
                            [--dry-run] [--no-build] [--perf EVENTS] [--clock-peak MHZ]
                            [--no-clock-probe] [--warm-ms N] [--expect-default HEX]
                            [--stage1 DIR] [--code-from DIR] [--map]

``--no-hold`` is a smoke run's (ADR-025's slice P3.1 ran each set so on each machine, as data): no
lock, the floor read and recorded but not required below 5 %, no settling before a command and no
repeat — the benches get ``--tries 1`` —, the hold record saying ``"measurement": false``.

Exit codes: 0 every command ran and exited 0; 1 a command failed, the toolchain moved, the lock or a
quiet machine was not had in time, or a build failed; 2 a bad argument.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import io
import json
import os
import platform
import re
import signal
import statistics
import subprocess
import sys
import tarfile
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path

import machine
import proctree

ROOT = Path(__file__).resolve().parent.parent
WINDOWS = os.name == "nt"
DARWIN = sys.platform == "darwin"
# The quiet limit per system, total CPU usage in per cent (module documentation): the owner's 5 % on
# the release machine (ADR-021 E.2), and on the owner's Linux and Windows machines 1 %, in place of
# 5 % there, for a hold to begin and for every run (the owner's decision D55, 2026-11-02: "Please
# consider either machine (Windows / Linux) as quite below 1% CPU"). A system the table does not
# name keeps the owner's 5 %; --quiet-limit overrides it for one run.
QUIET_LIMITS = {"macOS": 5.0, "Linux": 1.0, "Windows": 1.0}
QUIET_CPU = 5.0
TOKEN = re.compile(r"token=[^\s&\"'<>]+")
SCALING_WORKERS = (1, 2, 4, 8, 12, 15, 31, 63, 127)
EXE = ".exe" if WINDOWS else ""


# --- the sets ------------------------------------------------------------------------------------

@dataclass(frozen=True)
class Command:
    """One command of a set: a bench with its arguments (``kind`` ``bench``) or a suite run of
    ``manytalk test`` (``kind`` ``suite``), the workers it names for the record, whether it is one
    run, which a marked reading repeats (D.4), and in a variant the names of the configurations it
    runs under (none: every one of the variant's). Since slice WS-P3.7 (ADR-025's amendment) also
    its environment, whether a suite reports its placement (the measuring build's
    ``MANYTALK_PLACEMENT_REPORT``, into a file beside the records), whether the driver's Windows
    clock sampler runs beside it, and a bench's own ``--runs`` where its set fixes one (stage 1's
    single run), and in a variant the rounds a command runs where its set runs more (``rounds``:
    D59's arm rows, three of ``pinned-V4``'s five) — ``--runs`` given to ``run`` still wins over
    both."""
    id: str
    kind: str
    name: str
    args: tuple[str, ...]
    workers: str
    one_run: bool = False
    configs: tuple[str, ...] = ()
    env: tuple[tuple[str, str], ...] = ()
    report: bool = False
    sampler: bool = False
    runs: int | None = None
    rounds: int | None = None


@dataclass(frozen=True)
class Config:
    """One configuration of a variant: its name, the build it runs (an index into the variant's
    builds; 0 for the default's), a placement's name (``setarch``: Linux's randomization off for
    the process, ADR-025 H.4), the environment it adds, its environment's size in place of
    ``--pad`` (``pad``), and arguments every bench of it gets (``bench_args``)."""
    name: str
    build: int = 0
    placement: str | None = None
    env: tuple[tuple[str, str], ...] = ()
    pad: int | None = None
    bench_args: tuple[str, ...] = ()


@dataclass(frozen=True)
class Build:
    """A build of a variant: its name, the cargo features of ``manytalk`` and ``mt-conformance``
    it enables, and ``RUSTFLAGS`` (``None``: unset; on Windows prefixed by ``.cargo/config.toml``'s
    flags for the target, which ``RUSTFLAGS`` would drop, ADR-024 A.4). Since slice WS-P3.7 also
    Cargo's variables (``cargo_env``: ``CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1``), the tree it is
    built in under ``--builds`` (``tree``, a name of one length for every build: ``p00`` …), and
    the build it is dropped beside when its code is that build's (``drop_if_same``: ``fn-16`` on
    x86-64, which aligns functions on 16 bytes already)."""
    name: str
    features: tuple[str, ...] = ()
    rustflags: str | None = None
    cargo_env: tuple[tuple[str, str], ...] = ()
    tree: str | None = None
    drop_if_same: str | None = None


@dataclass(frozen=True)
class Study:
    """A named set: its commands, and for a variant its configurations and builds."""
    name: str
    what: str
    commands: tuple[Command, ...]
    configs: tuple[Config, ...] = (Config("default"),)
    builds: tuple[Build, ...] = (Build("default"),)
    systems: tuple[str, ...] = ("macOS", "Linux", "Windows")
    rounds: int | None = None

    @property
    def variant(self) -> bool:
        return len(self.configs) > 1

    def configs_of(self, command: Command) -> list[Config]:
        """The configurations ``command`` runs under: those it names, in the variant's order, or
        every one."""
        return [c for c in self.configs if not command.configs or c.name in command.configs]


def bench(id_: str, name: str, *args: str, workers: str = "", configs: tuple[str, ...] = (),
          rounds: int | None = None) -> Command:
    return Command(id_, "bench", name, tuple(args), workers, configs=configs, rounds=rounds)


def suite(id_: str, workers: int | None, configs: tuple[str, ...] = (), report: bool = False) -> Command:
    args = ("--workers", str(workers)) if workers else ()
    env = (("MT_PLACEMENT", PLACEMENT_ZERO),) if report else ()
    return Command(id_, "suite", "manytalk test", args, "reference" if workers is None else str(workers),
                   one_run=True, configs=configs, env=env, report=report)


def default_workers(facts: machine.Facts) -> int:
    """The runtime's default worker count: ``available_parallelism`` − 1 (D.3)."""
    return max(1, facts.parallelism - 1)


def scaling_workers(facts: machine.Facts) -> list[int]:
    """Set B's worker counts up to the machine's own size: fewer workers than logical processors."""
    return [w for w in SCALING_WORKERS if w < facts.logical]


def worker_list(counts) -> str:
    return ",".join(str(c) for c in counts)


def suites(facts: machine.Facts, prefix: str, which: str = "all") -> list[Command]:
    """Set C's suite runs: the reference executor, 15 workers and the machine's default — one row
    where the default is 15."""
    out = []
    if which in ("all", "reference"):
        out.append(suite(f"{prefix}.reference", None))
    if which in ("all", "parallel"):
        default = default_workers(facts)
        out.append(suite(f"{prefix}.workers-15" + ("-default" if default == 15 else ""), 15))
        if default != 15:
            out.append(suite(f"{prefix}.workers-{default}-default", default))
    return out


def studies(facts: machine.Facts, choices: dict | None = None) -> dict[str, Study]:
    """Every set as this machine runs it (set B's and C's worker counts follow its size); the
    follow-up's sets with ``choices`` (:func:`follow_up_studies`)."""
    scale = worker_list(scaling_workers(facts))
    sets = {
        "A": Study("A", "the categories (ADR-025 B.1): the nine categories and the flag's wake-bound rows", (
            bench("A.sched_costs", "sched_costs", "--only", "futures,contexts,publication", "--workers", "1,15",
                  workers="1,15"),
            bench("A.family_costs", "family_costs", "--only", "scaling,members,layers,reads,recovery,parks",
                  "--workers", "1,15", "--warm", workers="1,15"),
            bench("A.tx_costs", "tx_costs", "--only", "rollback,detection,failures,retry,plain,g5",
                  workers="reference; 1,15"),
            bench("A.tm_costs", "tm_costs", workers="1,4,16 threads"),
            bench("A.commit_clock", "commit_clock", workers="1,4,8,15"),
            bench("A.gc_costs", "gc_costs", "--only", "heap,roots,rate,serial", "--workers", "1,15",
                  workers="1,15"),
            bench("A.level0_costs", "level0_costs", "--only", "attempt,handoff,kernels", "--workers", "1,15",
                  workers="1,15"),
        )),
        "B": Study("B", "scaling (ADR-025 B.1): S6's curves up to the machine's own size", (
            bench("B.family_costs", "family_costs", "--only", "scaling", "--workers", scale, workers=scale),
            bench("B.sched_costs", "sched_costs", "--only", "futures,subdivisions", "--workers", scale,
                  workers=scale),
            bench("B.gc_costs", "gc_costs", "--only", "rate", "--workers", scale, workers=scale),
            bench("B.level0_costs", "level0_costs", "--only", "kernels", "--workers", scale, workers=scale),
        )),
        "C": Study("C", "the suites (ADR-025 B.1): wall times and each test's duration_ms",
                   tuple(suites(facts, "C"))),
        "additions": Study("additions", "the measuring-only additions (ADR-025 B.2): platform_costs and the "
                                        "String rows beside its interp section", (
            bench("additions.platform_costs", "platform_costs", workers="reference, 1; in-process threads"),
            bench("additions.strings", "sched_costs", "--only", "strings", workers="1"),
        )),
    }

    def at(workers: int, prefix: str, configs: tuple[str, ...]) -> list[Command]:
        w = str(workers)
        return [
            bench(f"{prefix}.family_costs-{w}", "family_costs", "--only", "scaling", "--workers", w, workers=w,
                  configs=configs),
            bench(f"{prefix}.sched_costs-{w}", "sched_costs", "--only", "futures,subdivisions", "--workers", w,
                  workers=w, configs=configs),
            bench(f"{prefix}.gc_costs-{w}", "gc_costs", "--only", "rate", "--workers", w, workers=w,
                  configs=configs),
            bench(f"{prefix}.level0_costs-{w}", "level0_costs", "--only", "kernels", "--workers", w, workers=w,
                  configs=configs),
        ]

    def equal_counts(prefix: str, counts, extra: dict) -> list[Command]:
        """The owner's addition D56: k workers on k cores against k on k / 2 cores, for set A's
        and set B's parallel rows `family_costs --only scaling` and `sched_costs --only futures`."""
        out = []
        for k in counts:
            configs = extra.get(k, ()) + (f"k{k}-cores", f"k{k}-smt")
            if k == 64 and prefix == "V2":
                configs = extra.get(k, ()) + ("k64-smt",)  # 64 cores do not fit one group
            w = str(k)
            out += [bench(f"{prefix}.family_costs-k{w}", "family_costs", "--only", "scaling", "--workers", w,
                          workers=w, configs=configs),
                    bench(f"{prefix}.sched_costs-k{w}", "sched_costs", "--only", "futures", "--workers", w,
                          workers=w, configs=configs)]
        return out

    def placed(*names: str) -> tuple[Config, ...]:
        return tuple(Config(name, placement=name) for name in names)

    equal = ("k8-cores", "k8-smt", "k16-cores", "k16-smt", "k32-cores", "k32-smt")
    sets["V1"] = Study(
        "V1", "placements (ADR-025 C.1 V1, Linux): SMT and the L3 slices' crossings; what group 0's packing costs; "
              "equal worker counts on cores against hyper-threads (D56)",
        tuple(at(15, "V1", ("free", "w15-cores", "w15-smt", "w15-spread"))
              + at(63, "V1", ("free", "w63-cores", "w63-smt"))
              + equal_counts("V1", (8, 16, 32, 64), {})),
        configs=(Config("free"),) + placed("w15-cores", "w15-smt", "w15-spread", "w63-cores", "w63-smt",
                                           *equal, "k64-cores", "k64-smt"),
        systems=("Linux",))
    sets["V2"] = Study(
        "V2", "the groups (ADR-025 C.1 V2, Windows): 15, 63 and 127 workers where Windows places them, 15 "
              "inside one group, and equal worker counts on cores against hyper-threads within group 0 (D56)",
        tuple(at(15, "V2", ("free", "w15-cores", "w15-smt")) + at(63, "V2", ("free",))
              + at(127, "V2", ("free",)) + equal_counts("V2", (8, 16, 32, 64), {64: ("free",)})),
        configs=(Config("free"),) + placed("w15-cores", "w15-smt", *equal, "k64-smt"),
        systems=("Windows",))
    sets["V3"] = Study(
        "V3", "the tick (ADR-025 C.1 V3, Windows): the build timer-period against the default",
        (bench("V3.timer", "platform_costs", "--only", "timer", workers="reference, 1; in-process"),
         bench("V3.futures-15", "sched_costs", "--only", "futures", "--workers", "15", workers="15"),
         *suites(facts, "V3", "parallel")),
        configs=(Config("default", 0), Config("timer-period", 1)),
        builds=(Build("default"), Build("timer-period", ("manytalk/timer-period", "mt-conformance/timer-period"))),
        systems=("Windows",))
    sets["V4"] = Study(
        "V4", "the heap's arm (ADR-025 C.1 V4, Windows): the build zeroed-semispaces against the default",
        (bench("V4.interp-commit", "platform_costs", "--only", "interp,commit", workers="reference, 1"),
         bench("V4.gc_costs", "gc_costs", "--only", "heap,rate", "--workers", "1,15", workers="1,15"),
         *suites(facts, "V4", "reference")),
        configs=(Config("default", 0), Config("zeroed-semispaces", 1)),
        builds=(Build("default"),
                Build("zeroed-semispaces", ("manytalk/zeroed-semispaces", "mt-conformance/zeroed-semispaces"))),
        systems=("Windows",))
    cpus = (("native", "-C target-cpu=native"),) if facts.system == "macOS" else (
        ("znver5", "-C target-cpu=znver5"), ("x86-64-v3", "-C target-cpu=x86-64-v3"))
    sets["V5"] = Study(
        "V5", "code generation (ADR-025 C.1 V5, Linux; the Mac optional): target-cpu builds against the default",
        (bench("V5.interp-memory", "platform_costs", "--only", "interp,memory", workers="reference, 1"),
         bench("V5.strings", "sched_costs", "--only", "strings", workers="1"),
         bench("V5.tm_costs", "tm_costs", workers="1,4,16 threads"),
         *suites(facts, "V5", "reference")),
        configs=(Config("default", 0),) + tuple(Config(name, k + 1) for k, (name, _) in enumerate(cpus)),
        builds=(Build("default"),) + tuple(Build(name, (), flags) for name, flags in cpus),
        systems=("Linux", "macOS"))
    tunable = ("GLIBC_TUNABLES", "glibc.malloc.hugetlb=1")
    # The default's environment grown by a variable of the same size, so that only the tunable
    # differs (D.6: the environment's size moves image loops).
    filler = ("MT_TUNABLES_OFF", "x" * (len(tunable[0]) + len(tunable[1]) - len("MT_TUNABLES_OFF")))
    sets["V6"] = Study(
        "V6", "huge pages (ADR-025 C.1 V6, Linux): glibc's malloc asking for transparent huge pages",
        (bench("V6.interp-commit-memory", "platform_costs", "--only", "interp,commit,memory", workers="reference, 1"),
         bench("V6.gc_costs", "gc_costs", "--only", "heap", "--workers", "1,15", workers="1,15"),
         *suites(facts, "V6", "reference")),
        configs=(Config("default", env=(filler,)), Config("hugetlb", env=(tunable,))),
        systems=("Linux",))
    sets.update(follow_up_studies(facts, choices))
    sets.update(levers_studies(facts, choices))
    return sets


# --- the placement follow-up (ADR-025's amendment "placement", H.2 to H.7; slice WS-P3.7) ------

PLACEMENT_FEATURE = "manytalk/placement"
# The measuring build's options at their defaults, at the width every configuration shares (H.4).
PLACEMENT_ZERO = "shift=00,offset=none,pad=0000"
# The rows of the stack's sweep (H.5).
STACK_ROWS = "loop,send,Float,object,Plain"
# The kit's `perf stat` events (question 7; the owner's decision D58): user-space counts of our own
# processes under `kernel.perf_event_paranoid` 2 — cycles, instructions, the first-level
# instruction cache's misses, branch misses and Zen 5's op-cache misses, by the names `perf list`
# gives them on the owner's Linux machine. Five, since the NMI watchdog holds one of Zen 5's six
# counters there: six or more are multiplexed (counted 80 % of the time, ADR-025's notes of slice
# P3.7); `--perf EVENTS` names another list (the iTLB's `iTLB-load-misses:u` among them).
# `--perf default` names these.
PERF_EVENTS = "cycles:u,instructions:u,L1-icache-load-misses:u,branch-misses:u,op_cache_hit_miss.op_cache_miss:u"


def line_log2(facts: machine.Facts) -> int:
    """log2 of the machine's cache line: 64 bytes on the x86 machines, 128 on the release machine
    (H.3)."""
    return 7 if facts.system == "macOS" else 6


def follow_up_builds(facts: machine.Facts) -> dict[str, Build]:
    """H.3's builds by name, each in a tree of its own (``p00`` …), and the pinned variants'."""
    line = line_log2(facts)
    align = lambda n: f"-C llvm-args=-align-all-functions={n}"  # noqa: E731
    meta = lambda k: f"-C metadata=placement-{k}"  # noqa: E731
    zeroed = ("manytalk/zeroed-semispaces", "mt-conformance/zeroed-semispaces")
    timer = ("manytalk/timer-period", "mt-conformance/timer-period")
    builds = [
        Build("default", tree="p00"),
        Build("meta-1", rustflags=meta(1), tree="p01"),
        Build("meta-2", rustflags=meta(2), tree="p02"),
        Build("fn-16", rustflags=align(4), tree="p03", drop_if_same="default"),
        Build("fn-32", rustflags=align(5), tree="p04"),
        Build("fn-64", rustflags=align(6), tree="p05"),
        Build("fn-128", rustflags=align(7), tree="p06"),
        Build("line-meta-1", rustflags=f"{align(line)} {meta(1)}", tree="p07"),
        Build("line-all", rustflags=f"{align(line)} -C llvm-args=-align-all-nofallthru-blocks={line} "
                                    f"-C llvm-args=-align-loops={1 << line}", tree="p08"),
        Build("cgu-1", cargo_env=(("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),), tree="p09"),
        Build("placement", features=(PLACEMENT_FEATURE,), tree="p10"),
        Build("znver5-fn-64", rustflags=f"-C target-cpu=znver5 {align(6)}", tree="p11"),
        Build("znver5-line-meta-1", rustflags=f"-C target-cpu=znver5 {align(6)} {meta(1)}", tree="p12"),
        Build("x86-64-v3-fn-64", rustflags=f"-C target-cpu=x86-64-v3 {align(6)}", tree="p13"),
        Build("x86-64-v3-line-meta-1", rustflags=f"-C target-cpu=x86-64-v3 {align(6)} {meta(1)}", tree="p14"),
        Build("zeroed-fn-64", zeroed, rustflags=align(6), tree="p15"),
        Build("zeroed-line-meta-1", zeroed, rustflags=f"{align(6)} {meta(1)}", tree="p16"),
        Build("timer-period-fn-64", timer, rustflags=align(6), tree="p17"),
    ]
    return {b.name: b for b in builds}


def line_build(facts: machine.Facts) -> str:
    """The line's build: functions on 64 bytes on the x86 machines, 128 on the release machine."""
    return "fn-128" if facts.system == "macOS" else "fn-64"


def bit_reversed(bits: int) -> list[int]:
    """0 … 2^bits − 1 in bit-reversed order (0, 16, 8, 24, … for five bits)."""
    return [int(f"{k:0{bits}b}"[::-1], 2) for k in range(1 << bits)]


def stage1_items() -> list[str]:
    """H.5's stage 1: pads of 0 to 3 968 bytes in steps of 128 in bit-reversed order, the 0-byte pad
    again after every eight — 36 configurations, one run each."""
    items = []
    for k, step in enumerate(bit_reversed(5)):
        items.append(f"pad={128 * step}")
        if k % 8 == 7:
            items.append("pad=0")
    return items


def variant_of(name: str, what: str, builds: list[Build], commands, rounds: int,
               systems=("macOS", "Linux", "Windows")) -> Study:
    """A set over ``builds``, a configuration a build, alternating between invocations (D.2)."""
    return Study(name, what, tuple(commands), configs=tuple(Config(b.name, k) for k, b in enumerate(builds)),
                 builds=tuple(builds), systems=tuple(systems), rounds=rounds)


def follow_up_studies(facts: machine.Facts, choices: dict | None = None) -> dict[str, Study]:
    """The follow-up's sets (H.6) as this machine runs them; ``choices`` holds what a set needs from
    earlier records: ``stage2`` stage 2's four pads (H.5), ``code2`` the code set's second session's
    slowest and fastest builds (H.6)."""
    choices = choices or {}
    by = follow_up_builds(facts)
    x86 = facts.system in ("Linux", "Windows")
    linux = facts.system == "Linux"
    out: dict[str, Study] = {}
    out["clock"] = Study(
        "clock", "the clock (ADR-025 H.2): the probe on every placement (sampled outside on Windows), and the warm "
                 "test, interp with a warm-up of 3 s against none", (
            Command("clock.probe", "bench", "platform_costs", ("--only", "clock"), "1 thread", sampler=True),
            bench("clock.warm", "platform_costs", "--only", "interp", "--executors", "reference", "--warm-ms",
                  "0,3000", workers="reference"),
        ), rounds=5)
    out["clock-gaps"] = Study(
        "clock-gaps", "the ramp after idle gaps of 0.1 to 3 s on the best-ranked CPU (ADR-025 H.2; the default EPP "
                      "only)", (
            bench("clock-gaps.probe", "platform_costs", "--only", "clock", "--clock-places", "best", "--clock-gaps",
                  "0.1,0.5,1,2,3", workers="1 thread"),),
        systems=("Linux",), rounds=1)
    five = ("default", "meta-1", "meta-2", "fn-64", "cgu-1")
    code_builds = [by[n] for n in ("default", "meta-1", "meta-2", "fn-16", "fn-32", "fn-64", "fn-128", "line-meta-1",
                                   "line-all", "cgu-1")]
    code = [
        bench("code.interp", "platform_costs", "--only", "interp", "--executors", "reference", workers="reference"),
        suite("code.suite", None, configs=("default", "meta-1", "fn-64")),
        bench("code.tx_costs", "tx_costs", "--only", "rollback,plain", workers="reference", configs=five),
        bench("code.family_costs", "family_costs", "--only", "scaling", "--workers", "1", workers="1", configs=five),
    ]
    if x86:
        code.append(bench("code.smt", "platform_costs", "--only", "smt", "--smt-loads", "interp", "--smt-places",
                          "A,B", workers="1 a copy", configs=five))
    out["code"] = variant_of("code", "the code set (ADR-025 H.3, H.6): the study's build, reshuffles, alignments, "
                                     "the strongest pin and one codegen unit", code_builds, code, 3)
    second = ["default", line_build(facts), "cgu-1"]
    for name in choices.get("code2", []):
        if name not in second:
            second.append(name)
    out["code2"] = variant_of("code2", "the code set's second session (ADR-025 H.6): the study's build, the line's, "
                                       "one codegen unit and the first session's slowest and fastest builds "
                                       "(--code-from)", [by[n] for n in second], (
        bench("code2.interp", "platform_costs", "--only", "interp", "--executors", "reference,1",
              workers="reference, 1"),
        suite("code2.suite", None)), 5)
    def pinned_rows(name: str) -> tuple[Command, ...]:
        return (bench(f"{name}.interp", "platform_costs", "--only", "interp", "--executors", "reference",
                      workers="reference"),
                suite(f"{name}.suite", None))

    out["pinned-V5"] = variant_of("pinned-V5", "V5 pinned (ADR-025 H.3): the default, znver5 and x86-64-v3 "
                                               "builds, each at fn-64 and at line-meta-1",
                                  [by[n] for n in ("fn-64", "line-meta-1", "znver5-fn-64", "znver5-line-meta-1",
                                                   "x86-64-v3-fn-64", "x86-64-v3-line-meta-1")],
                                  pinned_rows("pinned-V5"), 5, systems=("Linux",))
    # V4 pinned (H.3) and, by the owner's decision D59 (question 6), over the rows V4 did not run —
    # P3.5's items 3 and 4: the futures demo, the round trips and the publications at one worker,
    # an empty transaction and `Plain`, `atomicNested:`, the rollback of 10 001 undo entries
    # (`tx_costs`' `retry`) —, the arm rows at three rounds (the integrator, 2026-11-03; `--runs 5`
    # gives them five), each its own id, so that `--only` splits the hold (`--only interp,suite`
    # and `--only arm`).
    arm = 3
    out["pinned-V4"] = variant_of(
        "pinned-V4", "V4 pinned (ADR-025 H.3): the default and zeroed-semispaces builds, each at fn-64 and at "
                     "line-meta-1, and over the rows V4 did not run (D59: P3.5's items 3 and 4, three rounds)",
        [by[n] for n in ("fn-64", "line-meta-1", "zeroed-fn-64", "zeroed-line-meta-1")],
        pinned_rows("pinned-V4") + (
            bench("pinned-V4.arm-sched", "sched_costs", "--only", "futures-demo,futures-loops,publication",
                  "--workers", "1", workers="1", rounds=arm),
            bench("pinned-V4.arm-tx", "tx_costs", "--only", "rollback,plain", workers="reference", rounds=arm),
            bench("pinned-V4.arm-family", "family_costs", "--only", "layers", workers="reference", rounds=arm),
            bench("pinned-V4.arm-retry", "tx_costs", "--only", "retry", workers="reference", rounds=arm),
        ), 5, systems=("Windows",))
    out["pinned-V3"] = variant_of("pinned-V3", "V3 pinned (ADR-025 H.3): the default and timer-period builds at "
                                               "fn-64, the suites at 63 and 15 workers",
                                  [by["fn-64"], by["timer-period-fn-64"]], suites(facts, "pinned-V3", "parallel"), 5,
                                  systems=("Windows",))
    measuring = [by["placement"]]
    # On the Linux machine the stack's sweep runs with randomization off for our own process (H.5).
    stack_config = (Config("aslr-off", placement="setarch"),) if linux else (Config("default"),)
    out["stack1"] = Study("stack1", "the stack's stage 1 (ADR-025 H.5): pads of 0 to 3 968 bytes in bit-reversed "
                                    "order on the measuring build, one run each", (
        Command("stack1.interp", "bench", "platform_costs",
                ("--only", "interp", "--rows", STACK_ROWS, "--executors", "reference,1", "--placements",
                 ",".join(stage1_items())), "reference, 1", runs=1),),
        configs=stack_config, builds=tuple(measuring), rounds=1)
    pads = [f"pad={p}" for p in choices.get("stage2", [])]
    sizes = ["env=1280", "env=2560"] if facts.system in ("macOS", "Linux") else []
    out["stack2"] = Study("stack2", "the stack's stage 2 (ADR-025 H.5): the 0-byte pad, stage 1's four farthest "
                                    "(--stage1) and D.6's sizes at pad 0, five rounds", (
        bench("stack2.interp", "platform_costs", "--only", "interp", "--rows", STACK_ROWS, "--executors",
              "reference,1", "--placements", ",".join(["pad=0"] + pads + sizes), workers="reference, 1"),),
        configs=stack_config, builds=tuple(measuring), rounds=5)
    out["stack2-chase"] = Study(
        "stack2-chase", "the chase at 16 and 32 MiB at D.6's three sizes, alternating (ADR-025 H.5)", (
            bench("stack2-chase.memory", "platform_costs", "--only", "memory", "--chase-mib", "16,32", "--streams",
                  "off", workers="1 thread"),),
        configs=tuple(Config(f"env-{n}", pad=n) for n in (0, 1280, 2560)), builds=tuple(measuring), rounds=5)
    interp_both = ("--only", "interp", "--executors", "reference,1")
    out["data-counts"] = Study("data-counts", "the cache's counts (ADR-025 H.4): interp under both executors and the "
                                              "reference suite, one run each, reported", (
        Command("data-counts.interp", "bench", "platform_costs", interp_both + ("--placements", "default"),
                "reference, 1", runs=1),
        suite("data-counts.suite", None, report=True)), builds=tuple(measuring), rounds=1)
    out["data-layout"] = Study("data-layout", "the virtual shifts and the real offsets (ADR-025 H.4): interp "
                                              "under both executors, three rounds", (
        bench("data-layout.interp", "platform_costs", *interp_both, "--placements",
              "default,shift=1,shift=2,shift=3,shift=5,shift=8,offset=0,offset=16,offset=2048",
              workers="reference, 1"),), builds=tuple(measuring), rounds=3)
    random_configs = (Config("aslr-on"), Config("aslr-off", placement="setarch")) if linux else (Config("as-is"),)
    out["data-random"] = Study("data-random", "randomization (ADR-025 H.4): the counts' rows, six rounds — on Linux "
                                              "setarch -R against randomization on, alternating", (
        bench("data-random.interp", "platform_costs", *interp_both, "--placements", "default",
              workers="reference, 1"),
        suite("data-random.suite", None, report=True)),
        configs=random_configs, builds=tuple(measuring), rounds=6)
    out["zero"] = variant_of("zero", "the measuring build at its defaults against the study's (ADR-025 H.4): interp "
                                     "under both executors, MT_PLACEMENT on both", [by["default"], by["placement"]], (
        bench("zero.interp", "platform_costs", *interp_both, "--placements", "default", workers="reference, 1"),), 5)
    out["perf-check"] = Study("perf-check", "perf stat's cost (ADR-025 question 7): interp with its counts against "
                                            "without, alternating", (
        bench("perf-check.interp", "platform_costs", *interp_both, workers="reference, 1"),),
        configs=(Config("plain"), Config("perf", bench_args=("--perf", PERF_EVENTS))), systems=("Linux",), rounds=5)
    return out


# --- the platform levers (ADR-026 B.6, C.1 to C.4; slice WS-P4.1) ----------------------------

# The run option of the measuring build that feeds every method-cache lookup to B.5's simulated
# caches (`mt_interp::send::placement`), whose counts the report adds.
CACHE_SIMS = ("MT_CACHE_SIMS", "on")


def levers_studies(facts: machine.Facts, choices: dict | None = None) -> dict[str, Study]:
    """The platform levers' sets (ADR-026 B.6, C.3) as this machine runs them."""
    out: dict[str, Study] = {}
    measuring = (follow_up_builds(facts)["placement"],)
    interp_both = ("--only", "interp", "--executors", "reference,1")
    sims = (CACHE_SIMS,)
    out["cache-counts"] = Study(
        "cache-counts", "B.5's candidate caches counted (ADR-026 B.5, B.6 item 5): interp under both executors and "
                        "the reference suite on the measuring build, MT_CACHE_SIMS=on, every run reported; three "
                        "rounds, no quiet wait needed (the counts depend on the virtual layout alone)", (
            Command("cache-counts.interp", "bench", "platform_costs", interp_both + ("--placements", "default"),
                    "reference, 1", runs=3, env=sims),
            Command("cache-counts.suite", "suite", "manytalk test", (), "reference", one_run=True,
                    env=(("MT_PLACEMENT", PLACEMENT_ZERO),) + sims, report=True)),
        builds=measuring, rounds=3)
    return out


def run_records(directory: Path, command: str) -> list[dict]:
    """The run records of ``command`` in ``directory``'s ``runs.jsonl`` (an earlier hold's)."""
    out = []
    try:
        lines = (directory / "runs.jsonl").read_text(encoding="utf-8").splitlines()
    except OSError as error:
        raise RuntimeError(f"no records in {directory}: {error}") from error
    for line in lines:
        try:
            record = json.loads(line)
        except ValueError:
            continue
        if record.get("kind") == "run" and record.get("command") == command and record.get("status") == 0:
            out.append(record)
    return out


def interp_runs(stdout: str) -> list[tuple[str, str, str, float]]:
    """``(row, executor, configuration, ms)`` of every run in ``interp``'s table of runs (``| run | row
    | executor | configuration | ms | …``)."""
    out = []
    for line in stdout.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 5 and cells[0].isdigit():
            try:
                out.append((cells[1], cells[2], cells[3], float(cells[4])))
            except ValueError:
                continue
    return out


def stage2_pads(directory: Path, count: int = 4) -> list[int]:
    """H.5's stage 2: the ``count`` pads stage 1 read farthest from the 0-byte pad — by the largest
    move of any of the ten series (a row under an executor) over its own 0-byte runs."""
    runs = [r for record in run_records(directory, "stack1.interp") for r in interp_runs(record["stdout"])]
    zero: dict[tuple[str, str], list[float]] = {}
    by_pad: dict[int, dict[tuple[str, str], list[float]]] = {}
    for row, executor, config, ms in runs:
        found = re.fullmatch(r"pad=(\d+)", config)
        if not found:
            continue
        pad = int(found.group(1))
        target = zero if pad == 0 else by_pad.setdefault(pad, {})
        target.setdefault((row, executor), []).append(ms)
    base = {series: statistics.median(values) for series, values in zero.items() if values}
    moves = {}
    for pad, series in by_pad.items():
        moved = [abs(statistics.median(v) / base[k] - 1) for k, v in series.items() if base.get(k)]
        if moved:
            moves[pad] = max(moved)
    if len(moves) < count:
        raise RuntimeError(f"stage 1's records in {directory} name {len(moves)} pads, not {count} (H.5)")
    return [pad for pad, _ in sorted(moves.items(), key=lambda item: (-item[1], item[0]))[:count]]


def interp_medians(stdout: str) -> dict[tuple[str, str], float]:
    """``interp``'s medians by ``(row, executor)`` from its main table, read from the right, since the
    row's description holds a code span's pipe: ``| row | … | executor | environment | iterations |
    ms, median (range) | ns per iteration | ns per operation |``."""
    out = {}
    for line in stdout.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 8:
            continue
        found = re.fullmatch(r"([\d.]+) \(.*\)", cells[-3])
        if found and cells[-4].isdigit():
            out[(cells[0], cells[-6])] = float(found.group(1))
    return out


def code2_builds(directory: Path, facts: machine.Facts) -> list[str]:
    """H.6's second session: the code set's slowest and fastest builds of its first session — by the
    geometric mean over ``interp``'s rows of each build's median against ``default``'s —, the
    builds the second session runs anyway (the study's, the line's, one codegen unit) left out."""
    medians: dict[str, dict[tuple[str, str], list[float]]] = {}
    for record in run_records(directory, "code.interp"):
        for key, ms in interp_medians(record["stdout"]).items():
            medians.setdefault(record["config"], {}).setdefault(key, []).append(ms)
    base = {k: statistics.median(v) for k, v in medians.get("default", {}).items()}
    if not base:
        raise RuntimeError(f"no code.interp runs of the default build in {directory}")
    scores = {}
    for build, rows in medians.items():
        if build in ("default", line_build(facts), "cgu-1"):
            continue
        ratios = [statistics.median(v) / base[k] for k, v in rows.items() if base.get(k)]
        if ratios:
            scores[build] = statistics.geometric_mean(ratios)
    if len(scores) < 2:
        raise RuntimeError(f"the code set's records in {directory} name {len(scores)} builds to choose from")
    ranked = sorted(scores, key=lambda b: scores[b])
    return [ranked[-1], ranked[0]]


def config_order(configs, round_: int) -> list:
    """A variant's configurations in round ``round_``: in their order, reversed every other round
    (D.2: alternating run by run)."""
    return list(configs) if round_ % 2 == 0 else list(reversed(configs))


# --- readings (D.4; the owner's decision D55) ------------------------------------------------------

def busy_threads(percent: float | None, logical: int) -> float | None:
    """A reading in busy threads: ``percent`` of ``logical`` logical processors."""
    return None if percent is None else round(percent * logical / 100.0, 2)


def quiet_limit(system: str, given: float | None = None) -> float:
    """The quiet limit of ``system`` (:data:`QUIET_LIMITS`; the owner's 5 % for a system it does not
    name), or ``given`` when a run names one (``--quiet-limit``)."""
    if given is not None:
        return given
    return QUIET_LIMITS.get(system, QUIET_CPU)


def redact(text: str) -> str:
    """``text`` with every ``token=…`` redacted (D.7: a log leaves a machine so)."""
    return TOKEN.sub("token=REDACTED", text)


# --- the system's state (D.7) -------------------------------------------------------------------

def _read(path: str) -> str | None:
    try:
        with open(path, encoding="ascii", errors="replace") as f:
            return f.read().strip()
    except OSError:
        return None


def _run(argv: list[str], timeout: float = 30.0) -> str | None:
    try:
        out = subprocess.run(argv, capture_output=True, timeout=timeout)
    except (OSError, subprocess.SubprocessError):
        return None
    if out.returncode != 0:
        return None
    return out.stdout.decode("utf-8", errors="replace").strip()


def linux_state(read=_read) -> dict:
    """Linux's state as read from ``/sys`` and ``/proc``: the governor, EPP and driver of cpu0, the
    boost and the driver's status, transparent huge pages, the clocksource, the kernel, the
    mitigations, ``perf_event_paranoid`` and every CPU's current frequency (minimum, median,
    maximum in MHz)."""
    cpu = "/sys/devices/system/cpu"
    freqs = []
    online = machine.parse_cpu_list(read(f"{cpu}/online"))
    for n in online:
        value = read(f"{cpu}/cpu{n}/cpufreq/scaling_cur_freq")
        if value and value.isdigit():
            freqs.append(int(value) / 1000.0)
    vulnerabilities = {}
    for name in ("spectre_v2", "spec_rstack_overflow", "retbleed"):
        value = read(f"{cpu}/vulnerabilities/{name}")
        if value is not None:
            vulnerabilities[name] = value
    return {
        "system": "Linux",
        "kernel": platform.release(),
        "governor": read(f"{cpu}/cpu0/cpufreq/scaling_governor"),
        "epp": read(f"{cpu}/cpu0/cpufreq/energy_performance_preference"),
        "driver": read(f"{cpu}/cpu0/cpufreq/scaling_driver"),
        "driver_status": read(f"{cpu}/amd_pstate/status"),
        "boost": read(f"{cpu}/cpufreq/boost"),
        "thp": read("/sys/kernel/mm/transparent_hugepage/enabled"),
        "thp_defrag": read("/sys/kernel/mm/transparent_hugepage/defrag"),
        "clocksource": read("/sys/devices/system/clocksource/clocksource0/current_clocksource"),
        "perf_event_paranoid": read("/proc/sys/kernel/perf_event_paranoid"),
        "vulnerabilities": vulnerabilities,
        "mhz": ({"min": min(freqs), "median": statistics.median(freqs), "max": max(freqs), "cpus": len(freqs)}
                if freqs else None),
    }


GUID = re.compile(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")


def windows_state(run=_run) -> dict:
    """Windows' state as read: the active power plan's GUID (``powercfg``'s text is in the display
    language, the GUID is not), VBS and the security services running (``Win32_DeviceGuard``: 2 is
    HVCI), Defender's real-time protection, and the build."""
    scheme = run(["powercfg", "/getactivescheme"]) or ""
    found = GUID.search(scheme)

    def powershell(script: str):
        text = run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script], timeout=60)
        try:
            return json.loads(text) if text else None
        except ValueError:
            return None

    guard = powershell("Get-CimInstance -ClassName Win32_DeviceGuard -Namespace root\\Microsoft\\Windows\\DeviceGuard"
                       " | Select-Object VirtualizationBasedSecurityStatus,SecurityServicesRunning | ConvertTo-Json")
    defender = powershell("Get-MpComputerStatus | Select-Object RealTimeProtectionEnabled | ConvertTo-Json")
    running = (guard or {}).get("SecurityServicesRunning") or []
    if isinstance(running, int):
        running = [running]
    return {
        "system": "Windows",
        "build": platform.version(),
        "power_plan": found.group(0).lower() if found else None,
        "vbs_status": (guard or {}).get("VirtualizationBasedSecurityStatus"),
        "security_services_running": running,
        "hvci_running": (2 in running) if guard else None,
        "defender_realtime": (defender or {}).get("RealTimeProtectionEnabled"),
    }


def darwin_state(run=_run) -> dict:
    return {
        "system": "macOS",
        "version": run(["sw_vers", "-productVersion"]),
        "build": run(["sw_vers", "-buildVersion"]),
    }


def system_state() -> dict:
    if WINDOWS:
        return windows_state()
    if DARWIN:
        return darwin_state()
    return linux_state()


# --- the lock (D.5) -----------------------------------------------------------------------------

def take_lock(lock: Path, deadline: float, sleep=time.sleep) -> bool:
    """Waits while ``lock`` exists (every 2 s), then creates it with this process's id inside;
    ``False`` when the deadline passed first."""
    while True:
        try:
            fd = os.open(lock, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
        except FileExistsError:
            if time.monotonic() >= deadline:
                return False
            sleep(2)
            continue
        with os.fdopen(fd, "w", newline="\n") as f:
            f.write(f"{os.getpid()}\n")
        return True


def release_lock(lock: Path) -> None:
    """Removes ``lock`` if this process holds it."""
    try:
        if lock.read_text().strip() == str(os.getpid()):
            lock.unlink()
    except OSError:
        pass


# --- builds and binaries ------------------------------------------------------------------------

def sha256(path: Path) -> str | None:
    try:
        digest = hashlib.sha256()
        with open(path, "rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                digest.update(chunk)
        return digest.hexdigest()
    except OSError:
        return None


def describe_file(path: Path | None) -> dict | None:
    if path is None:
        return None
    try:
        size = path.stat().st_size
    except OSError:
        return {"path": str(path), "sha256": None, "size": None}
    return {"path": str(path), "sha256": sha256(path), "size": size}


def git(repo: Path, *args: str) -> str | None:
    return _run(["git", "-C", str(repo), *args])


@dataclass
class Binaries:
    """A tree's binaries: ``manytalk``, the image built from its corpus, and the bench executables
    by name."""
    tree: Path
    manytalk: Path
    image: Path
    benches: dict[str, Path] = field(default_factory=dict)


def host_target() -> str | None:
    """rustc's host triple (``rustc -vV``), e.g. ``x86_64-pc-windows-msvc``."""
    text = _run(["rustc", "-vV"]) or ""
    found = re.search(r"^host: (\S+)$", text, re.MULTILINE)
    return found.group(1) if found else None


def config_rustflags(tree: Path, target: str | None) -> list[str]:
    """``.cargo/config.toml``'s ``rustflags`` for ``target`` in ``tree`` (none where it names none),
    which cargo drops when ``RUSTFLAGS`` is set (ADR-024 A.4)."""
    import tomllib

    try:
        data = tomllib.loads((tree / ".cargo" / "config.toml").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    flags = data.get("target", {}).get(target or "", {}).get("rustflags", [])
    return [str(f) for f in flags] if isinstance(flags, list) else str(flags).split()


def cargo_env(build: Build, tree: Path = ROOT, *, windows: bool = WINDOWS, target=None, map_file: bool = False) -> dict:
    """The environment ``build`` builds in: ``RUSTFLAGS`` as the build names it (unset for none) —
    on Windows prefixed by ``.cargo/config.toml``'s flags for the target, which ``RUSTFLAGS``
    would drop (the static C runtime, the 8 MiB main stack; ADR-024 A.4, ADR-025 H.3), and with
    ``map_file`` the linker's map (``/MAP``) —, and the build's Cargo variables."""
    env = dict(os.environ)
    env.pop("RUSTFLAGS", None)
    flags = build.rustflags
    if windows and map_file:
        flags = f"{flags} -C link-arg=/MAP" if flags else "-C link-arg=/MAP"
    if flags is not None:
        if windows:
            prefix = config_rustflags(tree, target or host_target())
            flags = " ".join(prefix + [flags])
        env["RUSTFLAGS"] = flags
    for key, value in build.cargo_env:
        env[key] = value
    return env


def code_sections(data: bytes) -> list[tuple[str, bytes]]:
    """The code sections of an executable as ``(name, bytes)``: a Mach-O's sections of instructions,
    an ELF's executable sections, a PE's code sections (``IMAGE_SCN_CNT_CODE`` or executable)."""
    import struct

    out = []
    if data[:4] == b"\xcf\xfa\xed\xfe":  # Mach-O, 64-bit little-endian
        (ncmds,) = struct.unpack_from("<I", data, 16)
        offset = 32
        for _ in range(ncmds):
            cmd, size = struct.unpack_from("<II", data, offset)
            if cmd == 0x19:  # LC_SEGMENT_64
                (nsects,) = struct.unpack_from("<I", data, offset + 64)
                at = offset + 72
                for _ in range(nsects):
                    name = data[at:at + 16].rstrip(b"\0").decode() + "," + data[at + 16:at + 32].rstrip(b"\0").decode()
                    _, sz, fo = struct.unpack_from("<QQI", data, at + 32)
                    (flags,) = struct.unpack_from("<I", data, at + 64)
                    if flags & 0x80000400 and fo:
                        out.append((name, data[fo:fo + sz]))
                    at += 80
            offset += size
    elif data[:4] == b"\x7fELF" and data[4] == 2:  # ELF64
        shoff, = struct.unpack_from("<Q", data, 0x28)
        shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x3A)
        headers = [struct.unpack_from("<IIQQQQ", data, shoff + k * shentsize) for k in range(shnum)]
        strtab = headers[shstrndx][4] if shstrndx < len(headers) else 0
        for name_at, kind, flags, _, fo, sz in headers:
            if flags & 0x4 and kind != 8:  # SHF_EXECINSTR, not NOBITS
                end = data.index(b"\0", strtab + name_at)
                out.append((data[strtab + name_at:end].decode(), data[fo:fo + sz]))
    elif data[:2] == b"MZ":  # PE
        (pe,) = struct.unpack_from("<I", data, 0x3C)
        sections, optional = struct.unpack_from("<HxxxxxxxxxxxxH", data, pe + 6)
        at = pe + 24 + optional
        for _ in range(sections):
            name = data[at:at + 8].rstrip(b"\0").decode(errors="replace")
            raw_size, raw_at = struct.unpack_from("<II", data, at + 16)
            (flags,) = struct.unpack_from("<I", data, at + 36)
            if flags & 0x20 or flags & 0x20000000:
                out.append((name, data[raw_at:raw_at + raw_size]))
            at += 40
    return out


def code_digest(path: Path) -> dict | None:
    """The SHA-256 of an executable's code sections and their sizes (H.7's D.1: on Windows the code
    sections are compared, the paths alone differing)."""
    try:
        data = path.read_bytes()
    except OSError:
        return None
    sections = code_sections(data)
    if not sections:
        return None
    digest = hashlib.sha256()
    for _, body in sections:
        digest.update(body)
    return {"sha256": digest.hexdigest(), "bytes": sum(len(b) for _, b in sections),
            "sections": {name: len(body) for name, body in sections}}


HOT = {"step": "mt_interp::exec::step::<mt_authority::mode::Plain>",
       "send_at": "<mt_interp::Interpreter>::send_at::<mt_authority::mode::Plain>"}
HOT_MANGLED = {"step": ("9mt_interp4exec4step", "5Plain"), "send_at": ("11Interpreter7send_at", "5Plain")}


def page_size(system: str | None = None) -> int:
    """The page a function's offset is read within: 16 KiB on the release machine, 4 KiB on x86."""
    system = system or ("macOS" if DARWIN else "Windows" if WINDOWS else "Linux")
    return 16 << 10 if system == "macOS" else 4 << 10


def hot_functions_from_nm(text: str, page: int) -> dict:
    """Two hot functions' addresses and offsets within a page from ``nm -C -n``'s output."""
    out = {}
    for line in text.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[1] in "tT":
            for key, name in HOT.items():
                if key not in out and parts[2].strip() == name:
                    address = int(parts[0], 16)
                    out[key] = {"address": f"{address:#x}", "page_offset": address % page}
    return out


def hot_functions_from_map(text: str, page: int) -> dict:
    """Two hot functions' addresses and offsets within a page from an MSVC linker map's publics
    (``Address Publics by Value Rva+Base``), their names mangled (v0)."""
    out = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 3 and ":" in parts[0]:
            for key, (path, mode) in HOT_MANGLED.items():
                if key not in out and path in parts[1] and mode in parts[1]:
                    try:
                        address = int(parts[2], 16)
                    except ValueError:
                        continue
                    out[key] = {"address": f"{address:#x}", "page_offset": address % page, "symbol": parts[1]}
    return out


def hot_functions(binary: Path) -> dict:
    """The build's hot functions' offsets within a page (H.3's records): from the symbol table
    (``nm``) off Windows, from the linker's map (``--map``) on Windows; empty where neither is."""
    if WINDOWS:
        maps = sorted(binary.parent.glob("deps/manytalk*.map")) + sorted(binary.parent.glob("manytalk*.map"))
        for m in maps:
            try:
                return hot_functions_from_map(m.read_text(encoding="utf-8", errors="replace"), page_size())
            except OSError:
                continue
        return {}
    text = _run(["nm", "-C", "-n", str(binary)], timeout=120) or ""
    return hot_functions_from_nm(text, page_size())


def check_pe(binary: Path, tree: Path = ROOT) -> dict:
    """``tools/pe_imports.py --check`` of a Windows build's ``manytalk.exe`` (H.3): no C runtime DLL
    among its imports, an 8 MiB main stack (ADR-024 A.4, E.1). Since slice WS-P4.1 the check is the
    build's own tree's — the ``tools/pe_imports.py`` of the commit it was built from —, so that every
    build is checked by its own commit's rules: a lever's manifest by the check that requires it, the
    base by the check of its own (the integrator's ruling for WS-N3.3's manifest, 2026-11-04)."""
    tool = tree / "tools" / "pe_imports.py"
    if not tool.exists():
        tool = ROOT / "tools" / "pe_imports.py"
    done = subprocess.run([sys.executable, str(tool), str(binary), "--check"], capture_output=True, timeout=120)
    return {"ok": done.returncode == 0, "tool": str(tool),
            "output": done.stdout.decode("utf-8", errors="replace").strip()
            + done.stderr.decode("utf-8", errors="replace").strip()}



def build_tree(tree: Path, build: Build, image: Path, log, limit: float, map_file: bool = False) -> Binaries:
    """Builds ``manytalk`` (release) and the benches (the bench profile) in ``tree`` with the build's
    features, flags and Cargo variables, and an image from the tree's corpus; on Windows checks the
    build's imports and stack (:func:`check_pe`); raises ``RuntimeError`` on a failure."""
    env = cargo_env(build, tree, map_file=map_file)
    manytalk_features = [f.split("/", 1)[1] for f in build.features if f.startswith("manytalk/")]
    bench_features = [f.split("/", 1)[1] for f in build.features if f.startswith("mt-conformance/")]
    steps = [["cargo", "build", "--release", "-p", "manytalk"]
             + (["--features", ",".join(manytalk_features)] if manytalk_features else [])]
    for argv in steps:
        say(log, f"build: {' '.join(argv)} in {tree}")
        done = subprocess.run(argv, cwd=tree, env=env, capture_output=True, timeout=limit)
        if done.returncode != 0:
            raise RuntimeError(f"{' '.join(argv)} failed: {done.stderr.decode(errors='replace')[-2000:]}")
    argv = (["cargo", "bench", "--no-run", "-p", "mt-conformance", "--message-format=json"]
            + (["--features", ",".join(bench_features)] if bench_features else []))
    say(log, f"build: {' '.join(argv)} in {tree}")
    done = subprocess.run(argv, cwd=tree, env=env, capture_output=True, timeout=limit)
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(argv)} failed: {done.stderr.decode(errors='replace')[-2000:]}")
    benches = bench_executables(done.stdout.decode("utf-8", errors="replace"))
    manytalk_path = tree / "target" / "release" / f"manytalk{EXE}"
    if WINDOWS:
        checked = check_pe(manytalk_path, tree)
        say(log, f"build {build.name}: tools/pe_imports.py --check: {checked['output']}")
        if not checked["ok"]:
            raise RuntimeError(f"{build.name}: manytalk.exe fails tools/pe_imports.py --check (ADR-024 A.4)")
    image.parent.mkdir(parents=True, exist_ok=True)
    built = subprocess.run([str(manytalk_path), "build", str(tree / "corpus"), "-o", str(image)], cwd=tree,
                           capture_output=True, timeout=limit)
    if built.returncode != 0:
        raise RuntimeError(f"the image did not build: {built.stderr.decode(errors='replace')[-2000:]}")
    return Binaries(tree, manytalk_path, image, benches)


def bench_executables(json_lines: str) -> dict[str, Path]:
    """The bench executables by name, from ``cargo bench --no-run --message-format=json``."""
    out = {}
    for line in json_lines.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        target = message.get("target") or {}
        if (message.get("reason") == "compiler-artifact" and "bench" in target.get("kind", [])
                and message.get("executable")):
            out[target["name"]] = Path(message["executable"])
    return out


def archive_tree(repo: Path, commit: str, tree: Path) -> None:
    """``tree`` holds a ``git archive`` of ``commit`` (D.2), made afresh unless it holds that commit
    already (``.study-commit``)."""
    marker = tree / ".study-commit"
    if marker.exists() and marker.read_text().strip() == commit:
        return
    if tree.exists():
        raise RuntimeError(f"{tree} holds another tree: remove it first (D.2: one build a directory)")
    archive = subprocess.run(["git", "-C", str(repo), "archive", "--format=tar", commit], capture_output=True)
    if archive.returncode != 0:
        raise RuntimeError(f"git archive failed: {archive.stderr.decode(errors='replace')}")
    tree.mkdir(parents=True)
    with tarfile.open(fileobj=io.BytesIO(archive.stdout)) as tar:
        tar.extractall(tree, filter="data")
    marker.write_text(commit + "\n")


# --- running ------------------------------------------------------------------------------------

def say(log, text: str) -> None:
    line = f"{datetime.datetime.now().strftime('%H:%M:%S')} {redact(text)}"
    print(line, flush=True)
    if log is not None:
        log.write(line + "\n")
        log.flush()


def placement_prefix(name: str | None, topo: machine.Topology | None, *, windows: bool = WINDOWS) -> list[str]:
    """The prefix that starts a command in placement ``name``: ``taskset -c LIST`` on Linux, ``cmd /c
    start /b /wait /affinity MASK`` on Windows (the mask within one group, applied in the group
    Windows gives the new process; a placement over both groups is refused); none for no
    placement."""
    if name is None:
        return []
    if name == "setarch":
        # Linux's address-space randomization off for our own process and its children: the
        # personality ADDR_NO_RANDOMIZE, unprivileged, no system setting (ADR-025 H.4).
        if windows or (topo is not None and topo.system != "Linux"):
            raise RuntimeError("setarch -R is Linux's: randomization off for one process")
        return ["setarch", platform.machine() or "x86_64", "-R"]
    if topo is None:
        raise RuntimeError(f"no topology for the placement {name}")
    if not windows and topo.system == "macOS":
        raise RuntimeError("macOS pins no thread of a user process: no placement there")
    placement = topo.placements().get(name)
    if placement is None:
        raise RuntimeError(f"this machine has no placement {name} (tools/machine.py topology)")
    if windows:
        masked = topo.mask(placement.cpus)
        if masked is None:
            raise RuntimeError(f"the placement {name} spans the processor groups: start /affinity cannot pin it")
        # No title argument: the program's path is unquoted (no spaces), so start takes it as the
        # program, and /wait answers its exit status.
        return ["cmd", "/c", "start", "/b", "/wait", "/affinity", f"{masked[1]:x}"]
    return ["taskset", "-c", machine.cpu_list(placement.cpus)]


def placement_record(name: str | None, topo: machine.Topology | None, *, windows: bool = WINDOWS) -> dict | None:
    """A placement as a run records it: its name and processors and, on Windows, the mask ``start
    /affinity`` set — in the group Windows gave the process, which the command cannot choose (slice
    WS-P3.1's probe: three processes started so ran in group 1), so the processors are the shape
    in group 0's numbering."""
    if name == "setarch":
        return {"name": name, "argv": ["setarch", platform.machine() or "x86_64", "-R"],
                "what": "address-space randomization off for the process (ADDR_NO_RANDOMIZE)"}
    if not name or topo is None or name not in topo.placements():
        return None
    cpus = topo.placements()[name].cpus
    record = {"name": name, "cpus": list(cpus), "list": machine.cpu_list(cpus)}
    if windows:
        masked = topo.mask(cpus)
        record["mask"] = f"{masked[1]:x}" if masked else None
        record["group"] = "the process's own, as Windows assigned it (start /affinity cannot choose it)"
    return record


@dataclass
class Hold:
    """What a hold knows: the machine, its floor and quiet limit (``level``), the reading function,
    the options."""
    facts: machine.Facts
    level: float
    floor: float | None
    read_cpu: object
    settle: float
    tries: int
    limit: float
    pad: int
    runs: int
    quick: bool
    out: Path
    log: object
    commit: str | None
    rustc: str | None
    measurement: bool = True
    perf: str | None = None
    clock_peak: float | None = None
    warm_ms: int = 0
    runs_given: bool = True

    def reading(self) -> float | None:
        return self.read_cpu()

    def busy(self, percent: float | None) -> float | None:
        return busy_threads(percent, self.facts.logical)


def quiet_reading(hold: Hold) -> list[float | None]:
    """The readings before a command: one, and more while it is at the quiet limit or above, for at
    most ``hold.settle`` seconds (D.4)."""
    started = time.monotonic()
    readings = [hold.reading()]
    while (readings[-1] is not None and readings[-1] >= hold.level
           and time.monotonic() - started < hold.settle):
        readings.append(hold.reading())
    return readings


def argv_of(command: Command, binaries: Binaries, hold: Hold, results: Path | None, variant: bool,
            config: Config | None = None, perf_file: Path | None = None) -> list[str]:
    config = config or Config("default")
    if command.kind == "suite":
        argv = [str(binaries.manytalk), "test", "--image", str(binaries.image), "--coverage", "-o", str(results),
                *command.args]
        if hold.perf and perf_file is not None:
            # Question 7's counts of the suite's own process (D58), as each doit's are in a bench.
            argv = ["perf", "stat", "-x", ",", "-e", hold.perf, "-o", str(perf_file), "--"] + argv
        return argv
    executable = binaries.benches.get(command.name)
    if executable is None:
        raise RuntimeError(f"no bench executable {command.name} in {binaries.tree}")
    runs = 1 if variant else hold.runs
    if command.runs is not None and not hold.runs_given:
        runs = command.runs
    argv = [str(executable), "--bench", "--runs", str(runs), *command.args, "--mark-at", f"{hold.level:.2f}"]
    given = set(command.args) | set(config.bench_args)
    if hold.perf and "--perf" not in given:
        argv += ["--perf", hold.perf]
    if hold.clock_peak and "--clock-peak" not in given:
        argv += ["--clock-peak", f"{hold.clock_peak:.0f}"]
    if hold.warm_ms and "--warm-ms" not in given:
        argv += ["--warm-ms", str(hold.warm_ms)]
    argv += list(config.bench_args)
    if not hold.measurement:
        argv += ["--tries", "1"]
    if hold.quick:
        argv.append("--quick")
    return argv


def run_command(command: Command, config: Config, binaries: Binaries, hold: Hold, topo, study: Study,
                round_: int, records, build: Build) -> int:
    """Runs one command once — a marked one-run command repeated (D.4) — and writes its record;
    answers its exit status."""
    tries = 0
    status = 0
    while True:
        tries += 1
        stem = f"{command.id}.{config.name}.r{round_}.t{tries}"
        results = perf_file = report_file = None
        if command.kind == "suite":
            results = hold.out / f"{stem}.json"
            perf_file = hold.out / f"{stem}.perf.csv" if hold.perf else None
            report_file = hold.out / f"{stem}.placement.txt" if command.report else None
        argv = placement_prefix(config.placement, topo) + argv_of(command, binaries, hold, results, study.variant,
                                                                  config, perf_file)
        env = dict(os.environ)
        env["MT_PAD"] = "x" * (config.pad if config.pad is not None else hold.pad)
        for key, value in command.env + config.env:
            env[key] = value
        if report_file is not None:
            env["MANYTALK_PLACEMENT_REPORT"] = str(report_file)
        before = quiet_reading(hold)
        stdout_path, stderr_path = hold.out / f"{stem}.out", hold.out / f"{stem}.err"
        sampler = WindowsClockSampler.start(hold.out / f"{stem}.clock.txt") if (command.sampler and WINDOWS) else None
        start = datetime.datetime.now(datetime.timezone.utc)
        t0 = time.monotonic()
        timed_out = False
        say(hold.log, f"run {stem}: {' '.join(argv)}")
        with open(stdout_path, "wb") as out, open(stderr_path, "wb") as err:
            cwd = binaries.tree / "crates" / "mt-conformance" if command.kind == "bench" else binaries.tree
            tree = proctree.Tree.start(argv, cwd=str(cwd), env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=err)
            try:
                status = tree.wait(timeout=hold.limit)
            except subprocess.TimeoutExpired:
                timed_out = True
                tree.stop()
                status = proctree.LIMIT_STATUS
            except BaseException:
                tree.stop()  # an interrupted driver leaves nothing running
                if sampler is not None:
                    sampler.stop()
                raise
            finally:
                tree.close()
        seconds = time.monotonic() - t0
        samples = sampler.stop() if sampler is not None else None
        after = hold.reading()
        level = hold.level
        marked = any(r is not None and r >= level for r in (before[-1], after))
        stdout = redact(stdout_path.read_text(encoding="utf-8", errors="replace"))
        stderr = redact(stderr_path.read_text(encoding="utf-8", errors="replace"))
        stdout_path.write_text(stdout, encoding="utf-8", newline="\n")
        stderr_path.write_text(stderr, encoding="utf-8", newline="\n")
        extras = run_extras(stdout, perf_file, report_file, samples)
        if samples is not None and not samples:
            say(hold.log, f"{command.id}: the clock sampler gave no sample (its errors: {stem}.clock.txt.err)")
        if extras.get("clock_windows"):
            for interval in extras["clock_windows"]:
                say(hold.log, f"clock {interval.get('place')}: instance {interval.get('instance')}, peak "
                              f"{interval.get('peak_mhz')} MHz, ramp {interval.get('ramp_s')} s, after it "
                              f"{interval.get('after_mhz')} MHz")
        record = {
            "kind": "run",
            "set": study.name,
            "command": command.id,
            "config": config.name,
            "round": round_,
            "try": tries,
            "argv": [redact(a) for a in argv],
            "workers": command.workers,
            "placement": placement_record(config.placement, topo),
            "pad": hold.pad,
            "env": dict(config.env),
            "features": list(build.features),
            "rustflags": build.rustflags,
            "commit": hold.commit,
            "rustc": hold.rustc,
            "binary": describe_file(binaries.manytalk),
            "bench_binary": describe_file(binaries.benches.get(command.name)) if command.kind == "bench" else None,
            "image": describe_file(binaries.image),
            "start": start.isoformat(timespec="seconds"),
            "seconds": round(seconds, 3),
            "status": status,
            "timed_out": timed_out,
            "readings": {
                "before": before,
                "after": after,
                "busy_before": [hold.busy(r) for r in before],
                "busy_after": hold.busy(after),
                "limit": level,
                "floor": hold.floor,
                "marked": marked,
            },
            "results_file": results.name if results else None,
            "perf_events": hold.perf,
            "clock_peak": hold.clock_peak,
            "warm_ms": hold.warm_ms or None,
            **extras,
            "stdout": stdout,
            "stderr_tail": stderr[-4000:],
        }
        records.write(json.dumps(record) + "\n")
        records.flush()
        say(hold.log, f"done {stem}: status {status}, {seconds:.1f} s, readings {before} / {after}"
                      f"{' MARKED' if marked else ''}")
        if not (command.one_run and marked and tries < hold.tries and status == 0):
            return status


def read_perf_csv(path: Path | None) -> dict | None:
    """``perf stat -x,``'s counts by event (``<not counted>`` and ``<not supported>`` as ``None``)."""
    if path is None:
        return None
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None
    out = {}
    for line in text.splitlines():
        fields = line.split(",")
        if line.startswith("#") or len(fields) < 3 or not fields[2].strip():
            continue
        try:
            out[fields[2].strip()] = float(fields[0])
        except ValueError:
            out[fields[2].strip()] = None
    return out


def run_extras(stdout: str, perf_file: Path | None, report_file: Path | None, samples) -> dict:
    """What a run read beside its numbers, for its record (H.7's D.7): a suite's counts (``perf``)
    and its placement report (``report``), a bench's ``- doit:`` lines (``doits``) and its
    ``clock-load:`` intervals with the Windows sampler's clocks (``clock_windows``)."""
    extras: dict = {}
    perf = read_perf_csv(perf_file)
    if perf is not None:
        extras["perf"] = perf
    if report_file is not None:
        try:
            lines = report_file.read_text(encoding="utf-8", errors="replace").splitlines()
        except OSError:
            lines = []
        extras["report"] = [redact(line.split(" -- ")[0]) for line in lines if line.startswith("placement: ")]
    doits = [line[len("- doit: "):] for line in stdout.splitlines() if line.startswith("- doit: ")]
    if doits:
        extras["doits"] = doits
    if samples is not None:
        extras["clock_windows"] = clock_intervals(stdout, samples)
    return extras


# The sampler of the processors' clocks on Windows (ADR-025 H.2): the raw counters of every logical
# processor's instance ("0,N": node, processor; not by group) of
# `Win32_PerfRawData_Counters_ProcessorInformation` every 0.5 s, one line a sample:
# `MS NAME|PERF|PERF_BASE|FREQUENCY|UTILITY|UTILITY_BASE;…` — `Get-Counter`'s names are localized,
# the CIM class's are not.
WINDOWS_SAMPLER = (
    "$ErrorActionPreference = 'Stop'; while ($true) { "
    "$t = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(); "
    "$rows = Get-CimInstance -ClassName Win32_PerfRawData_Counters_ProcessorInformation | "
    "Where-Object { $_.Name -notlike '*_Total*' } | ForEach-Object { '{0}|{1}|{2}|{3}|{4}|{5}' -f $_.Name, "
    "$_.PercentProcessorPerformance, $_.PercentProcessorPerformance_Base, $_.ProcessorFrequency, "
    "$_.PercentProcessorUtility, $_.PercentProcessorUtility_Base }; "
    "[Console]::Out.WriteLine(('{0} {1}' -f $t, ($rows -join ';'))); [Console]::Out.Flush(); "
    "Start-Sleep -Milliseconds 500 }"
)


class WindowsClockSampler:
    """The driver's sampler beside a command on Windows (ADR-025 H.2), outside the pinned process:
    a PowerShell loop over the processors' raw counters, its lines into a file and its errors into
    another beside it (``….clock.txt.err``), stopped by its own process's handle when the command
    ends."""

    def __init__(self, path: Path, process):
        self.path = path
        self.process = process

    @classmethod
    def start(cls, path: Path) -> "WindowsClockSampler":
        out = open(path, "wb")
        err = open(path.with_name(path.name + ".err"), "wb")
        process = subprocess.Popen(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", WINDOWS_SAMPLER],
                                   stdin=subprocess.DEVNULL, stdout=out, stderr=err)
        out.close()
        err.close()
        return cls(path, process)

    def stop(self) -> list:
        """Stops the sampler (its own process, by handle) and answers its samples."""
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=30)
        try:
            return parse_samples(self.path.read_text(encoding="utf-8", errors="replace"))
        except OSError:
            return []


def parse_samples(text: str) -> list[tuple[int, dict]]:
    """The sampler's lines as ``(ms, {instance: (perf, perf_base, frequency, utility, utility_base)})``."""
    out = []
    for line in text.splitlines():
        stamp, _, rest = line.strip().partition(" ")
        if not stamp.isdigit():
            continue
        instances = {}
        for item in rest.split(";"):
            fields = item.split("|")
            if len(fields) == 6:
                try:
                    instances[fields[0]] = tuple(float(f) for f in fields[1:])
                except ValueError:
                    continue
        out.append((int(stamp), instances))
    return out


def clock_intervals(stdout: str, samples: list[tuple[int, dict]]) -> list[dict]:
    """For each ``clock-load:`` interval a bench printed, the busiest processor over it — by
    ``PercentProcessorUtility``'s delta — and its clock sample by sample, ``PercentProcessorPerformance``
    over its base times ``ProcessorFrequency`` (the nominal MHz; a ratio read as a percentage when
    above 10): the ramp to 95 % of the peak, the clock after it and the peak (ADR-025 H.2)."""
    out = []
    for line in stdout.splitlines():
        if not line.startswith("clock-load: "):
            continue
        fields = dict(f.split("=", 1) for f in line[len("clock-load: "):].split() if "=" in f)
        try:
            start, end = int(fields["start_ms"]), int(fields["end_ms"])
        except (KeyError, ValueError):
            continue
        inside = [s for s in samples if start - 600 <= s[0] <= end + 600]
        pairs = list(zip(inside, inside[1:]))
        utility: dict[str, list[float]] = {}
        for (_, a), (t1, b) in pairs:
            if not start <= t1 <= end + 600:
                continue
            for name, now in b.items():
                was = a.get(name)
                if was and now[4] > was[4]:
                    utility.setdefault(name, []).append((now[3] - was[3]) / (now[4] - was[4]))
        if not utility:
            out.append({"place": fields.get("place"), "start_ms": start, "end_ms": end, "instance": None})
            continue
        busiest = max(utility, key=lambda n: statistics.mean(utility[n]))
        series = []
        for (_, a), (t1, b) in pairs:
            was, now = a.get(busiest), b.get(busiest)
            if not was or not now or now[1] <= was[1] or not start <= t1 <= end + 600:
                continue
            ratio = (now[0] - was[0]) / (now[1] - was[1])
            if ratio > 10:
                ratio /= 100.0
            series.append((round((t1 - start) / 1000.0, 3), round(ratio * now[2], 1)))
        peak = max((m for _, m in series), default=None)
        ramp = next((t for t, m in series if peak and m >= 0.95 * peak), None)
        after = [m for t, m in series if ramp is not None and t >= ramp]
        out.append({"place": fields.get("place"), "start_ms": start, "end_ms": end, "instance": busiest,
                    "utility": round(statistics.mean(utility[busiest]), 3), "peak_mhz": peak, "ramp_s": ramp,
                    "after_mhz": round(statistics.median(after), 1) if after else None, "series": series})
    return out


def peak_from_probe(stdout: str) -> float | None:
    """The peak clock (MHz) of a Linux probe's table (``| placement | CPUs | ramp | clock after |
    peak | …``): the largest over its placements."""
    peaks = []
    for line in stdout.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 8 and cells[0] in ("unpinned", "best"):
            try:
                peaks.append(float(cells[4]))
            except ValueError:
                continue
    return max(peaks) if peaks else None


def floor_readings(read_cpu, count: int, quiet_wait: float, limit: float, log) -> tuple[list, float | None]:
    """The hold's idle floor (D.4): waits up to ``quiet_wait`` seconds for a reading under the quiet
    ``limit``, then ``count`` readings; answers them and their median (``None`` when nothing was
    read)."""
    if count <= 0:
        return [], None
    deadline = time.monotonic() + max(0.0, quiet_wait)
    while True:
        first = read_cpu()
        if first is None or first < limit or time.monotonic() >= deadline:
            break
        say(log, f"floor: {first:.2f} % is not quiet yet (the limit {limit:g} %)")
    readings = [first] + [read_cpu() for _ in range(count - 1)]
    read = [r for r in readings if r is not None]
    return readings, (statistics.median(read) if read else None)


def prepare_builds(args, study: Study, repo: Path, out: Path, commit: str | None, log) -> list[Binaries]:
    """The binaries of every build of ``study``: the checkout's for a set and a variant of one build,
    each a ``git archive`` of ``HEAD`` under ``--builds DIR`` for a variant of several (D.2), built
    unless ``--no-build`` (then only found, the image built if missing)."""
    builds: list[Binaries] = []
    map_file = bool(getattr(args, "map", False))
    for k, build in enumerate(study.builds):
        if len(study.builds) == 1 and build.tree is None:
            tree, image = repo, out / "kernel.mtimage"
        else:
            if not args.builds:
                raise RuntimeError(f"{study.name} needs --builds DIR for its builds (D.2)")
            if commit is None:
                raise RuntimeError("no commit to archive")
            # The follow-up's builds each in a tree of their own name, one length for all (H.3).
            tree = Path(args.builds) / (build.tree or f"b{k}")
            archive_tree(repo, commit, tree)
            image = tree / "target" / "study-kernel.mtimage"
        if args.no_build:
            found = subprocess.run(["cargo", "bench", "--no-run", "-p", "mt-conformance", "--message-format=json"],
                                   cwd=tree, env=cargo_env(build, tree, map_file=map_file), capture_output=True,
                                   timeout=args.build_limit)
            binaries = Binaries(tree, tree / "target" / "release" / f"manytalk{EXE}", image,
                                bench_executables(found.stdout.decode("utf-8", errors="replace")))
            if not image.exists():
                image.parent.mkdir(parents=True, exist_ok=True)
                subprocess.run([str(binaries.manytalk), "build", str(tree / "corpus"), "-o", str(image)], cwd=tree,
                               capture_output=True, timeout=args.build_limit, check=True)
        else:
            binaries = build_tree(tree, build, image, log, args.build_limit, map_file=map_file)
        say(log, f"build {build.name}: manytalk {describe_file(binaries.manytalk)}; image "
                 f"{describe_file(binaries.image)}; code {code_digest(binaries.manytalk)}")
        builds.append(binaries)
    return builds


def rustc_version() -> str | None:
    return _run(["rustc", "--version"])


def run_study(args, study: Study, facts: machine.Facts, *, read_cpu=None, prepare=prepare_builds,
              rustc=rustc_version, topology=machine.topology, state=system_state) -> int:
    """Runs ``study`` as one hold (module documentation): the lock, the toolchain, the builds, the
    floor, then every command; answers the exit status. The keyword arguments stand in for the
    machine in the tests."""
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    repo = ROOT
    reader = read_cpu or machine.cpu_usage

    def read_cpu() -> float | None:
        value = reader()
        return None if value is None else round(value, 2)

    # LF on every platform (ADR-024 B.7): Windows' text mode would write CRLF.
    log = open(out / "driver.log", "a", encoding="utf-8", newline="\n")
    records = open(out / "runs.jsonl", "a", encoding="utf-8", newline="\n")
    hold_run = not getattr(args, "no_hold", False)
    lock = Path(args.lock) if (args.lock and hold_run) else None
    have_lock = False
    failures = 0
    outcome = "stopped"

    def on_signal(signum, frame):
        raise SystemExit(128 + signum)

    previous = {}
    for sig in (signal.SIGTERM, signal.SIGINT):
        try:
            previous[sig] = signal.signal(sig, on_signal)
        except (ValueError, OSError):
            pass
    try:
        version = rustc()
        if args.rustc and not (version or "").startswith(f"rustc {args.rustc}"):
            say(log, f"the toolchain moved: {version!r}, not rustc {args.rustc}: the run stops (ADR-025 D.1)")
            outcome = "the toolchain moved"
            return 1
        commit = git(repo, "rev-parse", "HEAD")
        if facts.system not in study.systems:
            say(log, f"note: {study.name} is planned for {', '.join(study.systems)}, not {facts.system}")
        if lock is not None:
            if not take_lock(lock, time.monotonic() + args.quiet_wait):
                say(log, f"the lock {lock} stayed held for {args.quiet_wait:g} s")
                outcome = "the lock stayed held"
                return 1
            have_lock = True
            say(log, f"took the lock {lock}")
        topo = None
        try:
            topo = topology()
        except OSError as error:
            say(log, f"no topology: {error}")
        builds = prepare(args, study, repo, out, commit, log)
        # The follow-up's builds (ADR-025 H.3, H.7): each one's code and hot functions, a build
        # dropped where its code is another's (fn-16 on x86-64), and the study's own build checked
        # against S's — the file's SHA-256, on Windows the code sections', the paths differing.
        digests = [code_digest(b.manytalk) for b in builds]
        dropped = set()
        for k, build in enumerate(study.builds):
            if build.drop_if_same:
                same = next((j for j, other in enumerate(study.builds) if other.name == build.drop_if_same), None)
                if (same is not None and digests[k] and digests[same]
                        and digests[k]["sha256"] == digests[same]["sha256"]):
                    dropped.add(build.name)
                    say(log, f"build {build.name}: its code is {build.drop_if_same}'s: dropped (H.3)")
        expected = getattr(args, "expect_default", None)
        default_check = None
        for k, build in enumerate(study.builds):
            if build.name == "default" and not build.features and build.rustflags is None and not build.cargo_env:
                seen = (digests[k] or {}).get("sha256") if WINDOWS else sha256(builds[k].manytalk)
                same = None if not expected else bool(seen and seen.startswith(expected))
                default_check = {"what": "code sections" if WINDOWS else "file", "sha256": seen,
                                 "expected": expected, "same": same}
                say(log, f"the default build's {default_check['what']}: {seen}"
                         + (f" (expected {expected}: {'the same' if default_check['same'] else 'DIFFERENT'})"
                            if expected else ""))
                if expected and not default_check["same"]:
                    outcome = "the default build is not S's"
                    say(log, "the default build is not S's byte for byte (ADR-025 H.7's D.1): the run stops")
                    return 1
        level = quiet_limit(facts.system, getattr(args, "quiet_limit", None))
        floor_values, floor = floor_readings(read_cpu, args.floor_readings, args.quiet_wait if hold_run else 0.0,
                                             level, log)
        if hold_run and floor is not None and floor >= level:
            say(log, f"the hold's floor is {floor:.2f} %: not a quiet machine (its limit is {level:g} %, D55)")
            outcome = "not quiet"
            return 1
        # A run without a hold (--no-hold: a smoke run, data, never a measurement) neither settles
        # nor repeats: it records what it read.
        perf = getattr(args, "perf", None)
        if perf == "default":
            perf = PERF_EVENTS
        if perf and facts.system != "Linux":
            say(log, f"--perf is the owner's Linux machine's (D58): not on {facts.system}")
            perf = None
        hold = Hold(facts, level, floor, read_cpu, args.settle if hold_run else 0.0,
                    args.tries if hold_run else 1, args.limit, args.pad, args.runs or study.rounds or 5, args.quick,
                    out, log, commit, version, measurement=hold_run, perf=perf,
                    clock_peak=getattr(args, "clock_peak", None), warm_ms=getattr(args, "warm_ms", None) or 0,
                    runs_given=args.runs is not None)
        records.write(json.dumps({
            "kind": "hold",
            "set": study.name,
            "what": study.what,
            "measurement": hold_run,
            "start": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
            "commit": commit,
            "rustc": version,
            "machine": asdict(facts),
            "topology": topo.to_json() if topo else None,
            "state": state(),
            "floor": {"readings": floor_values, "busy": [hold.busy(r) for r in floor_values], "median": floor},
            "quiet_limit": {"percent": level, "busy": hold.busy(level),
                            "source": "--quiet-limit" if getattr(args, "quiet_limit", None) is not None
                            else f"QUIET_LIMITS[{facts.system!r}]"},
            "lock": str(lock) if lock else None,
            "builds": [{"name": b.name, "features": list(b.features), "rustflags": b.rustflags,
                        "cargo_env": dict(b.cargo_env), "tree": str(bin_.tree),
                        "manytalk": describe_file(bin_.manytalk), "code": digest,
                        "hot": hot_functions(bin_.manytalk), "image": describe_file(bin_.image),
                        "benches": {n: describe_file(p) for n, p in sorted(bin_.benches.items())},
                        "dropped": b.name in dropped}
                       for b, bin_, digest in zip(study.builds, builds, digests)],
            "default_check": default_check,
            "perf": hold.perf,
            "warm_ms": hold.warm_ms or None,
            "options": {"runs": args.runs, "pad": args.pad, "limit": args.limit, "settle": args.settle,
                        "tries": args.tries, "quick": args.quick, "only": args.only,
                        "quiet_limit": getattr(args, "quiet_limit", None)},
        }) + "\n")
        records.flush()
        say(log, f"hold: floor {floor if floor is None else round(floor, 2)} %, quiet limit {level:.2f} % "
                 f"({facts.logical} logical processors)")
        # Every hold on the x86 machines opens with the clock probe's short form (ADR-025 H.2, H.7):
        # unpinned and on the best-ranked CPU; on Linux its peak marks the benches' slow runs.
        if facts.system in ("Linux", "Windows") and not getattr(args, "no_clock_probe", True) \
                and "platform_costs" in builds[0].benches:
            probe = Command("hold.clock-short", "bench", "platform_costs", ("--only", "clock", "--clock-places",
                                                                             "short"), "1 thread", sampler=True,
                            runs=1)
            failures += run_command(probe, Config("probe"), builds[0], hold, topo, study, 0, records,
                                    study.builds[0]) != 0
            if facts.system == "Linux" and hold.clock_peak is None:
                text = out / "hold.clock-short.probe.r0.t1.out"
                try:
                    hold.clock_peak = peak_from_probe(text.read_text(encoding="utf-8"))
                except OSError:
                    hold.clock_peak = None
                records.write(json.dumps({"kind": "peak", "mhz": hold.clock_peak}) + "\n")
                records.flush()
                say(log, f"the hold's peak clock: {hold.clock_peak} MHz (the benches mark a run below 95 % of it)")
        commands = [c for c in study.commands if not args.only or any(o in c.id for o in args.only.split(","))]
        rounds = hold.runs if (study.variant or any(c.kind == "suite" for c in commands)) else 1
        for round_ in range(rounds):
            for command in commands:
                if command.kind == "bench" and not study.variant and round_ > 0:
                    continue
                if command.rounds is not None and not hold.runs_given and round_ >= command.rounds:
                    continue
                for config in config_order(study.configs_of(command), round_):
                    if study.builds[config.build].name in dropped:
                        continue
                    status = run_command(command, config, builds[config.build], hold, topo, study, round_, records,
                                         study.builds[config.build])
                    failures += status != 0
        say(log, f"{study.name}: done, {failures} command(s) failed")
        outcome = "done"
        return 1 if failures else 0
    except (RuntimeError, subprocess.SubprocessError, OSError) as error:
        say(log, f"stopped: {error}")
        outcome = f"stopped: {error}"
        return 1
    except SystemExit:
        outcome = "interrupted"
        say(log, "interrupted: the command running was stopped with its tree")
        raise
    finally:
        records.write(json.dumps({"kind": "end", "set": study.name, "failures": failures, "outcome": redact(outcome),
                                  "end": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")})
                      + "\n")
        records.close()
        if have_lock and lock is not None:
            release_lock(lock)
            say(log, f"released the lock {lock}")
        log.close()
        for sig, handler in previous.items():
            signal.signal(sig, handler)


# --- the command line ---------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="The platform study's driver (ADR-025 B.2, C.1, D).")
    sub = parser.add_subparsers(dest="what", required=True)
    sets = sub.add_parser("sets", help="the sets and their commands on this machine")
    sets.add_argument("--json", action="store_true")
    state = sub.add_parser("state", help="the system's state as read (D.7)")
    state.add_argument("--json", action="store_true")
    run = sub.add_parser("run", help="run a set")
    run.add_argument("set", help="A, B, C, additions, V1 … V6")
    run.add_argument("--out", required=True, metavar="DIR", help="the records' directory (outside the repository)")
    run.add_argument("--runs", type=int, default=None, metavar="N",
                     help="a bench's runs, or the rounds (default: the set's own repeats, else 5)")
    run.add_argument("--lock", default=os.environ.get("MT_MEASURING_LOCK"), metavar="FILE",
                     help="the measuring lock (default $MT_MEASURING_LOCK; none without either)")
    run.add_argument("--builds", metavar="DIR", help="a variant's build trees (git archives of HEAD, D.2)")
    run.add_argument("--only", metavar="IDS", help="the commands whose ids contain one of these")
    run.add_argument("--pad", type=int, default=0, metavar="N", help="MT_PAD's bytes (D.6; default 0)")
    run.add_argument("--limit", type=float, default=7200.0, metavar="S", help="each command's limit (default 7200 s)")
    run.add_argument("--build-limit", type=float, default=3600.0, metavar="S", help="each build step's limit")
    run.add_argument("--settle", type=float, default=60.0, metavar="S",
                     help="how long to wait before a command for a reading under the quiet limit (default 60 s)")
    run.add_argument("--quiet-limit", type=float, metavar="P",
                     help="the quiet limit in per cent for this run (default: the machine's, QUIET_LIMITS: "
                          "1 on Linux and Windows, 5 on macOS; D55)")
    run.add_argument("--floor-readings", type=int, default=10, metavar="N", help="the hold's floor readings (10)")
    run.add_argument("--tries", type=int, default=2, metavar="N", help="a marked one-run command's tries (2)")
    run.add_argument("--quiet-wait", type=float, default=600.0, metavar="S",
                     help="how long to wait for the lock and a quiet start (default 600 s)")
    run.add_argument("--rustc", default="1.99.1", metavar="VERSION",
                     help="the toolchain the run expects (default 1.99.1; empty: any)")
    run.add_argument("--no-hold", action="store_true",
                     help="a smoke run, data and never a measurement: no lock, the floor recorded but not "
                          "required quiet, no settling, no repeats (the benches get --tries 1)")
    run.add_argument("--quick", action="store_true", help="pass --quick to the benches (a smoke run)")
    run.add_argument("--dry-run", action="store_true", help="list the commands, run nothing")
    run.add_argument("--no-build", action="store_true", help="use the binaries as they are")
    # The placement follow-up (ADR-025's amendment, H.2 to H.7; slice WS-P3.7).
    run.add_argument("--perf", metavar="EVENTS",
                     help="count every doit's process and every suite under perf stat -x, -e EVENTS (Linux; "
                          "'default': the kit's events; question 7, D58)")
    run.add_argument("--clock-peak", type=float, metavar="MHZ",
                     help="the hold's peak clock (Linux): a run below 95 %% of it is marked (default: the short "
                          "probe's peak)")
    run.add_argument("--no-clock-probe", action="store_true",
                     help="no clock probe at the hold's start (Linux and Windows open every hold with it, H.7)")
    run.add_argument("--warm-ms", type=int, metavar="N",
                     help="the warm rule: every doit busy-waits N ms before its clock (H.2; none by default)")
    run.add_argument("--expect-default", metavar="HEX",
                     help="stop unless the default build's manytalk (on Windows its code sections) has this SHA-256 "
                          "or a prefix of it (H.7's D.1)")
    run.add_argument("--stage1", metavar="DIR", help="stage 1's records, for stack2's four pads (H.5)")
    run.add_argument("--code-from", metavar="DIR",
                     help="the code set's first session's records, for code2's slowest and fastest builds (H.6)")
    run.add_argument("--map", action="store_true",
                     help="on Windows the linker's map of every build (/MAP), for its hot functions' offsets")
    sets.add_argument("--stage1", metavar="DIR", help="stage 1's records, for stack2's four pads")
    sets.add_argument("--code-from", metavar="DIR", help="the code set's records, for code2's builds")
    args = parser.parse_args(argv)
    facts = machine.facts()
    choices = {}
    try:
        if getattr(args, "stage1", None):
            choices["stage2"] = stage2_pads(Path(args.stage1))
        if getattr(args, "code_from", None):
            choices["code2"] = code2_builds(Path(args.code_from), facts)
    except RuntimeError as error:
        parser.error(str(error))
    all_sets = studies(facts, choices)
    if args.what == "state":
        state_ = system_state()
        print(json.dumps(state_, indent=2) if args.json else "\n".join(f"{k}: {v}" for k, v in state_.items()))
        return 0
    if args.what == "sets":
        if args.json:
            print(json.dumps({name: {"what": s.what, "systems": list(s.systems),
                                     "configs": [c.name for c in s.configs],
                                     "commands": [{"id": c.id, "kind": c.kind, "name": c.name, "args": list(c.args),
                                                   "workers": c.workers,
                                                   "configs": [x.name for x in s.configs_of(c)]}
                                                  for c in s.commands]}
                              for name, s in all_sets.items()}, indent=2))
        else:
            for name, s in all_sets.items():
                print(f"{name}: {s.what} [{', '.join(s.systems)}]")
                if s.variant:
                    print(f"  configurations: {', '.join(c.name for c in s.configs)}")
                for c in s.commands:
                    under = f" [{', '.join(x.name for x in s.configs_of(c))}]" if s.variant else ""
                    print(f"  {c.id}: {c.name} {' '.join(c.args)}{under}".rstrip())
        return 0
    study = all_sets.get(args.set)
    if study is None:
        parser.error(f"no set {args.set!r}: {', '.join(all_sets)}")
    if (args.runs is not None and args.runs < 1) or args.tries < 1:
        parser.error("--runs and --tries take 1 or more")
    if args.set == "stack2" and "stage2" not in choices:
        parser.error("stack2 takes stage 1's records: --stage1 DIR (H.5)")
    if args.set == "code2" and "code2" not in choices:
        parser.error("code2 takes the code set's first session: --code-from DIR (H.6)")
    if args.dry_run:
        for c in study.commands:
            if args.only and not any(o in c.id for o in args.only.split(",")):
                continue
            for config in study.configs_of(c):
                print(f"{c.id} [{config.name}]: {c.name} {' '.join(c.args)}".rstrip())
        return 0
    return run_study(args, study, facts)


if __name__ == "__main__":
    sys.exit(main())
