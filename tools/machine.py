#!/usr/bin/env python3
"""The machine's facts for the gates, the baseline check and the benches (ADR-024 C.2, item 5, and
F.3; the owner's decision D52; slice WS-N1.2). Standard library only; macOS, Windows and Linux.

- **The processor's name**: ``sysctl machdep.cpu.brand_string`` on macOS; on Windows the registry's
  ``ProcessorNameString`` (``winreg``), since ``PROCESSOR_IDENTIFIER`` names only a family, a model
  and a stepping; ``/proc/cpuinfo``'s ``model name`` on Linux.
- **The counts, each named for what it counts** (D52: more than 64 logical processors make more
  than one processor group on Windows): the cores; the logical processors — hardware threads — of
  the whole machine; the processor groups (Windows; one elsewhere); and the **parallelism**, what
  Rust's ``std::thread::available_parallelism`` answers, which sets ``cargo test``'s default test
  threads and, less one, the runtime's default workers: on Windows the logical processors of one
  processor group (``GetSystemInfo`` counts the calling process's group; the largest group is
  taken, a process landing in any), on macOS the logical processors online, on Linux those of the
  process's affinity. On the owner's machine: 64 cores, 128 logical processors in two groups of
  64, a parallelism of 64.
- **The physical memory** (``hw.memsize``; ``GlobalMemoryStatusEx``; ``sysconf``).
- **The total CPU usage**, user + sys, in per cent, as the owner's quiet rule reads it — the
  second sample of ``top -l 2 -n 0 -s 2`` on macOS, ``top`` itself —: two readings two seconds
  apart; on Windows ``GetSystemTimes`` (free of the display language, where ``typeperf``'s counter
  names are translated), **read once per processor group** with the reading thread moved into each
  group in turn (``SetThreadGroupAffinity``) and summed, since ``GetSystemTimes`` counts only the
  calling thread's group — on the owner's machine 64 of the 128 logical processors: with eight
  processes busy on group 1 the calling group read 1.81 % while the groups summed read 7.36 % (PDH's
  ``Processor Information`` 7.65 %); on Linux ``/proc/stat``.
- **The topology** (ADR-025 B.2, C.1; slice WS-P3.1): the cores with their logical processors, the
  L3 slices and the processor groups, read from ``/sys`` on Linux (``topology/core_cpus_list``,
  the ``cache/index*`` of level 3) and from ``GetLogicalProcessorInformationEx`` on Windows — never
  assumed from the other system's numbering: on the owner's Linux machine cpu N and N + 64 are one
  core's two threads, on Windows a core's two threads are numbered next to each other —, and the
  platform study's **named placements**: the ``wake`` section's pairs (``pair-smt``, one core's two
  threads; ``pair-slice``, two cores of one L3 slice; ``pair-cross``, two slices) and V1's and V2's
  lists for 15 and 63 workers, one processor more than the workers (``w15-cores``, one thread per
  core with the slices filled in turn; ``w15-smt``, both threads of 8 cores; ``w15-spread``, one
  thread per core over every slice; ``w63-cores``; ``w63-smt``, both threads of 32 cores, as
  Windows packs its group 0), and for the owner's addition D56 the equal worker counts on cores
  against hyper-threads, ``k8-cores`` and ``k8-smt`` to ``k64-cores`` and ``k64-smt``: k workers
  on k cores, one thread each, against k workers on k / 2 cores, both threads, each spread evenly
  over the L3 slices, within group 0 where there are several groups — each as ``taskset -c``'s
  list and, on Windows, as the group and the mask ``cmd /c start /affinity`` takes when it lies in
  one group. macOS pins no thread of a user process: no placement there.
- **The caches** (ADR-025's amendment "placement", H.7; slice WS-P3.7): each level's size, ways,
  line and the logical processors that share it, as ``describe`` reads them — ``/sys``'s
  ``cache/index*`` of cpu0 on Linux, ``GetLogicalProcessorInformationEx``'s cache records on Windows,
  ``sysctl``'s ``hw.perflevel*`` keys on macOS (each core type's) —; and in ``topology`` each
  logical processor's **rank** where the system names one (Linux's ``amd_pstate_prefcore_ranking``,
  Windows' CPU sets' ``SchedulingClass``), with the clock probe's placements ``clock-best`` — the
  best-ranked processor, within group 0 on Windows — and ``clock-slice0``, ``clock-slice1``, … — one
  processor of each L3 slice (H.2).
- **The test threads** the stage gates give the Rust rows and the exit tests (``--test-threads``,
  G.3 and D.2; D52): those take about 4 GB per test thread — 64.4 GB on the release machine's 16 —,
  and ``cargo test`` starts one per unit of parallelism, so the gates pass ``--test-threads N`` when
  the parallelism would ask more than three quarters of the memory: ``N = ⌊0.75 × memory / 4 GiB⌋``.
  The owner's machine: a parallelism of 64 asks about 256 GiB of its 255 GiB, so 47. The release
  machine (128 GiB, 16 threads): 24 fit, cargo's default stays. ``RUST_TEST_THREADS`` is cargo's
  default where set.
- **The sessions side by side** in which the stage gates run the tests of their parallel soaks (``manytalk
  test --jobs N``): one for every 16 logical processors, 16 at most. Every test still runs over every
  seed; one session runs them one after the other, which leaves most of a large machine idle. The release
  machine keeps one session, the owner's gets 8 for each of the three soaks that run at a time.

Usage:
    tools/machine.py [describe] [--json]     the machine in one line (or its facts as JSON)
    tools/machine.py name                      the processor's name
    tools/machine.py cpu [--interval S]        the total CPU usage in per cent (user + sys)
    tools/machine.py topology [--json] [--placement NAME [--mask]]
                                               the cores, L3 slices, groups and named placements, or
                                               one placement's list (GROUP:MASK with --mask)
    tools/machine.py test-threads [--per-thread-gib G] [--memory-share F] [--explain]
                                               the gates' test threads, or nothing where cargo's
                                               default fits (--explain: why, on standard error)
    tools/machine.py soak-jobs                 the sessions side by side of a stage gate's soak

Exit codes: 0; 1 when a fact cannot be read (``cpu`` where no reading is possible, ``topology
--placement`` a placement the machine has not, or with ``--mask`` one that spans the groups); 2 a
bad argument.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import subprocess
import sys
import time
from dataclasses import asdict, dataclass, replace

WINDOWS = os.name == "nt"
DARWIN = sys.platform == "darwin"
GIB = 2 ** 30
SAMPLE_SECONDS = 2.0  # top -l 2 -s 2: the second sample covers two seconds
# The gates' test threads (D.2; D52): about 4 GB a test thread for the Rust rows and the exit tests
# (docs/maintain/conformance.md: 64.4 GB on the release machine's 16 test threads), three quarters of the
# memory for them — the rest the system's and the desktop's, the owner's machine being a workstation.
PER_TEST_THREAD_GIB = 4.0
MEMORY_SHARE = 0.75
# A soak's sessions side by side: the stage gates run three soaks at a time, each session with workers of its own.
PROCESSORS_PER_SOAK_JOB = 16
MOST_SOAK_JOBS = 16


@dataclass(frozen=True)
class Cache:
    """One level of a core's caches (ADR-025's amendment, H.7): its level and kind (``data``,
    ``instruction`` or ``unified``), its size in bytes, its ways and line in bytes where named, the
    logical processors that share it, and on a machine of two core types the type it belongs to."""
    level: int
    kind: str
    size: int
    ways: int | None = None
    line: int | None = None
    shared: int | None = None
    cores: str | None = None

    def describe(self) -> str:
        name = f"L{self.level}" + {"instruction": "i", "data": "d"}.get(self.kind, "")
        size = (f"{self.size // 2 ** 20} MiB" if self.size >= 2 ** 20 and self.size % 2 ** 20 == 0
                else f"{self.size // 1024} KiB")
        parts = [f"{name} {size}"]
        if self.ways:
            parts.append(f"{self.ways}-way")
        if self.shared and self.shared > 1:
            parts.append(f"shared by {self.shared}")
        return " ".join(parts)


@dataclass(frozen=True)
class Facts:
    """A machine's facts (the module documentation names each count's meaning)."""
    system: str
    processor: str
    cores: int | None
    logical: int
    groups: int
    parallelism: int
    memory: int
    model: str | None = None
    performance: int | None = None
    efficiency: int | None = None
    caches: tuple[Cache, ...] = ()

    def describe(self) -> str:
        """One line: ``AMD … (Windows): 64 cores, 128 logical processors in 2 processor groups of up to 64
        (available_parallelism 64); 255 GiB of memory``."""
        what = self.processor + (f" ({self.system}, {self.model})" if self.model else f" ({self.system})")
        if self.cores is None:
            cores = "cores unknown"
        elif self.performance is not None and self.efficiency is not None:
            cores = f"{self.cores} cores ({self.performance} performance, {self.efficiency} efficiency)"
        else:
            cores = f"{self.cores} cores"
        if self.groups > 1:
            logical = (f"{self.logical} logical processors in {self.groups} processor groups of up to "
                       f"{self.parallelism}")
        else:
            logical = f"{self.logical} logical processors"
        line = (f"{what}: {cores}, {logical} (available_parallelism {self.parallelism}); "
                f"{self.memory / GIB:.0f} GiB of memory")
        if self.caches:
            line += "; caches " + describe_caches(self.caches)
        return line


def describe_caches(caches) -> str:
    """The caches in one phrase, each core type's apart: ``L1i 32 KiB 8-way, L1d 48 KiB 12-way, …,
    64-byte lines``."""
    out = []
    for cores in dict.fromkeys(c.cores for c in caches):
        these = [c for c in caches if c.cores == cores]
        lines = sorted({c.line for c in these if c.line})
        text = ", ".join(c.describe() for c in these)
        if lines:
            text += f", {'/'.join(str(n) for n in lines)}-byte lines"
        out.append(f"{cores} cores: {text}" if cores else text)
    return "; ".join(out)


# --- macOS ---------------------------------------------------------------------------------------

def sysctl(key: str) -> str | None:
    try:
        out = subprocess.run(["sysctl", "-n", key], capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None
    value = out.stdout.strip()
    return value if out.returncode == 0 and value else None


def _int(text: str | None) -> int | None:
    try:
        return int(text) if text is not None else None
    except ValueError:
        return None


def darwin_caches(read=sysctl) -> tuple[Cache, ...]:
    """The caches of each core type from ``sysctl``'s ``hw.perflevelN`` keys: L1i and L1d a core's,
    L2 shared by ``cpusperl2`` cores; the line ``hw.cachelinesize``."""
    line = _int(read("hw.cachelinesize"))
    out = []
    for level, cores in ((0, "performance"), (1, "efficiency")):
        key = f"hw.perflevel{level}"
        for name, cache_level, kind, shared in (("l1icachesize", 1, "instruction", "1"),
                                                ("l1dcachesize", 1, "data", "1"),
                                                ("l2cachesize", 2, "unified", read(f"{key}.cpusperl2")),
                                                ("l3cachesize", 3, "unified", read(f"{key}.cpusperl3"))):
            size = _int(read(f"{key}.{name}"))
            if size:
                out.append(Cache(cache_level, kind, size, None, line, _int(shared), cores))
    return tuple(out)


def darwin_facts() -> Facts:
    logical = os.cpu_count() or 1
    return Facts(
        system="macOS",
        processor=sysctl("machdep.cpu.brand_string") or "unknown processor",
        cores=_int(sysctl("hw.physicalcpu")),
        logical=_int(sysctl("hw.logicalcpu")) or logical,
        groups=1,
        parallelism=logical,
        memory=_int(sysctl("hw.memsize")) or 0,
        model=sysctl("hw.model"),
        performance=_int(sysctl("hw.perflevel0.physicalcpu")),
        efficiency=_int(sysctl("hw.perflevel1.physicalcpu")),
        caches=darwin_caches(),
    )


def top_usage(text: str) -> float | None:
    """User + sys of the last ``CPU usage`` line of ``top -l 2``'s output, at most 100 (on a machine
    busy on every core top's two rounded shares can sum to 100.4: slice WS-K22's check.sh, its tool
    tests beside the test binaries); 100 − idle where user, sys and idle disagree by more than a
    point (a formatting quirk); ``None`` without the line."""
    lines = [line for line in text.splitlines() if "CPU usage" in line]
    if not lines:
        return None
    share = {}
    for what in ("user", "sys", "idle"):
        found = re.search(r"([\d.]+)%\s+" + what, lines[-1])
        share[what] = float(found.group(1)) if found else None
    user, sys_, idle = share["user"], share["sys"], share["idle"]
    if user is not None and sys_ is not None and (idle is None or abs(user + sys_ + idle - 100.0) <= 1.0):
        return min(100.0, user + sys_)
    return 100.0 - idle if idle is not None else None


def darwin_cpu(interval: float) -> float | None:
    seconds = str(max(1, round(interval)))
    try:
        out = subprocess.run(["top", "-l", "2", "-n", "0", "-s", seconds], capture_output=True, text=True,
                             timeout=30 + interval).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    return top_usage(out)


# --- Linux ---------------------------------------------------------------------------------------

def proc_stat_times(text: str) -> tuple[int, int] | None:
    """``(busy, total)`` jiffies of ``/proc/stat``'s ``cpu`` line: idle and iowait idle, every other
    column busy."""
    for line in text.splitlines():
        if line.startswith("cpu "):
            values = [int(v) for v in line.split()[1:]]
            idle = values[3] + (values[4] if len(values) > 4 else 0)
            total = sum(values[:8])
            return total - idle, total
    return None


def linux_cpu(interval: float) -> float | None:
    try:
        with open("/proc/stat", encoding="ascii") as f:
            first = proc_stat_times(f.read())
        time.sleep(interval)
        with open("/proc/stat", encoding="ascii") as f:
            second = proc_stat_times(f.read())
    except OSError:
        return None
    if first is None or second is None or second[1] == first[1]:
        return None
    return 100.0 * (second[0] - first[0]) / (second[1] - first[1])


def linux_facts() -> Facts:
    name, pairs = "unknown processor", set()
    try:
        with open("/proc/cpuinfo", encoding="utf-8", errors="replace") as f:
            physical = core = None
            for line in f:
                key, _, value = line.partition(":")
                key, value = key.strip(), value.strip()
                if key == "model name" and name == "unknown processor":
                    name = value
                elif key == "physical id":
                    physical = value
                elif key == "core id":
                    core = value
                elif not key and core is not None:
                    pairs.add((physical, core))
                    physical = core = None
            if core is not None:
                pairs.add((physical, core))
    except OSError:
        pass
    logical = os.cpu_count() or 1
    try:
        parallelism = len(os.sched_getaffinity(0))
    except (AttributeError, OSError):
        parallelism = logical
    try:
        memory = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")
    except (ValueError, OSError, AttributeError):
        memory = 0
    return Facts("Linux", name, len(pairs) or None, logical, 1, parallelism, memory, caches=linux_caches())


def linux_caches(read=None, root: str = "/sys/devices/system/cpu") -> tuple[Cache, ...]:
    """cpu0's caches from ``/sys``'s ``cache/index*``: level, type, size, ways, line and the CPUs
    that share each."""
    read = read or _read_file
    out = []
    for index in range(8):
        base = f"{root}/cpu0/cache/index{index}"
        level = _int((read(f"{base}/level") or "").strip() or None)
        if level is None:
            continue
        kind = {"Data": "data", "Instruction": "instruction", "Unified": "unified"}.get(
            (read(f"{base}/type") or "").strip(), (read(f"{base}/type") or "").strip().lower() or "unified")
        size = _cache_size((read(f"{base}/size") or "").strip().upper()) or 0
        shared = parse_cpu_list(read(f"{base}/shared_cpu_list"))
        out.append(Cache(level, kind, size, _int((read(f"{base}/ways_of_associativity") or "").strip() or None),
                         _int((read(f"{base}/coherency_line_size") or "").strip() or None), len(shared) or None))
    return tuple(out)


# --- Windows -------------------------------------------------------------------------------------

def _kernel32():
    import ctypes
    from ctypes import wintypes as wt

    class GroupAffinity(ctypes.Structure):
        _fields_ = [("Mask", ctypes.c_size_t), ("Group", wt.WORD), ("Reserved", wt.WORD * 3)]

    class MemoryStatus(ctypes.Structure):
        _fields_ = [("dwLength", wt.DWORD), ("dwMemoryLoad", wt.DWORD), ("ullTotalPhys", ctypes.c_ulonglong),
                    ("ullAvailPhys", ctypes.c_ulonglong), ("ullTotalPageFile", ctypes.c_ulonglong),
                    ("ullAvailPageFile", ctypes.c_ulonglong), ("ullTotalVirtual", ctypes.c_ulonglong),
                    ("ullAvailVirtual", ctypes.c_ulonglong), ("ullAvailExtendedVirtual", ctypes.c_ulonglong)]

    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.GetActiveProcessorGroupCount.restype = wt.WORD
    k32.GetActiveProcessorCount.argtypes = [wt.WORD]
    k32.GetActiveProcessorCount.restype = wt.DWORD
    k32.GetCurrentThread.restype = wt.HANDLE
    k32.GetThreadGroupAffinity.argtypes = [wt.HANDLE, ctypes.POINTER(GroupAffinity)]
    k32.GetThreadGroupAffinity.restype = wt.BOOL
    k32.SetThreadGroupAffinity.argtypes = [wt.HANDLE, ctypes.POINTER(GroupAffinity), ctypes.POINTER(GroupAffinity)]
    k32.SetThreadGroupAffinity.restype = wt.BOOL
    k32.GetSystemTimes.argtypes = [ctypes.POINTER(wt.FILETIME)] * 3
    k32.GetSystemTimes.restype = wt.BOOL
    k32.GetLogicalProcessorInformationEx.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.POINTER(wt.DWORD)]
    k32.GetLogicalProcessorInformationEx.restype = wt.BOOL
    k32.GlobalMemoryStatusEx.argtypes = [ctypes.POINTER(MemoryStatus)]
    k32.GlobalMemoryStatusEx.restype = wt.BOOL
    return ctypes, wt, k32, GroupAffinity, MemoryStatus


def windows_facts() -> Facts:
    ctypes, wt, k32, _, MemoryStatus = _kernel32()
    groups = max(1, int(k32.GetActiveProcessorGroupCount()))
    per_group = [int(k32.GetActiveProcessorCount(g)) for g in range(groups)]
    logical = int(k32.GetActiveProcessorCount(0xFFFF)) or sum(per_group) or (os.cpu_count() or 1)
    # Cores: one record of GetLogicalProcessorInformationEx(RelationProcessorCore) per core.
    cores = None
    size = wt.DWORD(0)
    k32.GetLogicalProcessorInformationEx(0, None, ctypes.byref(size))
    if size.value:
        buffer = ctypes.create_string_buffer(size.value)
        if k32.GetLogicalProcessorInformationEx(0, buffer, ctypes.byref(size)):
            cores, offset = 0, 0
            while offset < size.value:
                _, record = ctypes.cast(ctypes.byref(buffer, offset), ctypes.POINTER(wt.DWORD * 2)).contents
                if not record:
                    break
                cores += 1
                offset += record
    status = MemoryStatus()
    status.dwLength = ctypes.sizeof(status)
    memory = int(status.ullTotalPhys) if k32.GlobalMemoryStatusEx(ctypes.byref(status)) else 0
    caches: tuple[Cache, ...] = ()
    try:
        caches = windows_caches(parse_logical_processor_information(windows_information())[1])
    except OSError:
        pass
    return Facts("Windows", windows_processor_name(), cores, logical, groups, max(per_group or [logical]), memory,
                 caches=caches)


def windows_caches(caches_raw) -> tuple[Cache, ...]:
    """The caches of the first core from ``GetLogicalProcessorInformationEx``'s cache records: the
    records whose masks hold logical processor 0 of group 0, each level and kind once."""
    kinds = {0: "unified", 1: "instruction", 2: "data", 3: "trace"}
    out = {}
    for record in caches_raw:
        level, kind, size, masks = record[:4]
        ways, line = (record[4], record[5]) if len(record) > 5 else (None, None)
        if not any(group == 0 and mask & 1 for mask, group in masks):
            continue
        shared = sum(bin(mask).count("1") for mask, _ in masks)
        out.setdefault((level, kind), Cache(level, kinds.get(kind, str(kind)), size, ways or None, line or None,
                                            shared or None))
    return tuple(out[key] for key in sorted(out, key=lambda k: (k[0], -k[1])))


def windows_processor_name() -> str:
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
            return " ".join(str(winreg.QueryValueEx(key, "ProcessorNameString")[0]).split())
    except OSError:
        return os.environ.get("PROCESSOR_IDENTIFIER", "unknown processor")


def windows_cpu(interval: float) -> float | None:
    """GetSystemTimes once per processor group, the reading thread moved into each group in turn, two
    readings ``interval`` seconds apart (module documentation); the thread's affinity restored."""
    ctypes, wt, k32, GroupAffinity, _ = _kernel32()
    thread = k32.GetCurrentThread()
    groups = max(1, int(k32.GetActiveProcessorGroupCount()))
    previous = GroupAffinity()
    restore = bool(k32.GetThreadGroupAffinity(thread, ctypes.byref(previous)))

    def read() -> list[tuple[float, float, float]] | None:
        readings = []
        for group in range(groups):
            count = int(k32.GetActiveProcessorCount(group))
            affinity = GroupAffinity(Mask=(1 << count) - 1 if count else 1, Group=group)
            if groups > 1 and not k32.SetThreadGroupAffinity(thread, ctypes.byref(affinity), None):
                return None
            idle, kernel, user = wt.FILETIME(), wt.FILETIME(), wt.FILETIME()
            if not k32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user)):
                return None
            value = lambda t: (t.dwHighDateTime << 32 | t.dwLowDateTime) / 1e7  # noqa: E731
            readings.append((value(idle), value(kernel), value(user)))
        return readings

    try:
        first = read()
        time.sleep(interval)
        second = read()
    finally:
        if restore and groups > 1:
            k32.SetThreadGroupAffinity(thread, ctypes.byref(previous), None)
    if not first or not second:
        return None
    return usage_of(first, second)


