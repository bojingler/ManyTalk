#!/usr/bin/env python3
"""Run a TESSERA deployment on several machines, and play the cases that need more than one (TM7's
slice 7l; TESSERA §6.5, §8; ADR-T01, "Implementation notes of slice 7l").

An inventory names the machines and how each is reached: ``here``, a directory of this machine, or
``ssh`` with an alias. It is never committed; ``machines_example.json`` beside this file shows its
form. Every run founds a deployment of its own: each machine makes its keys itself, and this program
carries the public files, and to each machine its own enrollment secret alone, which it neither
prints, logs nor keeps. Each process ends at a deadline on its own machine, whatever becomes of this
program, and is ended by the id that the shell which started it wrote. At the end, also after a
failure or an interrupt, the program removes what it made, and says what is left where it could not.

Nothing beyond loopback is opened, and no other machine is spoken to, unless the command line says
``--network``; the addresses and ports are named first.

Usage, from anywhere:
    python3 -B tessera/tools/machines_run.py INVENTORY [--network] [--only TEXT]... [--attended]
                      [--report FILE] [--histories DIR] [--checker BIN | --unchecked] [--list]

``--only`` plays the runs whose name holds TEXT; it may be repeated. ``--attended`` plays instead the
runs that somebody at a machine has to help with: they say what to do, and wait. ``--report`` writes
the results as JSON, with no name, address, account or path in them. The histories go to the checker
that was written apart (``crates/mt-conformance``), which ``cargo`` builds, or ``--checker`` names.
Exit codes: 0 every run went as written, 1 one did not or something is left, 2 a bad argument or
inventory. Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import getpass
import hashlib
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))

import two_peer_run as two_peers  # noqa: E402
from machines import Failed, Machine, Place, Process, inventory_from  # noqa: E402

ROOT = TOOLS.parent.parent
DEPLOYMENT = "shop"
VOTERS = (1, 2, 3)
LONGEST = 900  # seconds until a process of a run is ended on its own machine
HELPED = 3 * 3600  # the same where somebody at a machine has to help, or an hour passes
REPLICA = "{ TesseraTrustRecords replicaOfGroup: 1 }"
SIGNER = "{ { 1. 1 }. { 6. nil } }"  # a replica of group 1 that may publish manifests
SECOND_PEER = "{ { 1. 2 }. { 6. nil }. { 7. 'bob' utf8Encoded } }"
OPERATOR = "{ TesseraTrustRecords caller: 'operator' utf8Encoded }"
CALLERS = (
    "{ "
    + ". ".join(
        f"TesseraTrustRecords caller: '{name}' utf8Encoded" for name in ("alice", "bob", "carol")
    )
    + " }"
)
HOME = "root: #TesseraStock classes: #(#TesseraStock)"
COMMIT = r"^commit (\d+) at node (\d+)$"


def expect(condition: bool, *seen) -> None:
    if not condition:
        raise Failed("; ".join(map(str, seen))[:1600])


def answer_of(text: str) -> str:
    """What `manytalk run --eval` answered: the last line, a printed string."""
    lines = text.strip().splitlines()
    expect(bool(lines) and lines[-1].startswith("'"), "no answer", *lines[-3:])
    return lines[-1].strip("'").replace("''", "'")


def digest_in(text: str, of: str = "trust root") -> str:
    """The digest that a step printed, twelve groups of eight digits, behind the word `of`."""
    found = re.search(rf"{of} ((?:[0-9a-f]{{8}} ?){{12}})", text)
    expect(found is not None, "no digest", text)
    return found.group(1).strip()


def literals(places: list[Place]) -> str:
    return "#(" + " ".join(place.literal for place in places) + ")"


# The machines, for all runs.


@dataclass
class Fleet:
    """The machines, what each does beside its voter, and where this program keeps what it may."""

    machines: list[Machine]
    roles: dict[str, int]
    work: Path  # a directory here, removed at the end
    histories: Path
    tell: Callable[[str], None]
    ask: Callable[[str], None]
    commit: str = ""
    changed: bool = False  # whether files here differ from the commit
    built: set[int] = field(default_factory=set)
    about: dict[int, str] = field(default_factory=dict)
    asked_again: int = 0  # enrollments whose first opening took longer than its deadline

    def machine(self, number: int) -> Machine:
        return self.machines[number - 1]

    def of(self, who: str) -> Machine:
        """The machine of a party: `node-2`'s is machine 2; the trust root and the operator are
        beside the authority."""
        if found := re.fullmatch(r"node-(\d+)", who):
            return self.machine(int(found.group(1)))
        return self.machine(self.roles["caller" if who in ("caller", "signal") else "authority"])

    def equip(self) -> None:
        """Each machine's program and image: those the inventory names, or built there from this
        repository's last commit, which goes as one bundle whose digest is compared."""
        self.commit = git("rev-parse", "HEAD")
        self.changed = bool(git("status", "--porcelain", "--untracked-files=no"))
        building = [machine for machine in self.machines if not (machine.manytalk and machine.image)]
        if building:
            self.built = {machine.number for machine in building}
            bundle = self.work / "source.bundle"
            git("bundle", "create", "-q", str(bundle), "HEAD")
            with concurrent.futures.ThreadPoolExecutor() as pool:
                list(pool.map(lambda machine: build_on(machine, bundle, self.commit), building))

    def each(self, action: Callable[[Machine], object]) -> list:
        with concurrent.futures.ThreadPoolExecutor() as pool:
            return list(pool.map(action, self.machines))


def git(*arguments: str) -> str:
    ran = subprocess.run(
        ["git", "-C", str(ROOT), *arguments], capture_output=True, text=True, check=False
    )
    expect(ran.returncode == 0, f"git {arguments[0]}", ran.stderr.strip()[-400:])
    return ran.stdout.strip()


def take_source(machine: Machine, bundle: Path, commit: str) -> str:
    """The source as `commit` has it, on the machine; answers its directory there."""
    there, source = machine.path("source.bundle"), machine.path("source")
    machine.send(bundle, there)
    digest = hashlib.sha256(bundle.read_bytes()).hexdigest()
    expect(machine.digest(there) == digest, f"machine {machine.number}: another bundle arrived")
    machine.run(["git", "init", "-q", source], "make the source's repository")
    in_source = ["git", "-C", source, "-c", "core.autocrlf=false"]
    machine.run([*in_source, "fetch", "-q", there, "HEAD"], "take the source in", 300)
    machine.run([*in_source, "checkout", "-q", "FETCH_HEAD"], "lay the source out", 300)
    head = machine.run([*in_source, "rev-parse", "HEAD"], "say the source's commit").strip()
    expect(head == commit, f"machine {machine.number}: another commit was laid out")
    return source


