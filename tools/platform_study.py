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

**The platform levers** (ADR-026 B.6, C.1 to C.4; slice WS-P4.1): ``lever-cgu``, ``lever-heap``,
``lever-timer-segment`` (the owner's Windows machine), ``lever-cache`` and ``lever-candidate``, each
over the base pair and each lever's own pair at two layouts — L0 as Cargo builds the commit, L1
reseeded with ``-C metadata=placement-N`` (``--seed N``) —, the builds alternating run by run, five
rounds and C.3's three-round rows; ``--build ROLE=COMMIT`` names each role's commit (``base``,
``cgu-all``, ``heap``, …: a ``git archive`` of it under ``--builds``), ``--extra NAME=COMMIT`` adds
an optional pair (``--extra-only IDS`` limits it to some commands). As the owner's decision D63 has
them (2026-11-05, :func:`lean_guards`): on the owner's Windows machine each lever on its own target
rows and prices alone, A.1's guard rows read once, in the candidate's session; on the release
machine every lever beside the guard rows at three rounds, its target rows at their own, the
interpreter's crate alone on its target rows. ``plan`` projects a set's holds from an earlier run's
records and packs them into holds of at most 48 projected minutes, each an ``--only`` group (an
item naming a command's id exactly selects it alone); ``keep`` computes A.1's ρ₀, ρ₁ and σ of every
row and each lever's rules — a command's rows read over all its runs, one try a run, each row named
by its parameter cells (those the same in every run; a cell that opens with a code span by that
code), its time columns by their unit (also in its colon form, ``overshoot µs: minimum``, and the
columns that share it), a row not paired across every configuration of its part named in the
output, never dropped (:func:`command_rows`) —; ``seed`` finds C.1's N; ``cache-counts`` counts
B.5's caches on the measuring build. No ``--runs`` in a hold: it would override every command's
rounds.

**The levers' follow-ups** (ADR-027 C; slice WS-P5.1): ``same-code --build base=COMMIT --build
lever=COMMIT --builds DIR`` (C.7) builds each commit's release ``manytalk`` and image in the tree a
lever set builds its L0 in and compares their code sections' digest, their symbols' names and
sizes (``nm -n``; on Windows the linker's map), the hot functions' addresses and offsets and the
images, printing the files' SHA-256s beside them, never deciding: exit 0 when all four are the
same, 1 on a difference — how a change confined to Windows shows the release machine's code
unchanged (B.1). ``plan`` (C.1) projects a command split from another by its own records first —
of its own set, then of any set the records hold — and only then by its machine's measured share
of the command it was split from (:data:`SPLIT_SHARES`: the scaling's one-worker half 0.597 of the
whole command on the owner's Windows machine, 0.608 on the release machine), the driver's readings
paid whole. B.2's check runs at every one-unit build's L1 (C.3), one unit read from what the build
builds — its Cargo variables or its tree's ``Cargo.toml`` —, not from its role. The round's sets
(C.8; with fat LTO measured beside thin, the owner's decision D70): ``lever-p5`` on the owner's
Windows machine, one factorial session — the base, ``heap``, ``lto``, ``lto-fat`` and each LTO with
the heap's form (``candidate``: ``--build candidate:heap+lto=COMMIT``, and ``candidate-fat``) at L0
and L1 (the rows below, D71), the clean build at L0, and as data ``zeroed``, ``switch`` (the
switch's commits alone, run with ``--zeroed-semispaces``) and ``heap+switch`` at L0 on ``interp``
under the reference executor, the reference suite and the commit charge —; ``lever-lto`` on the
release machine — the base, ``lto`` and ``lto-fat``, the guard rows at three rounds, the clean
build at L0, and ``diag.inline-gap`` (C.6: the scaling bench on 15
workers unbracketed and G.5's cold doit, on the tag v0.2.0's tree and the base's, three rounds),
which a hold runs only where ``--build v0.2.0=v0.2.0`` names that tree. The scaling's guard rows
are one command a worker count and body (``G.family_costs-1-10us``: ``--bodies 10``; the
integrator's ruling, since bracketed over a set's builds one command a worker count passed a
hold), projected where no records of their own exist by each body's measured share of its worker
count's command (``split_chain``: a chain of splits compounded). The sets as the owner's decision
D71 has them, every hold at most 48 projected minutes: ``lever-p5`` A.1's guard commands at three
rounds over all six pairs, the heap's own target rows over the thin group alone (the base, the
heap, thin LTO and their combination; D59's rows at three, its futures demo a command of its own)
and the data configurations at L0 alone; ``lever-lto`` A.1's guard commands at three rounds. ``--build ROLE:LEVERS=COMMIT`` names the levers a
candidate combines (C.4), recorded in every run's record; ``keep`` then prints beside the
candidate's (ii) each named family's (i) and (iii) on its rows, reads each lever of a candidate
over the other lever's pair as well (A.1's factorial), the heap and thin LTO against the base with
zeroed-semispaces beside it as data, thin and fat LTO side by side (``lto_forms``: each one's
(i) and ``interp``'s mean, fat over thin), and the codegen unit's twice the build and 80 % share as
recorded (D64).

Usage:
    tools/platform_study.py sets [--json]               the sets and their commands on this machine
    tools/platform_study.py state [--json]              the system's state as read
    tools/platform_study.py run SET --out DIR [--runs N] [--lock FILE] [--builds DIR] [--only IDS]
                            [--pad N] [--limit S] [--settle S] [--quiet-limit P] [--floor-readings N]
                            [--tries N] [--quiet-wait S] [--rustc VERSION] [--no-hold] [--quick]
                            [--dry-run] [--no-build] [--perf EVENTS] [--clock-peak MHZ]
                            [--no-clock-probe] [--warm-ms N] [--expect-default HEX]
                            [--stage1 DIR] [--code-from DIR] [--map]
                            [--build ROLE[:LEVER+LEVER]=COMMIT …] [--seed N] [--extra NAME=COMMIT …]
                            [--extra-only IDS]
    tools/platform_study.py plan SET --from DIR [--repeats-from DIR] [--runs N] [--split-at MIN]
                            [--fixed S] [--extra NAME=COMMIT …] [--extra-only IDS] [--json]
    tools/platform_study.py keep --records DIR … [--json]
    tools/platform_study.py seed --build base=COMMIT --builds DIR [--max N] [--json]
    tools/platform_study.py same-code --build base=COMMIT --build lever=COMMIT --builds DIR [--json]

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
from dataclasses import asdict, dataclass, field, replace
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
    both. Since slice WS-P4.1 a command may also leave configurations out by name (``skip``: the
    switch's configurations on an in-process row it cannot reach) or run at some layouts alone
    (``layouts``: the clean build's price at L0), so that a pair ``--extra`` adds joins every row its
    siblings run; its kinds ``build`` (a clean ``cargo build --release -p manytalk``) and ``probe``
    (one ``manytalk run``) price a lever (ADR-026 A.2). Since slice WS-P5.1 commands of one
    ``together`` key go into one hold (``plan``): C.6's two programs, which alternate."""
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
    skip: tuple[str, ...] = ()
    layouts: tuple[str, ...] = ()
    together: str | None = None


@dataclass(frozen=True)
class Config:
    """One configuration of a variant: its name, the build it runs (an index into the variant's
    builds; 0 for the default's), a placement's name (``setarch``: Linux's randomization off for
    the process, ADR-025 H.4), the environment it adds, its environment's size in place of
    ``--pad`` (``pad``), and arguments every bench of it gets (``bench_args``). Since slice WS-P4.1
    also ``manytalk``'s runtime options it runs under (``run_args``: the owner's switch of D62 for
    the zeroed semispaces), given to every suite and probe and, through the benches' support
    (``--doit-flags``), to every doit."""
    name: str
    build: int = 0
    placement: str | None = None
    env: tuple[tuple[str, str], ...] = ()
    pad: int | None = None
    bench_args: tuple[str, ...] = ()
    run_args: tuple[str, ...] = ()


@dataclass(frozen=True)
class Build:
    """A build of a variant: its name, the cargo features of ``manytalk`` and ``mt-conformance``
    it enables, and ``RUSTFLAGS`` (``None``: unset; on Windows prefixed by ``.cargo/config.toml``'s
    flags for the target, which ``RUSTFLAGS`` would drop, ADR-024 A.4). Since slice WS-P3.7 also
    Cargo's variables (``cargo_env``: ``CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1``), the tree it is
    built in under ``--builds`` (``tree``, a name of one length for every build: ``p00`` …), and
    the build it is dropped beside when its code is that build's (``drop_if_same``: ``fn-16`` on
    x86-64, which aligns functions on 16 bytes already). Since slice WS-P4.1 (ADR-026 B.6 item 4,
    C.1) also the commit it is built from by its ``role`` (``--build ROLE=COMMIT``; ``None``: the
    checkout's ``HEAD``), its ``layout`` — ``L0`` as Cargo builds it, ``L1`` the same commit with
    ``-C metadata=placement-N``, N the machine's seed (``--seed``) — and whether its interpreter is
    one codegen unit (``one_unit``: B.2's check, its L1 the build's ``fn-32`` where the seed leaves
    ``step::<Plain>`` in place); its tree is then named by what it builds (:func:`tree_name`).
    Since slice WS-P5.1 (ADR-027 C.3) a build is one unit also when its tree says so
    (:func:`tree_one_unit`), whatever ``one_unit`` declares."""
    name: str
    features: tuple[str, ...] = ()
    rustflags: str | None = None
    cargo_env: tuple[tuple[str, str], ...] = ()
    tree: str | None = None
    drop_if_same: str | None = None
    role: str | None = None
    layout: str | None = None
    one_unit: bool = False


@dataclass(frozen=True)
class Study:
    """A named set: its commands, and for a variant its configurations and builds; since slice
    WS-P4.1 whether its builds need their hot functions on Windows (``map``: the linker's map, as
    ``--map`` gives every set), and for a lever set (ADR-026 B.6 item 4) its levers' roles, each a
    build pair at L0 and L1 beside the base's (``levers``), to which ``--extra NAME=COMMIT`` adds a
    pair of its own. Since slice WS-P5.1 (ADR-027 C.4, C.8) also the levers a role combines
    (``combines``: ``lever-p5``'s ``candidate`` is ``heap`` and ``lto``; ``--build
    ROLE:LEVERS=COMMIT`` names them for any set) and the roles a hold leaves out with their
    configurations unless ``--build`` names them (``optional``: ``lever-lto``'s ``v0.2.0``, the
    inline gap's tree)."""
    name: str
    what: str
    commands: tuple[Command, ...]
    configs: tuple[Config, ...] = (Config("default"),)
    builds: tuple[Build, ...] = (Build("default"),)
    systems: tuple[str, ...] = ("macOS", "Linux", "Windows")
    rounds: int | None = None
    map: bool = False
    levers: tuple[str, ...] = ()
    combines: tuple[tuple[str, tuple[str, ...]], ...] = ()
    optional: tuple[str, ...] = ()

    @property
    def variant(self) -> bool:
        return len(self.configs) > 1

    def configs_of(self, command: Command) -> list[Config]:
        """The configurations ``command`` runs under: those it names, in the variant's order, or
        every one — less those it skips, and at the layouts it names alone."""
        return [c for c in self.configs
                if (not command.configs or c.name in command.configs) and c.name not in command.skip
                and (not command.layouts or self.builds[c.build].layout in command.layouts)]


def bench(id_: str, name: str, *args: str, workers: str = "", configs: tuple[str, ...] = (),
          rounds: int | None = None, skip: tuple[str, ...] = ()) -> Command:
    return Command(id_, "bench", name, tuple(args), workers, configs=configs, rounds=rounds, skip=skip)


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
    out.update(lever_sets(facts))
    out["cache-counts"] = Study(
        "cache-counts", "B.5's candidate caches counted (ADR-026 B.5, B.6 item 5): interp under both executors and "
                        "the reference suite on the measuring build, MT_CACHE_SIMS=on, every run reported; three "
                        "rounds, no quiet wait needed (the counts depend on the virtual layout alone)", (
            Command("cache-counts.interp", "bench", "platform_costs", interp_both + ("--placements", "default"),
                    "reference, 1", runs=3, env=sims),
            Command("cache-counts.suite", "suite", "manytalk test", (), "reference", one_run=True,
                    env=(("MT_PLACEMENT", PLACEMENT_ZERO),) + sims, report=True)),
        builds=(replace(measuring[0], tree=None, role="counted"),), rounds=3)
    return out


# D62's switch of the zeroed semispaces (WS-N3.1's run-time option; ADR-026's owner's addition),
# measured beside the measuring feature on the heap's target rows as data (P4.3).
ZEROED_SWITCH = "--zeroed-semispaces"
ZEROED_FEATURES = ("manytalk/zeroed-semispaces", "mt-conformance/zeroed-semispaces")


def lever_pair(role: str, name: str | None = None, features: tuple[str, ...] = (), one_unit: bool = False) -> list[Build]:
    """A lever's two builds (ADR-026 C.1): ``NAME-L0`` as Cargo builds its commit, ``NAME-L1`` reseeded."""
    name = name or role
    return [Build(f"{name}-{layout}", features, role=role, layout=layout, one_unit=one_unit) for layout in ("L0", "L1")]


def lever_study(name: str, what: str, builds: list[Build], commands: list[Command], levers: tuple[str, ...],
                systems=("macOS", "Windows"), extra_configs: tuple[Config, ...] = ()) -> Study:
    """A lever set: a configuration a build, alternating run by run between invocations, the order
    reversed every other round (C.3), five rounds; on Windows every build's hot functions read
    from the linker's map (C.1's seed, B.2's check)."""
    configs = tuple(Config(b.name, k) for k, b in enumerate(builds)) + extra_configs
    return Study(name, what, tuple(commands), configs=configs, builds=tuple(builds), systems=tuple(systems), rounds=5,
                 map=True, levers=levers)


def guard_rows(facts: machine.Facts) -> list[Command]:
    """ADR-026 A.1's guard rows, every lever's: ``interp`` under the reference executor and on one
    worker, the reference suite and the suite at the machine's default worker count, ``tx_costs``'
    C.1 loop and empty transaction, and ``family_costs``' scaling on 1 and 15 workers (three rounds:
    the scaling rows, C.3) — ``interp`` and the scaling one command an executor or a worker count,
    so that ``plan`` can put them in holds apart (each, with six builds, near a hold on the owner's
    Windows machine) — since slice WS-P5.1 the scaling one command a worker count and body
    (:func:`scaling_rows`)."""
    default = default_workers(facts)
    return [
        bench("G.interp-reference", "platform_costs", "--only", "interp", "--executors", "reference",
              workers="reference"),
        bench("G.interp-1", "platform_costs", "--only", "interp", "--executors", "1", workers="1"),
        suite("G.suite-reference", None),
        suite(f"G.suite-{default}-default", default),
        bench("G.tx_costs", "tx_costs", "--only", "plain,rollback", workers="reference"),
    ] + scaling_rows()


# The scaling's bodies (`family_costs --only scaling --bodies B`, µs): a command a body and worker
# count since slice WS-P5.1 (ADR-027 C.2, the integrator's ruling): bracketed, the scaling over a
# lever set's eight to twelve builds at three rounds passes a hold as one command (69 minutes on
# one worker on the owner's Windows machine), which plan cannot split.
SCALING_BODIES = (1, 10, 100)


def scaling_rows() -> list[Command]:
    """A.1's scaling guard rows, ``family_costs --only scaling`` on 1 and 15 workers, one command a
    worker count and body (``G.family_costs-1-10us``), three rounds (C.3)."""
    return [bench(f"G.family_costs-{w}-{b}us", "family_costs", "--only", "scaling", "--workers", str(w), "--bodies",
                  str(b), workers=str(w), rounds=3)
            for w in (1, 15) for b in SCALING_BODIES]


def lever_targets(facts: machine.Facts) -> dict[str, tuple[str, ...]]:
    """ADR-026 A.2's target rows and prices of each lever's role on this machine, by command id —
    the rows the owner's decision D63 runs a lever on alone on the owner's Windows machine, and at
    their own rounds beside the guard rows at three on the release machine. The heap's threshold is
    the Windows machine's (A.2's "ships to"): on the release machine its rows are A.1 (ii)'s alone,
    none a target there."""
    default = f"G.suite-{default_workers(facts)}-default"
    fifteen = default if default_workers(facts) == 15 else "cache.suite-15"
    interp = ("G.interp-reference", "G.interp-1")
    cgu = interp + ("G.suite-reference", "cgu.build")
    heap: tuple[str, ...] = ()
    if facts.system == "Windows":
        heap = interp + ("G.suite-reference", "G.tx_costs", "heap.gc_costs", "heap.commit", "heap.d59-sched",
                         "heap.d59-layers", "heap.charge")
    return {"cgu-all": cgu, "cgu-interp": cgu, "heap": heap,
            "timer": ("ts.timer", "ts.suite-15", default),
            "segment": ("ts.commit-process-spawn", "G.suite-reference", "ts.suite-15", default),
            "cache": interp + ("G.suite-reference", fifteen, default)
            + tuple(f"cache.level0-idle-{pad}" for pad in (0, 1280, 2560))}


# D63 on the release machine: the levers on their target rows alone — the interpreter's crate in one
# unit, its other rows read for the whole build in one unit, whose change contains its own.
TARGETS_ALONE = ("cgu-interp",)
# The configurations that measure beside a lever and run where it runs: the heap's references, V4's
# zeroed semispaces and D62's switch.
REFERENCES = {"zeroed": "heap", "heap+switch": "heap"}


def lean_guards(study: Study, targets: dict[str, tuple[str, ...]], windows: bool) -> Study:
    """A lever set as the owner's decision D63 runs it (ADR-026 C.3, C.4; 2026-11-05). On the
    owner's Windows machine each lever on its own target rows and prices alone (A.2), at the set's
    five rounds and C.3's three-round rows: a command none of the set's levers names is left out,
    and a command runs under the base pair and the levers whose row it is, their references with
    them — A.1's guard rows are read once, in the combined candidate's session, whose set this
    leaves as it is. On the release machine every lever keeps the guard rows, at three rounds where
    a row is none of the set's levers' targets, its target rows at their own rounds; the levers of
    :data:`TARGETS_ALONE` on their target rows alone. An ``--extra`` pair runs every row the set
    keeps (``--extra-only`` limits it)."""
    def owner(config: Config) -> str:
        name = level_of(config.name)[0]
        return REFERENCES.get(name, name)

    commands = []
    for command in study.commands:
        owners = {lever for lever in study.levers if command.id in targets.get(lever, ())}
        if windows:
            if not owners:
                continue
            skip = [c.name for c in study.configs if owner(c) not in owners | {"base"}]
        else:
            skip = [c.name for c in study.configs if owner(c) in TARGETS_ALONE and owner(c) not in owners]
            if not owners:
                command = replace(command, rounds=min(command.rounds or 3, 3))
        commands.append(replace(command, skip=command.skip + tuple(n for n in skip if n not in command.skip)))
    lean = ("D63: each lever on its own target rows and prices alone, the guard rows in the candidate's session"
            if windows else
            "D63: the guard rows at three rounds beside the target rows, cgu-interp on its targets alone")
    return replace(study, what=f"{study.what}; {lean}", commands=tuple(commands))


def lever_sets(facts: machine.Facts) -> dict[str, Study]:
    """The lever sets (ADR-026 A.2, B.6 item 4, C.3, C.4), each its levers' target rows and the
    guard rows over the base pair and each lever's own: ``lever-cgu`` (B.2's two forms, both
    machines), ``lever-heap`` (B.1; on the Mac the guard rows alone, A.1 (ii)), ``lever-timer-segment``
    (B.4 and B.3 together, the Windows machine), ``lever-cache`` (B.5, both machines) and
    ``lever-candidate`` (the combined candidate's second session, C.3). The commits come from ``run
    --build ROLE=COMMIT`` (``base``, and each lever's role), the layouts' seed from ``--seed N``.
    Every set but the candidate's runs as the owner's decision D63 has it (:func:`lean_guards`)."""
    windows = facts.system == "Windows"
    systems = ("macOS", "Windows")
    base = lever_pair("base")
    default = default_workers(facts)
    out: dict[str, Study] = {}
    # A.2's price of one codegen unit, a clean build's time at L0 — three rounds: in the smoke runs
    # the whole build in one unit took 1.99 and 2.15 times the base's, at the price's edge.
    build_time = Command("cgu.build", "build", "cargo build --release -p manytalk (clean)", (), "-", rounds=3,
                         layouts=("L0",))
    out["lever-cgu"] = lever_study(
        "lever-cgu", "one codegen unit (ADR-026 B.2): the base, the whole build in one unit and the interpreter's "
                     "crate alone, each at L0 and L1 — interp, the reference suite (A.2), the guard rows, and the "
                     "price, a clean build's time (at L0, one round)",
        base + lever_pair("cgu-all", one_unit=True) + lever_pair("cgu-interp", one_unit=True),
        guard_rows(facts) + [build_time], ("cgu-all", "cgu-interp"), systems)
    heap_rows = guard_rows(facts)
    heap_builds = base + lever_pair("heap")
    switch: tuple[Config, ...] = ()
    if windows:
        heap_builds += lever_pair("base", "zeroed", ZEROED_FEATURES)
        # The heap's builds again with D62's switch: as data beside zeroed-semispaces (P4.3).
        switch = tuple(Config(f"heap+switch-{layout}", 2 + k, run_args=(ZEROED_SWITCH,))
                       for k, layout in enumerate(("L0", "L1")))
        in_process = tuple(c.name for c in switch)
        heap_rows += [
            bench("heap.gc_costs", "gc_costs", "--only", "heap", "--workers", "1,15", workers="1,15", rounds=3),
            bench("heap.commit", "platform_costs", "--only", "commit", workers="in-process", skip=in_process),
            # Three rounds, the longest benches' (C.3): with eight builds at five it passes a hold.
            bench("heap.d59-sched", "sched_costs", "--only", "futures-demo,futures-loops,publication", "--workers",
                  "1", workers="1", rounds=3),
            bench("heap.d59-layers", "family_costs", "--only", "layers", workers="reference"),
            Command("heap.charge", "probe", "manytalk run", ("--eval", "3 + 4"), "reference"),
        ]
    out["lever-heap"] = lever_study(
        "lever-heap", "the heap's access path (ADR-026 B.1): the base, the new path and, on Windows, "
                      "zeroed-semispaces (V4's numbers) and the new path under D62's switch, each at L0 and L1 — on "
                      "Windows V4's rows that survived placement and the commit charge, everywhere the guard rows",
        heap_builds, heap_rows, ("heap",), systems, switch)
    ts_rows = guard_rows(facts) + [
        bench("ts.timer", "platform_costs", "--only", "timer", workers="reference, 1; in-process", rounds=3),
        bench("ts.commit-process-spawn", "platform_costs", "--only", "commit,process,spawn",
              workers="in-process; processes"),
        suite("ts.suite-15", 15),
    ]
    out["lever-timer-segment"] = lever_study(
        "lever-timer-segment", "the timer and the segment heap (ADR-026 B.4, B.3) together, the base pair shared: "
                               "the timer's probe and rows, the allocator's, process and spawn rows, the suites at "
                               "the reference executor, 15 and 63 workers, and the guard rows",
        base + lever_pair("timer") + lever_pair("segment"), ts_rows, ("timer", "segment"), ("Windows",))
    # The cache's price, level0_costs' idle rows: an invocation takes about five minutes on the release
    # machine, so one command an environment size (its --pads), three rounds (the longest benches, C.3).
    idle = [bench(f"cache.level0-idle-{pad}", "level0_costs", "--only", "idle", "--pads", str(pad), workers="1,15",
                  rounds=3) for pad in (0, 1280, 2560)]
    cache_rows = guard_rows(facts) + idle
    if default != 15:
        cache_rows.insert(3, suite("cache.suite-15", 15))
    out["lever-cache"] = lever_study(
        "lever-cache", "the method cache (ADR-026 B.5): the base and the cache, each at L0 and L1 — the suites at the "
                       "reference executor, 15 workers and the default, interp's send (the guard's interp), the "
                       "price `level0_costs --only idle`, and the guard rows; the counts are cache-counts' (--build "
                       "counted=COMMIT)",
        base + lever_pair("cache"), cache_rows, ("cache",), systems)
    # The candidate's rows: the guard rows, each price, and every target row of this machine once
    # (the 15-worker suite and the allocator's rows shared by the cache, the heap and the segment heap).
    by_id = {row.id: row for row in heap_rows + ts_rows + cache_rows}
    rows = guard_rows(facts) + [build_time] + idle
    if windows:
        rows += [replace(by_id[i], skip=()) for i in ("ts.suite-15", "heap.gc_costs", "heap.d59-sched",
                                                       "heap.d59-layers", "heap.charge", "ts.timer",
                                                       "ts.commit-process-spawn")]
    out["lever-candidate"] = lever_study(
        "lever-candidate", "the combined candidate against the base, its second session (ADR-026 C.3): every lever's "
                           "target rows on this machine, the prices and the guard rows",
        base + lever_pair("candidate"), rows, ("candidate",), systems)
    # The owner's decision D63 (2026-11-05): each lever set's commands and rounds on this machine.
    targets = lever_targets(facts)
    for name in ("lever-cgu", "lever-heap", "lever-timer-segment", "lever-cache"):
        out[name] = lean_guards(out[name], targets, windows)
    out.update(follow_ups_sets(facts))
    out["lever-frozen"] = frozen_study(facts, base)
    return out


# The frozen code region (ADR-033 stage C, G.10, H.2; slices WS-Z5r, WS-FC1): since slice WS-FC1 the
# shipped build forms it where `--gc-frozen-code on` or `MANYTALK_GC_FROZEN_CODE=on` asks, so the
# study compares the option's two settings on one build. `MT_FROZEN_PAD` (read by nothing) keeps
# the environment's size the same at both settings (ADR-026's pads): `off` is a byte longer.
FROZEN_OFF = (("MANYTALK_GC_FROZEN_CODE", "off"), ("MT_FROZEN_PAD", ""))
FROZEN_ON = (("MANYTALK_GC_FROZEN_CODE", "on"), ("MT_FROZEN_PAD", "x"))


def frozen_study(facts: machine.Facts, base: list[Build]) -> Study:
    """``lever-frozen`` (ADR-033 G.10, H.2, ADR-032 G.3's guard rows; slices WS-Z5r, WS-FC1): the
    base pair (``--build base=COMMIT``, the commit's default build) at L0 and L1, each at both
    settings of ``MANYTALK_GC_FROZEN_CODE`` — ``off`` the heap's semispaces alone, ``on`` the
    region formed at the load —: four configurations alternating run by run, A.1's guard rows at
    three rounds, as ``lever-zones`` reads them (WS-Z3r). Windows too since slice WS-FC2 (the
    region compiled off there before it). Until slice WS-FC1 the second pair was a build of
    its own with the prototype's feature ``frozen``."""
    configs = (Config("off-L0", 0, env=FROZEN_OFF), Config("off-L1", 1, env=FROZEN_OFF),
               Config("on-L0", 0, env=FROZEN_ON), Config("on-L1", 1, env=FROZEN_ON))
    what = ("the frozen code region (ADR-033 stage C): the commit's default build at L0 and L1, "
            "each with the region off and on — ADR-032 G.3's guard rows")
    return Study("lever-frozen", what,
                 tuple(guard_rows(facts)), configs=configs, builds=tuple(base), systems=("macOS",),
                 rounds=3, map=True)


def g5_doit(l: int, k: int) -> str:
    """G.5's cold doit outside a transaction as `family_costs`' ``g5(l, k, false, false)`` writes it
    (``benches/family_costs.rs``), character for character: the inline loop, then the operation
    over ``(1 to: k)``, each timed; answers ``{ inline. elapsed }`` — P2.3's checks' runner's doit."""
    op = "(1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ]"
    return (f"| k l t0 inline t1 results elapsed var total c | k := {k}. l := {l}. "
            "c := SharedStorage size: 1 initial: 0. t0 := SystemClock monotonicMillis. total := 0. "
            "1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. "
            "inline := SystemClock monotonicMillis - t0. t1 := SystemClock monotonicMillis. "
            f"results := {op}. elapsed := SystemClock monotonicMillis - t1. "
            "(total = (results inject: 0 into: [ :a :b | a + b ])) ifFalse: [ Error signal: 'G.5 check' ]. "
            "{ inline. elapsed }")


# ADR-027 C.6: the tree of the tag v0.2.0, the inline gap's other build (`--build v0.2.0=v0.2.0`).
GAP_ROLE = "v0.2.0"


def follow_ups_sets(facts: machine.Facts) -> dict[str, Study]:
    """The levers' follow-ups' sets (ADR-027 A.2, C.6, C.8, D.3; the owner's decision D70: fat LTO
    measured beside thin): ``lever-p5`` on the owner's Windows machine — the factorial session of
    the heap's form and LTO, the base, ``heap``, ``lto``, ``lto-fat`` and each LTO with the heap's
    form (``candidate``, ``candidate-fat``) at L0 and L1 — as the owner's decision D71 has it, A.1's
    guard rows at three rounds over all six pairs, the heap's own target rows over the thin group
    alone —, and as data at L0 ``zeroed`` (the base with the feature ``zeroed-semispaces``), the
    heap under D62's switch (``heap+switch``) and the switch alone (``switch``, run with the
    switch) on ``interp`` under the reference executor, the reference suite and the commit charge
    —; and ``lever-lto`` on the release machine — the base, ``lto`` and ``lto-fat``, the guard rows
    at three rounds (D63 item 2's form, D71), the clean build at L0, and ``diag.inline-gap`` (C.6): the
    scaling bench on 15 workers (unbracketed, as P2.3 and P4.5 ran it) and P2.3's cold doit of
    G.5's 10 µs bodies, alternating, on the tag v0.2.0's tree and on the base's, three rounds, only
    where ``--build v0.2.0=v0.2.0`` names that tree."""
    out: dict[str, Study] = {}
    guards = guard_rows(facts)
    default = default_workers(facts)
    # Thin LTO's price, recorded (D64): a clean build's time at L0, the base's and the lever's — an
    # extra pair (`--extra lto-fat=COMMIT`, fat LTO's smoke reading, D69 question 5) joins it.
    def build_time(skip: tuple[str, ...]) -> Command:
        return Command("lto.build", "build", "cargo build --release -p manytalk (clean)", (), "-", rounds=3,
                       layouts=("L0",), skip=skip)

    # lever-p5 as the owner's decision D71 has it (2026-11-06, variant E5 of the integrator's
    # projections): six pairs — the base, the heap's form, thin LTO, fat LTO (D70) and each LTO with
    # the heap's form —; A.1's guard commands at three rounds over all six; the heap's own target
    # rows (the collector's heap rows, commit, D59's sched and layers rows, D59's at three) over the
    # thin group alone, the base, the heap, thin LTO and their combination (heap+fat read on the guard
    # rows); the commit charge and the clean build as A.2's prices; the data configurations at L0
    # alone on interp under the reference executor, the reference suite and the charge.
    builds = (lever_pair("base") + lever_pair("heap") + lever_pair("lto") + lever_pair("candidate")
              + lever_pair("lto-fat") + lever_pair("candidate-fat")
              + [Build("zeroed-L0", ZEROED_FEATURES, role="base", layout="L0"),
                 Build("switch-L0", role="switch", layout="L0")])
    configs = [Config(b.name, k, run_args=(ZEROED_SWITCH,) if b.role == "switch" else ())
               for k, b in enumerate(builds)]
    configs.append(Config("heap+switch-L0", 2, run_args=(ZEROED_SWITCH,)))
    data = ("zeroed-L0", "switch-L0", "heap+switch-L0")
    fat = tuple(f"{r}-{l}" for r in ("lto-fat", "candidate-fat") for l in ("L0", "L1"))
    data_rows = ("base-L0", "base-L1", "heap-L0", "heap-L1") + data
    rows = [replace(c, rounds=min(c.rounds or 3, 3), skip=c.skip + data) for c in guards]
    heap_own = data + fat
    rows += [
        bench("heap.gc_costs", "gc_costs", "--only", "heap", "--workers", "1,15", workers="1,15", rounds=3,
              skip=heap_own),
        bench("heap.commit", "platform_costs", "--only", "commit", workers="in-process", skip=heap_own),
        # D59's futures demo and its other rows a command each: over the thin group together they
        # pass the 48 minutes (48.1 projected).
        bench("heap.d59-sched-demo", "sched_costs", "--only", "futures-demo", "--workers", "1", workers="1",
              rounds=3, skip=heap_own),
        bench("heap.d59-sched-loops-publication", "sched_costs", "--only", "futures-loops,publication", "--workers",
              "1", workers="1", rounds=3, skip=heap_own),
        bench("heap.d59-layers", "family_costs", "--only", "layers", workers="reference", rounds=3, skip=heap_own),
        Command("heap.charge", "probe", "manytalk run", ("--eval", "3 + 4"), "reference"),
        build_time(("heap-L0", "candidate-L0", "candidate-fat-L0") + data),
        # The data configurations' own rows, beside the pairs they are read against (zeroed and the
        # switch alone over the base, the heap under the switch over the heap), at three rounds.
        bench("data.interp-reference", "platform_costs", "--only", "interp", "--executors", "reference",
              workers="reference", configs=data_rows, rounds=3),
        replace(suite("data.suite-reference", None), configs=data_rows, rounds=3),
    ]
    out["lever-p5"] = replace(
        lever_study("lever-p5", "the levers' follow-ups on the owner's Windows machine (ADR-027 A.1, A.2, D.3; D70, "
                                "D71): the base, the heap's form for Windows alone, thin LTO, fat LTO and each LTO with "
                                "the heap's form (candidate, candidate-fat) at L0 and L1, one factorial session — the "
                                "guard rows at three rounds over all six pairs, the heap's own rows over the thin "
                                "group —; zeroed-semispaces, the heap under D62's switch and the switch alone at L0 as "
                                "data on interp, the reference suite and the commit charge",
                    list(builds), rows, ("heap", "lto", "candidate", "lto-fat", "candidate-fat"), ("Windows",)),
        configs=tuple(configs), combines=(("candidate", ("heap", "lto")), ("candidate-fat", ("heap", "lto-fat"))))

    # lever-lto as D71 has it (D63 item 2's form, the integrator's variant B): A.1's guard commands
    # at three rounds, the clean build and the inline gap at their three.
    gap_configs = ("base-L0", f"{GAP_ROLE}-L0")
    rows = [replace(c, rounds=min(c.rounds or 3, 3), skip=c.skip + (f"{GAP_ROLE}-L0",)) for c in guards]
    rows += [
        build_time((f"{GAP_ROLE}-L0",)),
        replace(bench("diag.inline-gap.bench", "family_costs", "--only", "scaling", "--workers", "15", "--brackets",
                      "off", workers="15", configs=gap_configs, rounds=3), together="diag.inline-gap"),
        Command("diag.inline-gap.doit", "probe", "manytalk run --workers 15 (G.5's cold doit)",
                ("--workers", "15", "--eval", g5_doit(50, 100_000)), "15", configs=gap_configs, rounds=3,
                together="diag.inline-gap"),
    ]
    builds = (lever_pair("base") + lever_pair("lto") + lever_pair("lto-fat")
              + [Build(f"{GAP_ROLE}-L0", role=GAP_ROLE, layout="L0")])
    out["lever-lto"] = replace(
        lever_study("lever-lto", "thin and fat LTO on the release machine (ADR-027 A.2, B.3, D.3; D70, D71): the "
                                 "base, thin LTO and fat LTO at L0 and L1, the guard rows at three rounds, the clean "
                                 "build at L0; diag.inline-gap (C.6) on the tag v0.2.0's tree and the base's, three "
                                 "rounds (--build v0.2.0=v0.2.0)",
                    builds, rows, ("lto", "lto-fat"), ("macOS",)),
        optional=(GAP_ROLE,))
    return out


def with_extras(study: Study, extras, only: str | None = None) -> Study:
    """``study`` with a pair of builds and configurations for each ``--extra NAME=COMMIT`` (a lever
    set's optional candidate: WS-A13.1's contingency ``ws-a13.1-addr``, the integrator's request),
    which runs every row its siblings run — or, with ``--extra-only IDS`` (``only``, read as
    ``--only``'s items), those rows alone: B.1 (c) beside (d) on the owner's Windows machine, on
    ``interp`` and the reference suite (the integrator's ruling for D62's question 4, D63)."""
    names = []
    for item in extras or []:
        name, sep, _ = item.partition("=")
        if not sep or not name or not re.fullmatch(r"[a-z0-9][a-z0-9.-]*", name):
            raise RuntimeError(f"--extra takes NAME=COMMIT, NAME of lower-case letters, digits, '.' and '-': {item!r}")
        if name == "base" or any(b.role == name for b in study.builds):
            raise RuntimeError(f"--extra {name}: the set has a build of that role already")
        names.append(name)
    if not names:
        if only:
            raise RuntimeError("--extra-only limits --extra's pairs: no --extra given")
        return study
    if not study.levers:
        raise RuntimeError(f"--extra is a lever set's: {study.name} has no levers")
    builds = list(study.builds)
    configs = list(study.configs)
    added = []
    for name in names:
        for build in lever_pair(name):
            configs.append(Config(build.name, len(builds)))
            builds.append(build)
            added.append(build.name)
    commands = study.commands
    if only:
        chosen = {c.id for c in selected(study.commands, only)}
        if not chosen:
            raise RuntimeError(f"--extra-only {only}: no command of {study.name}")
        commands = tuple(c if c.id in chosen else replace(c, skip=c.skip + tuple(added)) for c in study.commands)
    return replace(study, builds=tuple(builds), configs=tuple(configs), levers=study.levers + tuple(names),
                   commands=commands)


def selected(commands, only: str | None) -> list[Command]:
    """``--only IDS``'s commands, in their order: an item that names a command's id exactly selects
    that command alone, any other every command whose id contains it (``interp,suite``), so that
    ``plan``'s groups run as projected — ``G.family_costs-1`` without ``G.family_costs-15`` (since
    slice WS-P4.1's D63 work; before it every item matched by containment)."""
    if not only:
        return list(commands)
    items = [o for o in only.split(",") if o]
    ids = {c.id for c in commands}
    return [c for c in commands if any(c.id == o if o in ids else o in c.id for o in items)]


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


def jit_setting(env: dict[str, str] | None = None) -> str:
    """The JIT's setting a run's ``manytalk`` sees (ADR-036 F; slice WS-J5a's review):
    ``MANYTALK_JIT`` from the run's environment — the configuration's, else the study's own —, else
    the default since 0.8, the JIT on under the parallel executor (``--workers N``, ``--parallel``)
    where the binary compiles and the reference executor interpreted. The §34.4 baseline reads both
    arms with ``MANYTALK_JIT=on`` and ``MANYTALK_JIT=off``."""
    value = (env if env is not None else os.environ).get("MANYTALK_JIT")
    if value is None:
        return "MANYTALK_JIT unset: the default, on under the parallel executor, the reference executor interpreted"
    return f"MANYTALK_JIT={value}"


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
    by name; since slice WS-P4.1 whether preparing them compiled anything (``built``: an artifact
    cargo did not find fresh) or wrote the image (``wrote_image``) — after either a hold settles
    before its floor (ADR-026 B.6 item 2) —, and the build as built (``effective``: its commit's
    flags at its layout) with what the record says of it (``info``)."""
    tree: Path
    manytalk: Path
    image: Path
    benches: dict[str, Path] = field(default_factory=dict)
    built: bool = False
    wrote_image: bool = False
    effective: "Build | None" = None
    info: dict = field(default_factory=dict)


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



def cargo_run(argv: list[str], tree: Path, env: dict, limit: float) -> tuple[bool, str]:
    """Runs cargo in ``tree`` with ``--message-format=json-render-diagnostics``: whether it compiled
    anything — a ``compiler-artifact`` it did not find ``fresh`` (ADR-026 B.6 item 2: a hold settles
    after a build) — and its messages; raises ``RuntimeError`` with the end of what it printed."""
    done = subprocess.run(argv + ["--message-format=json-render-diagnostics"], cwd=tree, env=env,
                          capture_output=True, timeout=limit)
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(argv)} failed: {done.stderr.decode(errors='replace')[-2000:]}")
    text = done.stdout.decode("utf-8", errors="replace")
    built = False
    for line in text.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") == "compiler-artifact" and not message.get("fresh", True):
            built = True
    return built, text


def feature_args(build: Build, package: str) -> list[str]:
    """``--features`` for ``package`` (``manytalk``, ``mt-conformance``) from the build's features."""
    names = [f.split("/", 1)[1] for f in build.features if f.startswith(f"{package}/")]
    return ["--features", ",".join(names)] if names else []


def corpus_digest(tree: Path) -> str | None:
    """The SHA-256 of ``tree``'s corpus — every file's path and bytes, in order —, the other half of
    what an image is made from."""
    corpus = tree / "corpus"
    if not corpus.is_dir():
        return None
    digest = hashlib.sha256()
    for path in sorted(p for p in corpus.rglob("*") if p.is_file()):
        digest.update(path.relative_to(corpus).as_posix().encode("utf-8") + b"\0")
        digest.update(path.read_bytes())
        digest.update(b"\0")
    return digest.hexdigest()


def ensure_image(binary: Path, tree: Path, image: Path, limit: float, log=None) -> bool:
    """``image`` built from ``tree``'s corpus by ``binary``, unless its stamp beside it
    (``IMAGE.stamp``: the binary's SHA-256 and the corpus's) says it was made so already — ADR-026
    B.6 item 2, P3.9's finding 2: a part writes an image only when its binary changed —; answers
    whether it wrote it."""
    stamp = {"binary_sha256": sha256(binary), "corpus_sha256": corpus_digest(tree)}
    stamp_file = image.with_name(image.name + ".stamp")
    try:
        if image.exists() and json.loads(stamp_file.read_text(encoding="utf-8")) == stamp:
            return False
    except (OSError, ValueError):
        pass
    image.parent.mkdir(parents=True, exist_ok=True)
    stamp_file.unlink(missing_ok=True)
    built = subprocess.run([str(binary), "build", str(tree / "corpus"), "-o", str(image)], cwd=tree,
                           capture_output=True, timeout=limit)
    if built.returncode != 0:
        raise RuntimeError(f"the image did not build: {built.stderr.decode(errors='replace')[-2000:]}")
    stamp_file.write_text(json.dumps(stamp) + "\n", encoding="utf-8", newline="\n")
    if log is not None:
        say(log, f"image {image}: written (its binary {(stamp['binary_sha256'] or '?')[:12]}…)")
    return True


def build_tree(tree: Path, build: Build, image: Path, log, limit: float, map_file: bool = False) -> Binaries:
    """Builds ``manytalk`` (release) and the benches (the bench profile) in ``tree`` with the build's
    features, flags and Cargo variables, and an image from the tree's corpus when its binary changed
    (:func:`ensure_image`); on Windows checks the build's imports and stack with the tree's own
    check (:func:`check_pe`); raises ``RuntimeError`` on a failure."""
    env = cargo_env(build, tree, map_file=map_file)
    argv = ["cargo", "build", "--release", "-p", "manytalk"] + feature_args(build, "manytalk")
    say(log, f"build: {' '.join(argv)} in {tree}")
    built, _ = cargo_run(argv, tree, env, limit)
    argv = ["cargo", "bench", "--no-run", "-p", "mt-conformance"] + feature_args(build, "mt-conformance")
    say(log, f"build: {' '.join(argv)} in {tree}")
    built_benches, text = cargo_run(argv, tree, env, limit)
    benches = bench_executables(text)
    manytalk_path = tree / "target" / "release" / f"manytalk{EXE}"
    if WINDOWS:
        checked = check_pe(manytalk_path, tree)
        say(log, f"build {build.name}: {checked['tool']} --check: {checked['output']}")
        if not checked["ok"]:
            raise RuntimeError(f"{build.name}: manytalk.exe fails tools/pe_imports.py --check (ADR-024 A.4)")
    wrote = ensure_image(manytalk_path, tree, image, limit, log)
    return Binaries(tree, manytalk_path, image, benches, built=built or built_benches, wrote_image=wrote,
                    effective=build)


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
    levers: dict = field(default_factory=dict)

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
    if command.kind == "build":
        # ADR-026 A.2's price of one codegen unit: a clean `cargo build --release -p manytalk`, in a
        # target directory of its own (run_command makes it empty and removes it).
        return ["cargo", "build", "--release", "-p", "manytalk"] + feature_args(binaries.effective or Build("-"),
                                                                                  "manytalk")
    if command.kind == "probe":
        # One `manytalk run` from start to exit, its peak commit the record's (A.2's commit charge).
        # Its default is the parallel executor (D269), so the reference executor is asked for.
        executor = ["--reference"] if command.workers == "reference" else []
        return [str(binaries.manytalk), "run", *executor, "--image", str(binaries.image), *config.run_args,
                *command.args]
    if command.kind == "suite":
        argv = [str(binaries.manytalk), "test", "--image", str(binaries.image), "--coverage", "-o", str(results),
                *command.args, *config.run_args]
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
    if config.run_args:
        # The configuration's runtime options for every doit's `manytalk run` (the support's
        # --doit-flags; D62's switch of the zeroed semispaces).
        argv += ["--doit-flags", " ".join(config.run_args)]
    if not hold.measurement:
        # A smoke run's bench neither repeats a run nor waits to settle (one reading), so that its
        # times are what plan projects a quiet hold from (ADR-026 B.6 item 3).
        argv += ["--tries", "1", "--settle-limit", "0"]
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
        clean = None
        if command.kind == "build":
            env = cargo_env(binaries.effective or build, binaries.tree)
            clean = binaries.tree / "target-clean"
            remove_tree(clean)
            env["CARGO_TARGET_DIR"] = str(clean)
        env["MT_PAD"] = "x" * (config.pad if config.pad is not None else hold.pad)
        for key, value in command.env + config.env:
            env[key] = value
        if report_file is not None:
            env["MANYTALK_PLACEMENT_REPORT"] = str(report_file)
        t_read = time.monotonic()
        before = quiet_reading(hold)
        read_before = time.monotonic() - t_read
        stdout_path, stderr_path = hold.out / f"{stem}.out", hold.out / f"{stem}.err"
        sampler = WindowsClockSampler.start(hold.out / f"{stem}.clock.txt") if (command.sampler and WINDOWS) else None
        start = datetime.datetime.now(datetime.timezone.utc)
        t0 = time.monotonic()
        timed_out = False
        say(hold.log, f"run {stem}: {' '.join(argv)}")
        with open(stdout_path, "wb") as out, open(stderr_path, "wb") as err:
            cwd = binaries.tree / "crates" / "mt-conformance" if command.kind == "bench" else binaries.tree
            tree = proctree.Tree.start(argv, cwd=str(cwd), env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=err)
            peak = None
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
                peak = tree.peak_bytes()
                tree.close()
                if clean is not None:
                    remove_tree(clean)
        seconds = time.monotonic() - t0
        samples = sampler.stop() if sampler is not None else None
        t_read = time.monotonic()
        after = hold.reading()
        read_after = time.monotonic() - t_read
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
            "jit": jit_setting(env),
            "features": list(build.features),
            "rustflags": build.rustflags,
            "commit": hold.commit,
            "rustc": hold.rustc,
            "binary": describe_file(binaries.manytalk),
            "bench_binary": describe_file(binaries.benches.get(command.name)) if command.kind == "bench" else None,
            "image": describe_file(binaries.image),
            "start": start.isoformat(timespec="seconds"),
            "seconds": round(seconds, 3),
            "reading_s": {"before": round(read_before, 2), "after": round(read_after, 2)},
            "peak_bytes": peak,
            "kind_of_command": command.kind,
            "build": {"name": build.name, "role": build.role, "layout": build.layout,
                      "commit": binaries.info.get("commit", hold.commit),
                      "rustflags": (binaries.effective or build).rustflags, "run_args": list(config.run_args),
                      "levers": hold.levers.get(build.role)},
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


def remove_tree(path: Path) -> None:
    """Removes ``path`` and everything under it, if it is there (a clean build's target directory)."""
    import shutil

    if path.exists():
        shutil.rmtree(path, ignore_errors=True)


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


# The roles a set builds from the checkout's HEAD unless --build names a commit for them.
OPTIONAL_ROLES = ("counted",)

# C.1's second layout: the same commit reseeded; B.2's fallback for a one-unit build, every
# function on 32 bytes (ADR-025 H.3's fn-32).
FN_32 = "-C llvm-args=-align-all-functions=5"


def meta_flag(seed: int) -> str:
    return f"-C metadata=placement-{seed}"


def joined_flags(*flags: str | None) -> str | None:
    return " ".join(f for f in flags if f) or None


def layout_build(build: Build, seed: int | None, *, fn32: bool = False) -> Build:
    """``build`` at its layout (ADR-026 C.1): ``L1`` adds ``-C metadata=placement-N`` to its own
    flags, N the machine's seed — or, for a one-unit build whose seed moved nothing (B.2), its
    ``fn-32``'s alignment —; any other layout as it is."""
    if build.layout != "L1":
        return build
    if fn32:
        return replace(build, rustflags=joined_flags(build.rustflags, FN_32))
    if seed is None:
        raise RuntimeError(f"{build.name}: a build at L1 needs the machine's seed, --seed N (ADR-026 C.1; "
                           "platform_study.py seed finds it)")
    return replace(build, rustflags=joined_flags(build.rustflags, meta_flag(seed)))


def tree_name(commit: str, build: Build) -> str:
    """A build tree's name, one length for every build (D.2): ``k`` and eleven hexadecimal digits of
    the SHA-256 of what it builds — the commit, the features, ``RUSTFLAGS`` and Cargo's variables —,
    so that a base pair is one tree a layout whatever set or hold builds it (ADR-026 B.6 item 4)."""
    key = json.dumps([commit, sorted(build.features), build.rustflags, sorted(build.cargo_env)])
    return "k" + hashlib.sha256(key.encode("utf-8")).hexdigest()[:11]


def resolve_commits(repo: Path, items) -> dict[str, str]:
    """``--build ROLE=COMMIT`` items as ``{role: the commit's full hash}``; a malformed item or a
    commit that does not resolve stops the run."""
    out = {}
    for item in items or []:
        role, sep, name = item.partition("=")
        role = role.partition(":")[0]
        if not sep or not role or not name:
            raise RuntimeError(f"--build takes ROLE=COMMIT, not {item!r}")
        full = git(repo, "rev-parse", "--verify", "--quiet", f"{name}^{{commit}}")
        if not full:
            raise RuntimeError(f"--build {item}: no commit {name!r} in {repo}")
        out[role] = full
    return out


def build_levers(items, study: Study | None = None) -> dict[str, list[str]]:
    """The levers each role combines (ADR-027 C.4): the set's own (``Study.combines``), and those
    ``--build ROLE:LEVERS=COMMIT`` names, ``LEVERS`` joined by ``+`` (``candidate:heap+lto``) — a
    role spelled ``heap+lto`` would read as one of the heap's configurations (:func:`lever_family`).
    A malformed item stops the run."""
    out = {role: list(levers) for role, levers in (study.combines if study else ())}
    for item in items or []:
        role, sep, levers = item.partition("=")[0].partition(":")
        if not sep:
            continue
        names = [n for n in levers.split("+") if n]
        if not role or not names or any(not re.fullmatch(r"[a-z0-9][a-z0-9.-]*", n) for n in names):
            raise RuntimeError(f"--build takes ROLE:LEVER+LEVER=COMMIT, not {item!r}")
        out[role] = names
    return out


def without_unnamed(study: Study, roles) -> Study:
    """``study`` without the builds of its optional roles that ``roles`` (the ``--build`` items'
    roles) do not name, their configurations and the commands left without one (ADR-027 C.8:
    ``lever-lto``'s inline gap runs only when ``--build v0.2.0=v0.2.0`` names its tree)."""
    named = {item.partition("=")[0].partition(":")[0] for item in roles or []}
    dropped = {k for k, b in enumerate(study.builds) if b.role in study.optional and b.role not in named}
    if not dropped:
        return study
    index = {}
    builds = []
    for k, build in enumerate(study.builds):
        if k not in dropped:
            index[k] = len(builds)
            builds.append(build)
    configs = tuple(replace(c, build=index[c.build]) for c in study.configs if c.build not in dropped)
    gone = {c.name for c in study.configs if c.build in dropped}
    kept = replace(study, builds=tuple(builds), configs=configs)
    commands = tuple(c for c in study.commands if kept.configs_of(c) and not set(c.configs) & gone)
    return replace(kept, commands=commands)


def is_default_build(build: Build) -> bool:
    """Whether ``build`` is the round's shipped build as Cargo makes it — the study's ``default``, or
    a lever set's base at L0 —, which ``--expect-default`` checks (H.7's D.1)."""
    plain = not build.features and build.rustflags is None and not build.cargo_env
    return plain and (build.name == "default" or (build.role == "base" and build.layout == "L0"))


def obtain(args, build: Build, tree: Path, image: Path, log, map_file: bool) -> Binaries:
    """The binaries of ``build`` in ``tree``: built (:func:`build_tree`), or with ``--no-build``
    found — the benches through ``cargo bench --no-run`` with the build's own features and flags, so
    that nothing is rebuilt without them — and the image written only when its binary changed."""
    if not args.no_build:
        return build_tree(tree, build, image, log, args.build_limit, map_file=map_file)
    env = cargo_env(build, tree, map_file=map_file)
    built, text = cargo_run(["cargo", "bench", "--no-run", "-p", "mt-conformance"]
                            + feature_args(build, "mt-conformance"), tree, env, args.build_limit)
    manytalk_path = tree / "target" / "release" / f"manytalk{EXE}"
    wrote = ensure_image(manytalk_path, tree, image, args.build_limit, log)
    return Binaries(tree, manytalk_path, image, bench_executables(text), built=built, wrote_image=wrote,
                    effective=build)


def tree_one_unit(tree: Path, build: Build) -> dict:
    """ADR-027 C.3: whether ``build``'s interpreter is one codegen unit, read from what it builds —
    its Cargo variables (``CARGO_PROFILE_RELEASE_CODEGEN_UNITS``, which override the manifest's
    profile, or the interpreter's crate's ``…_PACKAGE_MT_INTERP_CODEGEN_UNITS``), else its tree's
    ``Cargo.toml``: the release profile's ``codegen-units`` or the interpreter's crate's override
    (B.2 (b)) — not from its role, so that every one-unit build of main's profile, the base and the
    candidate among them, gets B.2's check at L1. Answers ``{"one_unit": …, "from": …}``."""
    import tomllib

    env = dict(build.cargo_env)
    for key in ("CARGO_PROFILE_RELEASE_PACKAGE_MT_INTERP_CODEGEN_UNITS", "CARGO_PROFILE_RELEASE_CODEGEN_UNITS"):
        if key in env:
            return {"one_unit": env[key].strip() == "1", "from": key}
    try:
        data = tomllib.loads((tree / "Cargo.toml").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"one_unit": build.one_unit, "from": "the build's role (no Cargo.toml read)"}
    release = data.get("profile", {}).get("release", {})
    interp = release.get("package", {}).get("mt-interp", {}).get("codegen-units")
    if interp is not None:
        return {"one_unit": interp == 1, "from": "Cargo.toml's [profile.release.package.mt-interp]"}
    return {"one_unit": release.get("codegen-units") == 1, "from": "Cargo.toml's [profile.release]"}


def one_unit_check(args, build: Build, measured: Binaries, base: Binaries | None, commit: str, repo: Path,
                   log, map_file: bool) -> Binaries:
    """ADR-026 B.2's check of a one-unit build at L1: when ``-C metadata=placement-N`` leaves
    ``step::<Plain>`` at its L0's offset within a page, the seed moves nothing the round reads and
    the build's second layout is its ``fn-32`` (built in its own tree); otherwise the reseeded build
    stands. The outcome joins the build's record."""
    here = hot_functions(measured.manytalk).get("step")
    there = hot_functions(base.manytalk).get("step") if base is not None else None
    info = {"check": "ADR-026 B.2", "l0_step": there, "meta_step": here}
    if here is None or there is None:
        info["outcome"] = "not read: no hot functions (on Windows the linker's map, --map)"
        measured.info.update(info)
        return measured
    if here["page_offset"] != there["page_offset"]:
        info["outcome"] = "the seed moves step::<Plain>: L1 is the reseeded build"
        measured.info.update(info)
        say(log, f"build {build.name}: {info['outcome']} (L0 {there['page_offset']}, reseeded {here['page_offset']})")
        return measured
    fn32 = layout_build(build, None, fn32=True)
    tree = Path(args.builds) / tree_name(commit, fn32)
    archive_tree(repo, commit, tree)
    moved = obtain(args, fn32, tree, tree / "target" / "study-kernel.mtimage", log, map_file)
    info["outcome"] = "the seed leaves step::<Plain> in place: L1 is fn-32 (B.2)"
    info["fn32_step"] = hot_functions(moved.manytalk).get("step")
    moved.info.update(info)
    moved.built = moved.built or measured.built
    moved.wrote_image = moved.wrote_image or measured.wrote_image
    say(log, f"build {build.name}: {info['outcome']} (L0 {there['page_offset']}, reseeded {here['page_offset']}, "
             f"fn-32 {(info['fn32_step'] or {}).get('page_offset')})")
    return moved


def settle_readings(read_cpu, limit: float, count: int, wait: float, log) -> dict:
    """ADR-026 B.6 item 2: after a build or an image write, ``count`` readings under the quiet
    ``limit`` in a row, waited for up to ``wait`` seconds, before the floor's; answers the readings,
    whether the run of quiet ones was had and the seconds spent (nothing read: no wait)."""
    started = time.monotonic()
    readings, quiet = [], 0
    while quiet < count:
        reading = read_cpu()
        readings.append(reading)
        if reading is None:
            break
        quiet = quiet + 1 if reading < limit else 0
        if quiet < count and time.monotonic() - started >= wait:
            break
    if quiet < count and readings and readings[-1] is not None:
        say(log, f"settle: {count} quiet readings in a row not had in {wait:g} s: {readings}")
    return {"readings": readings, "quiet": quiet >= count, "seconds": round(time.monotonic() - started, 1)}


def prepare_builds(args, study: Study, repo: Path, out: Path, commit: str | None, log) -> list[Binaries]:
    """The binaries of every build of ``study``: the checkout's for a set of one build without a
    role, each a ``git archive`` of its commit under ``--builds DIR`` otherwise (D.2) — the
    checkout's ``HEAD``, or for a role the commit ``--build ROLE=COMMIT`` names (ADR-026 B.6 item 4)
    —, at its layout (C.1, B.2), built unless ``--no-build`` (then only found). An image is written
    only when its binary changed (B.6 item 2)."""
    builds: list[Binaries] = []
    map_file = bool(getattr(args, "map", False)) or (WINDOWS and study.map)
    commits = getattr(args, "commits", None) or {}
    seed = getattr(args, "seed", None)
    at_l0: dict[tuple, Binaries] = {}
    for build in study.builds:
        effective = layout_build(build, seed)
        source = commit
        if len(study.builds) == 1 and build.tree is None and build.role is None:
            tree, image = repo, repo / "target" / "study-kernel.mtimage"
        else:
            if not args.builds:
                raise RuntimeError(f"{study.name} needs --builds DIR for its builds (D.2)")
            if build.role is not None:
                # cache-counts' build counts the checkout's HEAD unless --build counted=COMMIT.
                source = commits.get(build.role, commit if build.role in OPTIONAL_ROLES else None)
                if source is None:
                    raise RuntimeError(f"{study.name}: the build {build.name} needs --build {build.role}=COMMIT "
                                       "(ADR-026 B.6 item 4)")
            if source is None:
                raise RuntimeError("no commit to archive")
            # The follow-up's builds each in a tree of their own name (H.3); the levers' named by
            # what they build, one length for all.
            tree = Path(args.builds) / (build.tree or tree_name(source, effective))
            archive_tree(repo, source, tree)
            image = tree / "target" / "study-kernel.mtimage"
        binaries = obtain(args, effective, tree, image, log, map_file)
        key = (build.role, build.features, build.cargo_env, build.rustflags)
        if build.layout == "L0":
            at_l0[key] = binaries
        # ADR-027 C.3: one codegen unit as the build's tree has it, whatever its role.
        units = tree_one_unit(tree, build)
        if (build.one_unit or units["one_unit"]) and build.layout == "L1":
            binaries = one_unit_check(args, build, binaries, at_l0.get(key), source, repo, log, map_file)
        binaries.info.update({"commit": source, "layout": build.layout, "role": build.role,
                              "rustflags": (binaries.effective or effective).rustflags, "units": units})
        say(log, f"build {build.name}: manytalk {describe_file(binaries.manytalk)}; image "
                 f"{describe_file(binaries.image)}; code {code_digest(binaries.manytalk)}")
        builds.append(binaries)
    return builds


def build_manytalk(repo: Path, builds: Path, commit: str, build: Build, limit: float, log, map_file: bool) -> Path:
    """``manytalk`` alone of ``build`` at ``commit``, in the tree a lever set builds it in
    (:func:`tree_name`), checked by the tree's own ``tools/pe_imports.py`` on Windows; its path."""
    tree = builds / tree_name(commit, build)
    archive_tree(repo, commit, tree)
    argv = ["cargo", "build", "--release", "-p", "manytalk"] + feature_args(build, "manytalk")
    say(log, f"build: {' '.join(argv)} in {tree} ({build.rustflags or 'no RUSTFLAGS'})")
    cargo_run(argv, tree, cargo_env(build, tree, map_file=map_file), limit)
    binary = tree / "target" / "release" / f"manytalk{EXE}"
    if WINDOWS:
        checked = check_pe(binary, tree)
        if not checked["ok"]:
            raise RuntimeError(f"{build.name}: manytalk.exe fails tools/pe_imports.py --check: {checked['output']}")
    return binary


def find_seed(repo: Path, builds: Path, commit: str, top: int, limit: float, log, map_file: bool,
              hot=None, make=None) -> dict:
    """ADR-026 C.1's seed on this machine: the first N (1, 2, …, ``top``) whose build of ``commit``
    with ``-C metadata=placement-N`` puts ``step::<Plain>``, the dispatch loop, at another offset
    within its page than the base's L0 does; every N tried with both hot functions' offsets."""
    hot = hot or hot_functions
    make = make or (lambda build: build_manytalk(repo, builds, commit, build, limit, log, map_file))
    l0 = Build("base-L0", role="base", layout="L0")
    found = hot(make(l0))
    if "step" not in found:
        raise RuntimeError("no hot functions in the base's L0 (on Windows: --map)")
    tried = []
    for n in range(1, top + 1):
        build = layout_build(Build("base-L1", role="base", layout="L1"), n)
        at = hot(make(build))
        moved = "step" in at and at["step"]["page_offset"] != found["step"]["page_offset"]
        tried.append({"seed": n, "hot": at, "moved": moved})
        say(log, f"seed {n}: step::<Plain> at {at.get('step')}, L0 {found['step']}: {'moved' if moved else 'kept'}")
        if moved:
            return {"commit": commit, "seed": n, "l0": found, "tried": tried, "page": page_size()}
    return {"commit": commit, "seed": None, "l0": found, "tried": tried, "page": page_size()}


# --- same-code: a change confined to Windows proves the Mac's code unchanged (ADR-027 B.1, C.7) ---

def symbols_from_nm(text: str) -> dict[str, list]:
    """The defined symbols of ``nm -n``'s output (sorted by address, names as linked), each ``[type,
    size]``: the size the gap to the next defined symbol's address — a Mach-O's symbol table holds
    no sizes (``nm -S`` does not apply to it) —, the last symbol's ``None``."""
    entries = []
    for line in text.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and re.fullmatch(r"[0-9a-fA-F]+", parts[0]) and parts[1] not in "Uw":
            entries.append((int(parts[0], 16), parts[1], parts[2].strip()))
    out: dict[str, list] = {}
    for k, (address, kind, name) in enumerate(entries):
        size = entries[k + 1][0] - address if k + 1 < len(entries) else None
        out[name if name not in out else f"{name} @{address:#x}"] = [kind, size]
    return out


def symbols_from_map(text: str) -> dict[str, list]:
    """The publics of an MSVC linker map (``Address Publics by Value Rva+Base``), each ``[section,
    size]``, the size the gap to the next public's address, as :func:`symbols_from_nm` reads ``nm``."""
    entries = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 3 and re.fullmatch(r"[0-9a-fA-F]{4}:[0-9a-fA-F]{8}", parts[0]):
            try:
                entries.append((int(parts[2], 16), parts[0].split(":")[0], parts[1]))
            except ValueError:
                continue
    entries.sort()
    out: dict[str, list] = {}
    for k, (address, section, name) in enumerate(entries):
        size = entries[k + 1][0] - address if k + 1 < len(entries) else None
        out[name if name not in out else f"{name} @{address:#x}"] = [section, size]
    return out


def read_symbols(binary: Path) -> dict[str, list]:
    """A build's symbol table, names and sizes: ``nm -n`` off Windows, the linker's map on Windows
    (``/MAP``); empty where neither is read."""
    if WINDOWS:
        for m in sorted(binary.parent.glob("deps/manytalk*.map")) + sorted(binary.parent.glob("manytalk*.map")):
            try:
                return symbols_from_map(m.read_text(encoding="utf-8", errors="replace"))
            except OSError:
                continue
        return {}
    return symbols_from_nm(_run(["nm", "-n", str(binary)], timeout=120) or "")


def code_facts(binary: Path, image: Path | None, *, symbols=None, hot=None) -> dict:
    """What C.7 compares of one build: the file's SHA-256 (printed, not compared), its code
    sections' digest, its symbols' names and sizes, its hot functions' offsets and its image."""
    symbols = symbols or read_symbols
    hot = hot or hot_functions
    return {"manytalk": describe_file(binary), "code": code_digest(binary), "symbols": symbols(binary),
            "hot": hot(binary), "image": describe_file(image)}


def compare_code(base: dict, lever: dict, *, listed: int = 20) -> dict:
    """ADR-027 C.7's verdict on two builds' :func:`code_facts`: the code digests, the symbol tables
    (names and sizes), the hot functions' offsets and the images, each the same or not — a fact not
    read on either side is not the same, since nothing is proved —; the files' SHA-256s beside
    them, never deciding (a moved line in a shared file may change the panic locations' data
    alone: the files may differ while the code may not, B.1)."""
    checks = {}
    a, b = (base.get("code") or {}).get("sha256"), (lever.get("code") or {}).get("sha256")
    checks["code"] = {"same": bool(a and b and a == b), "base": a, "lever": b}
    sa, sb = base.get("symbols") or {}, lever.get("symbols") or {}
    only_base = sorted(set(sa) - set(sb))
    only_lever = sorted(set(sb) - set(sa))
    sized = sorted(n for n in set(sa) & set(sb) if sa[n] != sb[n])
    checks["symbols"] = {"same": bool(sa and sb) and not (only_base or only_lever or sized),
                         "base": len(sa), "lever": len(sb), "only_base": only_base[:listed],
                         "only_lever": only_lever[:listed],
                         "sized": [{"name": n, "base": sa[n], "lever": sb[n]} for n in sized[:listed]],
                         "differ": len(only_base) + len(only_lever) + len(sized)}
    ha, hb = base.get("hot") or {}, lever.get("hot") or {}
    read = all(k in ha and k in hb for k in HOT)
    checks["hot"] = {"same": read and all(ha[k]["address"] == hb[k]["address"]
                                          and ha[k]["page_offset"] == hb[k]["page_offset"] for k in HOT),
                     "base": ha, "lever": hb}
    ia, ib = (base.get("image") or {}).get("sha256"), (lever.get("image") or {}).get("sha256")
    checks["image"] = {"same": bool(ia and ib and ia == ib), "base": ia, "lever": ib}
    fa, fb = (base.get("manytalk") or {}).get("sha256"), (lever.get("manytalk") or {}).get("sha256")
    return {"same": all(c["same"] for c in checks.values()), "checks": checks,
            "files": {"base": fa, "lever": fb, "same": bool(fa and fb and fa == fb),
                      "sizes": {"base": (base.get("manytalk") or {}).get("size"),
                                "lever": (lever.get("manytalk") or {}).get("size")}}}


SAME_CODE_ROLES = ("base", "lever")


def same_code(repo: Path, builds: Path, commits: dict[str, str], limit: float, log, *, make=None,
              symbols=None, hot=None) -> dict:
    """ADR-027 C.7: the release ``manytalk`` and the image of each of ``commits``' two trees
    (``base`` and ``lever``), built as the lever sets build them — a ``git archive`` of the commit
    in the tree :func:`tree_name` names, so that a base pair's L0 tree serves both, ``cargo build
    --release -p manytalk``, on Windows checked by the tree's own ``tools/pe_imports.py`` and with
    the linker's map; the image from the tree's corpus by its own binary — and compared
    (:func:`compare_code`). ``make`` stands in for the builds in the tests."""
    def build(role: str) -> tuple[Path, Path]:
        spec = Build(f"{role}-L0", role=role, layout="L0")
        binary = build_manytalk(repo, builds, commits[role], spec, limit, log, WINDOWS)
        tree = builds / tree_name(commits[role], spec)
        image = tree / "target" / "study-kernel.mtimage"
        ensure_image(binary, tree, image, limit, log)
        return binary, image

    make = make or build
    facts = {}
    for role in SAME_CODE_ROLES:
        binary, image = make(role)
        facts[role] = code_facts(binary, image, symbols=symbols, hot=hot)
    report = compare_code(facts["base"], facts["lever"])
    report.update({"commits": dict(commits), "facts": {r: {k: v for k, v in f.items() if k != "symbols"}
                                                        for r, f in facts.items()}})
    return report


def print_same_code(report: dict) -> None:
    def short(value) -> str:
        return f"`{value[:16]}…`" if isinstance(value, str) and value else "not read"

    def mark(same: bool) -> str:
        return "the same" if same else "**DIFFERENT**"

    checks, files = report["checks"], report["files"]
    commits = report.get("commits", {})
    print(f"same-code (ADR-027 C.7): the release manytalk and image of base {commits.get('base', '?')[:12]} "
          f"and lever {commits.get('lever', '?')[:12]}\n")
    print("| what | base | lever | verdict |\n|---|---|---|---|")
    print(f"| the file manytalk, SHA-256 (bytes) | {short(files['base'])} ({files['sizes']['base']}) | "
          f"{short(files['lever'])} ({files['sizes']['lever']}) | "
          f"{'the same' if files['same'] else 'differs'} (printed, not checked) |")
    print(f"| code sections, SHA-256 | {short(checks['code']['base'])} | {short(checks['code']['lever'])} | "
          f"{mark(checks['code']['same'])} |")
    symbols = checks["symbols"]
    print(f"| symbols, names and sizes | {symbols['base']} | {symbols['lever']} | {mark(symbols['same'])}"
          + (f": {symbols['differ']} differ" if symbols["differ"] else "") + " |")
    for key, name in (("step", "step::<Plain>"), ("send_at", "send_at::<Plain>")):
        here = [checks["hot"][side].get(key) for side in ("base", "lever")]
        shown = [f"{h['address']}, offset {h['page_offset']}" if h else "not read" for h in here]
        same = bool(here[0] and here[1] and here[0]["address"] == here[1]["address"]
                    and here[0]["page_offset"] == here[1]["page_offset"])
        print(f"| {name} | {shown[0]} | {shown[1]} | {mark(same)} |")
    print(f"| image, SHA-256 | {short(checks['image']['base'])} | {short(checks['image']['lever'])} | "
          f"{mark(checks['image']['same'])} |")
    if symbols["differ"]:
        print("\nsymbols that differ (the first of each kind):")
        for name in symbols["only_base"]:
            print(f"- only in base: {name}")
        for name in symbols["only_lever"]:
            print(f"- only in lever: {name}")
        for entry in symbols["sized"]:
            print(f"- {entry['name']}: {entry['base']} against {entry['lever']}")
    differ = [name for name, check in checks.items() if not check["same"]]
    print("\n" + ("the same code: equal code sections, symbols, hot offsets and images (exit 0)" if report["same"]
                  else f"DIFFERENT: {', '.join(differ)} (exit 1)"))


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
        say(log, f"jit: {jit_setting()} (a configuration's environment may set its own)")
        # ADR-026 B.6 item 4: the commits the set's roles build (--build ROLE=COMMIT); ADR-027 C.4:
        # the levers a role combines (--build ROLE:LEVERS=COMMIT, the set's own).
        args.commits = resolve_commits(repo, getattr(args, "build", None))
        levers = build_levers(getattr(args, "build", None), study)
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
        level = quiet_limit(facts.system, getattr(args, "quiet_limit", None))
        timing: dict = {}
        t0 = time.monotonic()
        builds = prepare(args, study, repo, out, commit, log)
        timing["prepare_s"] = round(time.monotonic() - t0, 1)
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
            if is_default_build(build):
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
        # ADR-026 B.6 item 2: after any build or image write, three quiet readings in a row before
        # the floor's ten; a part the floor refuses retries once, its binaries found again with
        # --no-build (nothing rebuilt, no image rewritten), settled again (P3.9's departure 3).
        settles = []
        if hold_run and any(b.built or b.wrote_image for b in builds):
            t0 = time.monotonic()
            settles.append(settle_readings(read_cpu, level, 3, args.quiet_wait, log))
            timing["settle_s"] = round(time.monotonic() - t0, 1)
        t0 = time.monotonic()
        floor_values, floor = floor_readings(read_cpu, args.floor_readings, args.quiet_wait if hold_run else 0.0,
                                             level, log)
        floors = [{"readings": floor_values, "median": floor}]
        timing["floor_s"] = round(time.monotonic() - t0, 1)
        retried = False
        if hold_run and floor is not None and floor >= level:
            say(log, f"the hold's floor is {floor:.2f} %: not quiet (its limit {level:g} %, D55): the part retries "
                     "once with --no-build (ADR-026 B.6 item 2)")
            retried = True
            t0 = time.monotonic()
            again = argparse.Namespace(**{**vars(args), "no_build": True})
            builds = prepare(again, study, repo, out, commit, log)
            digests = [code_digest(b.manytalk) for b in builds]
            settles.append(settle_readings(read_cpu, level, 3, args.quiet_wait, log))
            floor_values, floor = floor_readings(read_cpu, args.floor_readings, args.quiet_wait, level, log)
            floors.append({"readings": floor_values, "median": floor})
            timing["retry_s"] = round(time.monotonic() - t0, 1)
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
                    runs_given=args.runs is not None, levers=levers)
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
            "floors": floors,
            "settle": settles,
            "retried": retried,
            "timing": timing,
            "quiet_limit": {"percent": level, "busy": hold.busy(level),
                            "source": "--quiet-limit" if getattr(args, "quiet_limit", None) is not None
                            else f"QUIET_LIMITS[{facts.system!r}]"},
            "lock": str(lock) if lock else None,
            "builds": [{"name": b.name, "features": list(b.features), "rustflags": b.rustflags,
                        "cargo_env": dict(b.cargo_env), "tree": str(bin_.tree), "role": b.role,
                        "levers": levers.get(b.role),
                        "layout": b.layout, "info": bin_.info,
                        "built": bin_.built, "wrote_image": bin_.wrote_image,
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
                        "quiet_limit": getattr(args, "quiet_limit", None), "seed": getattr(args, "seed", None),
                        "build": getattr(args, "build", None), "extra": getattr(args, "extra", None),
                        "extra_only": getattr(args, "extra_only", None)},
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
        commands = selected(study.commands, args.only)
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


# --- the holds' model (ADR-026 B.6 item 3, Found 6; slice WS-P4.1) ------------------------------

# A reading's time where the records name none: 2.05 s, 2.27 s on the release machine (P3.2's model).
READING_S = {"macOS": 2.27, "Linux": 2.05, "Windows": 2.05}
# A hold's limit and the projection at which plan splits it: four fifths of the limit (B.6 item 3).
HOLD_MINUTES = 60.0
SPLIT_MINUTES = 48.0
BRACKETS = re.compile(r"(\d+) runs, (\d+) repeated, (\d+) kept marked")
SECTION_END = re.compile(r"^_.*: CPU usage \(user \+ sys\) .* % before, .* % after.*_$")


def read_records(directories) -> list[dict]:
    """Every record of ``directories``' ``runs.jsonl`` files, in order, each with its part's name
    (``_part``: the directory's, or its parent's where it is a hold's ``records``), which keep pairs
    a command's rows within."""
    out = []
    for directory in directories:
        path = Path(directory) / "runs.jsonl"
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except OSError as error:
            raise RuntimeError(f"no records in {directory}: {error}") from error
        folder = Path(directory).resolve()
        part = folder.parent.name if folder.name == "records" else folder.name
        for line in lines:
            try:
                record = json.loads(line)
            except ValueError:
                continue
            if isinstance(record, dict):
                record["_part"] = part
                out.append(record)
    return out


def bench_name(record: dict) -> str:
    """The bench a run record ran (``platform_costs``), ``suite`` for a suite, else its kind."""
    argv = record.get("argv") or []
    kind = record.get("kind_of_command")
    if kind in ("build", "probe"):
        return kind
    if "test" in argv[1:3] and "--coverage" in argv:
        return "suite"
    for word in argv:
        name = re.split(r"[\\/]", word)[-1]  # a Windows record's paths read anywhere
        if re.fullmatch(r"[a-z0-9_]+-[0-9a-f]{16}(\.exe)?", name):
            return name.rsplit("-", 1)[0]
    return kind or "?"


def bracket_counts(stdout: str) -> tuple[int, int]:
    """The bracketed runs of a bench's output and those repeated, over its summaries."""
    runs = repeated = 0
    for found in BRACKETS.finditer(stdout or ""):
        runs += int(found.group(1))
        repeated += int(found.group(2))
    return runs, repeated


def repeat_shares(records: list[dict]) -> dict:
    """What a machine's earlier holds repeated (B.6 item 3, "as that machine's records show them per
    bench"): per bench the share of its bracketed runs repeated, the share of suite runs the driver
    repeated, and the settling readings a run waited for before it, on average."""
    runs: dict[str, list[int]] = {}
    suites = [0, 0]
    extra_readings = []
    for record in records:
        if record.get("kind") != "run":
            continue
        name = bench_name(record)
        if name == "suite":
            suites[0] += 1
            suites[1] += record.get("try", 1) > 1
        else:
            counted = runs.setdefault(name, [0, 0])
            k, r = bracket_counts(record.get("stdout", ""))
            counted[0] += k
            counted[1] += r
        before = (record.get("readings") or {}).get("before") or []
        extra_readings.append(max(0, len(before) - 1))
    return {"benches": {n: (r / k if k else 0.0) for n, (k, r) in runs.items()},
            "suite": suites[1] / suites[0] if suites[0] else 0.0,
            "settle_readings": statistics.mean(extra_readings) if extra_readings else 0.0}


def invocation_cost(record: dict, reading: float, shares: dict) -> float:
    """One invocation's projected seconds in a hold, from its smoke run (``--runs 1``, no repeats):
    its execution, the driver's readings before and after it, the settling its machine's holds
    waited, and the repeats they took — a bracketed run its execution and a reading, its execution
    estimated as half of what the invocation spent beside its readings (one warm-up a timed run)."""
    seconds = float(record.get("seconds") or 0.0)
    times = record.get("reading_s") or {}
    readings = float(times.get("before", reading)) + float(times.get("after", reading))
    cost = seconds + readings + shares.get("settle_readings", 0.0) * reading
    name = bench_name(record)
    if name == "suite":
        return cost + shares.get("suite", 0.0) * (seconds + readings)
    k, _ = bracket_counts(record.get("stdout", ""))
    if k:
        sections = sum(1 for line in (record.get("stdout") or "").splitlines() if SECTION_END.match(line))
        execution = max(0.0, seconds - reading * (1 + 2 * sections + k + 1)) / (2 * k)
        cost += shares.get("benches", {}).get(name, 0.0) * k * (execution + reading)
    return cost


# The guard rows split since the round's smoke runs (76a94975): each command and the share of its
# parent's invocation it takes where the records predate the split (an executor of two, a worker
# count of two).
SPLIT_FROM = {"G.interp-reference": ("G.interp", 0.5), "G.interp-1": ("G.interp", 0.5),
              "G.family_costs-1": ("G.family_costs", 0.5), "G.family_costs-15": ("G.family_costs", 0.5),
              **{f"cache.level0-idle-{pad}": ("cache.level0-idle", 1 / 3) for pad in (0, 1280, 2560)},
              **{f"G.family_costs-{w}-{b}us": (f"G.family_costs-{w}", 1 / 3) for w in (1, 15) for b in (1, 10, 100)},
              # lever-p5's two parts of D59's sched rows (D71): the futures demo, and the loops with
              # the publications.
              "heap.d59-sched-demo": ("heap.d59-sched", 0.5), "heap.d59-sched-loops-publication": ("heap.d59-sched", 0.5)}
# ADR-027 C.1 (P4.3's finding 1, P4.2's finding 1): each machine's measured share of a split
# command — its invocation over its parent's, so that the halves sum above one (each pays the
# bench's own start: the header's settle, the image, its warm-ups). The owner's Windows machine:
# the scaling's halves 85.9 and 64.9 s in P4.3's candidate session (C03) over 143.9 s, P4.1's
# smoke's `G.family_costs`; `interp`'s executors 52.0 and 51.8 s in P4.3's holds over 87.4 s. The
# release machine: the scaling's 76.4 and 61.2 s in P4.2's holds over 125.6 s, P4.1's smoke's
# `G.family_costs`; `interp`'s one-executor invocations in P4.2's holds, 62.2 s on one worker and
# 68.2 s under the reference executor (their medians; 65 to 78 s a hold), over 89.0 s.
#
# The scaling's bodies (since the integrator's ruling, `G.family_costs-W-Bus`): each body's part of
# the slice's smoke runs' invocations (2026-11-06) — its doits' own times from the table, a warm-up
# and three rounds, its nine bracketed runs' readings, its twelve process starts —, with the bench's
# own start, which each body's command pays: 0.31, 0.42 and 0.41 on one worker, 0.34, 0.41 and 0.41
# on fifteen on the release machine; 0.27, 0.42 and 0.41, and 0.30, 0.42 and 0.40 on the owner's
# Windows machine.
SPLIT_SHARES = {
    "Windows": {"G.family_costs-1": 0.597, "G.family_costs-15": 0.451,
                "G.interp-1": 0.595, "G.interp-reference": 0.593,
                # lever-p5's parts of D59's sched rows (the slice's smoke there), from their sections'
                # durations, the bench's start paid by each.
                "heap.d59-sched-demo": 0.870, "heap.d59-sched-loops-publication": 0.289,
                "G.family_costs-1-1us": 0.267, "G.family_costs-1-10us": 0.424, "G.family_costs-1-100us": 0.411,
                "G.family_costs-15-1us": 0.296, "G.family_costs-15-10us": 0.420, "G.family_costs-15-100us": 0.404},
    "macOS": {"G.family_costs-1": 0.608, "G.family_costs-15": 0.487,
              "G.interp-1": 0.699, "G.interp-reference": 0.766,
              "G.family_costs-1-1us": 0.312, "G.family_costs-1-10us": 0.418, "G.family_costs-1-100us": 0.407,
              "G.family_costs-15-1us": 0.336, "G.family_costs-15-10us": 0.412, "G.family_costs-15-100us": 0.406},
}


def split_source(command: str, system: str) -> tuple[str | None, float]:
    """The command ``command`` was split from and its share of that command's invocation on
    ``system``: the machine's measured share (:data:`SPLIT_SHARES`), else :data:`SPLIT_FROM`'s even
    one; ``(None, 1.0)`` for a command never split."""
    parent, share = SPLIT_FROM.get(command, (None, 1.0))
    return parent, SPLIT_SHARES.get(system, {}).get(command, share)


def split_chain(command: str, system: str) -> list[tuple[str, float]]:
    """The commands ``command`` was split from, nearest first, each with its share of ``command``'s
    parent's parent… compounded (a body's command of the scaling, of the worker count's command, of
    the two worker counts' one, since slice WS-P5.1); empty for a command never split."""
    out, share, seen = [], 1.0, {command}
    parent, part = split_source(command, system)
    while parent and parent not in seen:
        share *= part
        out.append((parent, share))
        seen.add(parent)
        parent, part = split_source(parent, system)
    return out


def plan_holds(study: Study, records: list[dict], system: str, *, runs: int | None = None, shares: dict | None = None,
               split: float = SPLIT_MINUTES, fixed: float | None = None) -> dict:
    """ADR-026 B.6 item 3: ``study``'s holds projected from an earlier run's ``records`` — each
    command under each configuration its smoke run's cost (:func:`invocation_cost`) times its
    rounds, each part its floor, builds' check, settle and probe as measured (``fixed`` seconds
    overrides them) — and split by ``--only`` where a hold's projection passes ``split`` minutes.
    Since slice WS-P5.1 (ADR-027 C.1) a command's own records come first, from its own set and then
    from any set of the records; only a command with none takes its machine's measured share of the
    command it was split from (:func:`split_source`), the driver's readings paid whole."""
    shares = shares or {"benches": {}, "suite": 0.0, "settle_readings": 0.0}
    runs_given = runs is not None
    planned = runs or study.rounds or 5
    measured = [r for r in records if r.get("kind") == "run" and r.get("set") == study.name and r.get("status") == 0]
    readings = [float(v) for r in measured for v in (r.get("reading_s") or {}).values()]
    reading = statistics.median(readings) if readings else READING_S.get(system, 2.05)
    holds = [r for r in records if r.get("kind") == "hold" and r.get("set") == study.name]
    if fixed is None:
        probe = statistics.mean([invocation_cost(r, reading, shares) for r in records
                                 if r.get("kind") == "run" and r.get("command") == "hold.clock-short"] or [0.0])
        parts = [h.get("timing") or {} for h in holds]
        prepared = min((t.get("prepare_s", 0.0) for t in parts), default=0.0)
        floor = statistics.mean([t.get("floor_s", reading * 10) for t in parts] or [reading * 10])
        settle = statistics.mean([t.get("settle_s", 0.0) for t in parts] or [0.0])
        fixed = prepared + floor + settle + probe
    # Each invocation's cost and the driver's own part of it — its readings before and after and
    # the settling —, which a command split from it pays whole (ADR-027 C.1).
    def costed(record: dict) -> tuple[float, float]:
        times = record.get("reading_s") or {}
        part = (float(times.get("before", reading)) + float(times.get("after", reading))
                + shares.get("settle_readings", 0.0) * reading)
        return invocation_cost(record, reading, shares), part

    def scaled(pairs, share: float = 1.0) -> list[float]:
        return [cost if share == 1.0 else share * (cost - part) + part for cost, part in pairs]

    by_command: dict[str, dict[str, list[tuple[float, float]]]] = {}
    for record in measured:
        by_command.setdefault(record["command"], {}).setdefault(record["config"], []).append(costed(record))
    # A command another set ran (a set projected from its siblings' records: the owner's Windows
    # machine's lever-candidate, the integrator's ruling): that set's invocations, every
    # configuration's alike.
    elsewhere: dict[str, list[tuple[float, float]]] = {}
    for record in records:
        if record.get("kind") == "run" and record.get("status") == 0 and record.get("set") != study.name:
            elsewhere.setdefault(record["command"], []).append(costed(record))
    commands = []
    missing = []
    borrowed: list[str] = []
    split_from: dict[str, dict] = {}
    for command in study.commands:
        seen = {config: scaled(pairs) for config, pairs in by_command.get(command.id, {}).items()}
        if not seen and elsewhere.get(command.id):
            # ADR-027 C.1: a command's own records come before its parent's share — from its own set
            # (above), then from any set of the records (a sibling set's runs of it).
            seen = {"*": scaled(elsewhere[command.id])}
            borrowed.append(command.id)
        if not seen:
            # A command split since the records were made (`G.interp-reference` from `G.interp`):
            # its machine's measured share of the run it was split from (split_source), the
            # driver's readings and settling paid whole.
            for parent, share in split_chain(command.id, system):
                if by_command.get(parent):
                    seen = {config: scaled(pairs, share) for config, pairs in by_command[parent].items()}
                elif elsewhere.get(parent):
                    seen = {"*": scaled(elsewhere[parent], share)}
                    borrowed.append(command.id)
                if seen:
                    split_from[command.id] = {"parent": parent, "share": round(share, 4)}
                    break
        if not seen:
            missing.append(command.id)
            continue
        rounds = planned if runs_given or command.rounds is None else min(planned, command.rounds)
        everyone = [statistics.mean(v) for v in seen.values()]
        per_round = sum(statistics.mean(seen.get(c.name) or everyone) for c in study.configs_of(command))
        commands.append({"id": command.id, "rounds": rounds, "seconds": round(per_round * rounds, 1)})
    # Commands of one `together` key are one item (C.6's two programs alternate in one hold).
    keys = {c.id: c.together for c in study.commands if c.together}
    merged: list[dict] = []
    for c in commands:
        key = keys.get(c["id"])
        twin = next((m for m in merged if key and m.get("together") == key), None)
        if twin is None:
            merged.append(dict(c, together=key) if key else c)
        else:
            twin["id"] += "," + c["id"]
            twin["rounds"] = max(twin["rounds"], c["rounds"])
            twin["seconds"] = round(twin["seconds"] + c["seconds"], 1)
    commands = [{k: v for k, v in c.items() if k != "together"} for c in merged]
    # First fit, the longest first: each command into the first hold it fits in under the split, a
    # hold's commands then run in the set's order; a command over the split alone a hold of its own.
    order = {c["id"]: k for k, c in enumerate(commands)}
    out_holds: list[list[dict]] = []
    for command in sorted(commands, key=lambda c: -c["seconds"]):
        for part in out_holds:
            if fixed + sum(c["seconds"] for c in part) + command["seconds"] <= split * 60:
                part.append(command)
                break
        else:
            out_holds.append([command])
    out_holds = [sorted(part, key=lambda c: order[c["id"]]) for part in out_holds]
    out_holds.sort(key=lambda part: order[part[0]["id"]])
    holds_out = []
    for part in out_holds:
        seconds = fixed + sum(c["seconds"] for c in part)
        holds_out.append({"only": ",".join(c["id"] for c in part), "minutes": round(seconds / 60, 1),
                          "over": seconds > split * 60, "commands": part})
    return {"set": study.name, "system": system, "rounds": planned, "runs_given": runs_given, "reading_s": reading,
            "fixed_s": round(fixed, 1), "split_minutes": split, "holds": holds_out, "missing": missing,
            "borrowed": borrowed, "split_from": split_from,
            "minutes": round(sum(h["minutes"] for h in holds_out), 1), "shares": shares}


# --- the levers' verdicts (ADR-026 A.1, A.2, B.6 item 4; slice WS-P4.1) ----------------------------

# A table's columns that are a row's own time (ADR-026 A.1 as keep reads a bench's tables): a unit
# of time in the header — also in its colon form, `overshoot µs: minimum` —, and the columns after
# it that share its unit (:func:`time_columns`), nothing derived from other columns (a speed-up, a
# difference — `added`, `less`, `−` —, a share, a rate per collection or allocation).
TIME_UNIT = re.compile(r"(^|[\s,(])(ms|µs|us|ns|s)([\s,):]|$)")
STATISTIC = re.compile(r"(median|mean|minimum|maximum|\d+(st|nd|rd|th) percentile)\b")
DERIVED = re.compile(r"speed-up|×|\bover\b|\badded\b|\bless\b|%|−|per collection|per allocation of")
# A run's own data in a table (its runs' times, its brackets, its readings): no row's name or time.
RUN_DATA = ("runs (", "bracket", "readings")
# A path in a cell (`this build (/…/target/release/manytalk)`): no part of a row's name.
PATH_IN_CELL = re.compile(r"\s*\((?:[A-Za-z]:)?[/\\][^)]*\)")


def clean_cell(cell: str) -> str:
    """A cell as a row's name reads it: code spans' and bold's marks stripped, a path in
    parentheses left out, and a ``|`` inside it read ``¦`` (a row's name joins its parts with
    ``|``)."""
    return PATH_IN_CELL.sub("", cell.replace("**", "").replace("`", "")).replace("|", "¦").strip()


def table_cells(line: str) -> list[str]:
    """A Markdown table row's cells, split at each ``|`` outside a code span (``[ :i | x := i ]``)
    and not escaped (``\\|``)."""
    text = line.strip()
    if text.startswith("|"):
        text = text[1:]
    if text.endswith("|") and not text.endswith("\\|"):
        text = text[:-1]
    cells: list[str] = []
    cell: list[str] = []
    code = False
    k = 0
    while k < len(text):
        ch = text[k]
        if ch == "\\" and text[k + 1:k + 2] == "|":
            cell.append("|")
            k += 2
            continue
        if ch == "`":
            code = not code
        if ch == "|" and not code:
            cells.append("".join(cell).strip())
            cell = []
        else:
            cell.append(ch)
        k += 1
    cells.append("".join(cell).strip())
    return cells


def bench_tables(stdout: str | None) -> list[tuple[str, list[str], list[list[str]]]]:
    """A bench's tables, each its section, its header's cells and its rows' — but a run's own
    listings (the per-run and bracket tables); a ``- doit:`` line between a table's rows is
    skipped (since slice WS-P5.1)."""
    out = []
    section = ""
    lines = (stdout or "").splitlines()
    k = 0
    while k < len(lines):
        line = lines[k].strip()
        if line.startswith("## "):
            section = clean_cell(line[3:].split(":")[0].split(" (")[0])
        if line.startswith("|") and k + 1 < len(lines) and re.match(r"^\|[-:| ]+\|$", lines[k + 1].strip()):
            header = table_cells(line)
            k += 2
            body = []
            # A doit's line inside a table's body (ADR-027 C.6: every doit prints one, and a bench
            # that prints its rows as they come prints them between its rows) does not end it.
            while k < len(lines) and (lines[k].strip().startswith("|") or lines[k].startswith("- doit: ")):
                if lines[k].strip().startswith("|"):
                    body.append(table_cells(lines[k]))
                k += 1
            first = header[0].lower()
            if not (first == "run" or (first == "row" and any("bracket" in h.lower() for h in header))):
                out.append((section, header, body))
            continue
        k += 1
    return out


def measured_time(cell: str) -> bool:
    """Whether a cell reads as a measured time does: a number with decimals or a range (``210.4
    (210.4–210.4)``), not a count (``0``)."""
    return bool(re.search(r"\d\.\d|\(\s*-?\d[^)]*–", cell))


def time_columns(header: list[str], body=()) -> list[int]:
    """The columns of a table whose header names a time and nothing derived from others: a unit of
    time (``ms, median (range)``), also in its colon form (``overshoot µs: minimum``). A column
    without a unit after one shares its unit when it names a statistic (``median …``, ``90th
    percentile``, ``maximum``) or — after a header that opens with its unit (``µs per MiB, first
    touch (first semispace)``) — when its cells (``body``, the table's rows) read as measured times
    do: ``first touch (second semispace)`` and ``written again (warm)``, not ``early returns``."""
    out = []
    # "statistics" after a time column; "parallel" after one whose header opens with its unit.
    shared = ""
    for k, cell in enumerate(header):
        text = clean_cell(cell).lower()
        derived = bool(DERIVED.search(text)) or any(w in text for w in RUN_DATA)
        unit = TIME_UNIT.search(text)
        if unit and not derived:
            out.append(k)
            opens = unit.group(3) == ":" or bool(TIME_UNIT.search(text.split(",")[0]))
            shared = "parallel" if opens else "statistics"
            continue
        if shared and not unit and not derived:
            cells = [row[k] for row in body if len(row) == len(header) and clean_cell(row[k]) not in ("", "-")]
            if STATISTIC.match(text) or (shared == "parallel" and cells and all(measured_time(c) for c in cells)):
                out.append(k)
                continue
        shared = ""
    return out


def number_of(cell: str) -> float | None:
    found = re.search(r"-?\d+(?:\.\d+)?", cell.replace("**", "").replace("−", "-").replace(" ", ""))
    return float(found.group(0)) if found else None


def name_cell(cell: str) -> str:
    """A parameter cell as a row's name reads it (:func:`clean_cell`): a cell that opens with a code
    span by that code alone — what ran (``manytalk run --image … --eval '0'``, ``thread::sleep``,
    interp's loop) —, the words after it describing it; any other by its text."""
    text = cell.strip()
    if text.startswith("`"):
        close = text.find("`", 1)
        if close > 0:
            return clean_cell(text[:close + 1])
    return clean_cell(text)


def last_tries(records: list[dict]) -> list[dict]:
    """One try a run (C.3's rule as the driver keeps it): of a run repeated because it read at the
    quiet limit, the repeat — kept marked when it read so again —, the first try left out."""
    chosen: dict[tuple, dict] = {}
    for record in records:
        key = (record.get("_part"), record.get("set"), record.get("command"), record.get("config"),
               record.get("round") if record.get("round") is not None else id(record))
        if key not in chosen or (record.get("try") or 1) >= (chosen[key].get("try") or 1):
            chosen[key] = record
    kept = {id(r) for r in chosen.values()}
    return [r for r in records if id(r) in kept]


def command_rows(runs: list[dict]) -> dict:
    """The rows of one command's runs (ADR-026 A.1 as keep reads them): ``rows``, each ``{name:
    {(build, layout): [values]}}`` — a suite's, a probe's and a clean build's wall seconds and,
    where read, peak commit in MB; a bench's every table row, a time column each
    (:func:`time_columns`), named by its section, its table's first header and its parameter
    cells, the cells that read the same in every run of the command (a loop, an executor, ``asked,
    ms``: a column whose every cell is the same in every run is a parameter even with a unit), a
    cell that opens with a code span by that code (:func:`name_cell`), a run's data left out; with
    one run a parameter is a cell outside the time columns —; ``present``, per part the
    configurations each row has values under, and ``configs`` the part's; ``unsplit``, rows whose
    cells did not split as their header (none read); ``repeated``, names a table gave twice (each
    numbered); ``constant_times``, time columns read as parameters."""
    rows: dict[str, dict[tuple, list[float]]] = {}
    present: dict[str, dict[str, set]] = {}
    configs: dict[str, set] = {}
    unsplit: list[str] = []
    repeated: list[str] = []
    constant_times: set = set()
    tables: dict[tuple, list[tuple[str, tuple, list[list[str]]]]] = {}

    def add(part, key, name, value):
        rows.setdefault(name, {}).setdefault(key, []).append(value)
        present.setdefault(part, {}).setdefault(name, set()).add(key)

    for run in runs:
        key = level_of(run.get("config", ""))
        part = run.get("_part") or "-"
        configs.setdefault(part, set()).add(key)
        kind = run.get("kind_of_command")
        if bench_name(run) in ("suite", "probe", "build") or kind in ("suite", "probe", "build"):
            add(part, key, "wall, s", float(run.get("seconds") or 0.0))
            if run.get("peak_bytes"):
                add(part, key, "peak commit, MB", run["peak_bytes"] / 1048576)
            continue
        seen: dict[tuple, int] = {}
        for section, header, body in bench_tables(run.get("stdout")):
            ident = (section, tuple(header))
            seen[ident] = seen.get(ident, -1) + 1
            tables.setdefault(ident + (seen[ident],), []).append((part, key, body))
    for (section, header_t, _nth), entries in tables.items():
        header = list(header_t)
        width = len(header)
        times = time_columns(header, [row for _, _, body in entries for row in body])
        data = [j for j, h in enumerate(header) if not any(w in h.lower() for w in RUN_DATA)]
        constant = set(data)
        if len(entries) > 1:
            depth = max(len(body) for _, _, body in entries)
            for j in data:
                for i in range(depth):
                    cells = {clean_cell(body[i][j]) for _, _, body in entries if i < len(body) and len(body[i]) == width}
                    if len(cells) > 1:
                        constant.discard(j)
                        break
        else:
            constant -= set(times)
        values = [j for j in times if j not in constant]
        names = [j for j in data if j in constant]
        constant_times.update(f"{section} | {clean_cell(header[j])}" for j in times if j in constant)
        if not values:
            continue
        for part, key, body in entries:
            given: dict[str, int] = {}
            for i, cells in enumerate(body):
                if len(cells) != width:
                    unsplit.append(f"{section} | {clean_cell(header[0])}: row {i + 1}")
                    continue
                label = " / ".join(c for c in (name_cell(cells[j]) for j in names) if c and c != "-") or f"row {i + 1}"
                given[label] = given.get(label, 0) + 1
                if given[label] > 1:
                    repeated.append(f"{section} | {clean_cell(header[0])}: {label}")
                    label = f"{label} #{given[label]}"
                for j in values:
                    value = number_of(cells[j])
                    if value is not None and value > 0:
                        add(part, key, f"{section} | {clean_cell(header[0])}: {label} | {clean_cell(header[j])}", value)
    return {"rows": rows, "present": present, "configs": configs, "unsplit": sorted(set(unsplit)),
            "repeated": sorted(set(repeated)), "constant_times": sorted(constant_times)}


def row_values(record: dict) -> dict[str, float]:
    """One run's rows (:func:`command_rows` of it alone): each row's value by name."""
    return {name: values[0] for name, by in command_rows([record])["rows"].items() for values in by.values()}


def level_of(config: str) -> tuple[str, str]:
    """A lever configuration's build and layout: ``cgu-all-L1`` → (``cgu-all``, ``L1``)."""
    found = re.fullmatch(r"(.+)-(L[01])", config)
    return (found.group(1), found.group(2)) if found else (config, "")


def gmean(values) -> float:
    values = [v for v in values if v and v > 0]
    return statistics.geometric_mean(values) if values else float("nan")


def ratio_row(t: dict, lever: str, base: str = "base") -> dict | None:
    """A.1's ρ₀, ρ₁ and σ of one row: ``t[(build, layout)]`` its runs' values."""
    keys = [(base, "L0"), (base, "L1"), (lever, "L0"), (lever, "L1")]
    if any(not t.get(k) for k in keys):
        return None
    med = {k: statistics.median(t[k]) for k in keys}
    spread = max(abs(med[(base, "L1")] / med[(base, "L0")] - 1), abs(med[(lever, "L1")] / med[(lever, "L0")] - 1),
                 *[(max(t[k]) - min(t[k])) / med[k] for k in keys])
    return {"rho0": med[(lever, "L0")] / med[(base, "L0")], "rho1": med[(lever, "L1")] / med[(base, "L1")],
            "sigma": spread, "medians": {f"{b}-{l}": round(v, 3) for (b, l), v in med.items()},
            "runs": {f"{b}-{l}": len(t[(b, l)]) for (b, l) in keys}}


def mean_row(rows: dict[str, dict], lever: str, base: str = "base") -> dict | None:
    """The geometric mean of rows (each ``{(build, layout): [values by round]}``) as one row of its
    own — its values per round the rounds' means —, so that its σ is "the spread of the same mean"."""
    combined: dict[tuple, list[float]] = {}
    keys = [(base, "L0"), (base, "L1"), (lever, "L0"), (lever, "L1")]
    for key in keys:
        series = [rows[r].get(key) or [] for r in rows]
        if not series or any(not s for s in series):
            return None
        width = min(len(s) for s in series)
        combined[key] = [gmean(s[i] for s in series) for i in range(width)]
    return ratio_row(combined, lever, base)


LEVER_RULES = {"cgu": "interp's geometric mean at most 0.98 at both layouts (E.4 a); the crate-alone form's share of "
                      "the whole build's gain and the clean build's time recorded (D64)",
               "heap": "the reference suite or interp's geometric mean at most 0.98 of the base's at both layouts "
                       "(ADR-027 A.2, D62 item 4); price: the commit charge and the suites' peak commit within 10 % "
                       "of the base's; the remainder against zeroed-semispaces recorded, not checked",
               "lto": "interp's geometric mean or a suite at most 0.98 at both layouts on one machine (ADR-027 A.2; "
                      "ADR-021 E.4 a's 2 %); price: none checked (D64), the clean build's time and the binary's size "
                      "recorded",
               "segment": "at least 10 % on the small allocations, or 2 % on a suite, at both layouts; price: the "
                          "suites' peak commit within 10 % of the base's",
               "timer": "N2.1's probe at most 2.5 ms a sleep under each executor; price: the suites at 15 and 63 "
                        "workers within 1 + σ",
               "cache": "at least 2 % on the reference suite at both layouts; price: level0_costs --only idle within "
                        "1 + σ, the cache at most 64 KiB a worker (its entries, the integrator's ruling)"}

# Builds read beside a lever as data, with no rule of their own (ADR-027 A.2: zeroed-semispaces and
# D62's switch, alone and under the heap's form).
DATA_BUILDS = ("zeroed", "switch", "heap+switch")


# D63's proxies for keep's (ii): a lever of TARGETS_ALONE read on the set's other rows through the
# lever whose change contains its own (the crate alone in one unit through the whole build in one).
PROXIES = {"cgu-interp": "cgu-all"}

# The commands whose rows are the heap's target rows (A.2), beside `G.interp…`.
HEAP_TARGETS = ("G.suite-reference", "G.tx_costs", "heap.gc_costs", "heap.commit", "heap.d59-sched", "heap.d59-layers")


def lever_family(name: str) -> str | None:
    """The rules a lever's build follows by its name (``cgu-all`` → ``cgu``, an extra ``cache-addr``
    → ``cache``); a build read as data (:data:`DATA_BUILDS`) has none."""
    if name in DATA_BUILDS:
        return None
    for family in LEVER_RULES:
        if name == family or name.startswith(family + "-") or name.startswith(family + "+"):
            return family
    return None


def gains(r: dict, threshold: float = 0.98) -> bool:
    """A.1's rule (i) on one row or mean: at most ``threshold`` at both layouts, the gain below 1 − σ."""
    return r["rho0"] <= threshold and r["rho1"] <= threshold and max(r["rho0"], r["rho1"]) < 1 - r["sigma"]


def family_rules(family: str | None, rows: dict, lever: str, base: str = "base", sizes: dict | None = None) -> dict:
    """A lever family's rules (i) and (iii) for ``lever`` over ``base`` on a set's ``rows`` (each ``{(build,
    layout): [values]}``): what each rule computes — ``interp``'s mean, a suite, the probe, the
    small allocations — and its verdict ``i``, and the prices (iii) checked or recorded. Since
    slice WS-P5.1 (ADR-027 C.4) the same for any pair: a candidate read under each family it names,
    the factorial's pair of both levers over the other lever's."""
    out: dict = {}
    ratios = {row: r for row, r in ((row, ratio_row(t, lever, base)) for row, t in rows.items()) if r is not None}
    interp = {row: t for row, t in rows.items() if row.startswith("G.interp") and "ms, median" in row}
    if family in ("cgu", "heap", "lto") and interp:
        out["interp_mean"] = mean_row(interp, lever, base)
    mean = out.get("interp_mean")
    if family == "cgu" and mean:
        out["i"] = gains(mean)
    if family in ("heap", "lto"):
        suites = {row: r for row, r in ratios.items() if row.startswith("G.suite") and "| wall" in row
                  and (family == "lto" or row.startswith("G.suite-reference"))}
        out["suites"] = suites
        out["i"] = bool(mean and gains(mean)) or any(gains(r) for r in suites.values())
    if family == "cache":
        suite = next((r for row, r in ratios.items() if row.startswith("G.suite-reference | wall")), None)
        if suite:
            out["i"] = max(suite["rho0"], suite["rho1"]) <= 0.98 and max(suite["rho0"], suite["rho1"]) < 1 - suite["sigma"]
    if family == "segment":
        small = [r for row, r in ratios.items() if "small" in row.lower() and "commit" in row.split(" | ")[0]]
        suites = [r for row, r in ratios.items() if "suite" in row and "| wall" in row]
        ok_small = bool(small) and all(max(r["rho0"], r["rho1"]) <= 0.90 and max(r["rho0"], r["rho1"]) < 1 - r["sigma"]
                                        for r in small)
        out["i"] = ok_small or any(gains(r) for r in suites)
    if family == "timer":
        # N2.1's probe, 200 sleeps of 1 ms under each executor: its column `ms per sleep`.
        probe = {row: t for row, t in rows.items()
                 if row.startswith("ts.timer") and "N2.1" in row and row.endswith("| ms per sleep")}
        per_sleep = {f"{row} ({layout})": statistics.median(t[(lever, layout)]) for row, t in probe.items()
                     for layout in ("L0", "L1") if t.get((lever, layout))}
        out["probe_ms_a_sleep"] = per_sleep
        out["i"] = bool(per_sleep) and all(v <= 2.5 for v in per_sleep.values())
    if family == "heap" and any(b == "zeroed" for (b, _) in (k for t in rows.values() for k in t)):
        # The heap's remainder against zeroed-semispaces (A.2, D62 item 4): recorded, not checked —
        # on every time row both ran.
        v4 = {row: ratio_row(t, lever, base="zeroed") for row, t in rows.items() if "| peak commit" not in row}
        out["against_zeroed"] = {row: r for row, r in v4.items() if r is not None}
    # (iii) A.2's price, by family: the commit charge — the probe's and the suites' peak commit —
    # within 10 % (heap, segment); the suites at 15 and 63 workers within 1 + σ (timer);
    # level0_costs' idle rows within 1 + σ (cache); the clean build's time and the binary's size,
    # recorded (cgu, lto: D64).
    prices = {}
    for row, r in ratios.items():
        peak = "| peak commit" in row and not row.split(" | ")[0].endswith(".build")
        if peak and family in ("heap", "segment") and (family == "heap" or "suite" in row):
            prices[row] = {"ratio_l0": r["rho0"], "ratio_l1": r["rho1"],
                           "within_10_percent": max(r["rho0"], r["rho1"]) <= 1.10}
        within = max(r["rho0"], r["rho1"]) <= 1 + r["sigma"]
        if family == "timer" and "| wall" in row and ("suite-15" in row or "suite-63" in row):
            prices[row] = {"ratio_l0": r["rho0"], "ratio_l1": r["rho1"], "sigma": r["sigma"], "within": within}
        if family == "cache" and row.startswith("cache.level0-idle"):
            prices[row] = {"ratio_l0": r["rho0"], "ratio_l1": r["rho1"], "sigma": r["sigma"], "within": within}
    if family in ("cgu", "lto"):
        for row, t in rows.items():
            if row.split(" | ")[0].endswith(".build") and "| wall" in row and t.get((base, "L0")) and t.get((lever, "L0")):
                ratio = statistics.median(t[(lever, "L0")]) / statistics.median(t[(base, "L0")])
                prices[row] = {"ratio": ratio, "recorded": "D64"}
        here, there = (sizes or {}).get((lever, "L0")), (sizes or {}).get((base, "L0"))
        if family == "lto" and here and there:
            prices["the binary's size at L0"] = {"ratio": here / there, "bytes": here, "base_bytes": there,
                                                 "recorded": "D64"}
    out["iii_prices"] = prices
    return out


# The data configurations' references beyond the base (D71: data at L0 alone): the heap under the
# switch over the heap, the switch alone over zeroed-semispaces.
DATA_REFERENCES = {"heap+switch": "heap", "switch": "zeroed"}


def data_at_l0(rows: dict, lever: str) -> dict:
    """A data configuration's reading at L0 (the owner's decision D71 runs them at L0 alone, so A.1's
    ratio of two layouts has none): every row's median over the base's at L0, and over its
    reference's (:data:`DATA_REFERENCES`), and ``interp``'s geometric mean over the base's."""
    out = {}
    for ref in ("base", DATA_REFERENCES.get(lever)):
        if ref is None:
            continue
        ratios = {row: statistics.median(t[(lever, "L0")]) / statistics.median(t[(ref, "L0")])
                  for row, t in rows.items() if t.get((lever, "L0")) and t.get((ref, "L0"))}
        interp = [r for row, r in ratios.items() if "interp" in row.split(" | ")[0] and "ms, median" in row]
        out[ref] = {"rows": ratios, "interp_mean": gmean(interp) if interp else None}
    return out


def keep_verdicts(records: list[dict]) -> dict:
    """ADR-026 A.1 on a lever set's records: per machine and set, every row's ρ₀, ρ₁ and σ for each
    lever build against the base pair, and per lever each rule's verdict on that machine — (i) its
    threshold at both layouts, every gain below 1 − σ, (ii) no ρ above 1 + σ on any row, (iii) its
    price —; the analysis slice states them. One try a run (:func:`last_tries`); each command's
    rows read over all its runs (:func:`command_rows`); beside the verdicts the rows not paired
    across every configuration of their part (``unpaired``), rows whose cells did not split
    (``unsplit``), names a table gave twice (``repeated``) and the time columns read as parameters
    (``constant_times``). Since slice WS-P5.1 (ADR-027 C.4): a candidate whose ``--build
    ROLE:LEVERS`` named its levers gets each named family's (i) and (iii) on its rows beside its
    (ii) (``families``); a lever one of whose candidates combines it with another lever present in
    the set gets its rules read over that lever's pair too (``factorial``: the pair of both over the
    other's, A.1); the heap reads against the base, zeroed-semispaces beside it as data; the
    builds of :data:`DATA_BUILDS` are data; the diagnostics' commands (``diag.``) are not read."""
    machines: dict[tuple, dict] = {}
    holds = {}
    for record in records:
        if record.get("kind") == "hold":
            m = record.get("machine") or {}
            holds[record.get("set")] = (m.get("system"), m.get("model") or m.get("processor"))
    runs: dict[tuple, list[dict]] = {}
    combined: dict[tuple, dict[str, list[str]]] = {}
    sizes: dict[tuple, dict[tuple, int]] = {}
    for record in last_tries([r for r in records if r.get("kind") == "run"]):
        if record.get("status") != 0 or not str(record.get("set", "")).startswith("lever-"):
            continue
        name, layout = level_of(record.get("config", ""))
        if not layout or str(record.get("command", "")).startswith("diag."):
            continue
        machine_key = holds.get(record.get("set"), ("?", "?"))
        runs.setdefault((machine_key, record["set"], record["command"]), []).append(record)
        levers = (record.get("build") or {}).get("levers")
        if levers:
            combined.setdefault((machine_key, record["set"]), {})[name] = list(levers)
        size = (record.get("binary") or {}).get("size")
        if size:
            sizes.setdefault((machine_key, record["set"]), {})[(name, layout)] = size
    reading: dict[tuple, dict] = {}
    for (machine_key, set_name, command), group in runs.items():
        read = command_rows(group)
        rows = machines.setdefault((machine_key, set_name), {})
        notes = reading.setdefault((machine_key, set_name), {"unpaired": [], "unsplit": [], "repeated": [],
                                                             "constant_times": []})
        for name, by in read["rows"].items():
            rows[f"{command} | {name}"] = by
        # Every row a command prints pairs across every configuration of its part, or is named here.
        for part, names in read["present"].items():
            everyone = read["configs"][part]
            for name, have in sorted(names.items()):
                if have != everyone:
                    notes["unpaired"].append({"command": command, "part": part, "row": name,
                                              "missing": sorted(f"{b}-{l}" for b, l in everyone - have)})
        notes["unsplit"] += [f"{command} | {r}" for r in read["unsplit"]]
        notes["repeated"] += [f"{command} | {r}" for r in read["repeated"]]
        notes["constant_times"] += [f"{command} | {r}" for r in read["constant_times"]]
    out = {}
    for (machine_key, set_name), rows in machines.items():
        builds = sorted({b for r in rows.values() for (b, _) in r} - {"base"})
        report = {"machine": {"system": machine_key[0], "model": machine_key[1]}, "set": set_name, "levers": {},
                  **reading.get((machine_key, set_name), {})}
        combines = combined.get((machine_key, set_name), {})
        set_sizes = sizes.get((machine_key, set_name), {})

        def above(lever: str, base: str = "base") -> tuple[dict, list[str]]:
            ratios = {row: ratio_row(t, lever, base) for row, t in rows.items()}
            ratios = {row: r for row, r in ratios.items() if r is not None}
            # (ii) reads the time rows; a peak commit is a price (iii).
            worse = sorted(row for row, r in ratios.items()
                           if "| peak commit" not in row and max(r["rho0"], r["rho1"]) > 1 + r["sigma"])
            return ratios, worse

        for lever in builds:
            family = lever_family(lever)
            ratios, worse = above(lever)
            named = combines.get(lever)
            rule = LEVER_RULES.get(family)
            if named:
                rule = f"a candidate of {' and '.join(named)}: each family's (i) and (iii) on its rows beside (ii)"
            elif lever in DATA_BUILDS:
                rule = "data (ADR-027 A.2): no rule of its own"
            verdict = {"family": family, "rule": rule, "rows": ratios, "ii_rows_above": worse, "ii": not worse,
                       # The commands (ii) read for this lever: under D63 on the owner's Windows
                       # machine its target rows and prices alone, the guard rows the candidate's.
                       "ii_commands": sorted({row.split(" | ")[0] for row in ratios})}
            verdict.update(family_rules(family, rows, lever, sizes=set_sizes))
            if named:
                verdict["families"] = {f: family_rules(lever_family(f), rows, lever, sizes=set_sizes) for f in named}
            if lever in DATA_BUILDS:
                verdict["data_l0"] = data_at_l0(rows, lever)
            # A.1's factorial: a lever a candidate combines with another lever of the set is read over
            # that lever's pair as well — the pair of both over the other's, what ships where it is kept.
            for candidate, levers in combines.items():
                if lever in levers and candidate in builds:
                    for other in (o for o in levers if o != lever and o in builds):
                        pair_ratios, pair_worse = above(candidate, other)
                        verdict.setdefault("factorial", {})[other] = {
                            "pair": candidate, "over": other, "rows": pair_ratios, "ii_rows_above": pair_worse,
                            "ii": not pair_worse, **family_rules(family, rows, candidate, other, set_sizes)}
            report["levers"][lever] = verdict
        # D63 on the release machine: a lever of TARGETS_ALONE ran its target rows alone; its (ii)
        # on the set's other rows is the whole build in one unit's, whose change contains its own.
        for alone_name, whole_name in PROXIES.items():
            alone_v, whole_v = report["levers"].get(alone_name), report["levers"].get(whole_name)
            if not alone_v or not whole_v:
                continue
            others = sorted(set(whole_v["rows"]) - set(alone_v["rows"]))
            if others:
                hit = [row for row in others if row in whole_v["ii_rows_above"]]
                alone_v["ii_proxy"] = {"by": whole_name, "rows": others, "rows_above": hit,
                                       "commands": sorted({row.split(" | ")[0] for row in others})}
                alone_v["ii_own"] = alone_v["ii"]
                alone_v["ii"] = alone_v["ii"] and not hit
        # D70: thin and fat LTO side by side, each by the lto family's rules, and fat over thin.
        forms = {n: v for n, v in report["levers"].items() if v.get("family") == "lto"}
        if len(forms) > 1:
            interp = {row: t for row, t in rows.items() if row.startswith("G.interp") and "ms, median" in row}
            report["lto_forms"] = {
                "forms": {n: {"i": v.get("i"), "interp_mean": v.get("interp_mean")} for n, v in forms.items()},
                "fat_over_thin": mean_row(interp, "lto-fat", "lto") if {"lto", "lto-fat"} <= set(forms) else None}
        if "cgu-all" in report["levers"] and "cgu-interp" in report["levers"]:
            whole, alone = (report["levers"][n].get("interp_mean") for n in ("cgu-all", "cgu-interp"))
            if whole and alone:
                shares = [(1 - alone[k]) / (1 - whole[k]) if whole[k] < 1 else None for k in ("rho0", "rho1")]
                report["crate_alone_share"] = shares
                report["crate_alone_recorded"] = "D64"
        out[f"{machine_key[0]} {set_name}"] = report
    return out


def rules_text(v: dict) -> list[str]:
    """The lines of one reading of a family's rules (:func:`family_rules`): ``interp``'s mean, the
    suites and the probe it computed, (i), and the prices (iii) checked or recorded."""
    lines = []
    if v.get("interp_mean"):
        m = v["interp_mean"]
        lines.append(f"interp's geometric mean: ρ₀ {m['rho0']:.3f}, ρ₁ {m['rho1']:.3f}, σ {m['sigma']:.3f}")
    for row, r in sorted((v.get("suites") or {}).items()):
        lines.append(f"{row}: ρ₀ {r['rho0']:.3f}, ρ₁ {r['rho1']:.3f}, σ {r['sigma']:.3f}")
    if v.get("probe_ms_a_sleep"):
        lines.append("N2.1's probe, ms a sleep: " + ", ".join(f"{k}: {x:.3f}" for k, x in v["probe_ms_a_sleep"].items()))
    prices = []
    for row, price in (v.get("iii_prices") or {}).items():
        if "bytes" in price:
            prices.append(f"{row}: {price['bytes']} bytes, {price['ratio']:.3f} of the base's (recorded, D64)")
        elif "recorded" in price:
            prices.append(f"{row}: {price['ratio']:.2f} of the base's (recorded, D64)")
        elif "within_10_percent" in price:
            prices.append(f"{row}: {price['ratio_l0']:.3f} and {price['ratio_l1']:.3f} of the base's "
                          f"({'within' if price['within_10_percent'] else 'beyond'} 10 %)")
        else:
            prices.append(f"{row}: {price['ratio_l0']:.3f} and {price['ratio_l1']:.3f} of the base's, σ "
                          f"{price['sigma']:.3f} ({'within' if price['within'] else 'beyond'} 1 + σ)")
    lines.append(f"(i) threshold: {v.get('i', 'not computed here')}; (iii) prices: "
                 + ("; ".join(prices) if prices else "none read here"))
    if v.get("against_zeroed") is not None:
        hit = sum(1 for r in v["against_zeroed"].values() if max(r["rho0"], r["rho1"]) > 1 + r["sigma"])
        lines.append(f"against zeroed-semispaces (recorded, not checked; D62 item 4): {len(v['against_zeroed'])} rows, "
                     f"{hit} above 1 + σ")
    return lines


def print_verdicts(verdicts: dict) -> None:
    for key, report in verdicts.items():
        print(f"## {key} ({report['machine']['model']})")
        for lever, v in report["levers"].items():
            print(f"\n### {lever} — {v['rule'] or 'no rule of its own (a session of rows)'}")
            print("\n| row | ρ₀ | ρ₁ | σ | above 1 + σ |\n|---|---:|---:|---:|---|")
            for row, r in sorted(v["rows"].items()):
                flag = "**yes**" if max(r["rho0"], r["rho1"]) > 1 + r["sigma"] else ""
                shown = row.replace("|", "\\|")  # a row's name holds the cells' separator
                print(f"| {shown} | {r['rho0']:.3f} | {r['rho1']:.3f} | {r['sigma']:.3f} | {flag} |")
            print()
            print(f"(ii) no row above 1 + σ: {v['ii']}"
                  + (f" ({len(v['ii_rows_above'])} rows above)" if v["ii_rows_above"] else "")
                  + f"; read on: {', '.join(v.get('ii_commands') or []) or 'no row'}")
            if v.get("family"):
                for line in rules_text(v):
                    print(line)
            for ref, d in (v.get("data_l0") or {}).items():
                suite = next((r for row, r in d["rows"].items() if "suite" in row and "| wall" in row), None)
                charge = next((r for row, r in d["rows"].items() if row.startswith("heap.charge | peak commit")), None)
                print(f"at L0 over {ref}'s (data, D71): {len(d['rows'])} rows; interp's mean "
                      + (f"{d['interp_mean']:.3f}" if d["interp_mean"] else "not read")
                      + (f", the reference suite {suite:.3f}" if suite else "")
                      + (f", the commit charge {charge:.2f}" if charge else ""))
            for family, rules in (v.get("families") or {}).items():
                print(f"\nas {family} (ADR-027 C.4): " + "; ".join(rules_text(rules)))
            for other, f in (v.get("factorial") or {}).items():
                print(f"\nthe factorial (ADR-027 A.1): {f['pair']} over {other}'s pair — (ii) no row above 1 + σ: "
                      f"{f['ii']}" + (f" ({len(f['ii_rows_above'])} rows above)" if f["ii_rows_above"] else "")
                      + "; " + "; ".join(rules_text(f)))
            if v.get("ii_proxy"):
                proxy = v["ii_proxy"]
                hit = f"{len(proxy['rows_above'])} rows above 1 + σ" if proxy["rows_above"] else "none above 1 + σ"
                print(f"(ii) on {', '.join(proxy['commands'])} read through {proxy['by']} (D63): {hit}; "
                      f"its own rows: {v['ii_own']}")
        if report.get("lto_forms"):
            lto = report["lto_forms"]
            shown = "; ".join(f"{n}: (i) {f['i']}, interp's mean "
                              + (f"{f['interp_mean']['rho0']:.3f} / {f['interp_mean']['rho1']:.3f}"
                                 if f.get("interp_mean") else "not read")
                              for n, f in lto["forms"].items())
            over = lto.get("fat_over_thin")
            print(f"\nthe LTO forms (D70): {shown}"
                  + (f"; fat over thin: interp's mean {over['rho0']:.3f} / {over['rho1']:.3f}, σ {over['sigma']:.3f}"
                     if over else ""))
        if "crate_alone_share" in report:
            print(f"\nthe crate-alone form's share of the whole build's gain (L0, L1): {report['crate_alone_share']}; "
                  "recorded (D64)")
        unpaired = report.get("unpaired") or []
        print(f"\nrows not paired across every configuration of their part: {len(unpaired) or 'none'}")
        if unpaired:
            print("\n| command | part | row | missing under |\n|---|---|---|---|")
            for u in unpaired:
                print(f"| {u['command']} | {u['part']} | {u['row'].replace('|', chr(92) + '|')} | "
                      f"{', '.join(u['missing'])} |")
        for field_name, what in (("unsplit", "rows whose cells did not split as their header (not read)"),
                                 ("repeated", "names a table gave twice (numbered)"),
                                 ("constant_times", "time columns the same in every run (read as parameters)")):
            if report.get(field_name):
                print(f"\n{what}: " + "; ".join(report[field_name]))
        print()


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
    run.add_argument("--only", metavar="IDS", help="the commands named by these ids, or whose ids contain one of "
                                                   "them (an item naming an id exactly selects that command alone)")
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
    # The platform levers (ADR-026 B.6, C.1; slice WS-P4.1).
    run.add_argument("--build", action="append", metavar="ROLE=COMMIT",
                     help="the commit a lever set's role builds from (base, cgu-all, heap, …; repeated); "
                          "ROLE:LEVER+LEVER=COMMIT names the levers a candidate combines (ADR-027 C.4)")
    run.add_argument("--seed", type=int, metavar="N",
                     help="this machine's seed of C.1's second layout: L1 is -C metadata=placement-N")
    run.add_argument("--extra", action="append", metavar="NAME=COMMIT",
                     help="a lever set's optional extra candidate, a build pair of its own at L0 and L1 (repeated)")
    run.add_argument("--extra-only", metavar="IDS",
                     help="the commands the --extra pairs run, as --only names them (default: every command)")
    plan = sub.add_parser("plan", help="the holds of SET projected from an earlier run's records, split by --only "
                                       "where a hold passes --split-at minutes (ADR-026 B.6 item 3)")
    plan.add_argument("set")
    plan.add_argument("--from", dest="source", action="append", required=True, metavar="DIR",
                      help="the earlier run's records (a smoke run's, --runs 1), repeated")
    plan.add_argument("--repeats-from", action="append", metavar="DIR",
                      help="this machine's earlier holds' records: the repeats and settling their runs took")
    plan.add_argument("--runs", type=int, metavar="N", help="the rounds (default: the set's own, its rows' caps)")
    plan.add_argument("--split-at", type=float, default=SPLIT_MINUTES, metavar="MIN")
    plan.add_argument("--fixed", type=float, metavar="S", help="a part's fixed seconds (default: as measured)")
    plan.add_argument("--extra", action="append", metavar="NAME=COMMIT", help="as run's")
    plan.add_argument("--extra-only", metavar="IDS", help="as run's")
    plan.add_argument("--json", action="store_true")
    keep = sub.add_parser("keep", help="A.1's ρ₀, ρ₁ and σ of every row of a lever set's records and each lever's "
                                       "verdict per rule (ADR-026 B.6 item 4)")
    keep.add_argument("--records", action="append", required=True, metavar="DIR", help="a hold's records, repeated")
    keep.add_argument("--json", action="store_true")
    seed = sub.add_parser("seed", help="C.1's seed on this machine: the first N whose -C metadata=placement-N moves "
                                       "step::<Plain> within its page against the base's L0")
    seed.add_argument("--build", action="append", required=True, metavar="base=COMMIT", help="the round's base")
    seed.add_argument("--builds", required=True, metavar="DIR", help="the build trees (shared with the lever sets)")
    seed.add_argument("--max", type=int, default=8, metavar="N", help="the largest N tried (8)")
    seed.add_argument("--build-limit", type=float, default=3600.0, metavar="S")
    seed.add_argument("--map", action="store_true", help="on Windows the linker's map (implied there)")
    seed.add_argument("--json", action="store_true")
    same = sub.add_parser("same-code", help="ADR-027 C.7: the release manytalk and image of two commits' trees "
                                            "compared — code sections, symbols, hot offsets, images; exit 1 on a "
                                            "difference")
    same.add_argument("--build", action="append", required=True, metavar="ROLE=COMMIT",
                      help="base=COMMIT and lever=COMMIT (a branch, a tag or a hash)")
    same.add_argument("--builds", required=True, metavar="DIR", help="the build trees (shared with the lever sets)")
    same.add_argument("--build-limit", type=float, default=3600.0, metavar="S")
    same.add_argument("--json", action="store_true")
    sets.add_argument("--stage1", metavar="DIR", help="stage 1's records, for stack2's four pads")
    sets.add_argument("--code-from", metavar="DIR", help="the code set's records, for code2's builds")
    args = parser.parse_args(argv)
    facts = machine.facts()
    if args.what == "keep":
        try:
            verdicts = keep_verdicts(read_records(args.records))
        except RuntimeError as error:
            print(f"keep: {error}", file=sys.stderr)
            return 1
        if args.json:
            print(json.dumps(verdicts, indent=2, default=str))
        else:
            print_verdicts(verdicts)
        return 0
    if args.what == "plan":
        try:
            records = read_records(args.source)
            hold = next((r for r in records if r.get("kind") == "hold"), None)
            plan_facts = machine.Facts(**hold["machine"]) if hold and hold.get("machine") else facts
            study = studies(plan_facts).get(args.set)
            if study is None:
                parser.error(f"no set {args.set!r}")
            study = with_extras(study, args.extra, args.extra_only)
            shares = repeat_shares(read_records(args.repeats_from)) if args.repeats_from else None
            projected = plan_holds(study, records, plan_facts.system, runs=args.runs, shares=shares,
                                   split=args.split_at, fixed=args.fixed)
        except (RuntimeError, TypeError) as error:
            print(f"plan: {error}", file=sys.stderr)
            return 1
        if args.json:
            print(json.dumps(projected, indent=2))
        else:
            print(f"{projected['set']} on {projected['system']}: {len(projected['holds'])} hold(s), "
                  f"{projected['minutes']} minutes, {projected['rounds']} rounds, a part's fixed "
                  f"{projected['fixed_s']} s, a reading {projected['reading_s']:.2f} s")
            for k, h in enumerate(projected["holds"], 1):
                print(f"  {k}: run {projected['set']} --only {h['only']}: {h['minutes']} min"
                      + (" (over the split: one command)" if h["over"] else ""))
            if projected["borrowed"]:
                print(f"  from other sets' records: {', '.join(projected['borrowed'])}")
            if projected["split_from"]:
                print("  a share of the command they were split from (no records of their own): "
                      + ", ".join(f"{c} ({s['share']:.3f} of {s['parent']})" for c, s in projected["split_from"].items()))
            if projected["missing"]:
                print(f"  not in the records: {', '.join(projected['missing'])}")
        return 0
    if args.what == "seed":
        try:
            commits = resolve_commits(ROOT, args.build)
            if "base" not in commits:
                parser.error("seed takes --build base=COMMIT")
            import contextlib

            with contextlib.redirect_stdout(sys.stderr):  # the log beside the answer
                found = find_seed(ROOT, Path(args.builds), commits["base"], args.max, args.build_limit, None,
                                  args.map or WINDOWS)
        except (RuntimeError, subprocess.SubprocessError, OSError) as error:
            print(f"seed: {error}", file=sys.stderr)
            return 1
        print(json.dumps(found, indent=2) if args.json else
              f"seed {found['seed']} (the base's step::<Plain> at page offset {found['l0']['step']['page_offset']}; "
              + ", ".join(f"N={t['seed']}: {t['hot'].get('step', {}).get('page_offset')}" for t in found["tried"]) + ")")
        return 0 if found["seed"] is not None else 1
    if args.what == "same-code":
        try:
            commits = resolve_commits(ROOT, args.build)
        except RuntimeError as error:
            print(f"same-code: {error}", file=sys.stderr)
            return 2
        if sorted(commits) != sorted(SAME_CODE_ROLES):
            parser.error("same-code takes --build base=COMMIT and --build lever=COMMIT")
        try:
            import contextlib

            with contextlib.redirect_stdout(sys.stderr):  # the log beside the answer
                report = same_code(ROOT, Path(args.builds), commits, args.build_limit, None)
        except (RuntimeError, subprocess.SubprocessError, OSError) as error:
            print(f"same-code: {error}", file=sys.stderr)
            return 1
        if args.json:
            print(json.dumps(report, indent=2))
        else:
            print_same_code(report)
        return 0 if report["same"] else 1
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
    try:
        study = with_extras(study, args.extra, args.extra_only)
    except RuntimeError as error:
        parser.error(str(error))
    args.build = (args.build or []) + list(args.extra or [])
    try:
        build_levers(args.build, study)
    except RuntimeError as error:
        parser.error(str(error))
    # ADR-027 C.8: an optional role's builds and rows only where --build names it.
    study = without_unnamed(study, args.build)
    if (args.runs is not None and args.runs < 1) or args.tries < 1:
        parser.error("--runs and --tries take 1 or more")
    if args.set == "stack2" and "stage2" not in choices:
        parser.error("stack2 takes stage 1's records: --stage1 DIR (H.5)")
    if args.set == "code2" and "code2" not in choices:
        parser.error("code2 takes the code set's first session: --code-from DIR (H.6)")
    if args.dry_run:
        for c in selected(study.commands, args.only):
            for config in study.configs_of(c):
                print(f"{c.id} [{config.name}]: {c.name} {' '.join(c.args)}".rstrip())
        return 0
    return run_study(args, study, facts)


if __name__ == "__main__":
    sys.exit(main())
