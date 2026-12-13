"""Tests for tools/proctree.py, a command run as a process tree (ADR-024 C.2, item 1; slice
WS-N1.2): the program a command names on Windows — checked on every platform through the
function's platform switch: ``python3`` this interpreter, a bare name ``PATH``'s and never
``System32``'s, a path with ``PATHEXT``'s extensions against the command's directory, a ``#!``
script under its interpreter, ``env NAME=VALUE`` taken apart —, unchanged on POSIX; the tree
stopped whole, a grandchild with it; a pipe read on a thread of its own; and the command line, the
gates' step runner in their Windows branch: the status passed through, the log and the report with
the peak, the limit's message and status 124, a program that does not exist."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from pathlib import Path

from helpers import TOOLS

import proctree

SCRIPT = TOOLS / "proctree.py"
WINDOWS = os.name == "nt"


def alive(pid: int) -> bool:
    """Whether process ``pid`` still runs (never signalling it: on Windows ``os.kill`` terminates)."""
    if WINDOWS:
        import ctypes
        from ctypes import wintypes as wt
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.OpenProcess.restype = wt.HANDLE
        k32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
        handle = k32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not handle:
            return False
        code = wt.DWORD()
        k32.GetExitCodeProcess(handle, ctypes.byref(code))
        k32.CloseHandle(handle)
        return code.value == 259  # STILL_ACTIVE
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    # A zombie (exited, not yet reaped by its parent) counts as gone.
    status = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(status) and not status.startswith("Z")


def gone_within(pid: int, seconds: float) -> bool:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if not alive(pid):
            return True
        time.sleep(0.1)
    return not alive(pid)


class CommandTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        # PATH's programs, as shutil.which would find them on Windows.
        self.found = {"bash": r"C:\Program Files\Git\usr\bin\bash.exe", "sh": r"C:\Program Files\Git\usr\bin\sh.exe",
                      "cargo": r"C:\Users\x\.cargo\bin\cargo.exe"}

    def find(self, name: str) -> str:
        return sys.executable if proctree.PYTHON.fullmatch(name) else self.found.get(name, name)

    def windows(self, argv, cwd=None) -> list[str]:
        return proctree.command(argv, cwd or self.root, windows=True, find=self.find)

    def write(self, rel: str, text: str) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        return path

    def test_posix_runs_the_command_as_given(self):
        argv = ["bash", "-c", "true", "target/release/manytalk", "python3"]
        self.assertEqual(proctree.command(argv, windows=False), argv)

    def test_bare_names_are_paths_programs_and_python_is_this_one(self):
        self.assertEqual(self.windows(["bash", "-c", "echo"]), [self.found["bash"], "-c", "echo"])
        self.assertEqual(self.windows(["python3", "-B", "tools/x.py"]), [sys.executable, "-B", "tools/x.py"])
        self.assertEqual(self.windows(["python", "-V"])[0], sys.executable)
        self.assertEqual(self.windows(["cargo", "test"])[0], self.found["cargo"])
        # Nothing found: the name stays, and Popen reports it missing as on POSIX.
        self.assertEqual(self.windows(["no-such-program"]), ["no-such-program"])
        # On Windows itself, a bare bash is never System32's (WSL's).
        if WINDOWS:
            self.assertNotIn("system32", proctree.which("bash").lower())
            self.assertEqual(proctree.which("python3"), sys.executable)

    def test_a_path_takes_pathext_against_the_commands_directory(self):
        exe = self.write("target/release/manytalk.exe", "MZ")
        self.assertEqual(self.windows(["target/release/manytalk", "serve"]), [str(exe), "serve"])
        self.assertEqual(self.windows(["./target/release/manytalk.exe", "--version"])[1:], ["--version"])
        # A path that names nothing under the command's directory stays a path there, never one
        # CreateProcess would look up in this process's directory (slice WS-N2.1).
        self.assertEqual(self.windows(["target/release/absent", "x"]),
                         [str(self.root / "target" / "release" / "absent"), "x"])

    def test_a_script_runs_under_its_interpreter(self):
        cases = {
            "#!/usr/bin/env python3\nprint(1)\n": [sys.executable],
            "#!/usr/bin/python3 -u\n": [sys.executable, "-u"],
            "#!/bin/sh\necho stub\n": [self.found["sh"]],
            "#!/usr/bin/env bash\n": [self.found["bash"]],
            f"#!{sys.executable}\n": [sys.executable],
        }
        for text, interpreter in cases.items():
            with self.subTest(shebang=text.splitlines()[0]):
                script = self.write("bin/manytalk", text)
                self.assertEqual(self.windows(["bin/manytalk", "serve", "--port", "0"]),
                                 [*interpreter, script.as_posix(), "serve", "--port", "0"])
        # A file without #! is no script.
        self.write("bin/plain", "echo no shebang\n")
        self.assertEqual(self.windows(["bin/plain"]), [str(self.root / "bin" / "plain")])

    def test_an_msys_programs_command_line_is_quoted_its_way(self):
        # MSYS globs an argument a native program passes unquoted and collapses a doubled backslash
        # inside quotes: every argument in quotes, every backslash doubled, every quote escaped.
        self.assertEqual(proctree.msys_quote('a\\b"c'), '"a\\\\b\\"c"')
        self.assertEqual(proctree.msys_quote(""), '""')
        self.assertEqual(proctree.args(["bash", "-c", "x"], windows=False), ["bash", "-c", "x"])
        # A program that is no MSYS program keeps its argument list.
        self.assertFalse(proctree.is_msys(sys.executable))

    @unittest.skipUnless(WINDOWS, "Windows: Git Bash's bash is an MSYS program")
    def test_every_argument_reaches_git_bash_as_given(self):
        bash = proctree.which("bash")
        self.assertTrue(proctree.is_msys(bash), bash)
        self.assertFalse(proctree.is_msys(sys.executable))
        cases = ['s/token=[^\\s&"\\x27<>\\\\]+/token=\\xe2\\x80\\xa6/g', "a*b?c", "C:\\Users\\x\\y z\\", "",
                 '"quoted"', "{a,b}", "line\nbreak", "C:/a/x.json,C:/a/y.json", "\\\\server\\share"]
        program = 'for a in "$@"; do printf "%s\\0" "$a"; done'
        result = subprocess.run(proctree.args([bash, "-c", program, "x", *cases]), capture_output=True)
        self.assertEqual(result.stdout.decode().split("\0")[:-1], cases)

    def test_env_is_taken_apart_on_windows_only(self):
        argv = ["env", "MT_RESULTS=C:/x/rust.json", "MT_SOAK_SEEDS=7", "cargo", "test"]
        rest, env = proctree.split_env(argv, {"PATH": "p"}, windows=True)
        self.assertEqual(rest, ["cargo", "test"])
        self.assertEqual(env, {"PATH": "p", "MT_RESULTS": "C:/x/rust.json", "MT_SOAK_SEEDS": "7"})
        self.assertEqual(proctree.split_env(argv, None, windows=False), (argv, None))
        self.assertEqual(proctree.split_env(["env"], None, windows=True), (["env"], None))


class TreeTests(unittest.TestCase):
    def test_stopping_the_tree_stops_a_grandchild(self):
        child = textwrap.dedent("""
            import subprocess, sys, time
            grand = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
            print(grand.pid, flush=True)
            time.sleep(60)
        """)
        tree = proctree.Tree.start([sys.executable, "-c", child], stdout=subprocess.PIPE)
        try:
            reader = proctree.LineReader(tree.stdout)
            line = reader.readline(time.monotonic() + 30)
            self.assertRegex(line, rb"^\d+\s*$")
            grandchild = int(line)
            self.assertTrue(alive(grandchild))
            tree.stop(grace=2.0)
            self.assertIsNotNone(tree.returncode)
            self.assertTrue(gone_within(grandchild, 10), "the grandchild outlived its tree")
        finally:
            if tree.poll() is None:
                tree.stop(grace=1.0)
            tree.close()

    def test_a_pipe_is_read_line_by_line_with_a_deadline(self):
        tree = proctree.Tree.start([sys.executable, "-c",
                                    "import sys, time; print('first', flush=True); time.sleep(1.5); print('second')"],
                                   stdout=subprocess.PIPE)
        try:
            reader = proctree.LineReader(tree.stdout)
            self.assertEqual(reader.readline(time.monotonic() + 30).strip(), b"first")
            self.assertEqual(reader.readline(time.monotonic() + 0.2), b"", "the deadline passes first")
            tree.wait(timeout=30)
            self.assertEqual(reader.rest().strip(), b"second")
            self.assertEqual(reader.readline(time.monotonic() + 1), b"")
        finally:
            tree.close()


class StopBelowTests(unittest.TestCase):
    """``--stop-below`` (slice WS-K88: check.sh's interrupt on Windows): the processes a shell and
    its runs started, read from a made-up snapshot on every platform, Windows' reused ids among
    them (the slice's review, B2 and S1, and its re-review: a run's window from its own start)."""

    # pid, parent, name, creation: the wrapper 10 started the check's shell 20 (created at 100); a
    # lane's shell 30 (started at 105) ended and left its cargo 31, whose rustc 32 runs on; lane 40
    # (started at 110) runs a test binary 41; the runner 50 (this tool) under the shell; an older
    # process 60 whose parent id is a reused 31; 70 an unrelated process; 4 the system's; 33 a child
    # whose time cannot be read.
    TABLE = [(10, 1, "bash.exe", 90), (20, 10, "bash.exe", 100), (31, 30, "cargo.exe", 120),
             (32, 31, "rustc.exe", 130), (40, 20, "bash.exe", 110), (41, 40, "frozen.exe", 140),
             (50, 20, "python.exe", 200), (60, 31, "old.exe", 50), (70, 1, "other.exe", 150),
             (4, 0, "System", None), (33, 32, "late.exe", None)]
    RUNS = [(30, 105), (40, 110)]

    def pids(self, table, runs, ended=None) -> list[int]:
        return sorted(pid for pid, _, _ in proctree.below(table, 20, runs, me=50, ended=ended))

    def test_the_shell_and_the_runs_descendants_and_nothing_else(self):
        found = {pid: (name, at) for pid, name, at in proctree.below(self.TABLE, 20, self.RUNS, me=50)}
        self.assertEqual(sorted(found), [31, 32, 40, 41])
        self.assertEqual(found[31], ("cargo.exe", 120))
        # Never the shell, the runner or its ancestors (the wrapper), nothing older than the shell
        # (60, a reused parent id), nothing that is no one's descendant, nothing unread.
        for spared in (10, 20, 50, 60, 70, 4, 33):
            self.assertNotIn(spared, found)
        # Without runs, the shell's descendants: a live run (40, the shell's child) among them.
        self.assertEqual(self.pids(self.TABLE, []), [40, 41])
        self.assertEqual(self.pids(self.TABLE, [(0, 1), (4, 1), (20, 100), (50, 200)]), [40, 41])
        self.assertEqual(proctree.below(self.TABLE, 99, self.RUNS, me=50), [], "no shell, nothing")

    def test_a_reused_run_id_is_never_taken_and_its_orphans_are(self):
        # The review's B2: lane 30 ended and Windows gave its id to notepad (300, an unrelated
        # parent), which started a child of its own: the orphans of 30 (older than notepad) are
        # taken, notepad and its child never.
        table = [*self.TABLE, (30, 7, "notepad.exe", 300), (34, 30, "notepad-child.exe", 310)]
        self.assertEqual(self.pids(table, self.RUNS), [31, 32, 40, 41])
        # The id held now by a process whose parent is not the shell is no run: held by the test
        # binary's child, it is taken as that child, and the ended run's orphans by their times;
        # held by an unrelated process, that process never.
        table = [*self.TABLE, (30, 41, "helper.exe", 160)]
        self.assertEqual(self.pids(table, [(30, 105)]), [30, 31, 32, 40, 41])
        table = [*self.TABLE, (30, 70, "helper.exe", 160)]
        self.assertEqual(self.pids(table, [(30, 105)]), [31, 32, 40, 41])
        # The re-review's nits: a holder whose creation time cannot be read closes the id's window
        # (its child is not taken, nor the old orphans); the shell's own later child holding the
        # id is taken as the shell's, and the ended run's orphans (older than it) by the window.
        table = [*self.TABLE, (30, 70, "protected.exe", None), (34, 30, "kid.exe", 170)]
        self.assertEqual(self.pids(table, [(30, 105)]), [40, 41])
        table = [*self.TABLE, (30, 20, "bash.exe", 180), (34, 30, "kid.exe", 190)]
        self.assertEqual(self.pids(table, [(30, 105)]), [30, 31, 32, 34, 40, 41])

    def test_a_runs_window_opens_at_its_own_start(self):
        # Main's 15:06: an unrelated process held the id 30 after the shell's start (100) and
        # before the run's (105) and left a child 37 (created at 102) that runs on: never taken,
        # where a window from the shell's start took it; the run's own orphans are. A run whose
        # start is not known (check.sh read none) takes nothing by its id.
        table = [*self.TABLE, (37, 30, "unrelated-child.exe", 102)]
        self.assertEqual(self.pids(table, [(30, 105)]), [31, 32, 40, 41])
        self.assertEqual(self.pids(table, [(30, None), (40, None)]), [40, 41])
        self.assertEqual([proctree.run_arg(a) for a in ("30:105", "30:?", "30", "30:105:200", "30:?:200")],
                         [(30, 105, None), (30, None, None), (30, None, None), (30, 105, 200), (30, None, 200)])

    def test_a_runs_window_closes_at_its_end(self):
        # The last look's case 6: run 30 (started at 105) ended at 200 leaving its cargo 31 and
        # rustc 32 (120, 130); a short-lived unrelated launcher then took the freed id 30, started a
        # child 44 at 310 and ended, so the id is free again. With the run's end known, 44 (younger
        # than it) is never taken and the orphans are; without it, the window runs on and takes 44.
        table = [*self.TABLE, (44, 30, "launched.exe", 310)]
        self.assertEqual(self.pids(table, [(30, 105, 200), (40, 110, None)]), [31, 32, 40, 41])
        self.assertEqual(self.pids(table, [(30, 105, None)]), [31, 32, 40, 41, 44])
        # The holder now closes the window where it came before the end mark (a mark made late).
        table = [*self.TABLE, (30, 70, "other.exe", 150), (34, 30, "its-child.exe", 160)]
        self.assertEqual(self.pids(table, [(30, 105, 400)]), [31, 32, 40, 41])

    def test_a_later_round_finds_the_children_of_what_an_earlier_one_ended(self):
        # S1: round 1 ended cargo 31 (created at 120); it had started a linker 35 meanwhile, which
        # names it as its parent. With 31 gone, the shell's walk cannot reach 35; the ended list
        # does. Its id reused by a later process (500) bounds the window.
        table = [row for row in self.TABLE if row[0] not in (31, 32)] + [(35, 31, "link.exe", 125)]
        self.assertEqual(self.pids(table, []), [40, 41])
        self.assertEqual(self.pids(table, [], ended={31: 120}), [35, 40, 41])
        reused = [*table, (31, 70, "other2.exe", 500), (36, 31, "other2-child.exe", 510)]
        self.assertEqual(self.pids(reused, [], ended={31: 120}), [35, 40, 41])

    def test_the_option_is_windows_only_and_a_command_needs_its_limit(self):
        if WINDOWS:
            self.skipTest("POSIX's refusal")
        result = subprocess.run([sys.executable, "-B", str(SCRIPT), "--stop-below", "1"], capture_output=True,
                                text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("Windows only", result.stderr)
        result = subprocess.run([sys.executable, "-B", str(SCRIPT), "--", "true"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("--limit is required", result.stderr)


class CommandLineTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.log = Path(tmp.name) / "step.log"

    def runner(self, *argv: str, timeout: float = 60) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, "-B", str(SCRIPT), *argv], capture_output=True, text=True,
                              timeout=timeout)

    def test_the_status_the_log_and_the_report(self):
        program = "import sys; x = bytearray(40 << 20); print('out'); print('err', file=sys.stderr); sys.exit(3)"
        result = self.runner("--limit", "60", "--log", str(self.log), "--", sys.executable, "-c", program)
        self.assertEqual(result.returncode, 3, result.stderr)
        log = self.log.read_text(encoding="utf-8")
        self.assertIn("out", log)
        self.assertIn("err", log)
        report = re.search(r"^proctree: peak memory (\d+) MB \(.*\); exit status 3 after [\d.]+ s$", log, re.MULTILINE)
        self.assertIsNotNone(report, log)
        self.assertGreaterEqual(int(report.group(1)), 40)
        self.assertTrue(log.rstrip("\n").splitlines()[-1].startswith("proctree: peak memory"))

    def test_the_limit_stops_the_tree_with_status_124(self):
        child = ("import subprocess, sys, time; "
                 "g = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)']); "
                 "print('grandchild', g.pid, flush=True); time.sleep(60)")
        started = time.monotonic()
        result = self.runner("--name", "test-gate", "--limit", "2", "--grace", "1", "--log", str(self.log), "--",
                             sys.executable, "-c", child)
        self.assertEqual(result.returncode, 124, result.stderr)
        self.assertLess(time.monotonic() - started, 30)
        log = self.log.read_text(encoding="utf-8")
        self.assertIn("test-gate: the limit of 2 s passed; stopping the step", log)
        self.assertIn("exit status 124 (the limit)", log)
        grandchild = int(re.search(r"grandchild (\d+)", log).group(1))
        self.assertTrue(gone_within(grandchild, 10), "the grandchild outlived the limit")

    def test_without_a_log_the_output_is_inherited_and_nothing_is_reported(self):
        result = self.runner("--limit", "60", "--", sys.executable, "-c", "print(7)")
        self.assertEqual((result.returncode, result.stdout.strip(), result.stderr), (0, "7", ""))

    def test_a_missing_program_and_a_missing_command(self):
        result = self.runner("--limit", "10", "--log", str(self.log), "--", "no-such-program-n12")
        self.assertEqual(result.returncode, 127)
        self.assertIn("cannot start no-such-program-n12", self.log.read_text(encoding="utf-8"))
        self.assertEqual(self.runner("--limit", "10").returncode, 2)

    def test_exit_statuses(self):
        self.assertEqual(proctree.exit_status(0), (0, "0"))
        self.assertEqual(proctree.exit_status(-15), (143, "143 (signal 15)"))
        self.assertEqual(proctree.exit_status(0xC0000005), (255, "0xc0000005"))


if __name__ == "__main__":
    unittest.main()