def build_on(machine: Machine, bundle: Path, commit: str) -> None:
    source = take_source(machine, bundle, commit)
    at = machine.system.join
    cargo = ["cargo", "build", "--release", "--locked", "-p", "manytalk"]
    cargo += ["--manifest-path", at(source, "Cargo.toml"), "--target-dir", machine.path("target")]
    machine.run(cargo, "build manytalk", 3600)
    machine.manytalk = machine.system.program(machine.path("target", "release", "manytalk"))
    machine.image = machine.path("tessera.mtimage")
    building = [machine.manytalk, "build", "--project", at(source, "tessera")]
    building += ["--kernel", at(source, "corpus"), "-o", machine.image]
    machine.run(building, "build the image", 600)
    machine.tools = at(source, "tessera", "tools")


# One deployment.


class Deployment:
    """A deployment's parties, each with directories of its own on its machine, under one name."""

    def __init__(self, fleet: Fleet, name: str):
        self.fleet, self.name, self.longest = fleet, name, LONGEST
        self.made: set[str] = set()

    def directory(self, who: str, kind: str) -> str:
        return self.fleet.of(who).path(self.name, who, kind)

    def _made(self, who: str) -> None:
        if who not in self.made:
            machine = self.fleet.of(who)
            machine.make(self.directory(who, "data"))
            machine.make_private(self.directory(who, "keys"), self.directory(who, "secrets"))
            self.made.add(who)

    def command(self, who: str, expression: str, listen=(), connect=()) -> list[str]:
        """`manytalk run` as the party `who`. Loopback's own ports need no grant to listen."""
        self._made(who)
        machine = self.fleet.of(who)
        command = [machine.manytalk, "run", "--image", machine.image, "--no-step-limit"]
        for kind in ("data", "keys", "secrets"):
            command += [f"--{kind}-dir", self.directory(who, kind)]
        for place in listen:
            command += [] if str(place).isdigit() else ["--listen", str(place)]
        for place in connect:
            command += ["--connect", str(place)]
        return [*command, "--eval", expression]

    def evaluate(self, who: str, expression: str, connect=(), seconds: int = 60) -> str:
        command = self.command(who, expression, connect=connect)
        return self.fleet.of(who).run(command, f"a process of {who}", seconds)

    def said(self, who: str, expression: str, connect=()) -> list[str]:
        """The lines that TesseraGatePeer wrote."""
        lines = self.evaluate(who, expression, connect).splitlines()
        return [line[6:] for line in lines if line.startswith("gate: ")]

    def step(self, who: str, steps: str) -> str:
        """The operator's steps on one machine (TesseraTrustSetup)."""
        return answer_of(self.evaluate(who, f"TesseraTrustSetup here {steps}"))

    # What the operator carries.

    def carry(self, name: str, one: str, other: str) -> None:
        """A public file, from one party's data directory to another's."""
        self._made(other)
        source, target = self.fleet.of(one), self.fleet.of(other)
        there = target.system.join(self.directory(other, "data"), name)
        target.write(there, source.read(source.system.join(self.directory(one, "data"), name)))

    def carry_secret(self, machine: str, number: int = 1) -> None:
        """A machine's own enrollment secret, from the authority's directory of secrets to that
        machine's and nowhere else, over this program's memory; it is removed at the authority."""
        self._made(machine)
        name = f"{machine}.p{number}"
        source, target = self.fleet.of("authority"), self.fleet.of(machine)
        target.write(
            target.system.join(self.directory(machine, "secrets"), name),
            source.read(source.system.join(self.directory("authority", "secrets"), name)),
        )

    def found(self, members: dict[str, str]) -> None:
        """Begin the deployment (deploying.md, "Giving a deployment its keys") and provision each
        member for its roles. A machine makes its key pair itself, when it takes its file in; it
        enrolls when a process of it starts. The operator's eye is a comparison here."""
        root = digest_in(self.step("root", "makeRoot"))
        self.carry("root.pub", "root", "authority")
        asked = self.step(
            "authority", f"makeIssuerFor: '{DEPLOYMENT}' machine: 'authority' root: 'root.pub'"
        )
        self.carry("issuer.req", "authority", "root")
        certified = self.step("root", "certifyIssuer: 'issuer.req'")
        expect(digest_in(asked) == root, "the authority was given another trust root")
        request = "issuer request"
        expect(digest_in(asked, request) == digest_in(certified, request), asked, certified)
        self.carry("issuer.cert", "root", "authority")
        expected = "; ".join(f"expect: '{who}' roles: {roles}" for who, roles in members.items())
        self.step(
            "authority",
            f"beginIssuer: 'issuer.cert' voters: {len(VOTERS)} leaseMillis: 20000 homes: 1; "
            f"makeEnrollmentSecret; {expected}",
        )

        def provision(who: str) -> None:
            self.carry(f"{who}.prov", "authority", who)
            self.carry_secret(who)
            taken = self.step(who, f"takeIn: '{who}.prov'")
            expect(digest_in(taken) == root, f"{who} was given another trust root")
            expect(taken.endswith(" is here"), taken)

        with concurrent.futures.ThreadPoolExecutor() as pool:
            list(pool.map(provision, [who for who in members if who != "second-peer"]))
        kept = [who for who in members if who != "second-peer"]
        self.step("authority", "; ".join(f"forget: '{who}.p1'" for who in kept))

    # The processes.

    def places(self, port: str) -> list[Place]:
        return [self.fleet.machine(number).place(port) for number in VOTERS]

    @property
    def authority_place(self) -> Place:
        return self.fleet.of("authority").place("authority")

    def start_authority(self) -> Process:
        place = self.authority_place
        expression = f"TesseraAuthorityMain runAuthority: {place.literal} obeying: #('operator')"
        command = self.command("authority", expression, listen=[place])
        return self.fleet.of("authority").start(command, "the authority", self.longest)

    def start_node(self, number: int, scaled: str = "") -> Process:
        peers, clients = self.places("peer"), self.places("client")
        own = [peers[number - 1], clients[number - 1]]
        others = [place for place in peers if place != own[0]]
        expression = (
            f"(TesseraNodeMain node: {number} peerPorts: {literals(peers)} "
            f"clientPorts: {literals(clients)} authorityPort: {self.authority_place.literal}) "
            f"{HOME}; {scaled and f'scaled: {scaled}; '}givesEvidence: true; run"
        )
        who = f"node-{number}"
        command = self.command(who, expression, own, [*others, self.authority_place])
        return self.fleet.of(who).start(command, f"node {number}", self.longest)

    def operate(self, act: str) -> str:
        """An act of the operator, asked of the authority's process."""
        asked = f"(TesseraAdministrator at: {self.authority_place.literal}) {act}"
        return answer_of(self.evaluate("operator", asked, [self.authority_place], 90))


