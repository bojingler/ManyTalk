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

runs COMMAND as a tree — its standard output and error into FILE (truncated), else inherited —,
stops the tree when S seconds have passed (``NAME: the limit of S s passed; stopping the step``,
exit status 124, as the gates' perl runner does), and with ``--log`` appends ``proctree: peak
memory N MB (…); exit status E after T s`` to FILE: the tree's peak committed memory on Windows
(the job's), the largest process's peak resident size on POSIX (``wait4``). The exit status is the
command's, 128 + the signal for one a signal ended, and 255 for a Windows status beyond 255 (an
exception code, named in hexadecimal in the report). A TERM or an interrupt to the runner stops the
tree first (POSIX; on Windows the job's kill-on-close does).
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
    parser.add_argument("--limit", type=float, required=True, metavar="S",
                        help="stop the tree after S seconds and exit 124")
    parser.add_argument("--log", metavar="FILE",
                        help="the command's standard output and error (truncated), and the runner's report")
    parser.add_argument("--name", default="proctree", help="the name the limit's message begins with")
    parser.add_argument("--grace", type=float, default=5.0, metavar="S",
                        help="POSIX: KILL this long after TERM (default 5)")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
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
