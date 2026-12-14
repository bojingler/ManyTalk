#!/usr/bin/env python3
"""A command run as a process tree: started, stopped whole, its peak memory read (ADR-024 C.2,
item 1; slice WS-N1.2). Standard library only.

On POSIX a tree is a process group, as the tools have always started their servers, browsers and
lines (``start_new_session``), stopped by TERM to the group and KILL after a grace period. On
Windows it is a **Job Object**, which holds every descendant a process starts — Git Bash's process
groups do not reach a native program's children (cargo's test binaries, ``manytalk``, Python, the
browser) —: the command starts suspended, joins the job, and only then runs, so no child can start
outside it; stopping the tree terminates the job; the job's accounting gives the tree's peak
committed memory; and a job closed by its holder's end kills what is left (the job's
kill-on-close), so nothing a tree started outlives its runner. A nested job (a gate's step that
runs a gate) is Windows' own since Windows 8.

**The program a command names** (C.2, item 3). Windows' ``CreateProcess`` looks for a bare name in
``System32`` before ``PATH`` — where ``bash.exe`` is WSL's — and runs no ``#!`` script, so on
Windows :func:`command` resolves the name first: ``python3`` and ``python`` are this interpreter
(``sys.executable``), another bare name is ``PATH``'s (``shutil.which``), a path is taken relative
to the command's working directory with ``PATHEXT``'s extensions (``target/release/manytalk`` is
``manytalk.exe``), a file that begins with ``#!`` runs under its interpreter (``python3`` this
one; ``bash``, ``sh`` and ``perl`` ``PATH``'s; an interpreter named by a whole path), and a leading
``env NAME=VALUE …`` sets the variables itself. Two facts of the owner's machine make that
resolution load-bearing: ``python3`` there is an *app execution alias*, and the interpreter it
starts runs **outside the job** of the process that started it (measured: a ``python3`` started
by PowerShell outlived its tree's stop), so a tree names the interpreter by its own path; and an
MSYS program started by a native one reads its command line back its own way — an unquoted
argument is globbed (``[^\\s"]+`` arrives as ``[^s]+``), a doubled backslash inside quotes
collapses —, so an MSYS program (known by the ``msys-2.0.dll`` beside it) gets its command line
in MSYS's quoting (:func:`args`, :func:`msys_quote`). On POSIX nothing is changed.

**A pipe read with a thread** (C.2, item 1): :class:`LineReader` reads a child's output on a thread
of its own, line by line, where the tools used a selector, which Windows offers for sockets only.

Library::

    tree = Tree.start(argv, cwd=…, stdin=…, stdout=…, stderr=…, env=…)
    tree.wait(timeout)        # the exit status; subprocess.TimeoutExpired at the timeout
    tree.stop(grace=5.0)      # TERM to the group, KILL after grace (POSIX); the job terminated (Windows)
    tree.close()              # the job's handle released (Windows): what is left of the tree ends
    reader = LineReader(tree.stdout); reader.readline(deadline); reader.rest()

Command line (the gates' step runner in their Windows branch, ADR-024 C.2)::

    tools/proctree.py --limit S [--log FILE] [--name NAME] [--grace S] -- COMMAND...
    tools/proctree.py --created SHELL RUN...          (Windows)
    tools/proctree.py --stop-below SHELL [RUN:CREATED[:ENDED]...]     (Windows)

runs COMMAND as a tree — its standard output and error into FILE (truncated), else inherited —,
stops the tree when S seconds have passed (``NAME: the limit of S s passed; stopping the step``,
exit status 124, as the gates' perl runner does), and with ``--log`` appends ``proctree: peak
memory N MB (…); exit status E after T s`` to FILE: the tree's peak committed memory on Windows
(the job's), the largest process's peak resident size on POSIX (``wait4``). The exit status is the
command's, 128 + the signal for one a signal ended, and 255 for a Windows status beyond 255 (an
exception code, named in hexadecimal in the report). A TERM or an interrupt to the runner stops the
tree first (POSIX; on Windows the job's kill-on-close does).

``--stop-below SHELL [RUN:CREATED...]`` (Windows; slice WS-K88: ``scripts/check.sh``'s interrupt)
ends the processes that the Windows process ``SHELL`` and the runs ``RUN`` started, by the parent
ids of a Toolhelp snapshot (:func:`below`): ``SHELL``'s descendants, a run among them while it runs,
and the children a run left when it ended, found by its id — each id held to the creation times
that tie it to its holder, since Windows reuses ids: a run's from its own start, which ``--created
SHELL RUN...`` prints as each run starts (``RUN:CREATED``, ``RUN:?`` where unknown, which takes
nothing by that id), to its end where ``:ENDED`` follows —, never ``SHELL`` itself, this runner or
its ancestors, and nothing created before ``SHELL``; every one of a snapshot ended before the next
snapshot, each only
while its handle names the snapshot's creation time, three rounds at most, a later round seeded with
the processes ended before it (:func:`stop_below`). Git Bash's ``ps`` sees few of them: a native
program's children are no Cygwin processes. It prints the processes ended by name and exits 0, or
1 when any was left.
"""

from __future__ import annotations

import argparse
import functools
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

WINDOWS = os.name == "nt"
LIMIT_STATUS = 124
PYTHON = re.compile(r"python(3(\.\d+)?)?(\.exe)?", re.IGNORECASE)
ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=")