class Group(Deployment):
    """A deployment that runs: the authority, the three nodes, and a caller that commits."""

    def __init__(self, fleet: Fleet, name: str, first=VOTERS, scaled="", longest=LONGEST):
        super().__init__(fleet, name)
        self.longest = longest
        members = {f"node-{number}": REPLICA for number in VOTERS}
        self.found({**members, "caller": CALLERS, "asker": CALLERS, "operator": OPERATOR})
        self.scaled = scaled
        self.authority = self.start_authority()
        self.nodes = {number: self.start_node(number, scaled) for number in first}
        self.authority.wait_for("^tessera authority ready", 60)
        for number in first:
            self.nodes[number].wait_for(f"^tessera node {number} ready", 60)
        self.caller: Process | None = None
        self.seen = 0  # lines of the caller that were read

    def call(self, case: str, more: str = "") -> None:
        """Start the caller's side of a case (TesseraNodeCaller)."""
        machine = self.fleet.of("caller")
        connect = [*self.places("client"), self.authority_place]
        if "signalPort:" in case:
            connect.append(machine.place("signal"))
        expression = case.format(
            clients=literals(self.places("client")),
            authority=self.authority_place.literal,
            signal=machine.place("signal").literal,
        )
        command = self.command("caller", f"TesseraNodeCaller {expression} {HOME}{more}", (), connect)
        self.caller = machine.start(command, "the caller", self.longest)

    def commit(self) -> None:
        """A caller that commits one request after another until `finish` (relayCaseWithPorts:…)."""
        self.call("relayCaseWithPorts: {clients} authorityPort: {authority} signalPort: {signal}")

    def hears(self, pattern: str, seconds: float = 180) -> re.Match:
        self.seen, found = self.caller.wait_for(pattern + "|^'(?!phase 2)", seconds, self.seen)
        expect(not found.group().startswith("'") or "phase 2" in found.string, found.string)
        return found

    def commits(self, count: int = 10, seconds: float = 90) -> int:
        """Wait for so many commits from now on; the node that made the last."""
        self.caller.look()
        self.seen = len(self.caller.lines)
        for _ in range(count):
            node = int(self.hears(COMMIT, seconds).group(2))
        return node

    def commits_at(self, wanted, seconds: float = 90) -> int:
        """Wait for a commit that one of the nodes `wanted` made."""
        until = time.monotonic() + seconds
        while (node := self.commits(1)) not in wanted:
            expect(time.monotonic() < until, f"node {node} goes on leading")
        return node

    def kill(self, number: int) -> None:
        self.nodes[number].kill()

    def start_again(self, number: int) -> None:
        """Start the node over its directories, and wait until its replica holds the home."""
        self.nodes[number] = self.start_node(number, self.scaled)
        self.nodes[number].wait_for(f"^tessera node {number} ready", 90)
        self.knows(number)

    def knows(self, number: int, seconds: int = 120) -> None:
        clients, authority = self.places("client"), self.authority_place
        asked = (
            f"TesseraNodeCaller rootAtNode: {number} ports: {literals(clients)} "
            f"authorityPort: {authority.literal} within: {seconds * 1000}"
        )
        said = self.evaluate("asker", asked, [*clients, authority], seconds + 30)
        expect(answer_of(said) == f"root known at node {number}", said)

    def end_of_caller(self, seconds: float = 180) -> str:
        """The caller's last line, once it was given the signal, and its history kept."""
        machine = self.fleet.of("caller")
        place = machine.place("signal")
        listens = (
            f"| door | door := TesseraConnections listenerAt: {place.literal}. "
            f"Transcript show: 'signal'; cr. SystemClock sleepMillis: {LONGEST * 1000}. door close"
        )
        signals = machine.start(self.command("signal", listens), "the signal", LONGEST)
        try:
            signals.wait_for("^signal", 60)
            self.caller.wait(seconds)
        finally:
            signals.kill()
        return self.history()

    def history(self) -> str:
        code = self.caller.code
        expect(code == 0, f"the caller ended with {code}", self.caller.why())
        kept = history_in(self.caller.lines)
        expect(kept is not None, "the caller wrote no history", *self.caller.lines[-3:])
        self.entries = [json.loads(line) for line in kept]
        text = "\n".join(kept) + "\n"
        (self.fleet.histories / f"{self.name}.jsonl").write_text(text)
        return answer_of(self.caller.text)

    def finish(self) -> dict:
        """End the caller; every commit was read once, and the three logs agree."""
        said = self.end_of_caller()
        found = re.fullmatch(r"the relay: (\d+) commits, read (\d+), the logs agree to (\d+)", said)
        expect(found is not None and found.group(1) == found.group(2), said)
        return {"commits": int(found.group(1)), "logs_agree_to": int(found.group(3))}


def history_in(lines: list[str]) -> list[str] | None:
    """The history that a caller wrote between its two marks (T27)."""
    begins = [at for at, line in enumerate(lines) if line.startswith(">>> tessera-history ")]
    ends = [at for at, line in enumerate(lines) if line.strip() == "<<< tessera-history"]
    return lines[begins[0] + 1 : ends[0]] if begins and ends else None


# The runs. Each answers what it saw: a sentence, and numbers beside it.


def openings(fleet: Fleet) -> dict:
    parties = enrolled(fleet, "openings", {f"node-{n}": REPLICA for n in VOTERS})
    opened = 0
    for one in VOTERS:
        for other in VOTERS:
            if one != other:
                opens_and_answers(parties, one, other)
                opened += 1
    return {
        "result": "each machine opened a channel to each other one, two frames went and came back; "
        "each side verified the other's proof over its own binding, its identity and its role",
        "channels": opened,
    }


def enrolled(fleet: Fleet, name: str, members: dict[str, str]) -> Deployment:
    """A deployment whose machines have their credentials and run nothing."""
    parties = Deployment(fleet, name)
    parties.found(members)
    authority = parties.start_authority()
    authority.wait_for("^tessera authority ready", 60)
    for who in members:
        if who != "second-peer":
            enroll(parties, who)
    parties.authority = authority
    return parties


def enroll(parties: Deployment, who: str) -> None:
    """Its machine asks for its credential, and asks again where the opening took longer than its
    deadline, as a node does by itself. It befalls a program that a machine's network filter does
    not know yet: one held up the first opening of a new file for 5 to 11 seconds."""
    place = parties.authority_place
    for _ in range(3):
        (said,) = parties.said(who, f"TesseraGatePeer enrollAt: {place.literal}", [place])
        if not said.endswith("an opening not done at the opening deadline"):
            break
        parties.fleet.asked_again += 1
    expect(said.startswith("enrolled "), who, said)


def listen_at(parties: Deployment, who: str) -> tuple[Process, Place]:
    """TesseraGatePeer as the responder of one channel, at the machine's gate."""
    machine = parties.fleet.of(who)
    place = machine.place("gate")
    command = parties.command(who, f"TesseraGatePeer serve: 1 at: {place.literal}", [place])
    process = machine.start(command, f"a responder of {who}", 90)
    process.wait_for("^gate: listening", 30)
    return process, place


def heard(process: Process) -> list[str]:
    expect(process.wait(60) == 0, process.why())
    lines = [line[6:] for line in process.lines if line.startswith("gate: ")]
    return [line for line in lines if not line.startswith("listening ")]


def opens_and_answers(parties: Deployment, one: int, other: int) -> None:
    process, place = listen_at(parties, f"node-{other}")
    said = parties.said(
        f"node-{one}",
        f"TesseraGatePeer openTo: 'node-{other}' at: {place.literal} "
        "role: { 1. 1 } peerRole: { 1. 1 }",
        [place],
    )
    met = heard(process)
    for lines, peer in ((said, other), (met, one)):
        expect(len(lines) == 2 and lines[1] == "closed 2", said, met)
        expect(lines[0].startswith(f"opened {two_peers.hexed(f'node-{peer}')} "), said, met)


