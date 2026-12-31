#!/usr/bin/env python3
"""Update a running group of TESSERA nodes from one version of ManyTalk to another, one process after
another, and see that it loses nothing (docs/update-run.md).

Each case deploys an identity authority, three nodes and a caller with the old version, on 127.0.0.1
and in directories of its own. It commits a request, ends one process after the other and starts it
again over the same directories with the new version. After every step a caller of each version
repeats the first request and must get the receipt that it had, and a new request must commit on the
state that is there. In the end one node is started with the old version again. Whether it can take
over is told and not judged; with the new version it must go on.

The cases are every combination of
- **one**, **two** or **added**: one home; two homes; or one, and a second added after the update;
- **nodes** or **authority**: which is updated first;
- nothing, or **shortened**: the update waits until the old version has shortened every node's log.

Usage, from anywhere:
    python3 -B tessera/tools/update_run.py --old FOLDER [--new FOLDER] [--only TEXT] [--jobs N]
                                           [--limit SECONDS] [--keep DIR] [--report FILE]

FOLDER is ManyTalk's download with the directory ``tessera`` of the same version in it, as
tessera/README.md sets it up: it holds ``manytalk`` (``manytalk.exe`` on Windows), ``corpus`` and
``tessera``. ``--new`` defaults to this repository with its ``target/release/manytalk``. ``--only``
runs the cases whose name holds TEXT; ``--jobs``, 3 unless told, is how many run at once, each with
five processes and some 2 GB of memory. A case ends after ``--limit`` seconds, 300 unless told.
``--keep`` leaves the cases' directories in DIR, which must not exist yet; they hold the private keys
of the run. ``--report`` writes the results as JSON.
Exit codes: 0 every case lost nothing, 1 one did, or did not come to its end, 2 a bad argument. An
interrupted run (Ctrl-C, SIGTERM) ends its nodes; its directories stay under the system's temporary one.
Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import random
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

ROOT = Path(__file__).resolve().parent.parent.parent
WINDOWS = os.name == "nt"
NODES = ("node-1", "node-2", "node-3")
AUTHORITY = "authority"
LEASE_MILLIS = 20000
STOCK = "#(#TesseraStock #(#TesseraStock))"
# A tick, T_retire, the lag of an inclusion and the interval of certification, in microseconds: the
# group shortens its log within some twenty seconds, and forgets no request during the case.
SHORT_INTERVALS = "#(6400000 600000000 12800000 15000000)"


GROUPS: list[Group] = []  # every case's, for whoever ends the tool before they are done


class Failed(Exception):
    """The case cannot go on: a process ended, said nothing in time, or answered nothing."""


@dataclass(frozen=True)
class Case:
    homes: str  # one, two or added
    first: str  # nodes or authority
    shortened: bool

    @property
    def name(self) -> str:
        return "-".join([self.homes, self.first] + (["shortened"] if self.shortened else []))

    @property
    def order(self) -> tuple[str, ...]:
        return (*NODES, AUTHORITY) if self.first == "nodes" else (AUTHORITY, *reversed(NODES))


CASES = [
    Case(homes, first, shortened)
    for shortened in (False, True)
    for homes in ("one", "two", "added")
    for first in ("nodes", "authority")
]


@dataclass(frozen=True)
class Version:
    """One of the two versions: its program and the image that it built of its own TESSERA."""

    name: str
    program: Path
    image: Path


@dataclass(frozen=True)
class Answer:
    outcome: str
    receipt: str
    session: str


def program_of(folder: Path) -> Path:
    return folder / ("manytalk.exe" if WINDOWS else "manytalk")


def lacking(folder: Path, program: Path) -> list[str]:
    """What FOLDER lacks to be a version."""
    wanted = (program, folder / "corpus", folder / "tessera" / "project.st")
    return [str(path) for path in wanted if not path.exists()]


def printed_string(output: str) -> str | None:
    """The string that `run --eval` answered: the last line that is one in quotes."""
    for line in reversed(output.splitlines()):
        line = line.strip()
        if len(line) > 1 and line[0] == line[-1] == "'":
            return line[1:-1]
    return None


def literal(ports: list[int]) -> str:
    return f"#({' '.join(map(str, ports))})"


class Ports:
    """Free ports of 127.0.0.1, none given twice in one run, and none of those from which macOS, Linux and
    Windows take the port of an outgoing connection: one of these can go to another program between
    here and the process that is to listen on it."""

    RANGE = range(20000, 32000)

    def __init__(self) -> None:
        self.given: set[int] = set()
        self.lock = threading.Lock()

    def take(self, count: int) -> list[int]:
        with self.lock:
            found: list[int] = []
            for port in random.sample(self.RANGE, len(self.RANGE)):
                if len(found) == count:
                    return found
                if port not in self.given and self.is_free(port):
                    self.given.add(port)
                    found.append(port)
            raise Failed("no free ports")

    @staticmethod
    def is_free(port: int) -> bool:
        with socket.socket() as one:
            try:
                one.bind(("127.0.0.1", port))
            except OSError:
                return False
            return True


class Group:
    """A deployment's processes and directories. Every process that it starts it also ends, by its own
    handle and no other."""

    def __init__(self, directory: Path, ports: list[int], limit: float) -> None:
        self.directory = directory
        self.peers, self.clients, self.authority = ports[:3], ports[3:6], ports[6]
        self.end = time.monotonic() + limit
        self.processes: list[subprocess.Popen] = []  # every one that runs
        self.running: dict[str, subprocess.Popen] = {}  # the deployment's own, by machine
        self.lines: dict[str, list[str]] = {}
        self.homes = 1
        self.shortens = False
        self.closed = False
        self.lock = threading.Lock()

    def left(self, most: float) -> float:
        left = self.end - time.monotonic()
        if left <= 0:
            raise Failed("the case's time is over")
        return min(left, most)

    def directories(self, machine: str) -> list[Path]:
        found = [self.directory / f"{machine}-{kind}" for kind in ("data", "keys", "secrets")]
        # `run` wants the last two for its user alone; on Windows it makes them itself.
        for one in found[:1] if WINDOWS else found:
            one.mkdir(mode=0o700, parents=True, exist_ok=True)
        return found

    def command(self, version: Version, machine: str, code: str, connect: list[int]) -> list[str]:
        data, keys, secrets = map(str, self.directories(machine))
        command = [str(version.program), "run", "--image", str(version.image), "--no-step-limit"]
        command += ["--data-dir", data, "--keys-dir", keys, "--secrets-dir", secrets]
        for port in connect:
            command += ["--connect", str(port)]
        return command + ["--eval", code]

    def ask(self, version: Version, machine: str, code: str, connect: list[int]) -> str:
        patience = self.left(180)
        process = self.begin(self.command(version, machine, code, connect), subprocess.PIPE)
        try:
            output, errors = process.communicate(timeout=patience)
        except subprocess.TimeoutExpired:
            raise Failed(f"{machine} did not answer in time") from None
        finally:
            self.end_of(process)
        answer = printed_string(output)
        if process.returncode or answer is None:
            told = (output + errors).strip()[-900:]
            raise Failed(f"{machine} ended with {process.returncode}: {told}")
        return answer

    def begin(self, command: list[str], errors: int) -> subprocess.Popen:
        """Every process of the group begins here, so that none is started once it is closed, and none
        outlives it."""
        with self.lock:
            if self.closed:
                raise Failed("the tool is ending")
            process = subprocess.Popen(
                command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=errors,
                encoding="utf-8", errors="replace",
            )
            self.processes.append(process)
            return process

    def end_of(self, process: subprocess.Popen) -> None:
        if process.poll() is None:
            process.kill()
            process.wait()
        if process in self.processes:
            self.processes.remove(process)

    def step(self, version: Version, machine: str, code: str) -> str:
        return self.ask(version, machine, f"TesseraTrustSetup here {code}", [])

    def carry(self, name: str, source: str, target: str) -> None:
        shutil.copy(self.directories(source)[0] / name, self.directories(target)[0] / name)

    def begin_issuer(self, version: Version, homes: int, admissions: str = "") -> None:
        self.step(
            version, AUTHORITY,
            f"beginIssuer: 'issuer.cert' voters: 3 leaseMillis: {LEASE_MILLIS} homes: {homes}{admissions}",
        )
        self.homes = homes

    def deploy(self, version: Version, homes: int) -> None:
        """The operator's steps (docs/deploying.md, "Giving a deployment its keys")."""
        roles = dict.fromkeys(NODES, "{ TesseraTrustRecords replicaOfGroup: 1 }")
        roles["caller"] = "{ TesseraTrustRecords caller: 'alice' utf8Encoded }"
        self.step(version, "root", "makeRoot")
        self.carry("root.pub", "root", AUTHORITY)
        named = "'tessera-update' machine: 'authority' root: 'root.pub'"
        self.step(version, AUTHORITY, f"makeIssuerFor: {named}")
        self.carry("issuer.req", AUTHORITY, "root")
        self.step(version, "root", "certifyIssuer: 'issuer.req'")
        self.carry("issuer.cert", "root", AUTHORITY)
        for machine in roles:
            self.carry("root.pub", "root", machine)
            self.step(
                version, machine,
                f"makeMachine: '{machine}' deployment: 'tessera-update' "
                "issuerMachine: 'authority' root: 'root.pub'",
            )
            self.carry(f"{machine}.req", machine, AUTHORITY)
        admitted = "".join(f"; admit: '{name}.req' roles: {own}" for name, own in roles.items())
        self.begin_issuer(version, homes, admitted)
        for machine in roles:
            self.carry(f"{machine}.cred", AUTHORITY, machine)
            self.step(version, machine, f"install: '{machine}.cred'")

    def code_of(self, machine: str) -> tuple[str, list[int], str]:
        """What a process runs, the ports that it may connect to, and what it says once it is ready."""
        if machine == AUTHORITY:
            return f"TesseraAuthorityMain runAuthority: {self.authority}", [], "tessera authority ready"
        number = NODES.index(machine) + 1
        holds = f"homes: #({' '.join([STOCK] * self.homes)})"
        if self.homes == 1:
            holds = "root: #TesseraStock classes: #(#TesseraStock)"
        code = (
            f"(TesseraNodeMain node: {number} peerPorts: {literal(self.peers)} "
            f"clientPorts: {literal(self.clients)} authorityPort: {self.authority}) {holds}"
        )
        code += f"; scaled: {SHORT_INTERVALS}; run" if self.shortens else "; run"
        others = [port for port in self.peers if port != self.peers[number - 1]]
        return code, [*others, self.authority], f"tessera node {number} ready"

    def start(self, version: Version, machine: str) -> bool:
        """Start MACHINE's process; whether it said that it is ready before it ended."""
        code, connect, ready = self.code_of(machine)
        process = self.begin(self.command(version, machine, code, connect), subprocess.STDOUT)
        lines: list[str] = []
        self.running[machine], self.lines[machine] = process, lines

        def read() -> None:
            for line in process.stdout:
                lines.append(line.strip())

        reader = threading.Thread(target=read, daemon=True)
        reader.start()
        patience = time.monotonic() + self.left(120)
        while time.monotonic() < patience:
            if ready in lines:
                return True
            if process.poll() is not None:
                reader.join(2)
                return ready in lines
            time.sleep(0.1)
        return False

    def stop(self, machine: str) -> None:
        """End MACHINE's process at once, as a loss of power would."""
        process = self.running.pop(machine, None)
        if process is not None:
            self.end_of(process)

    def stop_all(self) -> None:
        for machine in list(self.running):
            self.stop(machine)

    def close(self) -> None:
        """End every process, and start none any more."""
        with self.lock:
            self.closed = True
        for process in list(self.processes):
            self.end_of(process)

    def told(self, machine: str) -> str:
        """Why MACHINE's process ended, as far as it said so."""
        lines = self.lines.get(machine, [])
        return next((line for line in lines if line.startswith("Unhandled ")), " / ".join(lines[-3:]))

    def request(
        self, version: Version, token: str, count: int, session: str | None = None, home: int = 1
    ) -> Answer:
        """Alice adds COUNT to a home's stock under the key TOKEN of SESSION, or of a new one."""
        opened = "[ caller sessionFor: 'alice' ] whileFalse: [ SystemClock sleepMillis: 200 ]"
        if session is not None:
            opened = f"sessions at: 'alice' put: (TesseraTce bytesFromHex: '{session}')"
        code = f"""| caller sessions var pair var last var receipt |
caller := TesseraNodeCaller ports: {literal(self.clients)} authorityPort: {self.authority}.
{"caller atHome: 2." if home == 2 else ""}
sessions := caller instVarNamed: 'sessions'.
(caller factsWithin: 120000) ifFalse: [ 'no node told the root' ] ifTrue: [
    {opened}.
    pair := caller submit: #replenish: with: #({count}) token: '{token}' as: 'alice' within: 90000.
    pair isNil ifTrue: [ 'no answer; ; ' ] ifFalse: [
        last := pair last.
        receipt := last receipt ifNil: [ #[] ].
        (TesseraNodeCaller outcomeOf: last) , '; ' , (TesseraTce hexOf: receipt) , '; '
            , (TesseraTce hexOf: (sessions at: 'alice')) ] ]"""
        parts = self.ask(version, "caller", code, [*self.clients, self.authority]).split("; ")
        return Answer(*parts) if len(parts) == 3 else Answer("; ".join(parts), "", "")

    def shortened(self) -> list[bool]:
        """Whether each node's log begins after an entry that it no longer holds."""
        return [(self.directories(node)[0] / "raft" / "base").exists() for node in NODES]


