"""Tests for scripts/check.sh's interrupt (slice WS-K85's review; slice WS-K88 and its review): its
trap and its runs side by side, taken from the script's text and run over two made-up lanes, each a
subshell whose Python child starts a grandchild of its own. Every signal source stops every one of
the lanes' processes and ends the shell by the signal: a SIGTERM to the check's shell; a SIGTERM
to the shell and to a lane's subshell together, which ends that subshell at once and leaves its
children without the parent a walk by parent ids starts from (the administrator's Linux machine:
lane F's cargo, test binary and manytalk ran on); and on POSIX a SIGHUP to the shell's process
group (a closed terminal, a dropped ``ssh -t``) and the release gate's limiter, a SIGTERM to the
group, five seconds, a SIGKILL to the group, the lanes' processes ignoring SIGTERM. On POSIX the
lanes run in process groups of their own, read from the processes themselves; on Windows (Git
Bash, whose ps sees few of a native program's processes) the trap stops the Windows process tree
(tools/proctree.py --stop-below). The shell's own signals travel as bash's ``kill``: Python's
``os.kill`` on Windows would terminate the shell without its trap."""

from __future__ import annotations

import os
import re
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from helpers import BASH, REPO

import proctree
from test_proctree import alive

CHECK = REPO / "scripts" / "check.sh"

# A lane's Python child: writes its process id (Windows' for a native program) to ARG.child, starts
# a grandchild that writes its own to ARG.grandchild, and both sleep; with IGNORE_TERM set, both
# ignore SIGTERM.
CHILD = """import os, signal, subprocess, sys, time
if os.environ.get("IGNORE_TERM"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
if len(sys.argv) > 2:
    open(sys.argv[1] + ".grandchild", "w").write(str(os.getpid()))
else:
    open(sys.argv[1] + ".child", "w").write(str(os.getpid()))
    subprocess.Popen([sys.executable, __file__, sys.argv[1], "grandchild"])
time.sleep(60)
"""


def trap_text() -> str:
    """The script's trap, from its process lists to the trap commands, and its ``side_by_side``."""
    text = CHECK.read_text(encoding="utf-8")
    end = text.index("trap 'interrupted TERM' TERM\n") + len("trap 'interrupted TERM' TERM\n")
    trap = text[text.index("side_groups=()\n"):end]
    side = re.search(r"^side_by_side\(\) \{\n.*?^\}$", text, re.MULTILINE | re.DOTALL).group(0)
    return trap + side + "\n"


def program(out: Path) -> str:
    """The trap and two lanes, each recording its subshell's pid (sh's parent) and running the child."""
    (out / "child.py").write_text(CHILD, encoding="utf-8", newline="\n")
    q = out.as_posix()
    python = Path(proctree.which("python3")).as_posix() if proctree.WINDOWS else "python3"
    lane = "lane_{n}() {{ sh -c 'echo $PPID' > '{q}/{n}.subshell'; '{python}' '{q}/child.py' '{q}/{n}'; }}"
    return "\n".join([
        "set -euo pipefail",
        trap_text(),
        lane.format(n="a", q=q, python=python),
        lane.format(n="b", q=q, python=python),
        f"echo $$ > '{q}/shell'",
        f"side_by_side lane '{q}/lane-' lane_ A B",
        "echo 'the lanes ended'",
    ])


def pgid(pid: int) -> int:
    return os.getpgid(pid)