def statements(fleet: Fleet) -> dict:
    parties = enrolled(fleet, "statements", {f"node-{n}": SIGNER for n in VOTERS})
    parties.authority.kill()  # its directories belong to one process at a time
    digest = hashlib.sha384(b"a manifest").digest()
    shapes = {  # as two_peer_run has them: the subject, the fence, the body
        1: ((1, None, None), (1, 1005), [1005, b"alice"]),
        2: ((1, None, None), (1, 1005), [1005]),
        3: ((None, None, None), (2, 2000), [1001, 2000]),
        10: ((1, 7, None), (5, 314), digest),
        11: ((1, 7, 1), (5, 315), digest),
        13: ((None, None, 3), (7, 1), [b"node-1", bytes(range(16, 32)), 3600000]),
        14: ((1, 7, 1), (5, 320), [2, digest]),
    }
    judged = 0
    for kind, parts in shapes.items():
        signers = ["authority"] if kind in (1, 2, 3, 13) else [f"node-{n}" for n in VOTERS]
        text = " ".join(two_peers.smalltalk(part) + "." for part in (kind, *parts))
        for signer in signers:
            (said,) = parties.said(signer, f"TesseraGatePeer sign: {{ {text} }}")
            word, statement, *chain = said.split()
            expect(word == "signed", said[:200])
            given = {"as signed": statement, **two_peers.altered(statement)}
            lines = "\n".join(" ".join((each, *chain)) for each in given.values())
            for number in VOTERS:
                if fleet.of(signer) is not fleet.machine(number):
                    judge(parties, number, f"type {kind} of {signer}", list(given), lines, kind)
                    judged += 1
    return {
        "result": "each type of statement was accepted on the machines that did not sign it, and "
        "refused there with a byte changed in the record and in each half of the signature",
        "types": len(shapes),
        "statements_judged": judged,
    }


def judge(parties, number: int, what: str, given: list[str], lines: str, kind: int) -> None:
    who = f"node-{number}"
    machine = parties.fleet.of(who)
    machine.write(
        machine.system.join(parties.directory(who, "data"), "statements"), (lines + "\n").encode()
    )
    said = parties.said(who, "TesseraGatePeer verifyIn: 'statements'")
    expect(len(said) == len(given) and said[0] == f"accepted {kind}", what, said)
    for where, line in zip(given[1:], said[1:]):
        expect(line.startswith("refused "), what, where, line)


def decisive(fleet: Fleet) -> dict:
    group = Group(fleet, "decisive")
    group.call("decisiveCaseWithPorts: {clients} authorityPort: {authority}")
    first = int(group.hears(r"^committed at node (\d)").group(1))
    group.kill(first)
    said = group.hears("^phase 1: .*").string
    expect(
        said.startswith(f"phase 1: leader {first} ended; retry at node ")
        and said.endswith(": committed, same receipt true; read 2"),
        said,
    )
    group.start_again(first)
    second = int(group.hears(r"^sent at node (\d)", 300).group(1))
    group.kill(second)
    said = group.hears("^'phase 2: .*", 300).string.strip("'")
    group.caller.wait(60)
    expect(
        said.startswith(f"phase 2: leader {second} ended after a lost reply; retry at node ")
        and said.endswith(": committed 1; bob committed 0; carol rejected; read 0"),
        said,
    )
    group.history()
    group.start_again(second)
    return {
        "result": "the leader's process was killed after a commit, and again after a sale whose "
        "reply was lost; the retry had the recorded result, and the item was sold once",
        "leaders_killed": [first, second],
    }


def first_enrollment(fleet: Fleet) -> dict:
    group = Group(fleet, "enrollment", first=(1, 2))
    group.commit()
    group.commits(5)
    began = time.monotonic()
    group.start_again(3)
    took = time.monotonic() - began
    group.kill(1)
    group.commits(10)  # two of three voters are up: none of these was made without node 3
    group.start_again(1)
    return {
        "result": "node 3, which nobody had seen, started with its two files and no further act; it "
        "enrolled, opened its channels, and the group committed with its vote while node 1 was down. "
        "What passed on the connection that enrolled was not looked at",
        "seconds_until_it_held_the_home": round(took, 1),
        **group.finish(),
    }


def revocation(fleet: Fleet) -> dict:
    group = Group(fleet, "revocation")
    group.commit()
    out = group.commits(10)
    others = [number for number in VOTERS if number != out]
    told = group.operate(f"revoke: 'node-{out}'")
    expect(told.startswith(f"revoked: machine node-{out}, number 1, disabled, credentials 0"), told)
    group.commits_at(others)
    group.commits(10)
    group.kill(out)
    group.nodes[out] = again = group.start_node(out)
    again.wait_for("no credential was issued to this machine", 60)
    group.commits(20)
    again.look()
    expect(not any(line.endswith(" ready") for line in again.lines), "it is back", *again.lines)
    again.kill()
    # Provisioned again, under the next number, it is the same voter with another key. §7.10, 'A
    # suspected secret', asks for the time until it is counted, and for the steps at the machine.
    began = time.monotonic()
    told = group.operate(f"expect: 'node-{out}' roles: {REPLICA}")
    expect(f"its secret node-{out}.p2" in told, told)
    group.carry(f"node-{out}.prov", "authority", f"node-{out}")
    group.carry_secret(f"node-{out}", 2)
    taken = group.step(f"node-{out}", f"takeIn: 'node-{out}.prov'")
    expect(taken.endswith(f"the secret node-{out}.p2 is here; it takes a new key pair"), taken)
    group.start_again(out)
    held = time.monotonic() - began
    group.kill(others[0])
    group.commits(10)  # two of three voters are up: none of these was made without its vote
    counted = time.monotonic() - began
    group.start_again(others[0])
    return {
        "result": "the leader was revoked while it committed; another node led on, and the revoked "
        "one did not come back by a restart; provisioned again, it was counted again",
        "revoked": out,
        "seconds_from_provisioning_until_it_held_the_home": round(held, 1),
        "seconds_from_provisioning_until_ten_commits_with_its_vote": round(counted, 1),
        "steps_at_the_machine": ["its .prov file", "its secret", "takeIn:", "the node's start"],
        **group.finish(),
    }


def rotation(fleet: Fleet) -> dict:
    group = Group(fleet, "rotation")
    group.commit()
    leader = group.commits(10)
    who = f"node-{leader}"
    keys = group.directory(who, "keys")
    before = set(fleet.of(who).names(keys))
    told = group.operate(f"rotate: '{who}'")
    expect(told.startswith(f"ordered: machine {who}, number 1, enabled"), told)
    group.nodes[leader].wait_for("this machine's key was changed on the order ", 60)
    group.commits(20)
    after = set(fleet.of(who).names(keys))
    expect(len(before) == len(after) == 1 and before != after, "one key pair in place of another")
    group.kill(leader)
    group.start_again(leader)
    return {
        "result": "the machine that led changed its key pair on an order while the group committed; "
        "the old pair is gone, and the node starts with the new one",
        "rotated": leader,
        **group.finish(),
        "longest_seconds_between_commits": longest_pause(group.entries),
    }