@dataclass
class Course:
    """One case as it goes: what was asked, and what came of it that should not have."""

    case: Case
    group: Group
    old: Version
    new: Version
    say: Callable[[str], None]
    problems: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    stock: int = 0
    asked: int = 0
    first: Answer | None = None
    second: Answer | None = None

    def judge(self, good: bool, what: str) -> None:
        self.say(what if good else f"NOT AS IT SHOULD BE: {what}")
        if not good:
            self.problems.append(what)

    def commit(self, version: Version, count: int, token: str) -> Answer:
        answer = self.group.request(version, token, count)
        self.stock += count
        self.judge(answer.outcome == f"committed {self.stock}", f"{token} at {version.name}: {answer.outcome}")
        return answer

    def commit_next(self) -> None:
        self.asked += 1
        self.commit(self.new, 1, f"request {self.asked}")

    def begin_second_home(self, version: Version) -> None:
        self.second = self.group.request(version, "second home", 7, home=2)
        self.judge(self.second.outcome == "committed 7", f"the second home: {self.second.outcome}")

    def repeat(self, version: Version, token: str, count: int, had: Answer, home: int) -> None:
        again = self.group.request(version, token, count, session=had.session, home=home)
        same = (again.outcome, again.receipt) == (had.outcome, had.receipt)
        found = "the same receipt" if same else f"{again.outcome}, receipt {again.receipt or 'none'}"
        self.judge(same, f"{token} again, asked with the {version.name} version: {found}")

    def look(self, when: str) -> None:
        """Nothing is lost, and the group works."""
        self.say(f"-- {when}")
        for version in (self.old, self.new):
            self.repeat(version, "the first request", 5, self.first, home=1)
        if self.second is not None:
            self.repeat(self.new, "second home", 7, self.second, home=2)
        self.commit_next()

    def restart(self, version: Version, machine: str) -> None:
        self.group.stop(machine)
        what = f"{machine} with the {version.name} version"
        if not self.group.start(version, machine):
            raise Failed(f"{what} is not ready: {self.group.told(machine)}")
        self.say(f"{what} is ready")

    def wait_until_shortened(self) -> None:
        """A version that does not shorten its logs loses nothing by it: that is noted, and the case goes on."""
        patience = time.monotonic() + 45
        while not all(self.group.shortened()) and time.monotonic() < patience:
            self.asked += 1
            self.commit(self.old, 1, f"request {self.asked}")
            self.group.left(1)
            time.sleep(1)
        shortened = sum(self.group.shortened())
        self.say(f"the old version shortened the logs of {shortened} of 3 nodes before the update")
        if shortened < 3:
            self.notes.append("not every log was shortened before the update")

    def go(self) -> None:
        group, case = self.group, self.case
        group.shortens = case.shortened
        group.deploy(self.old, homes=2 if case.homes == "two" else 1)
        for machine in (AUTHORITY, *NODES):
            self.restart(self.old, machine)
        self.first = self.commit(self.old, 5, "the first request")
        if case.homes == "two":
            self.begin_second_home(self.old)
        if case.shortened:
            self.wait_until_shortened()
        for machine in case.order:
            self.restart(self.new, machine)
            self.look(f"after {machine} was updated")
        if case.homes == "added":
            group.stop_all()
            group.begin_issuer(self.new, homes=2)
            for machine in (AUTHORITY, *NODES):
                self.restart(self.new, machine)
            self.begin_second_home(self.new)
            self.look("after a home was added")
        self.go_back()

    def go_back(self) -> None:
        machine = NODES[-1]
        self.group.stop(machine)
        ready = self.group.start(self.old, machine)
        what = "is ready" if ready else f"does not start: {self.group.told(machine)}"
        self.say(f"for your information: {machine} with the old version again {what}")
        self.restart(self.new, machine)
        self.look("after a node went back and forth")


