#!/usr/bin/env python3
"""Play TESSERA's machine trust between two peers that share no code (TESSERA §7.10, "Two
independent peers"): this port, and ``second_peer`` beside this file, which was written from the
specification alone.

Every case makes one connection, or one statement, between a process of the port
(``TesseraGatePeer`` in the project's image) and one of the second peer, on 127.0.0.1 and on
directories made for the case. What each side says of it must be what is written here:

- **statements**: each verifies the other's signed statement of every type of Phase 0, and refuses
  it with one byte changed, in what is signed and in each half of the signature, and refuses one
  that the signer's role does not permit;
- **enroll**: each enrolls at the other, which is the issuer for the run under a master secret of
  its own, and as the issuer or the machine that asks it refuses the other's hostile variants;
- **rotate**: each changes its key pair at the other's issuer, on an order (§6.5.3, "Key rotation"):
  honestly, after a lost answer, after the order was withdrawn, with two requests at once, and with
  the hostile variants of a rotation; the port's issuer commits one rotation, or none, and marks
  nobody but for a key or a secret that is not the machine's;
- **open**: each opens a channel to the other and accepts one, with nothing known of the other's
  credential, and again after the other has renewed; both derive one binding, frames pass both ways,
  and each refuses the other's hostile variants;
- **carrier**: other certificates change nothing, and a machine in the middle is refused by both.

A refusal counts only for the reason that is written beside the variant, and only if the second
peer had an occasion to play it. After a refused enrollment the machine
enrolls honestly, as if nothing had been.

Usage, from anywhere:
    python3 -B tessera/tools/two_peer_run.py [--manytalk BIN] [--image IMG] [--only TEXT]
                                             [--report FILE] [--transcripts DIR] [--jobs N]

``--manytalk`` defaults to ``target/release/manytalk`` under the repository, ``--image`` to the
project's image built into a scratch directory. ``--only`` runs the cases whose name holds TEXT,
``--report`` writes the results as JSON, ``--transcripts`` keeps what the second peer saw pass.
Exit codes: 0 every case went as written, 1 one did not, 2 a bad argument, or a lacking binary or
OpenSSL. Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent.parent
PROFILE, DEPLOYMENT = "MT-P0-1-v7", "gate"
LIMIT = 60.0  # seconds for one process; an opening ends by itself after ten

# What the port says when it refuses a variant of the second peer. "" stands for one that changes
# nothing: a ticket or early data that is offered is passed over, and the handshake is a whole one.
CARRIER = "the secure carrier of connection .* failed"
SIGNATURE = "a signature that does not verify"
OTHER_CONNECTION = "a proof bound to another connection"
OTHER_CREDENTIAL = "a proof under another credential than the one presented"
LATE = "an opening not done at the opening deadline"
ENDED = "the connection ended during its opening"
OTHER_PEER = "a proof to a side with another credential"
FALSE_FLOOR = "a floor of a higher sequence that "
HALVES = [f"{half}-{how}" for half in ("mldsa", "ed25519") for how in ("missing", "altered")]
ANYONE = {
    **dict.fromkeys(("group-classical", "suite-other"), CARRIER),
    "length-over": "an opening message over the opening bound",
    "deep-nesting": "malformed: ",
    **dict.fromkeys(("silent", "length-at-bound"), LATE),
}
WHO_PROVES = {  # a side with a credential: either of an opening, and the issuer's machine
    **ANYONE,
    **{f"{what}-{half}": SIGNATURE for what in ("credential", "floor", "proof") for half in HALVES},
    "composite-sha384": SIGNATURE,
    "digest-sha512": OTHER_CREDENTIAL,
    "proof-own": OTHER_CREDENTIAL,
    "proof-side": "a proof of the other side",
    "proof-peer": OTHER_PEER,
    "floor-lowered": FALSE_FLOOR + "lowers the epoch",
    "floor-revocations-dropped": FALSE_FLOOR + "withdraws a revocation",
    "floor-suites-dropped": FALSE_FLOOR + "accepts a retired suite again",
    **dict.fromkeys(("proof-binding", "recorded"), OTHER_CONNECTION),
}
AN_INITIATOR = {
    **dict.fromkeys(("group-beside", "scheme-other"), CARRIER),
    **dict.fromkeys(("ticket", "early-data"), ""),
    "early-message": "bytes behind an opening message that is not answered yet",
}
A_RESPONDER = {"scheme-other-responder": CARRIER, "tickets-given": ""}
NAMES = ("suite", "profile", "lineage", "deployment", "initiator", "responder")
BOUND = dict.fromkeys((f"bound-{name}" for name in NAMES), OTHER_CONNECTION)
# As the responder of an opening, as its initiator, as the issuer that is asked to certify a key,
# and as the machine that asks.
PORT_ANSWERS_OPENING = {
    **WHO_PROVES, **AN_INITIATOR, **BOUND,
    **{f"context-{name}": "a context of another suite, deployment or lineage"
       for name in ("suite", "lineage", "deployment")},
    "context-profile": "a context of another profile version",
    "context-initiator": "a credential of another machine than the context names",
    "context-responder": "a context that names another responder",
    "proof-names-responder": OTHER_PEER,
    "role-not-held": "a role that the credential does not hold",
    "refused-credential": "a credential that the floor refuses",
}  # fmt: skip
PORT_OPENS = {
    **WHO_PROVES, **A_RESPONDER, **BOUND,
    **{f"context-{name}": "another context than the one sent" for name in NAMES},
    "role-not-held-responder": "a role that the credential does not hold",
    "proof-names-nobody": OTHER_PEER,
    "refused-credential": "a credential that the floor refuses",
    "early-message": "malformed: no opening message",
}  # fmt: skip
PORT_ISSUES = {
    **ANYONE, **AN_INITIATOR,
    **{f"request-{half}": "a request not signed by the key it names" for half in HALVES},
    **dict.fromkeys(("recorded", "request-binding", "request-other-machine"),
                    "a request that is not of this connection"),
    **dict.fromkeys(("code-wrong", "secret-other"), "a code that does not verify"),
    **dict.fromkeys(("key-other", "enroll-while-rotating"), "a request that the record refuses"),
    "number-earlier": "no enabled record of that machine and number",
    "message-behind-request": "bytes behind an opening message that is not answered yet",
    "message-behind-answer": "",
}  # fmt: skip
PORT_ENROLLS = {
    **WHO_PROVES, **A_RESPONDER,
    **{f"issued-{half}": SIGNATURE for half in HALVES},
    "issued-other-issuer": SIGNATURE,
    "false-issuer": "a machine that is no identity authority",
    "early-message": "malformed: no answer to a request to certify a key",
    "message-with-answer": "",
    **dict.fromkeys(("lose-answer", "stop-before-commit"), ENDED),
}  # fmt: skip
# The same two, asked for a key rotation: the issuer, and the machine that asks.
PORT_ROTATES = {
    **{name: why for name, why in PORT_ISSUES.items() if name != "enroll-while-rotating"},
    **{f"request-{half}": "a request not signed by both keys it names" for half in HALVES},
    "old-signature-missing": "a request not signed by both keys it names",
    "old-signature-other": "a request not signed by both keys it names",
    "order-unknown": "",  # answered with a credential over the key that the machine has
}
PORT_ASKS_TO_ROTATE = {name: why for name, why in PORT_ENROLLS.items() if name != "false-issuer"}
# Variants without a case, each with its place, and why.
NOT_PLAYED = {
    ("responder rotate", "false-issuer"): "needs a machine that no issuer of its own certified",
}


class Failed(Exception):
    """A case, or a step before the cases, that did not go as written."""


@dataclass(frozen=True)
class Case:
    name: str
    play: Callable[[Path], str]


def hexed(text: str) -> str:
    return text.encode().hex()


def literal(data: bytes) -> str:
    """The Smalltalk literal of some bytes."""
    return "#[" + " ".join(map(str, data)) + "]"


class Gate:
    """The two programs, and the machines that are made once and copied for every case."""

    def __init__(self, manytalk: Path, image: Path, work: Path, transcripts: Path | None):
        self.manytalk, self.image, self.work = manytalk, image, work
        self.transcripts = transcripts

    # The second peer.

    def _peer(self, arguments) -> list[str]:
        return [sys.executable, "-B", "-m", "second_peer", *map(str, arguments)]

    @staticmethod
    def _events(text: str) -> list[dict]:
        return [json.loads(line) for line in text.splitlines() if line.startswith("{")]

    def peer(self, *arguments) -> list[dict]:
        """Run one command of the second peer to its end, and answer its events."""
        ran = subprocess.run(
            self._peer(arguments), cwd=TOOLS, capture_output=True, text=True, timeout=LIMIT
        )
        events = self._events(ran.stdout)
        if not events:
            raise Failed(f"second_peer {arguments[0]}: {(ran.stderr or ran.stdout).strip()[-600:]}")
        return events

    def peer_listens(self, *arguments) -> tuple[subprocess.Popen, int]:
        """Start the second peer as a responder, and answer its process and its port."""
        process = subprocess.Popen(
            self._peer(("listen", "--lifetime", LIMIT / 2, *arguments)),
            cwd=TOOLS, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )  # fmt: skip
        line = process.stdout.readline()
        if not line.startswith("{"):
            process.kill()
            raise Failed(f"second_peer listen: {line}{process.communicate()[0][-600:]}")
        return process, json.loads(line)["port"]

    def peer_ended(self, process: subprocess.Popen) -> list[dict]:
        try:
            return self._events(process.communicate(timeout=LIMIT)[0])
        finally:
            process.kill()

    # The port.

    def _port(self, machine: Path, expression: str, connect: int | None) -> list[str]:
        command = [str(self.manytalk), "run", "--image", str(self.image), "--no-step-limit"]
        for name in ("data", "keys", "secrets"):
            (machine / name).mkdir(mode=0o700, parents=True, exist_ok=True)
            command += [f"--{name}-dir", str(machine / name)]
        if connect:
            command += ["--connect", str(connect)]
        return [*command, "--eval", expression]

    @staticmethod
    def _said(text: str) -> list[str]:
        return [line[6:] for line in text.splitlines() if line.startswith("gate: ")]

    def port(self, machine: Path, expression: str, connect: int | None = None) -> list[str]:
        """Evaluate `expression` in a process of the port, and answer the lines it said."""
        ran = subprocess.run(
            self._port(machine, expression, connect), capture_output=True, text=True, timeout=LIMIT
        )
        if ran.returncode:
            raise Failed(f"manytalk run: {(ran.stderr + ran.stdout).strip()[-800:]}")
        return self._said(ran.stdout + ran.stderr) or [ran.stdout.strip()]

    def port_listens(self, machine: Path, expression: str) -> tuple[subprocess.Popen, int]:
        process = subprocess.Popen(
            self._port(machine, expression, None),
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )  # fmt: skip
        seen = ""
        for line in process.stdout:
            seen += line
            if line.startswith("gate: listening "):
                return process, int(line.split()[-1])
        raise Failed(f"manytalk run: {seen.strip()[-800:]}")

    def port_ended(self, process: subprocess.Popen) -> list[str]:
        try:
            text = process.communicate(timeout=LIMIT)[0]
        finally:
            process.kill()
        if process.returncode:
            raise Failed(f"manytalk run: {text.strip()[-800:]}")
        return self._said(text)

    # The machines.

    def prepare(self) -> None:
        """Two deployments of one name and lineage: the issuer of the one is the port's, with the
        machines `port-1` and `peer-1`, and of the other the second peer's, with `guest-1` of the
        port and `host-1`, `stray-1` of the second peer."""
        self._found_ports()
        self._found_peers()

    def _step(self, machine: Path, expression: str) -> str:
        return self.port(machine, f"TesseraTrustSetup here {expression}")[0]

    def _carry(self, name: str, one: Path, other: Path, kind: str = "data") -> None:
        for machine in (one, other):
            (machine / kind).mkdir(mode=0o700, parents=True, exist_ok=True)
        shutil.copy2(one / kind / name, other / kind / name)

    def _found_ports(self) -> None:
        root, issuer, one = (self.work / name for name in ("root", "issuer", "port-1"))
        self._step(root, "makeRoot")
        self._carry("root.pub", root, issuer)
        self._step(issuer, f"makeIssuerFor: '{DEPLOYMENT}' machine: 'issuer-1' root: 'root.pub'")
        self._carry("issuer.req", issuer, root)
        self._step(root, "certifyIssuer: 'issuer.req'")
        self._carry("issuer.cert", root, issuer)
        self._step(
            issuer,
            "beginIssuer: 'issuer.cert' voters: 1 leaseMillis: 20000 homes: 1; makeEnrollmentSecret; "
            f"expect: 'port-1' roles: {ROLES_OF_PORT}; expect: 'peer-1' roles: {ROLES_OF_PEER}",
        )
        self._carry("port-1.prov", issuer, one)
        self._carry("port-1.p1", issuer, one, "secrets")
        self._step(one, "takeIn: 'port-1.prov'")
        (trust_root,) = self.port(
            one, "TesseraGatePeer say: (TesseraTce hexOf: TesseraGatePeer store trust rootKey)"
        )
        secret = (issuer / "secrets/peer-1.p1").read_bytes()[12:60]
        side = {
            "profile": hexed(PROFILE), "deployment": hexed(DEPLOYMENT), "lineage": 1,
            "machine": hexed("peer-1"), "trust_root": trust_root, "authority": hexed("issuer-1"),
            "provisioning": 1, "enrollment_secret": secret.hex(),
        }  # fmt: skip
        write_private(self.work / "peer-1-asking.json", json.dumps(side).encode())
        self.peer("key", "--side", self.work / "peer-1-asking.json")  # one key in every case
        # The two enroll once for all cases that need a certified machine.
        shutil.copytree(issuer, self.work / "issuer-asked")
        shutil.copy2(self.work / "peer-1-asking.json", self.work / "peer-1.json")
        process, port = self.port_listens(self.work / "issuer-asked", "TesseraGatePeer serveDesk: 2")
        self.peer("enroll", "--side", self.work / "peer-1.json", "--port", port)
        said = self.port(one, f"TesseraGatePeer enrollAt: {port}", port)
        granted = self.port_ended(process)
        if granted != ["granted", "granted"] or not said[-1].startswith("enrolled "):
            raise Failed(f"the port's issuer: {granted}, its machine: {said}")

    def _found_peers(self) -> None:
        root, house = self.work / "peers-root.json", self.work / "peers-issuer"
        self.peer("root", "--out", root)
        self.peer(
            "found", "--dir", house, "--root", root, "--deployment", hexed(DEPLOYMENT),
            "--lineage", 1, "--administrator", hexed("operator"), "--retired-suite", 2,
        )  # fmt: skip
        roles = {
            "issuer-2": ["authority"],
            "guest-1": ["replica:1", "caller:" + hexed("alice")],
            "host-1": ["replica:2", "publisher", "caller:" + hexed("bob")],
            "stray-1": ["replica:2"],
        }
        for machine, held in roles.items():
            side = self.work / f"{machine}.json"
            self.peer(
                "provision", "--dir", house, "--root", root, "--side", side, "--machine",
                hexed(machine), "--authority", hexed("issuer-2"),
                *(word for role in held for word in ("--role", role)),
            )  # fmt: skip
        for machine in ("issuer-2", "stray-1"):
            side = self.work / f"{machine}.json"
            (issued,) = self.peer("issue", "--dir", house, "--side", side)
        self.peer(
            "revoke", "--dir", house, "--caller", hexed("operator"), "--key", "01",
            "--credential", issued["identity"],
        )  # fmt: skip
        self.peer("issue", "--dir", house, "--side", self.work / "host-1.json")
        # The machine that was revoked learns the floor that says so.
        stray, host = (
            json.loads((self.work / f"{name}.json").read_text()) for name in ("stray-1", "host-1")
        )
        stray["floor"] = host["floor"]
        write_private(self.work / "stray-1.json", json.dumps(stray).encode())
        # The port's machine, and the same machine told that `host-1` is the issuer's.
        self._provision_guest(self.work / "guest-1-asking", "issuer-2")
        self._provision_guest(self.work / "guest-1-misled", "host-1")
        shutil.copytree(self.work / "guest-1-asking", self.work / "guest-1")
        said, events = self.enroll_at_peer(self.work / "enrolled-once", self.work / "guest-1")
        if not said.startswith("enrolled ") or events[-1].get("outcome") != "enrolled":
            raise Failed(f"the second peer's issuer: {events}, the port's machine: {said}")

    def _provision_guest(self, guest: Path, issuer: str) -> None:
        given = json.loads((self.work / "guest-1.json").read_text())
        (guest / "secrets").mkdir(mode=0o700, parents=True)
        secret = guest / "secrets" / f"guest-1.p{given['provisioning']}"
        write_private(secret, secret_file(bytes.fromhex(given["enrollment_secret"])))
        self.port(
            guest,
            "| store | store := TesseraGatePeer store. "
            f"store provisionRootKey: {literal(bytes.fromhex(given['trust_root']))} "
            f"deployment: '{DEPLOYMENT}' utf8Encoded lineage: 1 machine: 'guest-1' utf8Encoded "
            f"issuerMachine: '{issuer}' utf8Encoded number: {given['provisioning']}. "
            "store keyToEnroll. TesseraGatePeer say: 'provisioned'",
        )

    # One connection of each kind, its responder first, and what both sides said of it.

    def _kept(self, place: Path) -> list:
        return ["--transcript", place / "transcripts"]

    def bring(self, place: Path, *names: str) -> None:
        """Copy what was prepared under these names, unless the case has its own already."""
        for name in names:
            if (self.work / name).is_dir() and not (place / name).exists():
                shutil.copytree(self.work / name, place / name)
            elif not (place / name).exists():
                shutil.copy2(self.work / name, place)

    def enroll_at_port(self, place: Path, issuer: Path, side: Path, *more):
        process, port = self.port_listens(issuer, "TesseraGatePeer serveDesk: 1")
        events = self.peer("enroll", "--side", side, "--port", port, *self._kept(place), *more)
        return self.port_ended(process)[-1], events

    def ask_at_peer(self, place: Path, guest: Path, asking: str, *more, side="issuer-2.json"):
        house = place / "peers-issuer"
        self.bring(place, "peers-issuer", side)
        process, port = self.peer_listens(
            "--side", place / side, "--issuer", house, *self._kept(place), *more
        )
        said = self.port(guest, f"TesseraGatePeer {asking.format(port=port)}", port)[-1]
        return said, self.peer_ended(process)

    def enroll_at_peer(self, place: Path, guest: Path, *more, side="issuer-2.json"):
        return self.ask_at_peer(place, guest, "enrollAt: {port}", *more, side=side)

    def rotate_at_peer(self, place: Path, guest: Path, order: str, *more):
        return self.ask_at_peer(place, guest, f"rotateAt: {{port}} order: '{order}'", *more)

    def rotate_at_port(self, place: Path, issuer: Path, side: Path, *more, connections=1):
        process, port = self.port_listens(issuer, f"TesseraGatePeer serveDesk: {connections}")
        events = self.peer("rotate", "--side", side, "--port", port, *self._kept(place), *more)
        return self.port_ended(process), events

    def order_at_port(self, issuer: Path, machine: str) -> str:
        return self.port(issuer, f"TesseraGatePeer order: '{machine}'")[-1].split()[1]

    def tally(self, issuer: Path, machine: str) -> list[int]:
        """Of the port's issuer: the rotations it committed, the credentials of `machine` that
        stand, the floor's revocations, and the machines that are marked."""
        said = self.port(issuer, f"TesseraGatePeer tally: '{machine}'")[-1]
        return [int(word) for word in said.split()[1:]]

    def open_at_port(self, place: Path, machine: str, side: str, *more, through=None):
        self.bring(place, machine, side)
        process, port = self.port_listens(place / machine, "TesseraGatePeer serve: 1")
        events = self.peer(
            "connect", "--side", place / side, "--port", through(port) if through else port,
            "--peer", hexed(machine), "--role", "replica:2", "--peer-role", "replica:1",
            "--key-update", *self._kept(place), *more,
        )  # fmt: skip
        return self.port_ended(process), events

    def open_at_peer(self, place: Path, machine: str, side: str, *more, role="{ 1. 2 }",
                     through=None):  # fmt: skip
        self.bring(place, machine, side)
        process, port = self.peer_listens("--side", place / side, *self._kept(place), *more)
        port = through(port) if through else port
        name = side.removesuffix(".json")
        said = self.port(
            place / machine,
            f"TesseraGatePeer openTo: '{name}' at: {port} role: {{ 1. 1 }} peerRole: {role}",
            port,
        )
        return said, self.peer_ended(process)