def copied_directory(fleet: Fleet) -> dict:
    group = Group(fleet, "copied")
    group.commit()
    group.commits(10)
    group.kill(3)
    source, target = fleet.machine(3), fleet.machine(1)
    archive, between = source.path("data.tar"), fleet.work / "data.tar"
    source.run(["tar", "-cf", archive, "-C", group.directory("node-3", "data"), "."], "pack")
    source.fetch(archive, between)
    # The copy's party stands beside node 1, with the data directory and with no key and no secret.
    copy = Copied(group, target)
    target.send(between, target.path("data.tar"))
    between.unlink()
    target.run(["tar", "-xf", target.path("data.tar"), "-C", copy.directory("data")], "unpack")
    group.start_again(3)
    peer, authority = group.places("peer")[1], group.authority_place
    opens = f"openTo: 'node-2' at: {peer.literal} role: {{ 1. 1 }} peerRole: {{ 1. 1 }}"
    no_key = "cannot sign with the key 'node-3'"
    copy.is_refused(no_key, f"TesseraGatePeer {opens}", [peer])
    lost = "this machine has lost the key pair of its credential"
    copy.is_refused(lost, f"TesseraGatePeer enrollAt: {authority.literal}", [authority])
    starts = (
        f"(TesseraNodeMain node: 3 peerPorts: {literals(group.places('peer'))} clientPorts: "
        f"{literals(group.places('client'))} authorityPort: {authority.literal}) {HOME}; run"
    )
    keyless = "this process does not hold the key of the machine's credential"
    copy.is_refused(keyless, starts, [*group.places("peer")[:2], authority])
    group.commits(10)
    return {
        "result": "the data directory of machine 3 on machine 1, without keys and secrets, opened no "
        "channel, could not enroll and did not start as node 3; the group went on",
        "refusals": {"a channel": no_key, "an enrollment": lost, "a start": keyless},
        **group.finish(),
    }


class Copied:
    """Whoever holds a copy of node 3's data directory on another machine."""

    def __init__(self, group: Group, machine: Machine):
        self.group, self.machine = group, machine
        machine.make(self.directory("data"))
        machine.make_private(self.directory("keys"), self.directory("secrets"))

    def directory(self, kind: str) -> str:
        return self.machine.path(self.group.name, "copy", kind)

    def process(self, expression: str, connect, seconds: int) -> Process:
        command = [self.machine.manytalk, "run", "--image", self.machine.image, "--no-step-limit"]
        for kind in ("data", "keys", "secrets"):
            command += [f"--{kind}-dir", self.directory(kind)]
        for place in connect:
            command += ["--connect", str(place)]
        return self.machine.start([*command, "--eval", expression], "the copy", seconds)

    def is_refused(self, why: str, expression: str, connect) -> None:
        """A process of the copy ends for the reason `why`, with nothing opened before."""
        process = self.process(expression, connect, 60)
        process.wait(65)
        said = [line for line in process.lines if line.startswith(("gate: ", "tessera node"))]
        reason = process.why()
        expect(process.code == 1 and why in reason, "refused for another reason", reason, *said)
        expect(not any(re.search("opened|enrolled| ready", line) for line in said), *said)


PATIENT = ("--deadline", "15")
ISSUERS = "it needs the key of the deployment's issuer, which the second peer does not hold here"
ELSEWHERE = {  # variants of the second peer that two_peer_run.py alone plays, each with its reason
    "recorded": "it sends the bytes of an earlier connection",
    "refused-credential": "it needs a machine that was revoked in another deployment",
    "floor-lowered": ISSUERS,
    "floor-revocations-dropped": ISSUERS,
    "floor-suites-dropped": ISSUERS,
}


def second_peer(fleet: Fleet) -> dict:
    parties = enrolled(fleet, "peers", {"node-1": REPLICA, "second-peer": SECOND_PEER})
    machine = fleet.machine(fleet.roles["caller"])
    if machine is fleet.machine(1):
        machine = fleet.machine(2)
    expect(machine.tools is not None, f"machine {machine.number}'s inventory names no tools")
    peer = SecondPeer(parties, machine)
    probe = peer.events("probe")[-1]
    expect(not probe["lacking"], f"machine {machine.number} lacks {probe['lacking']}")
    peer.provision()
    identity = "TesseraTce hexOf: TesseraGatePeer store trust credential identity"
    (peer.node_credential,) = parties.said("node-1", f"TesseraGatePeer say: ({identity})")
    place = parties.authority_place
    events = peer.events("enroll", *peer.side, "--address", place.address, "--port", place.port)
    expect(events[-1].get("outcome") == "installed", events[-1])
    parties.authority.kill()
    parties.step("authority", "forget: 'second-peer.p1'")
    variants = [each for each in peer.events("variants") if each["event"] == "variant"]
    failed, played = [], 0
    for where, plays, written in (
        ("initiator open", peer.opens, two_peers.PORT_ANSWERS_OPENING),
        ("responder open", peer.accepts, two_peers.PORT_OPENS),
    ):
        names = [each["name"] for each in variants if where in each["where"]]
        for name in ["", *(name for name in names if name not in ELSEWHERE)]:
            played += 1
            try:
                plays(name, written.get(name, ""))
            except Failed as failure:
                failed.append(f"{where} {name or 'honestly'}: {failure}")
    expect(not failed, f"{len(failed)} of {played} openings", *failed)
    return {
        "result": f"the second peer, on machine {machine.number}, enrolled at the port's authority, "
        "and opened and accepted channels with node 1; the port refused each hostile variant for its "
        "reason. Its enrollments and rotations with hostile variants run on one machine alone "
        "(two_peer_run.py)",
        "openings": played,
        "openssl": probe["openssl"],
        "variants_not_played": ELSEWHERE,
    }