def play(case: Case, old: Version, new: Version, directory: Path, ports: Ports, limit: float) -> dict:
    """The case, begun again on other ports where another program took one of them."""
    for attempt in (1, 2, 3):
        result = play_once(case, old, new, directory / f"{case.name}.{attempt}", ports, limit)
        if not any("cannot listen on" in problem for problem in result["problems"]):
            break
    return result


def play_once(case: Case, old: Version, new: Version, directory: Path, ports: Ports, limit: float) -> dict:
    began = time.monotonic()
    lines: list[str] = []

    def say(line: str) -> None:
        lines.append(f"{time.monotonic() - began:6.1f} s  {line}")

    group = Group(directory, ports.take(7), limit)
    GROUPS.append(group)
    course = Course(case, group, old, new, say)
    try:
        course.go()
    except (Failed, OSError) as why:
        course.judge(False, f"the case did not come to its end: {why}")
    finally:
        group.close()
    seconds = round(time.monotonic() - began, 1)
    return {
        "case": case.name, "seconds": seconds, "problems": course.problems, "notes": course.notes,
        "lines": lines,
    }


def built(name: str, folder: Path, program: Path, directory: Path) -> Version:
    """The version of FOLDER, with an image of its TESSERA on its own kernel."""
    image = directory / f"{name}.mtimage"
    done = subprocess.run(
        [str(program), "build", "--project", "tessera", "--kernel", "corpus", "-o", str(image)],
        cwd=folder, capture_output=True, encoding="utf-8", errors="replace", stdin=subprocess.DEVNULL,
    )
    if done.returncode:
        raise SystemExit(f"update_run: the {name} version builds no image:\n{(done.stdout + done.stderr)[-2000:]}")
    return Version(name, program, image)