def usage_of(first: list[tuple[float, float, float]], second: list[tuple[float, float, float]]) -> float | None:
    """User + sys in per cent from two lists of ``(idle, kernel, user)`` readings, one per processor
    group — Windows' kernel time includes the idle time —, summed over the groups."""
    busy = total = 0.0
    for (idle0, kernel0, user0), (idle1, kernel1, user1) in zip(first, second):
        kernel, user, idle = kernel1 - kernel0, user1 - user0, idle1 - idle0
        busy += kernel - idle + user
        total += kernel + user
    if total <= 0:
        return None
    return max(0.0, min(100.0, 100.0 * busy / total))


# --- the topology (ADR-025 B.2, C.1 V1 and V2; slice WS-P3.1) ------------------------------------

@dataclass(frozen=True)
class Core:
    """One core: its logical processors in the machine's numbering, ascending (Linux's CPU numbers;
    on Windows each group's processors after the groups before it), its processor group and its L3
    slice — an index into :attr:`Topology.slices`, ``None`` where no L3 is known."""
    cpus: tuple[int, ...]
    group: int = 0
    slice: int | None = None


@dataclass(frozen=True)
class Placement:
    """A named placement: its logical processors and what the study runs on them."""
    name: str
    cpus: tuple[int, ...]
    what: str