class SecondPeer:
    """``second_peer`` on a machine of the fleet, and node 1 of the port on machine 1."""

    def __init__(self, parties: Deployment, machine: Machine):
        self.parties, self.machine = parties, machine
        self.file = machine.path(parties.name, "second-peer.json")
        self.side = ("--side", self.file)

    def command(self, *arguments) -> list[str]:
        # PYTHONPATH is not to be set on a machine; the module is found from its directory.
        begin = f"import sys; sys.path.insert(0, '{self.machine.tools}'); "
        begin += "sys.dont_write_bytecode = True; "
        begin += "from runpy import run_module; run_module('second_peer', run_name='__main__')"
        return [self.machine.python, "-c", begin, *map(str, arguments)]

    def events(self, *arguments) -> list[dict]:
        process = self.machine.start(self.command(*arguments), "the second peer", 60)
        process.wait(65)
        return self.said(process)

    @staticmethod
    def said(process: Process) -> list[dict]:
        events = [json.loads(line) for line in process.lines if line.startswith("{")]
        expect(bool(events), "the second peer said nothing", process.why())
        return events

    def provision(self) -> None:
        """Its side's file, with its own enrollment secret, which goes from the authority's machine
        to its own as every machine's does."""
        parties = self.parties
        authority = parties.fleet.of("authority")
        (root,) = parties.said(
            "node-1", "TesseraGatePeer say: (TesseraTce hexOf: TesseraGatePeer store trust rootKey)"
        )
        path = authority.system.join(parties.directory("authority", "secrets"), "second-peer.p1")
        side = {
            "profile": two_peers.hexed(two_peers.PROFILE),
            "deployment": two_peers.hexed(DEPLOYMENT),
            "lineage": 1,
            "machine": two_peers.hexed("second-peer"),
            "trust_root": root,
            "authority": two_peers.hexed("authority"),
            "provisioning": 1,
            "enrollment_secret": authority.read(path)[12:60].hex(),
        }
        self.machine.make(self.machine.path(parties.name))
        self.machine.write(self.file, json.dumps(side).encode())
        self.events("key", *self.side)

    def opens(self, variant: str, wanted: str) -> None:
        process, place = listen_at(self.parties, "node-1")
        more = ["--hostile", variant, *PATIENT] if variant else ["--key-update"]
        if variant == "proof-names-responder":
            more += ["--peer-credential", self.node_credential]
        try:
            events = self.events(
                "connect", *self.side, "--address", place.address, "--port", place.port,
                "--peer", two_peers.hexed("node-1"), "--role", "replica:2",
                "--peer-role", "replica:1", *more,
            )  # fmt: skip
            self.judge(variant, wanted, heard(process), events)
        finally:
            process.kill()  # one that waits on would hold node 1's directory from the next opening

    def accepts(self, variant: str, wanted: str) -> None:
        place = self.machine.place("gate")
        more = ["--hostile", variant, *PATIENT] if variant else []
        process = self.machine.start(
            self.command(
                "listen", *self.side, "--address", place.address, "--port", place.port,
                "--lifetime", 40, *more,
            ),
            "the second peer", 60,
        )  # fmt: skip
        try:
            process.wait_for('"listening"', 30)
            role = "{ 3. nil }" if variant == "role-not-held-responder" else "{ 1. 2 }"
            said = self.parties.said(
                "node-1",
                f"TesseraGatePeer openTo: 'second-peer' at: {place.literal} role: {{ 1. 1 }} "
                f"peerRole: {role}",
                [place],
            )
            process.wait(60)
            self.judge(variant, wanted, said, self.said(process))
        finally:
            process.kill()

    def judge(self, variant: str, wanted: str, said: list[str], events: list[dict]) -> None:
        try:
            if variant:
                try:
                    two_peers.expect_played(variant, events)
                except two_peers.Failed as failure:
                    raise Failed(f"{failure}; the port: {said}") from None
            if wanted:
                expect(len(said) == 1, said, events)
                two_peers.expect_reason(wanted, said[0], events)
            else:
                expect(said[-1] == "closed 2" and len(said) == 2, said, events)
                expect(events[-1].get("outcome") == "channel", events)
        except two_peers.Failed as failure:
            raise Failed(str(failure)) from None


CHECKPOINTS = "#(6400000 60000000 40000000)"  # a tick, T_retire, twice the time to a checkpoint


def described_in(text: str) -> dict[str, str]:
    """What `manytalk inspect` says of an image, by its names, without the first line: that is the
    image's path, which every machine has its own of."""
    pairs = (line.split(":", 1) for line in text.splitlines()[1:] if ":" in line)
    return {name.strip(): value.strip() for name, value in pairs}


def images(fleet: Fleet) -> dict:
    def described(machine: Machine) -> dict:
        return described_in(
            machine.run([machine.manytalk, "inspect", machine.image], "describe the image")
        )

    first, *others = fleet.each(described)
    for number, other in enumerate(others, 2):
        differs = [name for name in first if first[name] != other.get(name)]
        expect(not differs and len(first) == len(other), f"machine {number}'s image differs", differs)
    group = Group(fleet, "images", scaled=CHECKPOINTS)
    group.call(
        "slowPathCaseWithPorts: {clients} authorityPort: {authority} signalPort: {signal}",
        f" scaled: {CHECKPOINTS}",
    )
    group.commits(5)
    time.sleep(28)  # the first checkpoint is cut twenty seconds after the first commit
    group.commits(5)
    said = group.finish()
    included = [
        entry["record"] for entry in group.entries
        if (entry.get("record") or {}).get("control") == "inclusion"
    ]  # fmt: skip
    expect(bool(included), "no checkpoint was included in the run")
    holders = sorted(max((record["holders"] for record in included), key=len))
    expect(len(holders) >= 2, "one voter alone held the checkpoint", included)
    for number in VOTERS:
        group.nodes[number].kill()
    identities = {number: manifest_of(group, number) for number in VOTERS}
    expect(len(set(identities.values())) == 1, "the manifest identities differ")
    return {
        "result": "the images agree in everything that they say of themselves, the hash of their "
        "sources included, and so do the manifest identities; the voters of machines "
        f"{', '.join(map(str, holders))} hold copies of one checkpoint with one checksum. "
        "The manifest identity is derived from the deployment's name alone (profile.md, difference "
        "19): the sources' hash is what compares the code",
        "corpus_hash": first.get("corpus hash", ""),
        "checkpoints": len(included),
        **said,
    }


def manifest_of(group: Group, number: int) -> str:
    (said,) = group.said(
        f"node-{number}",
        "TesseraGatePeer say: (TesseraTce hexOf: (TesseraNodeMain configurationFromFacts: "
        f"(TesseraNodeMain cachedFactsIn: SystemData) {HOME}) manifest)",
    )
    return said


# Runs with somebody at a machine.


def away_from(fleet: Fleet, group: Group) -> int:
    """Have a node lead whose machine is neither the authority's nor the caller's, by ending the
    others' processes in turn; that machine is the one that somebody then attends to."""
    kept = set(fleet.roles.values())
    wanted = [number for number in VOTERS if number not in kept]
    expect(bool(wanted), "a machine with a voter and neither the authority nor the caller")
    for _ in range(20):
        leader = group.commits(5)
        if leader in wanted:
            return leader
        group.kill(leader)
        group.commits(3)
        group.start_again(leader)
    raise Failed("another machine's node led each time")


def attended(fleet: Fleet, name: str, before: str, after: str, while_away: Callable) -> dict:
    """Somebody does `before` to the leader's machine, and `after` once `while_away`, given the
    group and the machine's number, has seen what it waits for."""
    group = Group(fleet, name, longest=HELPED)
    group.commit()
    number = away_from(fleet, group)
    fleet.ask(before.format(number=number))
    began = time.monotonic()
    while_away(group, number)
    fleet.ask(after.format(number=number))
    lasted = time.monotonic() - began
    group.knows(number)
    group.commits(20)
    return {
        "machine": number,
        "seconds_between_the_two_acts": round(lasted),
        **group.finish(),
        "longest_seconds_between_commits": longest_pause(group.entries),
    }