ROLES_OF_PORT = "{ { 1. 1 }. { 6. nil }. { 7. 'alice' utf8Encoded } }"
ROLES_OF_PEER = "{ { 1. 2 }. { 6. nil }. { 7. 'bob' utf8Encoded } }"
FLOORS = ("floor-lowered", "floor-revocations", "floor-suites")
# A hostile side waits longer than an opening may take, so that it is the port that ends it.
PATIENT = ("--deadline", 15)


def write_private(path: Path, data: bytes) -> None:
    path.unlink(missing_ok=True)
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as out:
        out.write(data)


def secret_file(secret: bytes) -> bytes:
    """An enrollment secret as `manytalk` keeps one (crates/mt-trust/src/keys.rs)."""
    body = b"MT-TRUST" + bytes([1, 3]) + len(secret).to_bytes(2, "big") + secret
    return body + hashlib.sha384(body).digest()


def expect(condition: bool, *seen) -> None:
    if not condition:
        raise Failed("; ".join(map(str, seen))[:1600])


def expect_reason(wanted: str | None, said: str, *seen) -> str:
    """`said`, which must be a refusal for the reason that is written for the variant."""
    expect(said.startswith("refused "), said, *seen)
    expect(wanted is not None, f"no reason is written for this: {said}", *seen)
    expect(re.search(wanted, said) is not None, f"refused for another reason than {wanted!r}", said)
    return said.removeprefix("refused ")