# --- the program a command names (Windows) ------------------------------------------------------

def which(name: str, *, windows: bool = WINDOWS) -> str:
    """The program a bare ``name`` runs: on Windows ``python3`` and ``python`` this interpreter and
    another name ``PATH``'s (``shutil.which``), never ``CreateProcess``'s search, which looks in
    ``System32`` first (WSL's ``bash.exe``); ``name`` itself where nothing is found, and on POSIX."""
    if not windows:
        return name
    if PYTHON.fullmatch(name):
        return sys.executable
    return shutil.which(name) or name


def pathext() -> list[str]:
    return [ext.lower() for ext in os.environ.get("PATHEXT", ".COM;.EXE;.BAT;.CMD").split(";") if ext]


def shebang(path: Path, *, find=which) -> list[str] | None:
    """The interpreter's words of a file that begins with ``#!``, or ``None``: ``#!/usr/bin/env
    python3`` and ``#!/usr/bin/python3`` this interpreter, ``#!/bin/sh`` and ``#!/usr/bin/env bash``
    ``PATH``'s, an interpreter named by a whole existing path (``#!C:\\Program Files\\…\\python.exe``,
    spaces and all) that path, and the words after the interpreter its arguments."""
    try:
        with open(path, "rb") as f:
            head = f.read(512)
    except OSError:
        return None
    if not head.startswith(b"#!"):
        return None
    line = head[2:].split(b"\n", 1)[0].decode("utf-8", "replace").strip()
    if not line:
        return None
    if re.match(r"^[A-Za-z]:[\\/]", line) and os.path.isfile(line):
        return [line]  # a whole Windows path, spaces and all
    words = line.split()
    if Path(words[0]).name.lower() in ("env", "env.exe"):
        words = words[1:]
        if words and words[0] == "-S":
            words = words[1:]
        if not words:
            return None
        return [find(words[0]), *words[1:]]
    name = Path(words[0].replace("\\", "/")).name
    if PYTHON.fullmatch(name):
        return [sys.executable, *words[1:]]
    if re.match(r"^[A-Za-z]:[\\/]", words[0]) and os.path.isfile(words[0]):
        return [words[0], *words[1:]]  # a Windows path that names the interpreter
    return [find(name), *words[1:]]  # /bin/sh, /usr/bin/perl: PATH's (Git Bash's) program


def command(argv: list[str] | tuple[str, ...], cwd: str | os.PathLike | None = None, *,
            windows: bool = WINDOWS, find=None) -> list[str]:
    """``argv`` as the platform runs it (C.2, item 3): unchanged on POSIX; on Windows its program
    resolved — a bare name by :func:`which`, a path against ``cwd`` with ``PATHEXT``'s extensions,
    a ``#!`` script under its interpreter (:func:`shebang`). ``find`` stands in for :func:`which`
    (tests)."""
    argv = [str(a) for a in argv]
    if not windows or not argv:
        return argv
    find = find or (lambda name: which(name, windows=True))
    name, rest = argv[0], argv[1:]
    if "/" not in name and "\\" not in name:
        found = find(name)
        found_path = Path(found)
        if found != name and found_path.suffix.lower() not in pathext() and found_path.is_file():
            head = shebang(found_path, find=find)
            if head:
                return [*head, found, *rest]
        return [found, *rest]
    path = Path(name)
    if not path.is_absolute():
        path = Path(cwd or os.getcwd()) / path
    if path.is_file():
        head = shebang(path, find=find)
        if head:
            return [*head, path.as_posix(), *rest]
    for ext in pathext():
        candidate = path.with_name(path.name + ext)
        if candidate.is_file():
            return [str(candidate), *rest]
    if path.is_file():
        return [str(path), *rest]
    # Nothing under ``cwd``: the path stays one there, which CreateProcess reports missing as
    # POSIX does. The bare relative name would be looked up in this process's directory instead,
    # where a program of that name may exist (slice WS-N2.1: the release gate's check.sh found the
    # gate's own target/release/manytalk.exe for a test's missing program).
    return [str(path), *rest]


@functools.lru_cache(maxsize=64)
def is_msys(program: str) -> bool:
    """Whether ``program`` is an MSYS program — Git Bash's ``bash``, ``sh``, ``perl``, ``grep`` —,
    known by the runtime that lies beside it: ``msys-2.0.dll`` in Git's ``usr\\bin`` (Cygwin's
    ``cygwin1.dll``, whose programs read their command line the same way); ``False`` otherwise."""
    directory = Path(program).parent
    return any((directory / runtime).is_file() for runtime in ("msys-2.0.dll", "cygwin1.dll"))


def msys_quote(arg: str) -> str:
    """An argument as an MSYS program reads its command line back: in double quotes, every
    backslash doubled and every double quote escaped. MSYS globs an argument a native program
    passes unquoted — ``[^\\s"]+`` arrives as ``[^s]+`` — and collapses a doubled backslash inside
    quotes, unlike Windows' own rule (measured on the owner's machine over 28 arguments)."""
    return '"' + arg.replace("\\", "\\\\").replace('"', '\\"') + '"'