def others_commit(group: Group, number: int, seconds: int) -> None:
    """The other two nodes commit, for so many seconds at least."""
    began = time.monotonic()
    others = [each for each in VOTERS if each != number]
    group.commits_at(others)
    while time.monotonic() - began < seconds:
        expect(group.commits(5) in others, f"node {number} still leads")


def off_the_network(fleet: Fleet) -> dict:
    return {
        "result": "the leader's machine was taken off the network, as somebody said; another node "
        "led, and the first came back to the same log",
        **attended(
            fleet, "network",
            "Take machine {number} off the network now (its cable, or its network switched off).",
            "Put machine {number} back on the network.",
            lambda group, number: others_commit(group, number, 30),
        ),
    }  # fmt: skip


def asleep(fleet: Fleet) -> dict:
    return {
        "result": "the leader's machine slept, as somebody said, for longer than its lease of 20 "
        "seconds; the others committed meanwhile, and its log is theirs",
        **attended(
            fleet, "sleep",
            "Put machine {number} to sleep now.",
            "Wake machine {number}.",
            lambda group, number: others_commit(group, number, 60),
        ),
    }  # fmt: skip


def wall_clocks(fleet: Fleet) -> dict:
    def is_apart(group: Group, number: int) -> None:
        apart = abs(fleet.machine(number).clock() - time.time())
        expect(apart > 3000, f"the clock of machine {number} is {apart:.0f} s apart, not an hour")
        group.commits(100)

    return {
        "result": "the wall clock of the leader's machine was an hour off; nothing changed",
        **attended(
            fleet, "clocks",
            "Set the wall clock of machine {number} an hour ahead now.",
            "Set the wall clock of machine {number} right again.",
            is_apart,
        ),
    }  # fmt: skip


def quiet_hour(fleet: Fleet, seconds: int = 4200) -> dict:
    group = Group(fleet, "quiet", longest=HELPED)
    processes = {"authority": group.authority, **{f"node {n}": group.nodes[n] for n in VOTERS}}

    def measured() -> dict:
        return {name: process.measures() for name, process in processes.items()}

    group.knows(1)
    before = measured()
    fleet.ask(f"Nobody is to touch the machines for {seconds // 60} minutes from now on; they stay awake.")
    time.sleep(seconds)
    after = measured()
    grown = {}
    for name, process in processes.items():
        expect(not process.look(), f"{name} ended")
        memory, files = zip(before[name], after[name])
        grown[name] = {"memory_kib": memory, "open_files": files}
        expect(files[1] <= files[0] + 8, f"{name} has more files open", files)
    group.commit()
    group.commits(20)
    return {
        "result": f"a group that nobody asked anything for {seconds} seconds went on; whether each "
        "rekeying passed is not told apart from a channel that was opened again",
        "before_and_after": grown,
        **group.finish(),
    }


def longest_pause(events: list[dict]) -> float:
    """The longest time between two answers that the caller received, by its own clock."""
    times = sorted(event["time"] for event in events if event.get("kind") == "reply")
    gaps = [later - earlier for earlier, later in zip(times, times[1:])]
    return round(max(gaps, default=0) / 1000, 2)


@dataclass(frozen=True)
class Run:
    name: str
    title: str
    play: Callable[[Fleet], dict]
    attended: str = ""  # what somebody has to do, for a run that is not played otherwise


RUNS = [
    Run("M3-01", "channels between every pair of machines", openings),
    Run("M3-02", "statements signed on one machine, judged on the others", statements),
    Run("M3-03", "the decisive case (§8)", decisive),
    Run("M3-04", "the leader's machine off the network", off_the_network, "a cable or a switch"),
    Run("M3-05", "a machine that sleeps past its lease", asleep, "a machine put to sleep"),
    Run("M3-06", "wall clocks an hour apart", wall_clocks, "a machine's clock set"),
    Run("M3-07", "the first enrollment of a machine", first_enrollment),
    Run("M3-08", "a machine revoked while it commits", revocation),
    Run("M3-09", "a key rotation of the machine that leads", rotation),
    Run("M3-10", "a data directory copied to another machine", copied_directory),
    Run("M3-11", "the second peer on another machine", second_peer),
    Run("M3-12", "the same image everywhere, and a checkpoint verified elsewhere", images),
    Run("M3-13", "a quiet group for an hour", quiet_hour, "an hour in which nobody touches it"),
]


# The report.


class Mask:
    """Takes out of a text what would tell whose machines these are."""

    def __init__(self, machines: list[Machine]):
        known: dict[str, str] = {}
        for machine in machines:
            of = f"machine {machine.number}'s"
            for path in (machine.directory, machine.manytalk, machine.image, machine.tools):
                known.setdefault(path or "", f"<{of} path>")
            known.setdefault(machine.address, f"<{of} address>")
            known.setdefault(getattr(machine.reach, "alias", ""), f"<machine {machine.number}>")
        for name in (socket.gethostname(), socket.gethostname().split(".")[0], getpass.getuser()):
            known.setdefault(name, "<name>")
        self.known = sorted(((k, v) for k, v in known.items() if k), key=lambda pair: -len(pair[0]))

    def text(self, text: str) -> str:
        for known, instead in self.known:
            text = re.sub(rf"(?<![\w.]){re.escape(known)}(?![\w])", instead, text)
        text = re.sub(r"\b\d{1,3}(\.\d{1,3}){3}\b", "<address>", text)
        text = re.sub(r"(?<![\w])[0-9a-fA-F]{0,4}(:[0-9a-fA-F]{0,4}){3,7}(?![\w])", "<address>", text)
        path = r"(/|\b[A-Za-z]:[/\\])(Users|home|private|tmp|var)[/\\][^\s'\";,)]*"
        return re.sub(path, "<path>", text)

    def __call__(self, value):
        if isinstance(value, str):
            return self.text(value)
        if isinstance(value, dict):
            return {self(key): self(each) for key, each in value.items()}
        return [self(each) for each in value] if isinstance(value, (list, tuple)) else value


def play(fleet: Fleet, run: Run) -> dict:
    began = time.monotonic()
    started = [len(machine.processes) for machine in fleet.machines]
    try:
        seen = {"passed": True, **run.play(fleet)}
    except (Failed, two_peers.Failed) as failure:
        seen = {"passed": False, "result": str(failure)}
    except (KeyError, IndexError, ValueError, TypeError) as failure:
        # What a process wrote was not what the run reads; its text may be anything.
        seen = {"passed": False, "result": f"{type(failure).__name__} in what the run read"}
    seconds = round(time.monotonic() - began, 1)

    def end(machine: Machine) -> None:
        for process in machine.processes[started[machine.number - 1] :]:
            try:
                process.kill()
            except Failed:
                pass  # `leave` says so at the end

    fleet.each(end)
    return {"run": run.name, "title": run.title, **seen, "seconds": seconds}