@dataclass(frozen=True)
class Topology:
    """The cores with their logical processors, the L3 slices and the processor groups, as read
    (``/sys`` on Linux, ``GetLogicalProcessorInformationEx`` on Windows), never assumed from
    another system's numbering: on the owner's Linux machine cpu N and N + 64 are one core's two
    threads, while Windows numbers a core's two threads next to each other."""
    system: str
    cores: tuple[Core, ...]
    slices: tuple[tuple[int, ...], ...] = ()
    groups: tuple[tuple[int, ...], ...] = ()
    group_bases: tuple[int, ...] = (0,)
    l3_bytes: int | None = None
    source: str = ""
    pins: bool = True
    ranks: tuple[tuple[int, int], ...] = ()
    rank_source: str = ""

    @property
    def logical(self) -> int:
        return sum(len(core.cpus) for core in self.cores)

    def group_of(self, cpu: int) -> int | None:
        for group, cpus in enumerate(self.groups):
            if cpu in cpus:
                return group
        return None

    def mask(self, cpus) -> tuple[int, int] | None:
        """On Windows ``(group, mask)`` of ``cpus`` when they lie in one processor group — the mask
        that ``cmd /c start /affinity`` takes (hexadecimal) —, else ``None``; ``None`` on every
        other system, where ``taskset -c`` takes the list."""
        if self.system != "Windows":
            return None
        groups = {self.group_of(cpu) for cpu in cpus}
        if len(groups) != 1 or None in groups:
            return None
        group = groups.pop()
        base = self.group_bases[group] if group < len(self.group_bases) else 0
        return group, sum(1 << (cpu - base) for cpu in cpus)

    def placements(self) -> dict[str, Placement]:
        """The named placements of ADR-025: the ``wake`` section's pairs, and V1's and V2's lists for
        15 and 63 workers — each worker count's processors one more than its workers, for the
        process's other threads (module documentation)."""
        out: dict[str, Placement] = {}
        cores = list(self.cores)
        if not cores or not self.pins:
            return out

        def add(name: str, cpus, what: str) -> None:
            if cpus:
                out[name] = Placement(name, tuple(sorted(cpus)), what)

        first = cores[0]
        if len(first.cpus) >= 2:
            add("pair-smt", first.cpus[:2], "the wake pair on one core's two threads")
        if first.slice is not None:
            same = [c for c in cores[1:] if c.slice == first.slice]
            other = [c for c in cores[1:] if c.slice is not None and c.slice != first.slice]
            if same:
                add("pair-slice", (first.cpus[0], same[0].cpus[0]), "the wake pair on two cores of one L3 slice")
            if other:
                add("pair-cross", (first.cpus[0], other[0].cpus[0]), "the wake pair on two L3 slices")
        by_slice = self.cores_by_slice()
        ordered = [core for slice_cores in by_slice for core in slice_cores]
        for workers in (15, 63):
            threads = workers + 1
            if len(ordered) >= threads:
                add(f"w{workers}-cores", [c.cpus[0] for c in ordered[:threads]],
                    f"{workers} workers: one thread per core, the L3 slices filled in turn")
            smt = [c for c in ordered if len(c.cpus) >= 2]
            if len(smt) >= threads // 2:
                add(f"w{workers}-smt", [cpu for c in smt[:threads // 2] for cpu in c.cpus[:2]],
                    f"{workers} workers: both threads of {threads // 2} cores, the L3 slices filled in turn")
            if len(by_slice) > 1 and len(ordered) >= threads:
                spread = [c.cpus[0] for c in round_robin(by_slice, threads)]
                packed = [c.cpus[0] for c in ordered[:threads]]
                if len(spread) == threads and len(set(spread)) == threads and sorted(spread) != sorted(packed):
                    add(f"w{workers}-spread", spread,
                        f"{workers} workers: one thread per core, spread over every L3 slice")
        # The owner's addition D56: k workers on k cores, one thread each, against k workers on k / 2
        # cores, both threads, each spread evenly over the L3 slices — within one processor group
        # where there are several (Windows: start /affinity pins within one group).
        pool = self.cores_by_slice(group=0 if len(self.groups) > 1 else None)
        where = " of group 0" if len(self.groups) > 1 else ""
        for k in (8, 16, 32, 64):
            cores_k = round_robin(pool, k)
            if len(cores_k) == k:
                add(f"k{k}-cores", [c.cpus[0] for c in cores_k],
                    f"{k} workers on {k} cores{where}, one thread each, spread evenly over the L3 slices")
            smt_pool = [[c for c in slice_cores if len(c.cpus) >= 2] for slice_cores in pool]
            smt_k = round_robin(smt_pool, k // 2)
            if len(smt_k) == k // 2:
                add(f"k{k}-smt", [cpu for c in smt_k for cpu in c.cpus[:2]],
                    f"{k} workers on {k // 2} cores{where}, both threads, spread evenly over the L3 slices")
        # The clock probe (ADR-025's amendment, H.2): the best-ranked processor and one processor of
        # each L3 slice, within group 0 where there are several (start /affinity pins within one).
        in_group = [cpu for core in self.cores if len(self.groups) <= 1 or core.group == 0 for cpu in core.cpus]
        ranked = [(rank, -cpu) for cpu, rank in self.ranks if cpu in in_group]
        if ranked and len({rank for rank, _ in ranked}) > 1:
            add("clock-best", [-max(ranked)[1]], f"the clock probe: the best-ranked processor{where} "
                                                 f"({self.rank_source})")
        for k, slice_cores in enumerate(pool if any(c.slice is not None for c in cores) else []):
            add(f"clock-slice{k}", [slice_cores[0].cpus[0]],
                f"the clock probe: one processor of L3 slice {k}{where}")
        return out

    def cores_by_slice(self, group: int | None = None) -> list[list[Core]]:
        """The cores of each L3 slice in turn, the slices in their order — of processor group
        ``group`` alone when given —; one list of every core when no slice is known. A slice none
        of whose cores is in the group is left out."""
        cores = [core for core in self.cores if group is None or core.group == group]
        if not self.slices or any(core.slice is None for core in cores):
            return [cores]
        lists = [[core for core in cores if core.slice == s] for s in range(len(self.slices))]
        return [cores_ for cores_ in lists if cores_]

    def to_json(self) -> dict:
        placements = {}
        for name, placement in self.placements().items():
            masked = self.mask(placement.cpus)
            placements[name] = {
                "cpus": list(placement.cpus),
                "list": cpu_list(placement.cpus),
                "group": masked[0] if masked else None,
                "mask": f"{masked[1]:x}" if masked else None,
                "what": placement.what,
            }
        return {
            "system": self.system,
            "source": self.source,
            "cores": [{"cpus": list(c.cpus), "group": c.group, "slice": c.slice} for c in self.cores],
            "logical": self.logical,
            "slices": [list(s) for s in self.slices],
            "l3_bytes": self.l3_bytes,
            "groups": [list(g) for g in self.groups],
            "group_bases": list(self.group_bases),
            "ranks": {str(cpu): rank for cpu, rank in self.ranks},
            "rank_source": self.rank_source,
            "placements": placements,
        }

    def describe(self) -> list[str]:
        threads = sorted({len(c.cpus) for c in self.cores})
        per_core = "/".join(str(n) for n in threads)
        lines = [f"{self.system}: {len(self.cores)} cores, {self.logical} logical processors, {per_core} per core; "
                 f"{len(self.slices) or 'no'} L3 slices"
                 + (f" of {self.l3_bytes // 2 ** 20} MiB" if self.l3_bytes else "")
                 + f"; {max(1, len(self.groups))} processor group{'s' if len(self.groups) > 1 else ''} ({self.source})"]
        for k, cpus in enumerate(self.slices):
            members = [c for c in self.cores if c.slice == k]
            lines.append(f"  L3 slice {k}: cpus {cpu_list(cpus)} ({len(members)} cores)")
        for g, cpus in enumerate(self.groups):
            lines.append(f"  group {g}: cpus {cpu_list(cpus)}")
        placements = self.placements()
        if placements:
            windows = self.system == "Windows"
            lines.append("  placements (" + ("cmd /c start /affinity MASK, within the group named"
                                             if windows else "taskset -c LIST") + "):")
            for name, placement in placements.items():
                where = cpu_list(placement.cpus)
                if windows:
                    masked = self.mask(placement.cpus)
                    where += f" (group {masked[0]} mask {masked[1]:x})" if masked else " (spans the groups)"
                lines.append(f"    {name}: {where}: {placement.what}")
        else:
            lines.append("  no placements: the system pins no thread for a user process")
        return lines


def round_robin(lists: list[list[Core]], count: int) -> list[Core]:
    """``count`` cores taken from ``lists`` in turn — the first of each list, then the second of
    each, … —; fewer when the lists hold fewer."""
    out: list[Core] = []
    depth = 0
    while len(out) < count:
        row = [cores[depth] for cores in lists if depth < len(cores)]
        if not row:
            break
        out.extend(row[:count - len(out)])
        depth += 1
    return out


def parse_cpu_list(text: str | None) -> list[int]:
    """The CPUs of a list in ``/sys``'s syntax, ``0-7,64-71``; none for an empty or missing one."""
    cpus: list[int] = []
    for part in (text or "").strip().split(","):
        part = part.strip()
        if not part:
            continue
        low, _, high = part.partition("-")
        cpus.extend(range(int(low), int(high or low) + 1))
    return cpus


def cpu_list(cpus) -> str:
    """``cpus`` in ``/sys``'s and ``taskset -c``'s list syntax, runs collapsed: ``0-7,64-71``."""
    out, run = [], []
    for cpu in sorted(set(cpus)):
        if run and cpu == run[-1] + 1:
            run.append(cpu)
            continue
        if run:
            out.append(f"{run[0]}-{run[-1]}" if len(run) > 1 else str(run[0]))
        run = [cpu]
    if run:
        out.append(f"{run[0]}-{run[-1]}" if len(run) > 1 else str(run[0]))
    return ",".join(out)


def _read_file(path: str) -> str | None:
    try:
        with open(path, encoding="ascii", errors="replace") as f:
            return f.read()
    except OSError:
        return None


def linux_topology(read=_read_file, root: str = "/sys/devices/system/cpu") -> Topology:
    """The topology from ``/sys``: each online CPU's ``topology/core_cpus_list`` (its core's
    threads) and the ``cache/index*`` whose ``level`` is 3 (its L3's ``shared_cpu_list``); one
    processor group. ``read`` stands in for the file system in the tests."""
    online = parse_cpu_list(read(f"{root}/online")) or list(range(os.cpu_count() or 1))
    core_sets: dict[tuple[int, ...], None] = {}
    slice_sets: dict[tuple[int, ...], None] = {}
    l3_of: dict[int, tuple[int, ...]] = {}
    l3_bytes = None
    for cpu in online:
        base = f"{root}/cpu{cpu}"
        siblings = parse_cpu_list(read(f"{base}/topology/core_cpus_list")
                                  or read(f"{base}/topology/thread_siblings_list")) or [cpu]
        core_sets.setdefault(tuple(c for c in siblings if c in online) or (cpu,), None)
        for index in range(8):
            level = (read(f"{base}/cache/index{index}/level") or "").strip()
            if not level:
                continue
            if level == "3":
                shared = tuple(c for c in parse_cpu_list(read(f"{base}/cache/index{index}/shared_cpu_list"))
                               if c in online)
                if shared:
                    slice_sets.setdefault(shared, None)
                    l3_of[cpu] = shared
                size = (read(f"{base}/cache/index{index}/size") or "").strip().upper()
                if l3_bytes is None and size:
                    l3_bytes = _cache_size(size)
                break
    slices = tuple(sorted(slice_sets, key=min))
    cores = []
    for cpus in sorted(core_sets, key=min):
        shared = l3_of.get(cpus[0])
        cores.append(Core(tuple(sorted(cpus)), 0, slices.index(shared) if shared in slices else None))
    ranks = []
    for cpu in online:
        rank = _int((read(f"{root}/cpu{cpu}/cpufreq/amd_pstate_prefcore_ranking") or "").strip() or None)
        if rank is not None:
            ranks.append((cpu, rank))
    return Topology("Linux", tuple(cores), slices, (tuple(sorted(online)),), (0,), l3_bytes, "/sys",
                    ranks=tuple(ranks), rank_source="amd_pstate_prefcore_ranking" if ranks else "")


def _cache_size(text: str) -> int | None:
    """``32768K`` (``/sys``'s form) in bytes."""
    found = re.fullmatch(r"(\d+)\s*([KMG]?)B?", text)
    if not found:
        return None
    return int(found.group(1)) * {"": 1, "K": 2 ** 10, "M": 2 ** 20, "G": 2 ** 30}[found.group(2)]


# GetLogicalProcessorInformationEx's relationships and the cache type it reports for a unified cache.
RELATION_PROCESSOR_CORE, RELATION_CACHE, RELATION_GROUP, RELATION_ALL = 0, 2, 4, 0xFFFF
CACHE_UNIFIED = 0


def parse_logical_processor_information(buffer: bytes) -> tuple[list, list, list]:
    """``(cores, caches, groups)`` from ``GetLogicalProcessorInformationEx``'s records (x64 layout):
    each core ``(flags, [(mask, group)…])``, each cache ``(level, type, size, [(mask, group)…],
    ways, line)``,
    each active group ``(active processors, active mask)``. A record of another relationship is
    skipped; a cache's ``GroupCount`` 0 (an older system's) counts as one mask."""
    import struct

    cores, caches, groups = [], [], []
    offset = 0
    while offset + 8 <= len(buffer):
        relationship, size = struct.unpack_from("<II", buffer, offset)
        if size < 8 or offset + size > len(buffer):
            break
        body = offset + 8
        if relationship == RELATION_PROCESSOR_CORE:
            (flags,) = struct.unpack_from("<B", buffer, body)
            (count,) = struct.unpack_from("<H", buffer, body + 22)
            masks = [struct.unpack_from("<QH", buffer, body + 24 + 16 * k) for k in range(count)]
            cores.append((flags, masks))
        elif relationship == RELATION_CACHE:
            level, ways, line, cache_size, kind = struct.unpack_from("<BBHII", buffer, body)
            (count,) = struct.unpack_from("<H", buffer, body + 30)
            masks = [struct.unpack_from("<QH", buffer, body + 32 + 16 * k) for k in range(max(1, count))]
            caches.append((level, kind, cache_size, masks, ways, line))
        elif relationship == RELATION_GROUP:
            _, active = struct.unpack_from("<HH", buffer, body)
            for g in range(active):
                at = body + 24 + 48 * g
                _, active_count = struct.unpack_from("<BB", buffer, at)
                (mask,) = struct.unpack_from("<Q", buffer, at + 40)
                groups.append((active_count, mask))
        offset += size
    return cores, caches, groups


def windows_topology_from(cores_raw, caches_raw, groups_raw) -> Topology:
    """The topology from parsed records: a group's processors numbered after the groups before it
    (64 · group + bit on the owner's machine, whose groups hold 64 each)."""
    bases, base = [], 0
    for _, mask in groups_raw:
        bases.append(base)
        base += mask.bit_length()
    bases = bases or [0]

    def cpus_of(masks) -> tuple[int, ...]:
        out = []
        for mask, group in masks:
            offset = bases[group] if group < len(bases) else 64 * group
            out.extend(offset + bit for bit in range(mask.bit_length()) if mask >> bit & 1)
        return tuple(sorted(out))

    groups = tuple(cpus_of([(mask, g)]) for g, (_, mask) in enumerate(groups_raw))
    slice_sets = sorted({cpus_of(record[3]) for record in caches_raw
                         if record[0] == 3 and record[1] == CACHE_UNIFIED and cpus_of(record[3])}, key=min)
    l3_bytes = next((record[2] for record in caches_raw if record[0] == 3 and record[1] == CACHE_UNIFIED), None)
    cores = []
    for _, masks in cores_raw:
        cpus = cpus_of(masks)
        if not cpus:
            continue
        slice_index = next((k for k, members in enumerate(slice_sets) if cpus[0] in members), None)
        cores.append(Core(cpus, masks[0][1], slice_index))
    cores.sort(key=lambda c: c.cpus[0])
    return Topology("Windows", tuple(cores), tuple(slice_sets), groups, tuple(bases), l3_bytes,
                    "GetLogicalProcessorInformationEx")


def windows_information() -> bytes:
    """``GetLogicalProcessorInformationEx(RelationAll)``'s records."""
    ctypes, wt, k32, _, _ = _kernel32()
    size = wt.DWORD(0)
    k32.GetLogicalProcessorInformationEx(RELATION_ALL, None, ctypes.byref(size))
    buffer = ctypes.create_string_buffer(size.value)
    if not size.value or not k32.GetLogicalProcessorInformationEx(RELATION_ALL, buffer, ctypes.byref(size)):
        raise OSError(ctypes.get_last_error(), "GetLogicalProcessorInformationEx failed")
    return buffer.raw[:size.value]


def parse_cpu_sets(buffer: bytes, bases) -> tuple[tuple[int, int], ...]:
    """``(processor, SchedulingClass)`` from ``GetSystemCpuSetInformation``'s records (x64 layout:
    ``Size``, ``Type``, then the set's ``Id``, ``Group``, ``LogicalProcessorIndex``, ``CoreIndex``,
    ``LastLevelCacheIndex``, ``NumaNodeIndex``, ``EfficiencyClass``, flags and ``SchedulingClass``),
    each processor numbered after the groups before it."""
    import struct

    out, offset = [], 0
    while offset + 8 <= len(buffer):
        size, kind = struct.unpack_from("<II", buffer, offset)
        if size < 8 or offset + size > len(buffer):
            break
        if kind == 0 and size >= 24:
            _, group, index, _, _, _, _, _, scheduling = struct.unpack_from("<IHBBBBBBB", buffer, offset + 8)
            base = bases[group] if group < len(bases) else 64 * group
            out.append((base + index, scheduling))
        offset += size
    return tuple(sorted(out))


def windows_ranks(bases) -> tuple[tuple[int, int], ...]:
    """Each logical processor's ``SchedulingClass`` from ``GetSystemCpuSetInformation`` (read only,
    no elevation): Windows' preferred-core ranking, higher preferred; none where it cannot be read."""
    import ctypes
    from ctypes import wintypes as wt

    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.GetSystemCpuSetInformation.argtypes = [ctypes.c_void_p, wt.ULONG, ctypes.POINTER(wt.ULONG), wt.HANDLE,
                                                wt.ULONG]
    k32.GetSystemCpuSetInformation.restype = wt.BOOL
    size = wt.ULONG(0)
    k32.GetSystemCpuSetInformation(None, 0, ctypes.byref(size), None, 0)
    if not size.value:
        return ()
    buffer = ctypes.create_string_buffer(size.value)
    if not k32.GetSystemCpuSetInformation(buffer, size, ctypes.byref(size), None, 0):
        return ()
    return parse_cpu_sets(buffer.raw[:size.value], bases)


def windows_topology() -> Topology:
    topo = windows_topology_from(*parse_logical_processor_information(windows_information()))
    try:
        ranks = windows_ranks(topo.group_bases)
    except (OSError, AttributeError):
        ranks = ()
    return replace(topo, ranks=ranks, rank_source="SchedulingClass") if ranks else topo


def darwin_topology() -> Topology:
    """macOS: one thread a core, no L3 slices it names and no affinity for a user process, so no
    placement; the cores counted from ``hw.physicalcpu``."""
    cores = _int(sysctl("hw.physicalcpu")) or (os.cpu_count() or 1)
    return Topology("macOS", tuple(Core((k,)) for k in range(cores)), (), (tuple(range(cores)),), (0,), None,
                    "sysctl", pins=False)


def topology() -> Topology:
    if WINDOWS:
        return windows_topology()
    if DARWIN:
        return darwin_topology()
    return linux_topology()


# --- what the tools ask --------------------------------------------------------------------------

def facts() -> Facts:
    if WINDOWS:
        return windows_facts()
    if DARWIN:
        return darwin_facts()
    return linux_facts()


def cpu_usage(interval: float = SAMPLE_SECONDS) -> float | None:
    """The total CPU usage in per cent, user + sys, over ``interval`` seconds (module
    documentation); ``None`` where it cannot be read."""
    if WINDOWS:
        return windows_cpu(interval)
    if DARWIN:
        return darwin_cpu(interval)
    return linux_cpu(interval)


def test_threads(machine: Facts, *, per_thread_gib: float = PER_TEST_THREAD_GIB, share: float = MEMORY_SHARE,
                 environ=None) -> tuple[int | None, str]:
    """The test threads the stage gates pass to the Rust rows and the exit tests, ``None`` where
    cargo's default fits (module documentation), and why."""
    environ = os.environ if environ is None else environ
    default, source = machine.parallelism, "available_parallelism"
    given = environ.get("RUST_TEST_THREADS", "")
    if given.isdigit() and int(given) > 0:
        default, source = int(given), "RUST_TEST_THREADS"
    budget = machine.memory * share
    fits = max(1, math.floor(budget / (per_thread_gib * GIB)))
    asked = default * per_thread_gib
    if fits >= default:
        return None, (f"cargo's default, {default} test threads ({source}), asks about {asked:.0f} GiB at "
                      f"{per_thread_gib:g} GiB a thread: within {share:.0%} of the {machine.memory / GIB:.0f} GiB")
    return fits, (f"{fits} test threads: cargo's default, {default} ({source}), would ask about {asked:.0f} GiB at "
                  f"{per_thread_gib:g} GiB a thread, more than {share:.0%} of the {machine.memory / GIB:.0f} GiB "
                  f"({budget / GIB:.0f} GiB)")


def soak_jobs(machine: Facts) -> int:
    """The sessions side by side in which a stage gate runs the tests of a soak (module documentation)."""
    return max(1, min(machine.logical // PROCESSORS_PER_SOAK_JOB, MOST_SOAK_JOBS))


def topology_command(args) -> int:
    """``topology``: the description, its JSON, or one placement (exit 1 when the machine has no
    such placement, or with ``--mask`` when it spans processor groups)."""
    try:
        topo = topology()
    except OSError as error:
        print(f"machine: the topology cannot be read here: {error}", file=sys.stderr)
        return 1
    if args.placement:
        placement = topo.placements().get(args.placement)
        if placement is None:
            print(f"machine: no placement {args.placement!r} on this machine "
                  f"(it has: {', '.join(topo.placements()) or 'none'})", file=sys.stderr)
            return 1
        if args.mask:
            masked = topo.mask(placement.cpus)
            if masked is None:
                print(f"machine: the placement {args.placement!r} spans processor groups", file=sys.stderr)
                return 1
            print(f"{masked[0]}:{masked[1]:x}")
        else:
            print(cpu_list(placement.cpus))
        return 0
    if args.json:
        print(json.dumps(topo.to_json(), indent=2))
    else:
        print("\n".join(topo.describe()))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="The machine's facts for the gates, the baseline check and the "
                                                 "benches (ADR-024 C.2, item 5; F.3; D52).")
    sub = parser.add_subparsers(dest="what")
    describe = sub.add_parser("describe", help="the machine in one line")
    describe.add_argument("--json", action="store_true", help="the facts as JSON")
    sub.add_parser("name", help="the processor's name")
    topo = sub.add_parser("topology", help="the cores, their logical processors, the L3 slices, the groups and the "
                                           "named placements (ADR-025 B.2)")
    topo.add_argument("--json", action="store_true", help="the topology as JSON")
    topo.add_argument("--placement", metavar="NAME", help="one placement's processors in taskset's list syntax")
    topo.add_argument("--mask", action="store_true",
                      help="with --placement: GROUP:MASK, the group and hexadecimal mask start /affinity takes")
    cpu = sub.add_parser("cpu", help="the total CPU usage in per cent, user + sys")
    cpu.add_argument("--interval", type=float, default=SAMPLE_SECONDS, metavar="S",
                     help="the seconds between the two readings (default 2, top's)")
    threads = sub.add_parser("test-threads", help="the stage gates' test threads, nothing where cargo's default fits")
    threads.add_argument("--per-thread-gib", type=float, default=PER_TEST_THREAD_GIB, metavar="G")
    threads.add_argument("--memory-share", type=float, default=MEMORY_SHARE, metavar="F")
    threads.add_argument("--explain", action="store_true", help="say why on standard error")
    sub.add_parser("soak-jobs", help="the sessions side by side of a stage gate's soak (manytalk test --jobs)")
    args = parser.parse_args(argv)
    if args.what == "topology":
        return topology_command(args)
    if args.what == "cpu":
        value = cpu_usage(args.interval)
        if value is None:
            print("machine: the CPU usage cannot be read here", file=sys.stderr)
            return 1
        print(f"{value:.1f}")
        return 0
    machine = facts()
    if args.what == "name":
        print(machine.processor)
    elif args.what == "soak-jobs":
        print(soak_jobs(machine))
    elif args.what == "test-threads":
        if not (0 < args.memory_share <= 1 and args.per_thread_gib > 0):
            parser.error("--memory-share takes (0, 1] and --per-thread-gib a positive size")
        count, why = test_threads(machine, per_thread_gib=args.per_thread_gib, share=args.memory_share)
        if count is not None:
            print(count)
        if args.explain:
            print(f"machine: {why}", file=sys.stderr)
    elif getattr(args, "json", False):
        print(json.dumps(asdict(machine), indent=2))
    else:
        print(machine.describe())
    return 0


if __name__ == "__main__":
    sys.exit(main())
