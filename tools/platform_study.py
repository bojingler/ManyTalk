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
                            [--dry-run] [--no-build]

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
    runs under (none: every one of the variant's)."""
    id: str
    kind: str
    name: str
    args: tuple[str, ...]
    workers: str
    one_run: bool = False
    configs: tuple[str, ...] = ()


@dataclass(frozen=True)
class Config:
    """One configuration of a variant: its name, the build it runs (an index into the variant's
    builds; 0 for the default's), a placement's name, and the environment it adds."""
    name: str
    build: int = 0
    placement: str | None = None
    env: tuple[tuple[str, str], ...] = ()


@dataclass(frozen=True)
class Build:
    """A build of a variant: its name, the cargo features of ``manytalk`` and ``mt-conformance``
    it enables, and ``RUSTFLAGS`` (``None``: unset)."""
    name: str
    features: tuple[str, ...] = ()
    rustflags: str | None = None


@dataclass(frozen=True)
class Study:
    """A named set: its commands, and for a variant its configurations and builds."""
    name: str
    what: str
    commands: tuple[Command, ...]
    configs: tuple[Config, ...] = (Config("default"),)
    builds: tuple[Build, ...] = (Build("default"),)
    systems: tuple[str, ...] = ("macOS", "Linux", "Windows")

    @property
    def variant(self) -> bool:
        return len(self.configs) > 1

    def configs_of(self, command: Command) -> list[Config]:
        """The configurations ``command`` runs under: those it names, in the variant's order, or
        every one."""
        return [c for c in self.configs if not command.configs or c.name in command.configs]


def bench(id_: str, name: str, *args: str, workers: str = "", configs: tuple[str, ...] = ()) -> Command:
    return Command(id_, "bench", name, tuple(args), workers, configs=configs)


def suite(id_: str, workers: int | None) -> Command:
    args = ("--workers", str(workers)) if workers else ()
    return Command(id_, "suite", "manytalk test", args, "reference" if workers is None else str(workers),
                   one_run=True)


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


def studies(facts: machine.Facts) -> dict[str, Study]:
    """Every set as this machine runs it (set B's and C's worker counts follow its size)."""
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
    return sets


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


def cargo_env(build: Build) -> dict:
    env = dict(os.environ)
    env.pop("RUSTFLAGS", None)
    if build.rustflags is not None:
        env["RUSTFLAGS"] = build.rustflags
    return env


def build_tree(tree: Path, build: Build, image: Path, log, limit: float) -> Binaries:
    """Builds ``manytalk`` (release) and the benches (the bench profile) in ``tree`` with the build's
    features and flags, and an image from the tree's corpus; raises ``RuntimeError`` on a failure."""
    env = cargo_env(build)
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


def argv_of(command: Command, binaries: Binaries, hold: Hold, results: Path | None, variant: bool) -> list[str]:
    if command.kind == "suite":
        argv = [str(binaries.manytalk), "test", "--image", str(binaries.image), "--coverage", "-o", str(results),
                *command.args]
        return argv
    executable = binaries.benches.get(command.name)
    if executable is None:
        raise RuntimeError(f"no bench executable {command.name} in {binaries.tree}")
    runs = 1 if variant else hold.runs
    argv = [str(executable), "--bench", "--runs", str(runs), *command.args, "--mark-at", f"{hold.level:.2f}"]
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
        results = None
        if command.kind == "suite":
            results = hold.out / f"{command.id}.{config.name}.r{round_}.t{tries}.json"
        argv = placement_prefix(config.placement, topo) + argv_of(command, binaries, hold, results, study.variant)
        env = dict(os.environ)
        env["MT_PAD"] = "x" * hold.pad
        for key, value in config.env:
            env[key] = value
        before = quiet_reading(hold)
        stem = f"{command.id}.{config.name}.r{round_}.t{tries}"
        stdout_path, stderr_path = hold.out / f"{stem}.out", hold.out / f"{stem}.err"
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
                raise
            finally:
                tree.close()
        seconds = time.monotonic() - t0
        after = hold.reading()
        level = hold.level
        marked = any(r is not None and r >= level for r in (before[-1], after))
        stdout = redact(stdout_path.read_text(encoding="utf-8", errors="replace"))
        stderr = redact(stderr_path.read_text(encoding="utf-8", errors="replace"))
        stdout_path.write_text(stdout, encoding="utf-8", newline="\n")
        stderr_path.write_text(stderr, encoding="utf-8", newline="\n")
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
            "stdout": stdout,
            "stderr_tail": stderr[-4000:],
        }
        records.write(json.dumps(record) + "\n")
        records.flush()
        say(hold.log, f"done {stem}: status {status}, {seconds:.1f} s, readings {before} / {after}"
                      f"{' MARKED' if marked else ''}")
        if not (command.one_run and marked and tries < hold.tries and status == 0):
            return status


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
    for k, build in enumerate(study.builds):
        if len(study.builds) == 1:
            tree, image = repo, out / "kernel.mtimage"
        else:
            if not args.builds:
                raise RuntimeError(f"{study.name} needs --builds DIR for its builds (D.2)")
            if commit is None:
                raise RuntimeError("no commit to archive")
            tree = Path(args.builds) / f"b{k}"
            archive_tree(repo, commit, tree)
            image = tree / "target" / "study-kernel.mtimage"
        if args.no_build:
            found = subprocess.run(["cargo", "bench", "--no-run", "-p", "mt-conformance", "--message-format=json"],
                                   cwd=tree, env=cargo_env(build), capture_output=True, timeout=args.build_limit)
            binaries = Binaries(tree, tree / "target" / "release" / f"manytalk{EXE}", image,
                                bench_executables(found.stdout.decode("utf-8", errors="replace")))
            if not image.exists():
                image.parent.mkdir(parents=True, exist_ok=True)
                subprocess.run([str(binaries.manytalk), "build", str(tree / "corpus"), "-o", str(image)], cwd=tree,
                               capture_output=True, timeout=args.build_limit, check=True)
        else:
            binaries = build_tree(tree, build, image, log, args.build_limit)
        say(log, f"build {build.name}: manytalk {describe_file(binaries.manytalk)}; image "
                 f"{describe_file(binaries.image)}")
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
        level = quiet_limit(facts.system, getattr(args, "quiet_limit", None))
        floor_values, floor = floor_readings(read_cpu, args.floor_readings, args.quiet_wait if hold_run else 0.0,
                                             level, log)
        if hold_run and floor is not None and floor >= level:
            say(log, f"the hold's floor is {floor:.2f} %: not a quiet machine (its limit is {level:g} %, D55)")
            outcome = "not quiet"
            return 1
        # A run without a hold (--no-hold: a smoke run, data, never a measurement) neither settles
        # nor repeats: it records what it read.
        hold = Hold(facts, level, floor, read_cpu, args.settle if hold_run else 0.0,
                    args.tries if hold_run else 1, args.limit, args.pad, args.runs, args.quick, out, log, commit,
                    version, measurement=hold_run)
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
                        "tree": str(bin_.tree), "manytalk": describe_file(bin_.manytalk),
                        "image": describe_file(bin_.image),
                        "benches": {n: describe_file(p) for n, p in sorted(bin_.benches.items())}}
                       for b, bin_ in zip(study.builds, builds)],
            "options": {"runs": args.runs, "pad": args.pad, "limit": args.limit, "settle": args.settle,
                        "tries": args.tries, "quick": args.quick, "only": args.only,
                        "quiet_limit": getattr(args, "quiet_limit", None)},
        }) + "\n")
        records.flush()
        say(log, f"hold: floor {floor if floor is None else round(floor, 2)} %, quiet limit {level:.2f} % "
                 f"({facts.logical} logical processors)")
        commands = [c for c in study.commands if not args.only or any(o in c.id for o in args.only.split(","))]
        rounds = args.runs if (study.variant or any(c.kind == "suite" for c in commands)) else 1
        for round_ in range(rounds):
            for command in commands:
                if command.kind == "bench" and not study.variant and round_ > 0:
                    continue
                for config in config_order(study.configs_of(command), round_):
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
    run.add_argument("--runs", type=int, default=5, metavar="N", help="a bench's runs, or the rounds (default 5)")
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
    args = parser.parse_args(argv)
    facts = machine.facts()
    all_sets = studies(facts)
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
    if args.runs < 1 or args.tries < 1:
        parser.error("--runs and --tries take 1 or more")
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