def check(histories: Path, checker: Path | None) -> dict:
    """The verdict of the checker that was written apart on every history of the runs."""
    name = "histories_in_tessera_histories"
    if checker:
        command = [str(checker), name, "--nocapture"]
    else:
        command = ["cargo", "test", "-q", "-p", "mt-conformance", "--test", "tessera_oracle", name]
        command += ["--", "--nocapture"]
    ran = subprocess.run(
        command, cwd=ROOT, env={**os.environ, "TESSERA_HISTORIES": str(histories)},
        capture_output=True, text=True, check=False,
    )  # fmt: skip
    found = re.search(r"(\d+) histories checked, (\d+) rejected", ran.stdout + ran.stderr)
    if found is None:
        return {"error": (ran.stderr or ran.stdout).strip()[-600:]}
    checked, rejected = map(int, found.groups())
    seen = {"checked": checked, "rejected": rejected}
    if rejected:
        seen["error"] = (ran.stdout + ran.stderr).strip()[-1600:]
    return seen


def named_openings(machines: list[Machine], roles: dict[str, int]) -> list[str]:
    """What the runs open beyond loopback, and on whom they call, for whoever starts them."""
    lines = []
    for machine in machines:
        if machine.is_beyond_loopback:
            ports = ["peer", "client", "gate"] if machine.number in VOTERS else ["gate"]
            ports += ["authority"] if machine.number == roles["authority"] else []
            named = ", ".join(f"{machine.ports[port]} ({port})" for port in ports)
            reach = f"over ssh as {machine.reach.alias}" if machine.reach.kind == "ssh" else "here"
            lines.append(f"machine {machine.number}, {reach}: listens on {machine.address}: {named}")
    return lines


def leave(fleet: Fleet) -> dict[str, str]:
    """Remove what was made on every machine; what is left, by machine."""
    left = fleet.each(lambda machine: machine.leave())
    return {f"machine {number}": what for number, what in enumerate(left, 1) if what}


def interrupted(_number, _frame) -> None:
    raise KeyboardInterrupt


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="machines_run", description=__doc__.split("\n", 1)[0])
    parser.add_argument("inventory", type=Path, nargs="?")
    parser.add_argument("--network", action="store_true")
    parser.add_argument("--only", action="append", default=[])
    parser.add_argument("--attended", action="store_true")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--histories", type=Path)
    parser.add_argument("--checker", type=Path)
    parser.add_argument("--unchecked", action="store_true")
    parser.add_argument("--list", action="store_true")
    given = parser.parse_args(arguments)
    if given.list:
        for run in RUNS:
            print(f"{run.name}  {run.title}{run.attended and f' (attended: {run.attended})'}")
        return 0
    chosen = [
        run for run in RUNS
        if bool(run.attended) == given.attended
        and (not given.only or any(text in run.name for text in given.only))
    ]  # fmt: skip
    try:
        expect(given.inventory is not None, "an inventory is needed")
        machines, roles = inventory_from(given.inventory.read_text())
        expect(bool(chosen), "no run has that name, or it needs --attended")
        opening = named_openings(machines, roles)
        expect(
            given.network or not opening,
            "the inventory goes beyond loopback, which needs --network",
        )
    except (Failed, OSError, UnicodeDecodeError) as failure:
        print(f"machines_run: {failure}", file=sys.stderr)
        return 2
    for line in opening:
        print(f"this run opens: {line}", flush=True)
    mask = Mask(machines)

    def tell(text: str) -> None:
        print(mask(text), flush=True)

    for number in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, interrupted)
    with tempfile.TemporaryDirectory(prefix="machines-run-") as scratch:
        histories = Path(scratch) / "histories"
        histories.mkdir()
        fleet = Fleet(machines, roles, Path(scratch), histories, tell, ask_somebody)
        report = carry_out(fleet, chosen, given)
        if given.histories:
            shutil.copytree(histories, given.histories, dirs_exist_ok=True)
    report["not_run"] = {
        run.name: f"needs somebody: {run.attended}" if run.attended else "not chosen"
        for run in RUNS if run not in chosen
    }  # fmt: skip
    about = report.pop("machines")
    report = {"machines": about, **mask(report)}
    if given.report:
        given.report.write_text(json.dumps(report, indent=1) + "\n")
    return summary(report, tell)


def ask_somebody(text: str) -> None:
    print(f"\n>>> {text}\n>>> Then press Enter: ", end="", flush=True)
    input()


def carry_out(fleet: Fleet, chosen: list[Run], given) -> dict:
    """Play the runs, and leave nothing behind, whatever happens."""
    beyond = any(machine.is_beyond_loopback for machine in fleet.machines)
    report: dict = {"runs": [], "stopped": ""}
    try:
        fleet.each(lambda machine: machine.claim())
        fleet.about = dict(enumerate(fleet.each(lambda machine: machine.about()), 1))
        fleet.equip()
        for run in chosen:
            fleet.tell(f"{run.name}: {run.title}")
            seen = play(fleet, run)
            report["runs"].append(seen)
            word = "ok" if seen["passed"] else "FAILED"
            fleet.tell(f"  {word}, {seen['seconds']} s: {seen['result']}")
    except KeyboardInterrupt:
        report["stopped"] = "interrupted"
    except (Failed, OSError) as failure:
        report["stopped"] = str(failure)
    finally:
        # A second interrupt must not stop this from leaving the machines as they were.
        for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(number, signal.SIG_IGN)
        report["left"] = leave(fleet)
        signal.signal(signal.SIGINT, signal.default_int_handler)
    written = sorted(fleet.histories.glob("*.jsonl"))
    if given.unchecked or not written:
        report["histories"] = {"written": len(written), "not_checked": bool(written)}
    else:
        report["histories"] = check(fleet.histories, given.checker)
    report["commit"] = fleet.commit + (" and changes to it" if fleet.changed else "")
    report["conditions"] = {
        "network": "the machines' own" if beyond else "loopback of one machine",
        "lease_seconds": 20,
        "enrollments_asked_again": fleet.asked_again,
        "times": "by this program's clock, looking at each process every "
        + ", ".join(sorted({f"{m.reach.pause:g} s ({m.reach.kind})" for m in fleet.machines})),
    }
    report["machines"] = [
        {
            "number": machine.number, "system": machine.system.name,
            "version": fleet.about.get(machine.number, "not reached"),
            "reached": machine.reach.kind,
            "program": "built there from the commit" if machine.number in fleet.built
            else "taken from a path",
            "does": [f"voter {machine.number}"] * (machine.number in VOTERS)
            + [role for role, number in fleet.roles.items() if number == machine.number],
        }
        for machine in fleet.machines
    ]  # fmt: skip
    return report


def summary(report: dict, tell: Callable[[str], None]) -> int:
    failed = [run["run"] for run in report["runs"] if not run["passed"]]
    checked = report["histories"]
    tell(f"machines_run: {len(report['runs'])} runs, {len(failed)} failed; histories: {checked}")
    for name, why in report["not_run"].items():
        tell(f"not run: {name}, {why}")
    if report["stopped"]:
        tell(f"stopped: {report['stopped']}")
    for machine, what in report["left"].items():
        tell(f"left on {machine}: {what}")
    wrong = failed or report["stopped"] or report["left"] or checked.get("error")
    return 1 if wrong or not report["runs"] else 0


if __name__ == "__main__":
    sys.exit(main())