def expect_played(variant: str, events: list[dict]) -> None:
    expect(bool(events), f"the second peer said nothing of {variant}")
    expect(variant in events[-1].get("played", []), f"{variant} had no occasion", events[-1])


# The cases.


def statements(gate: Gate) -> list[Case]:
    items = [[1, bytes(range(16)), 320, bytes(48)], [2, bytes(range(1, 17)), 7]]
    encoded = tce_of(items)
    request, digest = bytes(range(16, 32)), hashlib.sha384(b"a manifest").digest()
    staged = [len(items), hashlib.sha384(encoded).digest()]
    # type: who signs, the subject, the fence, the body
    shapes = {
        1: ("issuer", (1, None, None), (1, 1005), [1005, b"alice"]),
        2: ("issuer", (1, None, None), (1, 1005), [1005]),
        3: ("issuer", (None, None, None), (2, 2000), [1001, 2000]),
        10: ("machine", (1, 7, None), (5, 314), digest),
        11: ("machine", (1, 7, None), (5, 315), digest),
        13: ("issuer", (None, None, 3), (7, 1), [b"port-1", request, 3600000]),
        14: ("machine", (1, 7, None), (5, 320), staged),
    }

    def shape(kind: int, group: int) -> tuple:
        signer, subject, fence, body = shapes[kind]
        return signer, (*subject[:2], group) if kind in (11, 14) else subject, fence, body

    def by_port(place: Path, kind: int, by: str = "") -> tuple[str, str, str]:
        signer, *parts = shape(kind, 1)
        name = by or {"issuer": "issuer-asked", "machine": "port-1"}[signer]
        shutil.copytree(gate.work / name, place / name)
        text = " ".join(smalltalk(part) + "." for part in [kind, *parts])
        said = gate.port(place / name, f"TesseraGatePeer sign: {{ {text} }}")[-1]
        expect(said.startswith("signed "), said)
        return tuple(said.split()[1:])

    def by_peer(kind: int, by: str = "") -> tuple[str, str, str]:
        signer, subject, fence, body = shape(kind, 2)
        side = by or {"issuer": "issuer-2.json", "machine": "host-1.json"}[signer]
        (signed,) = gate.peer(
            "sign", "--side", gate.work / side, "--type", kind, "--subject", joined(subject),
            "--fence", joined(fence), "--body", tce_of(body).hex(),
        )  # fmt: skip
        return signed["statement"], signed["credential"], signed["issuer"]

    def peer_judges(kind: int, statement: str, credential: str, issuer: str) -> dict:
        more = ["--items", encoded.hex()] if kind == 14 else []
        return gate.peer(
            "verify", "--side", gate.work / "peer-1.json", "--statement", statement,
            "--credential", credential, "--issuer-credential", issuer, *more,
        )[-1]  # fmt: skip

    def ports_play(kind: int) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            statement, *chain = by_port(place, kind)
            accepted = peer_judges(kind, statement, *chain)
            expect(accepted.get("event") == "accepted" and accepted["type"] == kind, accepted)
            changed = altered(statement)
            for where, bytes_changed in changed.items():
                refused = peer_judges(kind, bytes_changed, *chain)
                expect(refused.get("event") == "refused", where, refused)
            return f"accepted, and refused with a byte changed in {', '.join(changed)}"

        return play

    def peers_play(kind: int) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            shutil.copytree(gate.work / "guest-1", place / "guest-1")
            statement, *chain = by_peer(kind)
            given = {"as signed": statement, **altered(statement)}
            # The credentials once: Linux takes no single argument of more than 128 KB.
            asked = f"| credential issuer | credential := '{chain[0]}'. issuer := '{chain[1]}'. "
            asked += " ".join(
                f"TesseraGatePeer verify: '{each}' credential: credential issuer: issuer."
                for each in given.values()
            )
            said = gate.port(place / "guest-1", asked)
            expect(len(said) == len(given) and said[0] == f"accepted {kind}", said)
            for where, line in zip(list(given)[1:], said[1:]):
                expect(line.startswith("refused "), where, line)
            return f"accepted, and refused with a byte changed in {', '.join(list(given)[1:])}"

        return play

    def ports_role(place: Path) -> str:
        refused = peer_judges(13, *by_port(place, 13, "port-1"))
        expect(refused.get("check") == "role", refused)
        return refused["why"]

    def peers_role(place: Path) -> str:
        shutil.copytree(gate.work / "guest-1", place / "guest-1")
        statement, credential, issuer = by_peer(13, "host-1.json")
        said = gate.port(
            place / "guest-1",
            f"TesseraGatePeer verify: '{statement}' credential: '{credential}' issuer: '{issuer}'",
        )[-1]
        return expect_reason("without the role", said)

    cases = [Case(f"statements/port signs type {kind}", ports_play(kind)) for kind in shapes]
    cases += [Case(f"statements/peer signs type {kind}", peers_play(kind)) for kind in shapes]
    cases.append(Case("statements/port signs without the role", ports_role))
    cases.append(Case("statements/peer signs without the role", peers_role))
    return cases