class InterruptTests(unittest.TestCase):
    def run_interrupted(self, how: str, ignore_term: bool = False) -> None:
        """Starts the program — leading a process group of its own where ``how`` signals the group,
        as the gate's step runner makes it —, waits until both lanes' children and grandchildren
        run, interrupts it ``how``, and asserts the shell ended by the signal and nothing of the
        lanes runs on."""
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            env = dict(os.environ, IGNORE_TERM="1") if ignore_term else None
            own_group = how in ("hup", "limiter")
            # The program goes to bash as a file, not as one `-c` argument: Git Bash's
            # runtime cuts an argument a native caller passes at 8 186 characters (D202).
            script = out / "program.sh"
            script.write_text(program(out), encoding="utf-8", newline="\n")
            proc = subprocess.Popen(proctree.args([BASH, script.as_posix()]), cwd=REPO, stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT, text=True, env=env, start_new_session=own_group)
            try:
                files = [out / f"{n}.{kind}" for n in ("a", "b") for kind in ("subshell", "child", "grandchild")]
                deadline = time.monotonic() + 60
                while not all(f.is_file() and f.read_text().strip() for f in [out / "shell", *files]):
                    self.assertLess(time.monotonic(), deadline, f"the lanes did not start: {proc.poll()}")
                    time.sleep(0.1)
                pids = {f.name: int(f.read_text().strip()) for f in files if f.suffix != ".subshell"}
                shell = (out / "shell").read_text().strip()
                if not proctree.WINDOWS:
                    # Each lane leads a process group of its own (its subshell's pid), which holds its
                    # child and grandchild, and the shell is in none of them.
                    for lane in ("a", "b"):
                        subshell = int((out / f"{lane}.subshell").read_text())
                        for kind in ("child", "grandchild"):
                            self.assertEqual(pgid(pids[f"{lane}.{kind}"]), subshell, f"{lane}.{kind}")
                        self.assertNotEqual(pgid(int(shell)), subshell)
                if how == "term":
                    subprocess.run(proctree.args([BASH, "-c", f"kill -TERM {shell}"]), check=True)
                elif how == "term and a lane":
                    lane = (out / "a.subshell").read_text().strip()
                    subprocess.run(proctree.args([BASH, "-c", f"kill -TERM {shell} {lane}"]), check=True)
                elif how == "hup":
                    os.killpg(proc.pid, signal.SIGHUP)
                else:  # the release gate's limiter: TERM to the group, 5 s, KILL to the group
                    os.killpg(proc.pid, signal.SIGTERM)
                    time.sleep(5)
                    try:
                        os.killpg(proc.pid, signal.SIGKILL)
                    except (ProcessLookupError, PermissionError):
                        pass  # the group gone, or (macOS) only its unreaped shell left
                text, _ = proc.communicate(timeout=60)
            finally:
                if proc.poll() is None:
                    proc.kill()
            ended_by = {"term": -15, "term and a lane": -15, "hup": -1, "limiter": -15}[how]
            if proctree.WINDOWS:
                self.assertNotEqual(proc.returncode, 0, text)
            else:
                self.assertEqual(proc.returncode, ended_by, f"ended by the signal: {text}")
            sig = {"hup": "SIGHUP"}.get(how, "SIGTERM")
            self.assertIn(f"check.sh: {sig}: stopping every process the check started", text)
            self.assertNotIn("the lanes ended", text)
            deadline = time.monotonic() + 15
            left = pids
            while left and time.monotonic() < deadline:
                left = {name: pid for name, pid in pids.items() if alive(pid)}
                time.sleep(0.2)
            for pid in left.values():
                if proctree.WINDOWS:
                    subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
                else:
                    os.kill(pid, signal.SIGKILL)
            self.assertEqual(left, {}, f"left running after the check's shell ended: {left}\n{text}")

    def test_a_term_to_the_shell_stops_every_lanes_processes(self):
        self.run_interrupted("term")

    def test_a_term_to_the_shell_and_a_lanes_subshell_stops_them_too(self):
        self.run_interrupted("term and a lane")

    @unittest.skipIf(proctree.WINDOWS, "POSIX: a terminal's hangup reaches the shell's group")
    def test_a_hangup_to_the_shells_group_stops_them(self):
        self.run_interrupted("hup")

    @unittest.skipIf(proctree.WINDOWS, "POSIX: the gate's step on Windows is a Job Object")
    def test_the_gates_limiter_stops_them_though_they_ignore_term(self):
        # The trap's SIGKILL comes within 2 s of its SIGTERM (the shell's clock), before the
        # limiter's to the group at 5 s, which holds the shell and not the lanes.
        started = time.monotonic()
        self.run_interrupted("limiter", ignore_term=True)
        self.assertLess(time.monotonic() - started, 40)


if __name__ == "__main__":
    unittest.main()