def args(argv, cwd=None, *, windows: bool = WINDOWS):
    """What to hand ``subprocess`` for ``argv``: :func:`command`'s list; on Windows, for an MSYS
    program, the command line as one string in MSYS's quoting (:func:`msys_quote`), so that every
    argument arrives as given."""
    resolved = command(argv, cwd, windows=windows)
    if windows and resolved and is_msys(resolved[0]):
        return " ".join(msys_quote(arg) for arg in resolved)
    return resolved


def split_env(argv: list[str], env: dict | None, *, windows: bool = WINDOWS) -> tuple[list[str], dict | None]:
    """A leading ``env NAME=VALUE … COMMAND`` taken apart on Windows: the variables set in a copy of
    ``env`` (``os.environ`` when ``None``) and the command left, so that no MSYS ``env.exe`` stands
    between the runner and the program. Anything else, and every platform but Windows, unchanged."""
    if not windows or not argv or argv[0] != "env":
        return argv, env
    rest = argv[1:]
    assigned = {}
    while rest and ASSIGNMENT.match(rest[0]):
        key, _, value = rest[0].partition("=")
        assigned[key] = value
        rest = rest[1:]
    if not rest:
        return argv, env
    merged = dict(os.environ if env is None else env)
    merged.update(assigned)
    return rest, merged


# --- Windows: the job --------------------------------------------------------------------------

class _Win32:
    """The kernel32 functions a job needs, loaded on first use (Windows only)."""
    _loaded = None

    CREATE_SUSPENDED = 0x00000004
    TH32CS_SNAPTHREAD = 0x00000004
    THREAD_SUSPEND_RESUME = 0x0002
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x00002000
    JOB_OBJECT_BASIC_ACCOUNTING = 1
    JOB_OBJECT_EXTENDED_LIMIT = 9

    @classmethod
    def load(cls):
        if cls._loaded is not None:
            return cls._loaded
        import ctypes
        from ctypes import wintypes as wt

        class IoCounters(ctypes.Structure):
            _fields_ = [(name, ctypes.c_ulonglong) for name in (
                "ReadOperationCount", "WriteOperationCount", "OtherOperationCount",
                "ReadTransferCount", "WriteTransferCount", "OtherTransferCount")]

        class BasicLimit(ctypes.Structure):
            _fields_ = [("PerProcessUserTimeLimit", ctypes.c_longlong), ("PerJobUserTimeLimit", ctypes.c_longlong),
                        ("LimitFlags", wt.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                        ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wt.DWORD),
                        ("Affinity", ctypes.c_size_t), ("PriorityClass", wt.DWORD),
                        ("SchedulingClass", wt.DWORD)]

        class ExtendedLimit(ctypes.Structure):
            _fields_ = [("BasicLimitInformation", BasicLimit), ("IoInfo", IoCounters),
                        ("ProcessMemoryLimit", ctypes.c_size_t), ("JobMemoryLimit", ctypes.c_size_t),
                        ("PeakProcessMemoryUsed", ctypes.c_size_t), ("PeakJobMemoryUsed", ctypes.c_size_t)]

        class Accounting(ctypes.Structure):
            _fields_ = [("TotalUserTime", ctypes.c_longlong), ("TotalKernelTime", ctypes.c_longlong),
                        ("ThisPeriodTotalUserTime", ctypes.c_longlong),
                        ("ThisPeriodTotalKernelTime", ctypes.c_longlong), ("TotalPageFaultCount", wt.DWORD),
                        ("TotalProcesses", wt.DWORD), ("ActiveProcesses", wt.DWORD),
                        ("TotalTerminatedProcesses", wt.DWORD)]

        class ThreadEntry(ctypes.Structure):
            _fields_ = [("dwSize", wt.DWORD), ("cntUsage", wt.DWORD), ("th32ThreadID", wt.DWORD),
                        ("th32OwnerProcessID", wt.DWORD), ("tpBasePri", wt.LONG), ("tpDeltaPri", wt.LONG),
                        ("dwFlags", wt.DWORD)]

        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.CreateJobObjectW.argtypes = [ctypes.c_void_p, wt.LPCWSTR]
        k32.CreateJobObjectW.restype = wt.HANDLE
        k32.SetInformationJobObject.argtypes = [wt.HANDLE, ctypes.c_int, ctypes.c_void_p, wt.DWORD]
        k32.SetInformationJobObject.restype = wt.BOOL
        k32.QueryInformationJobObject.argtypes = [wt.HANDLE, ctypes.c_int, ctypes.c_void_p, wt.DWORD,
                                                  ctypes.POINTER(wt.DWORD)]
        k32.QueryInformationJobObject.restype = wt.BOOL
        k32.AssignProcessToJobObject.argtypes = [wt.HANDLE, wt.HANDLE]
        k32.AssignProcessToJobObject.restype = wt.BOOL
        k32.TerminateJobObject.argtypes = [wt.HANDLE, wt.UINT]
        k32.TerminateJobObject.restype = wt.BOOL
        k32.CloseHandle.argtypes = [wt.HANDLE]
        k32.CloseHandle.restype = wt.BOOL
        k32.CreateToolhelp32Snapshot.argtypes = [wt.DWORD, wt.DWORD]
        k32.CreateToolhelp32Snapshot.restype = wt.HANDLE
        k32.Thread32First.argtypes = [wt.HANDLE, ctypes.POINTER(ThreadEntry)]
        k32.Thread32First.restype = wt.BOOL
        k32.Thread32Next.argtypes = [wt.HANDLE, ctypes.POINTER(ThreadEntry)]
        k32.Thread32Next.restype = wt.BOOL
        k32.OpenThread.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
        k32.OpenThread.restype = wt.HANDLE
        k32.ResumeThread.argtypes = [wt.HANDLE]
        k32.ResumeThread.restype = wt.DWORD
        cls._loaded = (ctypes, k32, ExtendedLimit, Accounting, ThreadEntry)
        return cls._loaded