def enrollments(gate: Gate, variants: list[dict]) -> list[Case]:
    def at_port(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            enrolled = variant in ("key-other", "number-earlier", "enroll-while-rotating")
            shutil.copytree(gate.work / ("issuer-asked" if enrolled else "issuer"), place / "issuer")
            side = place / "peer-1.json"
            shutil.copy2(gate.work / ("peer-1.json" if enrolled else "peer-1-asking.json"), side)
            shutil.copy2(side, place / "before.json")
            more = ["--hostile", variant, *PATIENT]
            if variant == "secret-other":
                more += ["--secret-of", gate.work / "guest-1.json"]
            if variant == "number-earlier":
                provisioned_again(gate, place / "issuer", side)
                shutil.copy2(side, place / "before.json")
            if variant == "enroll-while-rotating":
                # The certified key is still the old one: the request for the new one was refused.
                order = gate.order_at_port(place / "issuer", "peer-1")
                asked = ["--order", order, "--hostile", "code-wrong"]
                said, events = gate.rotate_at_port(place, place / "issuer", side, *asked)
                expect(said[-1].startswith("refused "), said, events)
                shutil.copy2(side, place / "before.json")
            if variant == "recorded":
                gate.enroll_at_port(place / "earlier", place / "issuer", side)
                more += ["--recorded", *(place / "earlier/transcripts").glob("initiator-*.json")]
                shutil.copy2(place / "before.json", side)
            said, events = gate.enroll_at_port(place, place / "issuer", side, *more)
            expect_played(variant, events)
            wanted = PORT_ISSUES.get(variant)
            if wanted == "":
                expect(said == "granted", said, events)
                result = said
            else:
                result = expect_reason(wanted, said, events)
                expect(events[-1]["event"] == "refused", events)
            # Whatever was asked before, the machine itself is served as if nothing had been.
            shutil.copy2(place / "before.json", side)
            if variant == "enroll-while-rotating":
                said, events = gate.rotate_at_port(place, place / "issuer", side)
                tally = gate.tally(place / "issuer", "peer-1")
                expect(said[-1] == "granted" and tally[:2] == [1, 1], said, tally, events)
                return result
            said, events = gate.enroll_at_port(place, place / "issuer", side)
            expect(said == "granted" and events[-1].get("outcome") == "installed", said, events)
            return result

        return play

    def at_peer(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            guest, side = place / "guest-1", "issuer-2.json"
            if variant == "false-issuer":
                side = "host-1.json"
            misled = side == "host-1.json"
            # Only a machine that holds the issuer's true floor can tell a false one by it.
            made = "guest-1" if variant.startswith(FLOORS) else "guest-1-asking"
            shutil.copytree(gate.work / ("guest-1-misled" if misled else made), guest)
            more = ["--hostile", variant, *PATIENT]
            if variant == "recorded":
                earlier = gate.work / "enrolled-once/transcripts"
                more += ["--recorded", *earlier.glob("responder-*.json")]
            said, events = gate.enroll_at_peer(place, guest, *more, side=side)
            expect_played(variant, events)
            wanted = PORT_ENROLLS.get(variant)
            if wanted == "":
                expect(said.startswith("enrolled "), said, events)
                return said
            result = expect_reason(wanted, said, events)
            if misled:
                return result
            said, events = gate.enroll_at_peer(place, guest)
            expect(said.startswith("enrolled "), said, events)
            return result

        return play

    def twice(place: Path) -> str:
        """A lost answer costs nothing: the same key gets the same credential."""
        shutil.copytree(gate.work / "issuer", place / "issuer")
        side = place / "peer-1.json"
        shutil.copy2(gate.work / "peer-1-asking.json", side)
        said, events = gate.enroll_at_port(place, place / "issuer", side, "--hostile", "lose-answer")
        again = [gate.enroll_at_port(place, place / "issuer", side) for _ in range(2)]
        given = {events[-1]["credential"] for _, events in again}
        expect(said == "granted" and len(given) == 1, said, events, again)
        return "the same credential each time"

    cases = [Case("enroll/peer asks again after a lost answer", twice)]
    for variant in variants:
        name = variant["name"]
        if "initiator enroll" in variant["where"] and name != "lose-answer":
            cases.append(Case(f"enroll/peer asks: {name}", at_port(name)))
        if "responder enroll" in variant["where"]:
            cases.append(Case(f"enroll/peer issues: {name}", at_peer(name)))
    return cases


def provisioned_again(gate: Gate, issuer: Path, side: Path) -> None:
    """`peer-1`, whose side file is `side`, is revoked at the port's issuer and provisioned under
    the next number; the operator carries its new secret, and it makes a new key."""
    asked = f"TesseraGatePeer provisionAgain: 'peer-1' roles: {ROLES_OF_PEER}"
    said = gate.port(issuer, asked)[-1]
    expect(said == "provisioned 2", said)
    held = json.loads(side.read_text())
    secret = (issuer / "secrets/peer-1.p2").read_bytes()[12:60]
    names = ("profile", "deployment", "lineage", "machine", "trust_root", "authority")
    held = {name: held[name] for name in names}
    held |= {"provisioning": 2, "enrollment_secret": secret.hex()}
    write_private(side, json.dumps(held).encode())
    gate.peer("key", "--side", side)


def rotations(gate: Gate, variants: list[dict]) -> list[Case]:
    def machines(place: Path) -> tuple[Path, Path]:
        shutil.copytree(gate.work / "issuer-asked", place / "issuer")
        shutil.copy2(gate.work / "peer-1.json", place)
        return place / "issuer", place / "peer-1.json"

    def held(side: Path) -> tuple[str, bool]:
        """The credential that the second peer holds, and whether its rotation has no answer."""
        kept = json.loads(side.read_text())
        return kept["credential"], bool(kept.get("rotation"))

    def rotated(issuer: Path, side: Path, before: str, marked: int = 0) -> str:
        """One rotation was committed and nobody else marked: one credential stands."""
        tally, (credential, waits) = gate.tally(issuer, "peer-1"), held(side)
        expect(tally == [1, 1, 1, marked], "tally", tally)
        expect(credential != before and not waits, "the peer holds its old credential", tally)
        return "one rotation, one credential stands"

    def at_port(place: Path) -> str:
        issuer, side = machines(place)
        before, _ = held(side)
        order = ["--order", gate.order_at_port(issuer, "peer-1")]
        said, events = gate.rotate_at_port(place, issuer, side, *order)
        expect(said[-1] == "granted", said, events)
        return rotated(issuer, side, before)

    def after_a_lost_answer(place: Path) -> str:
        issuer, side = machines(place)
        before, _ = held(side)
        order = ["--order", gate.order_at_port(issuer, "peer-1")]
        said, events = gate.rotate_at_port(place, issuer, side, *order, "--hostile", "lose-answer")
        expect(said[-1] == "granted" and held(side) == (before, True), said, events)
        said, events = gate.rotate_at_port(place, issuer, side)
        expect(said[-1] == "granted", said, events)
        return rotated(issuer, side, before)

    def after_a_withdrawal(place: Path) -> str:
        issuer, side = machines(place)
        before, _ = held(side)
        order = gate.order_at_port(issuer, "peer-1")
        gate.port(issuer, f"TesseraGatePeer withdraw: '{order}'")
        said, events = gate.rotate_at_port(place, issuer, side, "--order", order)
        tally = gate.tally(issuer, "peer-1")
        expect(said[-1] == "granted" and tally == [0, 1, 0, 0], said, tally, events)
        expect(held(side) == (before, False), "another credential", events)
        return "no rotation, the old credential stands"

    def two_at_once(place: Path) -> str:
        issuer, side = machines(place)
        order = ["--order", gate.order_at_port(issuer, "peer-1"), "--two-keys"]
        said, events = gate.rotate_at_port(place, issuer, side, *order, connections=2)
        tally = gate.tally(issuer, "peer-1")
        expect(tally[:3] == [1, 1, 1], said, tally, events)
        refused = [line for line in said if line.startswith("refused ")]
        expect(len(refused) == 1 and "granted" in said, said, events)
        return expect_reason("a request that the record refuses", refused[0])

    def variant_at_port(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            issuer, side = machines(place)
            if variant == "number-earlier":
                provisioned_again(gate, issuer, side)
                said, events = gate.enroll_at_port(place, issuer, side)
                expect(said == "granted", said, events)
            before, _ = held(side)
            listed = gate.tally(issuer, "peer-1")[2]
            order = ["--order", gate.order_at_port(issuer, "peer-1")]
            shutil.copy2(side, place / "before.json")
            more = [*order, "--hostile", variant, *PATIENT]
            if variant == "secret-other":
                more += ["--secret-of", gate.work / "guest-1.json"]
            if variant == "recorded":
                shutil.copytree(issuer, place / "earlier/issuer")
                gate.rotate_at_port(place / "earlier", place / "earlier/issuer", side, *order)
                more += ["--recorded", *(place / "earlier/transcripts").glob("initiator-*.json")]
                shutil.copy2(place / "before.json", side)
            said, events = gate.rotate_at_port(place, issuer, side, *more)
            expect_played(variant, events)
            wanted, marked = PORT_ROTATES.get(variant), int(variant == "key-other")
            done = wanted == "" and variant != "order-unknown"
            tally = gate.tally(issuer, "peer-1")
            expect(tally == [int(done), 1, listed + done, marked], "tally", tally, said, events)
            if wanted == "":
                expect(said[-1] == "granted", said, events)
                result = "one rotation" if done else "answered, and nothing changed"
            else:
                result = expect_reason(wanted, said[-1], events)
            # Whatever was asked before, the machine itself rotates on the order.
            shutil.copy2(place / "before.json", side)
            if not done:
                said, events = gate.rotate_at_port(place, issuer, side, *order)
                tally = gate.tally(issuer, "peer-1")
                expect(said[-1] == "granted" and tally[:3] == [1, 1, listed + 1], said, tally)
                expect(held(side)[0] != before and not held(side)[1], events)
            return result

        return play

    asked = gate.work / "enrolled-once"  # the second peer's issuer, which certified `guest-1`

    def order_at_peer(place: Path) -> str:
        house = place / "peers-issuer"
        shutil.copytree(asked / "peers-issuer", house)
        shutil.copy2(asked / "issuer-2.json", place)
        placed, *_ = gate.peer(
            "order", "--dir", house, "--caller", hexed("operator"), "--key", "02",
            "--machine", hexed("guest-1"),
        )  # fmt: skip
        expect("order" in placed, placed)
        return placed["order"]

    def record_of_peer(house: Path) -> tuple[int, str]:
        """Of the second peer's issuer: how many revocations its floor lists, and the key that it
        certified for the port's machine."""
        state = gate.peer("state", "--dir", house)[-1]
        return len(state["revoked"]), state["records"][hexed("guest-1")]["certified_key"]

    def rotated_at_peer(place: Path) -> None:
        """The second peer's issuer committed one rotation, however often it was asked."""
        (listed, key), (more, other) = map(
            record_of_peer, (asked / "peers-issuer", place / "peers-issuer")
        )
        expect(more == listed + 1 and other != key, f"{more} revocations after {listed}")

    def at_peer(place: Path) -> str:
        shutil.copytree(gate.work / "guest-1", place / "guest-1")
        order = order_at_peer(place)
        first, events = gate.rotate_at_peer(place, place / "guest-1", order)
        expect(first.startswith("rotated "), first, events)
        rotated_at_peer(place)
        return "a credential over the new key"

    def at_peer_withdrawn(place: Path) -> str:
        shutil.copytree(gate.work / "guest-1", place / "guest-1")
        order = order_at_peer(place)
        gate.peer(
            "withdraw", "--dir", place / "peers-issuer", "--caller", hexed("operator"),
            "--key", "03", "--order", order,
        )  # fmt: skip
        said, events = gate.rotate_at_peer(place, place / "guest-1", order)
        expect(said.startswith("kept "), said, events)
        before = record_of_peer(asked / "peers-issuer")
        expect(record_of_peer(place / "peers-issuer") == before, "the peer's record changed")
        return "a credential over the old key"

    def variant_at_peer(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            guest = place / "guest-1"
            shutil.copytree(gate.work / "guest-1", guest)
            order = order_at_peer(place)
            more = ["--hostile", variant, *PATIENT]
            if variant == "recorded":
                shutil.copytree(place / "peers-issuer", place / "earlier/peers-issuer")
                shutil.copy2(place / "issuer-2.json", place / "earlier")
                shutil.copytree(guest, place / "earlier/guest-1")
                gate.rotate_at_peer(place / "earlier", place / "earlier/guest-1", order)
                more += ["--recorded", *(place / "earlier/transcripts").glob("responder-*.json")]
            said, events = gate.rotate_at_peer(place, guest, order, *more)
            expect_played(variant, events)
            wanted = PORT_ASKS_TO_ROTATE.get(variant)
            if wanted == "":
                expect(said.startswith("rotated "), said, events)
                rotated_at_peer(place)
                return "a credential over the new key"
            result = expect_reason(wanted, said, events)
            # The machine drew no conclusion: the same request goes again, and is answered.
            said, events = gate.rotate_at_peer(place, guest, order)
            expect(said.startswith("rotated "), said, events)
            rotated_at_peer(place)
            return result

        return play

    cases = [
        Case("rotate/peer asks", at_port),
        Case("rotate/peer asks again after a lost answer", after_a_lost_answer),
        Case("rotate/peer asks after a withdrawal", after_a_withdrawal),
        Case("rotate/peer asks twice at once, for two keys", two_at_once),
        Case("rotate/port asks", at_peer),
        Case("rotate/port asks after a withdrawal", at_peer_withdrawn),
    ]
    for variant in variants:
        name = variant["name"]
        if "initiator rotate" in variant["where"] and name != "lose-answer":
            cases.append(Case(f"rotate/peer asks: {name}", variant_at_port(name)))
        if "responder rotate" in variant["where"] and ("responder rotate", name) not in NOT_PLAYED:
            cases.append(Case(f"rotate/peer issues: {name}", variant_at_peer(name)))
    return cases


def openings(gate: Gate, variants: list[dict]) -> list[Case]:
    def bindings(events: list[dict]) -> set:
        return {event["binding"] for event in events if "binding" in event}

    def at_port(place: Path) -> str:
        said, events = gate.open_at_port(place, "port-1", "peer-1.json")
        expect(said == [f"opened {hexed('peer-1')} 1", "closed 2"], said, events)
        expect(events[-1].get("outcome") == "channel" and events[-1]["echoed"] == 2, events)
        expect(events[-1]["key_updates_sent"] == 1, events)
        return f"a channel, two frames, one key update, binding {bindings(events).pop()[:16]}"

    def at_peer(place: Path) -> str:
        said, events = gate.open_at_peer(place, "port-1", "peer-1.json")
        expect(said == [f"opened {hexed('peer-1')} 1", "closed 2"], said, events)
        expect(events[-1].get("outcome") == "channel" and events[-1]["echoed"] == 2, events)
        return f"a channel, two frames, binding {bindings(events).pop()[:16]}"

    def variant_at_port(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            more = ["--hostile", variant, *PATIENT]
            machine, side = "port-1", "peer-1.json"
            if variant == "refused-credential":
                machine, side = "guest-1", "stray-1.json"
            if variant.startswith(FLOORS):
                machine, side = "guest-1", "host-1.json"
                gate.bring(place, "peers-issuer")
                more += ["--issuer", place / "peers-issuer"]
            if variant == "proof-names-responder":
                more += ["--peer-credential", (gate.work / "port-1.identity").read_text()]
            if variant == "recorded":
                earlier = place / "earlier"
                earlier.mkdir()
                gate.open_at_port(earlier, machine, side)
                more += ["--recorded", *(earlier / "transcripts").glob("initiator-*.json")]
            said, events = gate.open_at_port(place, machine, side, *more)
            expect_played(variant, events)
            wanted = PORT_ANSWERS_OPENING.get(variant)
            if wanted == "":
                expect(said[-1] == "closed 2", said, events)
                return "a channel as ever"
            expect(len(said) == 1, said, events)
            return expect_reason(wanted, said[0], events)

        return play

    def variant_at_peer(variant: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            more = ["--hostile", variant, *PATIENT]
            machine, side = "port-1", "peer-1.json"
            role = "{ 3. nil }" if variant == "role-not-held-responder" else "{ 1. 2 }"
            if variant == "refused-credential":
                machine, side = "guest-1", "stray-1.json"
            if variant.startswith(FLOORS):
                machine, side = "guest-1", "host-1.json"
                gate.bring(place, "peers-issuer")
                more += ["--issuer", place / "peers-issuer"]
            if variant == "recorded":
                earlier = place / "earlier"
                earlier.mkdir()
                gate.open_at_peer(earlier, machine, side)
                more += ["--recorded", *(earlier / "transcripts").glob("responder-*.json")]
            said, events = gate.open_at_peer(place, machine, side, *more, role=role)
            expect_played(variant, events)
            wanted = PORT_OPENS.get(variant)
            if wanted == "":
                expect(said[-1] == "closed 2", said, events)
                return "a channel as ever"
            expect(len(said) == 1, said, events)
            return expect_reason(wanted, said[0], events)

        return play

    def after_a_renewal(opens: str) -> Callable[[Path], str]:
        """`guest-1`, the port's, and `host-1`, the second peer's, of one issuer: the one that is
        opened to has a new credential since the first channel, and nobody told the other."""

        def play(place: Path) -> str:
            gate.bring(place, "peers-issuer", "issuer-2.json")
            opening = gate.open_at_port if opens == "peer" else gate.open_at_peer
            seen = []
            for epoch in (1, 2):
                if epoch == 2:
                    gate.peer("advance", "--dir", place / "peers-issuer")
                    if opens == "port":
                        house = ("--dir", place / "peers-issuer")
                        gate.peer("issue", *house, "--side", place / "host-1.json")
                    else:
                        said, events = gate.enroll_at_peer(place, place / "guest-1")
                        expect(said.startswith("enrolled ") and said.endswith(" 2"), said, events)
                said, events = opening(place, "guest-1", "host-1.json")
                its = epoch if opens == "port" else 1
                expect(said == [f"opened {hexed('host-1')} {its}", "closed 2"], said, events)
                expect(events[-1].get("outcome") == "channel", events)
                seen.append(next(event for event in events if event["event"] == "opened"))
            renewed = [event["peer_epoch"] for event in seen] == [1, 2]
            expect(renewed == (opens == "peer"), seen)
            expect(seen[0]["binding"] != seen[1]["binding"], seen)
            return "a channel to the credential of epoch 1, and one to that of epoch 2"

        return play

    cases = [Case("open/peer opens", at_port), Case("open/port opens", at_peer)]
    cases += [
        Case("open/peer opens again after the port renewed", after_a_renewal("peer")),
        Case("open/port opens again after the peer renewed", after_a_renewal("port")),
    ]
    for variant in variants:
        name = variant["name"]
        if "initiator open" in variant["where"]:
            cases.append(Case(f"open/peer opens: {name}", variant_at_port(name)))
        if "responder open" in variant["where"]:
            cases.append(Case(f"open/peer accepts: {name}", variant_at_peer(name)))
    return cases


def carriers(gate: Gate) -> list[Case]:
    def certificate(kind: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            more = ["--certificate", kind]
            said, events = gate.open_at_peer(place, "port-1", "peer-1.json", *more)
            expect(said[-1] == "closed 2", said, events)
            return "a channel as ever"

        return play

    def relayed(opens: str) -> Callable[[Path], str]:
        def play(place: Path) -> str:
            between: list[subprocess.Popen] = []

            def through(port: int) -> int:
                process = subprocess.Popen(
                    gate._peer(("relay", "--port", port, "--lifetime", 20)),
                    cwd=TOOLS, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                )  # fmt: skip
                between.append(process)
                return json.loads(process.stdout.readline())["port"]

            opening = gate.open_at_port if opens == "peer" else gate.open_at_peer
            said, events = opening(place, "port-1", "peer-1.json", through=through)
            passed = gate.peer_ended(between[0])[-1]
            expect(passed["event"] == "relayed" and passed["from_initiator"] == 1, passed)
            expect(events[-1]["event"] == "refused" and len(said) == 1, said, events)
            if opens == "peer":
                return expect_reason("bound to another connection", said[0])
            expect(events[-1]["check"] == "proof-binding", events)
            return events[-1]["why"]

        return play

    kinds = ("other-name", "expired", "issued")
    cases = [Case(f"carrier/peer's certificate: {kind}", certificate(kind)) for kind in kinds]
    return cases + [
        Case(f"carrier/{opens} opens through a machine in the middle", relayed(opens))
        for opens in ("peer", "port")
    ]


# Values, as each of the two takes them.


def tce_of(value) -> bytes:
    if str(TOOLS) not in sys.path:
        sys.path.insert(0, str(TOOLS))
    from second_peer import tce

    return tce.encode(list(value) if isinstance(value, tuple) else value)


def smalltalk(value) -> str:
    if value is None:
        return "nil"
    if isinstance(value, bytes):
        return literal(value)
    if isinstance(value, (list, tuple)):
        return "{ " + " ".join(f"{smalltalk(each)}." for each in value) + " }"
    return str(value)


def joined(numbers: tuple) -> str:
    return ",".join("null" if number is None else str(number) for number in numbers)


def altered(statement: str) -> dict[str, str]:
    """The signed object, `[tbs, signature]`, with one byte changed in each part that counts: near
    the end of what is signed, and in the ML-DSA half and the Ed25519 half of the signature."""
    data = bytes.fromhex(statement)
    half = 64  # the Ed25519 signature is the last of the object
    signature = 3309 + half
    places = {
        "the record": len(data) - signature - 3 - 1,
        "the ML-DSA half": len(data) - half - 1000,
        "the Ed25519 half": len(data) - 20,
    }
    return {
        where: (data[:at] + bytes([data[at] ^ 1]) + data[at + 1 :]).hex()
        for where, at in places.items()
    }


# The run.


def build(manytalk: Path, image: Path) -> None:
    command = [manytalk, "build", "--project", ROOT / "tessera", "--kernel", ROOT / "corpus"]
    ran = subprocess.run([*command, "-o", image], capture_output=True, text=True, check=False)
    if ran.returncode:
        raise Failed(f"manytalk build: {(ran.stdout + ran.stderr).strip()[-1600:]}")


def play(gate: Gate, number: int, case: Case) -> dict:
    place = gate.work / f"case-{number}"
    place.mkdir()
    start = time.monotonic()
    try:
        passed, why = True, case.play(place)
    except (Failed, subprocess.TimeoutExpired, OSError, KeyError, ValueError) as failure:
        passed, why = False, f"{type(failure).__name__}: {failure}"
    seconds = round(time.monotonic() - start, 2)
    if gate.transcripts:
        for kept in sorted(place.glob("transcripts/*.json")):
            name = re.sub(r"[^A-Za-z0-9]+", "-", case.name).strip("-")
            shutil.copy2(kept, gate.transcripts / f"{name}-{kept.name.split('-')[0]}.json")
    return {"case": case.name, "passed": passed, "result": why, "seconds": seconds}


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="two_peer_run", description=__doc__.split("\n", 1)[0])
    parser.add_argument("--manytalk", type=Path, default=ROOT / "target/release/manytalk")
    parser.add_argument("--image", type=Path)
    parser.add_argument("--only", default="")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--transcripts", type=Path)
    parser.add_argument("--jobs", type=int, default=min(8, os.cpu_count() or 1))
    given = parser.parse_args(arguments)
    manytalk = given.manytalk.resolve()
    if not manytalk.is_file():
        print(f"two_peer_run: no binary {manytalk}", file=sys.stderr)
        return 2
    if given.transcripts:
        given.transcripts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="two-peers-") as scratch:
        work = Path(scratch)
        image = given.image.resolve() if given.image else work / "gate.mtimage"
        gate = Gate(manytalk, image, work, given.transcripts)
        (probe,) = gate.peer("probe")
        if probe["lacking"]:
            print(f"two_peer_run: {probe['openssl']} lacks {probe['lacking']}", file=sys.stderr)
            return 2
        try:
            if not given.image:
                build(manytalk, image)
            gate.prepare()
            (identity,) = gate.port(
                work / "port-1",
                "TesseraGatePeer say: (TesseraTce hexOf: TesseraGatePeer store trust credential identity)",
            )
            (work / "port-1.identity").write_text(identity)
        except Failed as failure:
            print(f"two_peer_run: {failure}", file=sys.stderr)
            return 1
        variants = [event for event in gate.peer("variants") if event["event"] == "variant"]
        cases = [
            *statements(gate), *enrollments(gate, variants), *rotations(gate, variants),
            *openings(gate, variants), *carriers(gate),
        ]  # fmt: skip
        cases = [case for case in cases if given.only in case.name]
        with concurrent.futures.ThreadPoolExecutor(given.jobs) as pool:
            results = list(pool.map(lambda pair: play(gate, *pair), enumerate(cases, 1)))
    failed = [result for result in results if not result["passed"]]
    for result in results:
        print(f"{'ok    ' if result['passed'] else 'FAILED'} {result['case']}: {result['result']}")
    not_played = {f"{name} ({place})": why for (place, name), why in NOT_PLAYED.items()}
    for name, why in not_played.items():
        print(f"not played: {name}, which {why}")
    print(f"two_peer_run: {len(results)} cases, {len(failed)} failed")
    if given.report:
        report = {"openssl": probe["openssl"], "cases": results, "not_played": not_played}
        given.report.write_text(json.dumps(report, indent=1) + "\n")
    return 1 if failed or not results else 0


if __name__ == "__main__":
    sys.exit(main())