def arguments(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="update_run.py", description=__doc__.split("\n\n")[0])
    parser.add_argument("--old", type=Path, required=True, metavar="FOLDER")
    parser.add_argument("--new", type=Path, metavar="FOLDER")
    parser.add_argument("--only", default="", metavar="TEXT")
    parser.add_argument("--jobs", type=int, default=3, metavar="N")
    parser.add_argument("--limit", type=float, default=300.0, metavar="SECONDS")
    parser.add_argument("--keep", type=Path, metavar="DIR")
    parser.add_argument("--report", type=Path, metavar="FILE")
    options = parser.parse_args(argv)
    options.old = options.old.resolve()
    options.old_program = program_of(options.old)
    options.new_program = program_of(options.new.resolve()) if options.new else program_of(ROOT / "target" / "release")
    options.new = options.new.resolve() if options.new else ROOT
    for name in ("old", "new"):
        missing = lacking(getattr(options, name), getattr(options, f"{name}_program"))
        if missing:
            parser.error(f"--{name} lacks {', '.join(missing)}")
    options.cases = [case for case in CASES if options.only in case.name]
    if not options.cases:
        parser.error(f"no case has {options.only!r} in its name")
    if options.jobs < 1 or options.limit <= 0:
        parser.error("--jobs and --limit are at least one")
    if options.keep and options.keep.exists():
        parser.error(f"--keep: {options.keep} exists")
    return options