class Job:
    """A Windows Job Object with kill-on-close (ADR-024 C.2, item 1): every process it holds, and
    every process those start, ends with :meth:`terminate` or when its last handle closes."""

    def __init__(self) -> None:
        ctypes, k32, ExtendedLimit, _, _ = _Win32.load()
        handle = k32.CreateJobObjectW(None, None)
        if not handle:
            raise OSError(ctypes.get_last_error(), "CreateJobObjectW failed")
        self.handle = handle
        info = ExtendedLimit()
        info.BasicLimitInformation.LimitFlags = _Win32.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if not k32.SetInformationJobObject(handle, _Win32.JOB_OBJECT_EXTENDED_LIMIT, ctypes.byref(info),
                                           ctypes.sizeof(info)):
            error = ctypes.get_last_error()
            self.close()
            raise OSError(error, "SetInformationJobObject failed")

    def assign(self, process_handle: int) -> None:
        ctypes, k32, _, _, _ = _Win32.load()
        if not k32.AssignProcessToJobObject(self.handle, process_handle):
            raise OSError(ctypes.get_last_error(), "AssignProcessToJobObject failed")

    def terminate(self, code: int = 1) -> None:
        if self.handle:
            _, k32, _, _, _ = _Win32.load()
            k32.TerminateJobObject(self.handle, code)

    def active(self) -> int:
        """How many processes the job holds now."""
        if not self.handle:
            return 0
        ctypes, k32, _, Accounting, _ = _Win32.load()
        info = Accounting()
        if not k32.QueryInformationJobObject(self.handle, _Win32.JOB_OBJECT_BASIC_ACCOUNTING, ctypes.byref(info),
                                             ctypes.sizeof(info), None):
            return 0
        return int(info.ActiveProcesses)

    def peak_bytes(self) -> int | None:
        """The job's peak committed memory, every process it held summed (its accounting)."""
        if not self.handle:
            return None
        ctypes, k32, ExtendedLimit, _, _ = _Win32.load()
        info = ExtendedLimit()
        if not k32.QueryInformationJobObject(self.handle, _Win32.JOB_OBJECT_EXTENDED_LIMIT, ctypes.byref(info),
                                             ctypes.sizeof(info), None):
            return None
        return int(info.PeakJobMemoryUsed)

    def close(self) -> None:
        if self.handle:
            _, k32, _, _, _ = _Win32.load()
            k32.CloseHandle(self.handle)
            self.handle = None


def resume_threads(pid: int) -> int:
    """Resumes the threads of a process started suspended (``CREATE_SUSPENDED``), found through a
    Toolhelp snapshot; answers how many."""
    ctypes, k32, _, _, ThreadEntry = _Win32.load()
    snapshot = k32.CreateToolhelp32Snapshot(_Win32.TH32CS_SNAPTHREAD, 0)
    if not snapshot or snapshot == ctypes.c_void_p(-1).value:
        raise OSError(ctypes.get_last_error(), "CreateToolhelp32Snapshot failed")
    resumed = 0
    try:
        entry = ThreadEntry()
        entry.dwSize = ctypes.sizeof(entry)
        more = k32.Thread32First(snapshot, ctypes.byref(entry))
        while more:
            if entry.th32OwnerProcessID == pid:
                thread = k32.OpenThread(_Win32.THREAD_SUSPEND_RESUME, False, entry.th32ThreadID)
                if thread:
                    k32.ResumeThread(thread)
                    k32.CloseHandle(thread)
                    resumed += 1
            more = k32.Thread32Next(snapshot, ctypes.byref(entry))
    finally:
        k32.CloseHandle(snapshot)
    return resumed


# --- Windows: a tree stopped from outside (check.sh's interrupt; slice WS-K88) -------------------

class _Snapshot:
    """The kernel32 functions that read every process's parent and creation time and end a process,
    loaded on first use (Windows only)."""
    _loaded = None

    TH32CS_SNAPPROCESS = 0x00000002
    ERROR_BAD_LENGTH = 24
    PROCESS_TERMINATE = 0x0001
    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000

    @classmethod
    def load(cls):
        if cls._loaded is not None:
            return cls._loaded
        import ctypes
        from ctypes import wintypes as wt

        class ProcessEntry(ctypes.Structure):
            _fields_ = [("dwSize", wt.DWORD), ("cntUsage", wt.DWORD), ("th32ProcessID", wt.DWORD),
                        ("th32DefaultHeapID", ctypes.c_size_t), ("th32ModuleID", wt.DWORD),
                        ("cntThreads", wt.DWORD), ("th32ParentProcessID", wt.DWORD),
                        ("pcPriClassBase", wt.LONG), ("dwFlags", wt.DWORD), ("szExeFile", wt.WCHAR * 260)]

        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.CreateToolhelp32Snapshot.argtypes = [wt.DWORD, wt.DWORD]
        k32.CreateToolhelp32Snapshot.restype = wt.HANDLE
        k32.Process32FirstW.argtypes = [wt.HANDLE, ctypes.POINTER(ProcessEntry)]
        k32.Process32FirstW.restype = wt.BOOL
        k32.Process32NextW.argtypes = [wt.HANDLE, ctypes.POINTER(ProcessEntry)]
        k32.Process32NextW.restype = wt.BOOL
        k32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
        k32.OpenProcess.restype = wt.HANDLE
        times = ctypes.POINTER(ctypes.c_ulonglong)
        k32.GetProcessTimes.argtypes = [wt.HANDLE, times, times, times, times]
        k32.GetProcessTimes.restype = wt.BOOL
        k32.TerminateProcess.argtypes = [wt.HANDLE, wt.UINT]
        k32.TerminateProcess.restype = wt.BOOL
        k32.CloseHandle.argtypes = [wt.HANDLE]
        k32.CloseHandle.restype = wt.BOOL
        cls._loaded = (ctypes, k32, ProcessEntry)
        return cls._loaded


