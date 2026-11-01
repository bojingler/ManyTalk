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
- **The test threads** the stage gates give the Rust rows and the exit tests (``--test-threads``,
  G.3 and D.2; D52): those take about 4 GB per test thread — 64.4 GB on the release machine's 16 —,
  and ``cargo test`` starts one per unit of parallelism, so the gates pass ``--test-threads N`` when
  the parallelism would ask more than three quarters of the memory: ``N = ⌊0.75 × memory / 4 GiB⌋``.
  The owner's machine: a parallelism of 64 asks about 256 GiB of its 255 GiB, so 47. The release
  machine (128 GiB, 16 threads): 24 fit, cargo's default stays. ``RUST_TEST_THREADS`` is cargo's
  default where set.

Usage:
    tools/machine.py [describe] [--json]     the machine in one line (or its facts as JSON)
    tools/machine.py name                      the processor's name
    tools/machine.py cpu [--interval S]        the total CPU usage in per cent (user + sys)
    tools/machine.py test-threads [--per-thread-gib G] [--memory-share F] [--explain]
                                               the gates' test threads, or nothing where cargo's
                                               default fits (--explain: why, on standard error)

Exit codes: 0; 1 when a fact cannot be read (``cpu`` where no reading is possible); 2 a bad
argument.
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
from dataclasses import asdict, dataclass

WINDOWS = os.name == "nt"
DARWIN = sys.platform == "darwin"
GIB = 2 ** 30
SAMPLE_SECONDS = 2.0  # top -l 2 -s 2: the second sample covers two seconds
# The gates' test threads (D.2; D52): about 4 GB a test thread for the Rust rows and the exit tests
# (docs/conformance.md: 64.4 GB on the release machine's 16 test threads), three quarters of the
# memory for them — the rest the system's and the desktop's, the owner's machine being a workstation.
PER_TEST_THREAD_GIB = 4.0
MEMORY_SHARE = 0.75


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
        return (f"{what}: {cores}, {logical} (available_parallelism {self.parallelism}); "
                f"{self.memory / GIB:.0f} GiB of memory")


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
    )


def top_usage(text: str) -> float | None:
    """User + sys of the last ``CPU usage`` line of ``top -l 2``'s output; 100 − idle where user,
    sys and idle disagree by more than a point (a formatting quirk); ``None`` without the line."""
    lines = [line for line in text.splitlines() if "CPU usage" in line]
    if not lines:
        return None
    share = {}
    for what in ("user", "sys", "idle"):
        found = re.search(r"([\d.]+)%\s+" + what, lines[-1])
        share[what] = float(found.group(1)) if found else None
    user, sys_, idle = share["user"], share["sys"], share["idle"]
    if user is not None and sys_ is not None and (idle is None or abs(user + sys_ + idle - 100.0) <= 1.0):
        return user + sys_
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
    return Facts("Linux", name, len(pairs) or None, logical, 1, parallelism, memory)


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
    return Facts("Windows", windows_processor_name(), cores, logical, groups, max(per_group or [logical]), memory)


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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="The machine's facts for the gates, the baseline check and the "
                                                 "benches (ADR-024 C.2, item 5; F.3; D52).")
    sub = parser.add_subparsers(dest="what")
    describe = sub.add_parser("describe", help="the machine in one line")
    describe.add_argument("--json", action="store_true", help="the facts as JSON")
    sub.add_parser("name", help="the processor's name")
    cpu = sub.add_parser("cpu", help="the total CPU usage in per cent, user + sys")
    cpu.add_argument("--interval", type=float, default=SAMPLE_SECONDS, metavar="S",
                     help="the seconds between the two readings (default 2, top's)")
    threads = sub.add_parser("test-threads", help="the stage gates' test threads, nothing where cargo's default fits")
    threads.add_argument("--per-thread-gib", type=float, default=PER_TEST_THREAD_GIB, metavar="G")
    threads.add_argument("--memory-share", type=float, default=MEMORY_SHARE, metavar="F")
    threads.add_argument("--explain", action="store_true", help="say why on standard error")
    args = parser.parse_args(argv)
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