def give_up(number: int, _frame: object) -> None:
    """A signal ends the tool: no node of its cases outlives it."""
    for group in list(GROUPS):
        group.close()
    os._exit(128 + number)


def main(argv: list[str] | None = None) -> int:
    options = arguments(argv)
    for number in (signal.SIGINT, signal.SIGTERM):
        signal.signal(number, give_up)
    scratch = None
    if not options.keep:
        scratch = tempfile.TemporaryDirectory(prefix="tessera-update-", ignore_cleanup_errors=True)
    directory = options.keep.resolve() if options.keep else Path(scratch.name)
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    try:
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            old = pool.submit(built, "old", options.old, options.old_program, directory)
            new = pool.submit(built, "new", options.new, options.new_program, directory)
            old, new = old.result(), new.result()
        ports, results = Ports(), []
        with concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
            asked = [pool.submit(play, case, old, new, directory, ports, options.limit) for case in options.cases]
            for one in concurrent.futures.as_completed(asked):
                result = one.result()
                results.append(result)
                verdict = "FAILED" if result["problems"] else ", but ".join(["ok", *result["notes"]])
                print(f"{result['case']}: {verdict} ({result['seconds']} s)", flush=True)
                shown = result["lines"] if result["problems"] else [x for x in result["lines"] if "information" in x]
                for line in shown:
                    print(f"  {line}", flush=True)
    finally:
        if scratch is not None:
            scratch.cleanup()
    failed = sum(1 for result in results if result["problems"])
    if options.report:
        results.sort(key=lambda each: each["case"])
        options.report.write_text(json.dumps(results, indent=1) + "\n", "utf-8")
    noted = sum(1 for result in results if result["notes"])
    print(f"update_run: {len(results)} cases, {failed} failed" + (f", {noted} with a note" if noted else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