def windows_processes(times_for: set[int] | None = None) -> list[tuple[int, int, str, int | None]]:
    """Every process of the machine from one Toolhelp snapshot: its id, its parent's id as Windows
    recorded it at its start (kept when the parent ends: Windows passes no orphan on), its image's
    name and its creation time in 100 ns units (``None`` where it cannot be read, and for every
    process outside ``times_for`` where that is given)."""
    ctypes, k32, ProcessEntry = _Snapshot.load()
    # A snapshot taken while processes start and end fast can fail with ERROR_BAD_LENGTH, which
    # Windows' documentation says to retry (seen under lane P's load: a run's start time unread).
    for _ in range(50):
        snapshot = k32.CreateToolhelp32Snapshot(_Snapshot.TH32CS_SNAPPROCESS, 0)
        if snapshot and snapshot != ctypes.c_void_p(-1).value:
            break
        error = ctypes.get_last_error()
        if error != _Snapshot.ERROR_BAD_LENGTH:
            raise OSError(error, "CreateToolhelp32Snapshot failed")
        time.sleep(0.01)
    else:
        raise OSError(_Snapshot.ERROR_BAD_LENGTH, "CreateToolhelp32Snapshot failed 50 times")
    rows = []
    try:
        entry = ProcessEntry()
        entry.dwSize = ctypes.sizeof(entry)
        more = k32.Process32FirstW(snapshot, ctypes.byref(entry))
        while more:
            rows.append((int(entry.th32ProcessID), int(entry.th32ParentProcessID), str(entry.szExeFile)))
            more = k32.Process32NextW(snapshot, ctypes.byref(entry))
    finally:
        k32.CloseHandle(snapshot)
    table = []
    for pid, ppid, name in rows:
        created = None
        handle = None if times_for is not None and pid not in times_for else \
            k32.OpenProcess(_Snapshot.PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
        if handle:
            start, end, kernel, user = (ctypes.c_ulonglong() for _ in range(4))
            if k32.GetProcessTimes(handle, ctypes.byref(start), ctypes.byref(end), ctypes.byref(kernel),
                                   ctypes.byref(user)):
                created = int(start.value)
            k32.CloseHandle(handle)
        table.append((pid, ppid, name, created))
    return table


def runs_created(shell: int, runs: list[int]) -> list[tuple[int, int | None]]:
    """Windows: each run's creation time as it starts (slice WS-K88's re-review: ``scripts/check.sh``'s
    side by side records it, so that the interrupt's trap takes a run's orphans only from its own
    start on), read where the run is the child of ``shell`` in one snapshot; ``None`` where it is
    not, or its time cannot be read (the trap then takes nothing by that run's id)."""
    table = {pid: (ppid, c) for pid, ppid, _, c in windows_processes(set(runs))}
    return [(run, table[run][1] if run in table and table[run][0] == shell else None) for run in runs]


def run_arg(text: str) -> tuple[int, int | None, int | None]:
    """A run as ``--stop-below`` takes it: ``PID:CREATED`` (``runs_created``'s), ``PID:?`` or
    ``PID``, the last two of unknown start, each with ``:ENDED`` once the run has ended (the time
    it ended, in creation times' units)."""
    pid, _, rest = text.partition(":")
    created, _, ended = rest.partition(":")
    return int(pid), int(created) if created.isdigit() else None, int(ended) if ended.isdigit() else None


Row = tuple[int, int, str, "int | None"]


def below(table: list[Row], shell: int, runs: list[tuple[int, int | None, int | None]], me: int,
          ended: dict[int, int] | None = None) -> list[tuple[int, str, int]]:
    """The processes of ``table`` (:func:`windows_processes`' rows) that ``shell`` and ``runs`` started,
    by parent ids, each with its creation time: ``shell``'s descendants — a run still running among
    them —, and the children a run left when it ended, found by its id, which Windows leaves in its
    children's rows; never ``shell``, ``me`` or an ancestor of ``me``.

    Windows reuses process ids (slice WS-K88's review, B2), so an id is trusted only with the times
    that tie it to its holder: nothing created before ``shell`` is taken, nor a child created before
    its parent; a run (``(pid, its creation time at its start, the time it ended or None)``,
    :func:`runs_created`, :func:`run_arg`) is taken alive only while its parent is ``shell``, and by
    its id only its children created from the run's own start on and before its end or the id's
    holder now, whichever came first; a run whose start is not known, or an id whose holder's age
    cannot be read, takes nothing by its id.
    ``ended`` (a process id: its creation time) names the processes an earlier round ended
    (:func:`stop_below`), whose children born meanwhile are taken the same way, created after the
    ended process and before its id's new holder. A process whose creation time cannot be read is
    never taken."""
    created = {pid: c for pid, _, _, c in table}
    parent_of = {pid: ppid for pid, ppid, _, _ in table}
    names = {pid: name for pid, _, name, _ in table}
    since = created.get(shell)
    if since is None:
        return []
    children: dict[int, list[int]] = {}
    for pid, ppid, _, _ in table:
        if pid != ppid:
            children.setdefault(ppid, []).append(pid)
    spared, walk = {shell, 0, 4}, me
    while walk in parent_of and walk not in spared:
        spared.add(walk)
        walk = parent_of[walk]
    # The ids whose children are taken, each with the window of creation times a child of its
    # holder then had: (id, not before, before or None). A run's window opens at the run's own start
    # (the re-review: not the shell's, so that the children an unrelated process left that held the
    # id before the run are never taken) and closes at the run's end, where it is known, or at its
    # id's holder now, whichever comes first: an unrelated process that took the freed id after the
    # run, started a child and ended is no holder now, and its child, younger than the run's end, is
    # never taken (the last look's case 6). The holder now: the run itself, still running, which the
    # shell's walk takes with its own (the window is then empty), or a process that got the id
    # since — the shell's own later child among them, whose window still yields the ended run's
    # orphans. A run of unknown start, or a holder whose creation time cannot be read, closes the
    # window: nothing is taken by that id. What stays open: a run that has ended and whose end is
    # not known (check.sh marks it as the run exits, or, killed by a signal, as it is collected),
    # whose window runs to its id's holder now.
    roots: list[tuple[int, int, int | None]] = [(shell, since, None)]
    for run, started, *rest in runs:
        if run in spared or started is None or (run in names and created[run] is None):
            continue
        ends = [at for at in (rest[0] if rest else None, created.get(run)) if at is not None]
        roots.append((run, max(started, since), min(ends) if ends else None))
    for pid, at in (ended or {}).items():
        if pid in spared or (pid in names and created[pid] in (at, None)):
            continue  # still running (the walk finds it where the shell started it), or unknown
        roots.append((pid, max(at, since), created.get(pid)))
    found: list[tuple[int, str, int]] = []
    seen = set(spared)
    todo = list(roots)
    while todo:
        parent, low, high = todo.pop()
        for pid in children.get(parent, []):
            c = created.get(pid)
            if pid in seen or c is None or c < low or (high is not None and c >= high):
                continue
            seen.add(pid)
            found.append((pid, names[pid], c))
            todo.append((pid, c, None))
    return found


def stop_below(shell: int, runs: list[tuple[int, int | None, int | None]],
               rounds: int = 3) -> tuple[list[tuple[int, str]], list[tuple[int, str]]]:
    """Windows: :func:`below` ended, every process of a snapshot before any ends (TerminateProcess:
    a native program has no SIGTERM), in up to ``rounds`` rounds for what started meanwhile, each
    later round seeded with the processes ended before it, so that a child one of them started after
    the snapshot is found by its parent's id; a process is ended only while its handle names the
    creation time the snapshot read (its id not reused since). Answers the processes ended and
    those the last round still found."""
    ctypes, k32, _ = _Snapshot.load()
    ended: dict[int, int] = {}
    names: dict[int, str] = {}
    left: list[tuple[int, str, int]] = []
    for _ in range(rounds):
        left = below(windows_processes(), shell, runs, os.getpid(), ended)
        if not left:
            break
        for pid, name, at in left:
            handle = k32.OpenProcess(_Snapshot.PROCESS_TERMINATE | _Snapshot.PROCESS_QUERY_LIMITED_INFORMATION,
                                     False, pid)
            if not handle:
                continue
            start, end, kernel, user = (ctypes.c_ulonglong() for _ in range(4))
            if (k32.GetProcessTimes(handle, ctypes.byref(start), ctypes.byref(end), ctypes.byref(kernel),
                                    ctypes.byref(user))
                    and int(start.value) == at and k32.TerminateProcess(handle, 1)):
                ended[pid] = at
                names[pid] = name
            k32.CloseHandle(handle)
        time.sleep(0.3)
    else:
        left = below(windows_processes(), shell, runs, os.getpid(), ended)
    return [(pid, names[pid]) for pid in ended], [(pid, name) for pid, name, _ in left]


# --- the tree ------------------------------------------------------------------------------------

class Tree:
    """A command and everything it starts (module documentation)."""

    def __init__(self, proc: subprocess.Popen, job: Job | None = None) -> None:
        self.proc = proc
        self.job = job

    @classmethod
    def start(cls, argv, *, cwd=None, env=None, stdin=None, stdout=None, stderr=None) -> "Tree":
        """Starts ``argv`` (resolved by :func:`command`) as a tree; raises ``OSError`` (a missing
        program among them) as ``subprocess.Popen`` does."""
        argv, env = split_env([str(a) for a in argv], env)
        if not WINDOWS:
            proc = subprocess.Popen(command(argv, cwd), cwd=cwd, env=env, stdin=stdin, stdout=stdout,
                                    stderr=stderr, start_new_session=True)
            return cls(proc)
        job = Job()
        try:
            proc = subprocess.Popen(args(argv, cwd), cwd=cwd, env=env, stdin=stdin, stdout=stdout, stderr=stderr,
                                    creationflags=_Win32.CREATE_SUSPENDED)
        except BaseException:
            job.close()
            raise
        try:
            job.assign(int(proc._handle))  # noqa: SLF001 — Popen keeps the process handle there
            resume_threads(proc.pid)
        except BaseException:
            proc.kill()
            proc.wait()
            job.close()
            raise
        return cls(proc, job)

    @property
    def pid(self) -> int:
        return self.proc.pid

    @property
    def returncode(self) -> int | None:
        return self.proc.returncode

    @property
    def stdin(self):
        return self.proc.stdin

    @property
    def stdout(self):
        return self.proc.stdout

    @property
    def stderr(self):
        return self.proc.stderr

    def poll(self) -> int | None:
        return self.proc.poll()

    def wait(self, timeout: float | None = None) -> int:
        return self.proc.wait(timeout=timeout)

    def stop(self, grace: float = 5.0) -> None:
        """Stops the whole tree: on POSIX TERM to its group, KILL after ``grace`` seconds; on Windows
        the job terminated, every process it holds ended (Windows has no TERM to ask first: a
        server is asked to stop by its stop line before)."""
        if self.job is not None:
            self.job.terminate(1)
            try:
                self.proc.wait(timeout=max(grace, 5.0))
            except subprocess.TimeoutExpired:
                pass
            deadline = time.monotonic() + max(grace, 5.0)
            while self.job.active() and time.monotonic() < deadline:
                time.sleep(0.05)
            return
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(self.proc.pid, sig)
            except (ProcessLookupError, PermissionError):
                return
            try:
                self.proc.wait(timeout=grace)
                return
            except subprocess.TimeoutExpired:
                continue

    def peak_bytes(self) -> int | None:
        """The tree's peak committed memory (Windows; the job's accounting), ``None`` on POSIX."""
        return self.job.peak_bytes() if self.job is not None else None

    def close(self) -> None:
        """Closes the pipes to the tree and releases its job (Windows): a process of the tree still
        running ends with it."""
        for stream in (self.proc.stdin, self.proc.stdout, self.proc.stderr):
            if stream is not None:
                try:
                    stream.close()
                except OSError:
                    pass
        if self.job is not None:
            self.job.close()


class LineReader:
    """A child's output read on a thread of its own, line by line (ADR-024 C.2, item 1: a selector
    takes no pipe on Windows); the thread drains the pipe to its end, so the child never blocks on
    a full pipe."""

    def __init__(self, stream) -> None:
        self._lines: queue.Queue = queue.Queue()
        self._ended = False
        self._thread = threading.Thread(target=self._pump, args=(stream,), daemon=True)
        self._thread.start()

    def _pump(self, stream) -> None:
        try:
            for line in iter(stream.readline, b""):
                self._lines.put(line)
        except (OSError, ValueError):
            pass
        finally:
            self._lines.put(None)

    @property
    def ended(self) -> bool:
        """Whether the output has ended (its end read by :meth:`readline`, or met by
        :meth:`rest`)."""
        return self._ended

    def readline(self, deadline: float) -> bytes:
        """The next line before the ``time.monotonic()`` deadline, its newline kept — the last one
        without, where the output ends without one —; ``b""`` at the output's end (:attr:`ended`)
        or at the deadline."""
        if self._ended:
            return b""
        try:
            line = self._lines.get(timeout=max(0.0, deadline - time.monotonic()))
        except queue.Empty:
            return b""
        if line is None:
            self._ended = True
            return b""
        if not line.endswith(b"\n"):
            self._ended = True  # a line without its newline comes only at the output's end
        return line

    def rest(self, timeout: float = 5.0) -> bytes:
        """What the child wrote after the lines read, once its output has ended (waiting at most
        ``timeout`` seconds for that)."""
        self._thread.join(timeout)
        chunks = []
        while not self._ended:
            try:
                item = self._lines.get_nowait()
            except queue.Empty:
                break
            if item is None:
                self._ended = True
                break
            chunks.append(item)
        return b"".join(chunks)


# --- the command line ----------------------------------------------------------------------------

def exit_status(code: int | None) -> tuple[int, str]:
    """A status for the shell and its words for the report: a POSIX signal 128 + its number, a
    Windows status beyond 255 (an exception code) 255 with the code in hexadecimal."""
    if code is None:
        return 1, "unknown"
    if code < 0:
        return 128 - code, f"{128 - code} (signal {-code})"
    if code > 255:
        return 255, f"{code:#010x}"
    return code, str(code)


def _posix_run(argv: list[str], log, limit: float, grace: float, name: str) -> tuple[int, bool, int | None]:
    """Runs ``argv`` in a process group of its own under ``limit`` (POSIX): ``(status, timed out,
    peak resident bytes)``, the peak from ``wait4`` (bytes on macOS, KiB on Linux)."""
    proc = subprocess.Popen(argv, stdout=log, stderr=log, process_group=0)
    result: dict = {}

    def reap() -> None:
        _, status, usage = os.wait4(proc.pid, 0)
        result["status"] = os.waitstatus_to_exitcode(status)
        result["maxrss"] = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)

    def on_signal(signum, frame):  # the runner stopped: its tree with it
        stop_group()
        raise SystemExit(128 + signum)

    def stop_group() -> None:
        # As the gates' perl runner: TERM to the group, then KILL to what is left of it.
        try:
            os.killpg(proc.pid, signal.SIGTERM)
        except (ProcessLookupError, PermissionError):
            return
        reaper.join(grace)
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass

    reaper = threading.Thread(target=reap, daemon=True)
    reaper.start()
    previous = {sig: signal.signal(sig, on_signal) for sig in (signal.SIGTERM, signal.SIGINT)}
    try:
        reaper.join(limit)
        timed_out = reaper.is_alive()
        if timed_out:
            say(log, f"{name}: the limit of {limit:g} s passed; stopping the step")
            stop_group()
            reaper.join()
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    proc.returncode = result.get("status", -signal.SIGKILL)
    return proc.returncode, timed_out, result.get("maxrss")


def _windows_run(argv: list[str], log, limit: float, name: str) -> tuple[int, bool, int | None]:
    """Runs ``argv`` as a job under ``limit`` (Windows): ``(status, timed out, peak committed
    bytes)``."""
    tree = Tree.start(argv, stdout=log, stderr=log)
    try:
        try:
            status = tree.wait(timeout=limit)
            timed_out = False
        except subprocess.TimeoutExpired:
            say(log, f"{name}: the limit of {limit:g} s passed; stopping the step")
            tree.stop()
            status, timed_out = LIMIT_STATUS, True
        return status, timed_out, tree.peak_bytes()
    finally:
        tree.close()


def say(log, text: str) -> None:
    """A line of the runner's own, into the log (at its end) or onto standard error."""
    if log is None:
        print(text, file=sys.stderr, flush=True)
        return
    log.seek(0, os.SEEK_END)
    log.write((text + "\n").encode())
    log.flush()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Run a command as a process tree under a wall-clock limit: a process group on POSIX, "
                    "a Job Object on Windows (ADR-024 C.2, item 1).")
    parser.add_argument("--limit", type=float, metavar="S",
                        help="stop the tree after S seconds and exit 124")
    parser.add_argument("--stop-below", nargs="+", metavar="PID",
                        help="Windows: end the processes the first PID (a shell, spared) and the runs after it "
                             "(PID:CREATED, --created's) started")
    parser.add_argument("--created", type=int, nargs="+", metavar="PID",
                        help="Windows: print PID:CREATED for each PID after the first (a shell) that is its "
                             "child, PID:? otherwise")
    parser.add_argument("--log", metavar="FILE",
                        help="the command's standard output and error (truncated), and the runner's report")
    parser.add_argument("--name", default="proctree", help="the name the limit's message begins with")
    parser.add_argument("--grace", type=float, default=5.0, metavar="S",
                        help="POSIX: KILL this long after TERM (default 5)")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    if args.created:
        if not WINDOWS:
            parser.error("--created reads the Windows process tree: Windows only")
        runs = runs_created(args.created[0], args.created[1:])
        print(" ".join(f"{pid}:{'?' if at is None else at}" for pid, at in runs))
        return 0
    if args.stop_below:
        if not WINDOWS:
            parser.error("--stop-below reads the Windows process tree: Windows only")
        try:
            shell, runs = int(args.stop_below[0]), [run_arg(a) for a in args.stop_below[1:]]
        except ValueError:
            parser.error("--stop-below takes a shell's PID, then PID:CREATED[:ENDED], PID:? or PID")
        ended, left = stop_below(shell, runs)
        counts: dict[str, int] = {}
        for _, name in ended:
            counts[name] = counts.get(name, 0) + 1
        shown = ", ".join(f"{n} {name}" for name, n in sorted(counts.items())) or "none"
        print(f"proctree: ended {len(ended)} processes below {shell}: {shown}", file=sys.stderr)
        if left:
            print(f"proctree: still running: {' '.join(f'{pid} {name}' for pid, name in left)}", file=sys.stderr)
            return 1
        return 0
    if args.limit is None:
        parser.error("--limit is required with a command")
    words = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not words:
        parser.error("no command after --")
    log = open(args.log, "wb") if args.log else None
    started = time.monotonic()
    try:
        if WINDOWS:
            status, timed_out, peak = _windows_run(words, log, args.limit, args.name)
        else:
            status, timed_out, peak = _posix_run(words, log, args.limit, args.grace, args.name)
    except OSError as error:
        say(log, f"{args.name}: cannot start {words[0]}: {error.strerror or error}")
        if log is not None:
            log.close()
        return 127
    elapsed = time.monotonic() - started
    shell_status, shown = exit_status(status)
    if timed_out:
        shell_status, shown = LIMIT_STATUS, f"{LIMIT_STATUS} (the limit)"
    if log is not None:
        what = ("the tree's committed memory at its peak, its Job Object's" if WINDOWS
                else "the largest process's peak resident size, wait4's")
        peak_text = f"{peak // 1048576} MB ({what})" if peak is not None else "not read"
        say(log, f"proctree: peak memory {peak_text}; exit status {shown} after {elapsed:.1f} s")
        log.close()
    return shell_status


if __name__ == "__main__":
    sys.exit(main())
