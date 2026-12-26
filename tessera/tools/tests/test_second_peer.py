"""Tests of tessera/tools/second_peer, the second peer of the machine-trust gate (TESSERA §7.10):
the vectors of edition 18 and of the primitives' standards, each exchange of the peer with itself,
and each hostile variant refused at the check that is named for it."""

import base64
import dataclasses
import json
import os
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOOLS))

from second_peer import carrier, exchanges, hostile, issuer, primitives, records, tce  # noqa: E402
from second_peer.exchanges import Channel, Connection  # noqa: E402
from second_peer.hostile import ENROLLMENT, INITIATOR, OPEN, RESPONDER, ROTATION  # noqa: E402
from second_peer.issuer import IssuerHouse  # noqa: E402
from second_peer.records import Floor, Machine, Refused, Signed, Statement  # noqa: E402
from second_peer.side import Side  # noqa: E402

DATA = json.loads((Path(__file__).parent / "data/second_peer_primitives.json").read_text())
VECTORS = TOOLS.parent.parent / "spec/TESSERA-A1-edition-18-vectors.json"
EDITION = {vector["id"]: vector for vector in json.loads(VECTORS.read_text())["vectors"]}
# Where the whole of the official files lies, as DATA's sources name them, if somewhere.
OFFICIAL = os.environ.get("TESSERA_OFFICIAL_VECTORS")

ADMIN, DEPLOYMENT = b"admin", b"deployment-1"
AUTHORITY, ONE, TWO = b"authority-1", b"node-1", b"node-2"
REPLICA, AUTHORITY_ROLE = (records.REPLICA, 3), (records.AUTHORITY, None)
CALLER = (records.CALLER, b"someone")
LACKING = carrier.missing()
needs_suite = unittest.skipIf(LACKING, f"this OpenSSL lacks: {'; '.join(LACKING)}")


def unhex(text: str) -> bytes:
    return bytes.fromhex(text)


def bytes_of(vector) -> bytes:
    """A vector's bytes: its `hex`, or `unit` repeated `count` times and then `last`."""
    if "unit" not in vector:
        return unhex(vector["hex"])
    data = unhex(vector["unit"]) * vector["count"] + unhex(vector["last"])
    assert len(data) == vector["length"]
    return data


class Encoding(unittest.TestCase):
    """TCE-1 (R1) and the records of R9 against the vectors of edition 18."""

    def test_values(self):
        deepest = []
        for _ in range(4095):
            deepest = [deepest]
        values = {
            "TCE-01": 0, "TCE-02": 23, "TCE-03": 24, "TCE-04": -1, "TCE-05": 2**64 - 1,
            "TCE-06": 2**64, "TCE-07": -(2**64), "TCE-08": -(2**64) - 1, "TCE-09": None,
            "TCE-10": False, "TCE-11": True, "TCE-12": b"", "TCE-13": [1, [2, 3]],
            "TCE-14": {3: 4, 1: 2}, "TCE-15": 2**4096 - 1, "TCE-16": deepest,
        }  # fmt: skip
        named = {name for name in EDITION if name.startswith("TCE-") and "BAD" not in name}
        self.assertEqual(set(values), named)
        for name, value in values.items():
            with self.subTest(name):
                self.assertEqual(tce.encode(value), bytes_of(EDITION[name]))
                self.assertEqual(tce.decode(bytes_of(EDITION[name])), value)

    def test_every_vector_decodes_and_encodes_to_itself(self):
        for name, vector in EDITION.items():
            if ("hex" in vector or "unit" in vector) and vector.get("must") != "reject":
                with self.subTest(name):
                    data = bytes_of(vector)
                    self.assertEqual(tce.encode(tce.decode(data)), data)
                    self.assertEqual(primitives.sha384(data).hex(), vector["sha384"])

    def test_what_a_decoder_must_reject(self):
        bad = [
            bytes_of(vector).hex() for vector in EDITION.values() if vector.get("must") == "reject"
        ]
        self.assertEqual(len(bad), 12)
        # A head longer than its number, a count beyond the bytes, a cut value, nothing at all, a
        # deep nest, a simple value in two bytes, a key that is no integer, undefined, a bad tag.
        bad += ["190017", "1a0000ffff", "9b7fffffffffffffff", "4301", "", "81" * 5000]
        bad += ["f814", "a14001", "f7", "c3f6", "58", "c2490000000000000000ff"]
        for data in bad:
            with self.subTest(data[:20]), self.assertRaises(tce.Malformed):
                tce.decode(unhex(data))

    def test_what_an_encoder_refuses(self):
        """R1: no encoder writes what a decoder must reject."""
        deeper = []
        for _ in range(4096):
            deeper = [deeper]
        for value in (deeper, {0: deeper}, 2**4096, -(2**4096) - 1):
            with self.assertRaises(tce.Malformed):
                tce.encode(value)

    def test_records(self):
        kinds = {
            "TS-ISSUER": records.Issuer, "TS-MCRED": Machine, "TS-FLOOR": Floor,
            "TS-STMT": Statement, "TS-CHCTX": records.Context, "TS-CHPROOF": records.Proof,
            "TS-ENROLL": records.Enroll, "TS-ROTATE": records.Rotate,
        }  # fmt: skip
        contexts = {
            "TS-ISSUER": records.ISSUER_CONTEXT, "TS-MCRED": records.MACHINE_CONTEXT,
            "TS-FLOOR": records.FLOOR_CONTEXT, "TS-STMT": records.STATEMENT_CONTEXT,
            "TS-CHPROOF": records.CHANNEL_CONTEXT, "TS-ENROLL": records.ENROLL_CONTEXT,
            "TS-ROTATE": records.ROTATE_CONTEXT,
        }  # fmt: skip
        seen = set()
        for name, vector in EDITION.items():
            kind = name.rpartition("-")[0]
            if kind not in kinds:
                continue
            seen.add(kind)
            with self.subTest(name):
                record = kinds[kind].parse(unhex(vector["hex"]))
                self.assertEqual(record.tbs().hex(), vector["hex"])
                if kind in contexts:
                    self.assertEqual(contexts[kind].decode(), vector["ctx"])
                if kind == "TS-MCRED":
                    self.assertEqual(record.identity.hex(), vector["credential_id"])
        self.assertEqual(seen, set(kinds))

    def test_records_made_from_their_fields(self):
        """The same bytes from values that this test states, so that no field is misread twice."""
        key, one = b"\x5a" * 32, Machine
        made = one(DEPLOYMENT, 1, 4, ONE, (REPLICA,), key)
        self.assertEqual(made.tbs().hex(), EDITION["TS-MCRED-01"]["hex"])
        peer = one(DEPLOYMENT, 1, 4, TWO, (REPLICA,), key)
        floor = Floor(DEPLOYMENT, 1, 12, 3, (peer.identity,))
        self.assertEqual(floor.tbs().hex(), EDITION["TS-FLOOR-01"]["hex"])
        proof = records.Proof(0, bytes(range(48)), made.identity, None)
        self.assertEqual(proof.tbs().hex(), EDITION["TS-CHPROOF-01"]["hex"])
        enroll = records.Enroll(DEPLOYMENT, 1, b"node-3", 1, b"\x3c" * 32, bytes(range(48, 96)))
        self.assertEqual(enroll.tbs().hex(), EDITION["TS-ENROLL-01"]["hex"])
        order, binding = bytes(range(32, 48)), bytes(range(96, 144))
        keys = b"\x3c" * 32, b"\xc3" * 32
        rotate = records.Rotate(DEPLOYMENT, 1, b"node-3", 1, *keys, order, binding)
        self.assertEqual(rotate.tbs().hex(), EDITION["TS-ROTATE-01"]["hex"])

    def test_contexts(self):
        def context(profile, first, role, second, other):
            return records.Context(profile, DEPLOYMENT, 1, (first, role), (second, other))

        enrollee = (records.ENROLLEE, None)
        for profile, one, two in (
            (b"P0-default-24", EDITION["TS-CHCTX-01"], EDITION["TS-CHCTX-02"]),
            (
                records.PROFILE,
                # Computed apart for the profile version of ManyTalk's port, `MT-P0-1-v7`.
                {
                    "hex": "87182d014a4d542d50302d312d76374c6465706c6f796d656e742d310182466e6f6465"
                    "2d3182010382466e6f64652d32820103",
                    "sha384": "b950765818e19b3c46c06a8ad50212af276a491fb085175d74485678048578ec"
                    "5796960a379a1e1043842e93c4694ecc",
                },
                {
                    "hex": "87182d014a4d542d50302d312d76374c6465706c6f796d656e742d310182466e6f6465"
                    "2d338208f6824b617574686f726974792d318202f6",
                    "sha384": "d385dee92916fd78989a3215eae86ee735d3f98f9aef308f21e73c1c29f05174"
                    "e77a4e74277fc30126485f5e958c347d",
                },
            ),
        ):
            channel = context(profile, ONE, REPLICA, TWO, REPLICA)
            enrollment = context(profile, b"node-3", enrollee, AUTHORITY, AUTHORITY_ROLE)
            for made, vector in ((channel, one), (enrollment, two)):
                with self.subTest(profile=profile, vector=vector["hex"][-8:]):
                    self.assertEqual(made.tbs().hex(), vector["hex"])
                    self.assertEqual(made.exporter_context().hex(), vector["sha384"])

    def test_secrets_and_codes(self):
        for name, number in (("TS-ESEC-01", 1), ("TS-ESEC-02", 2)):
            vector = EDITION[name]
            info = records.secret_info(DEPLOYMENT, 1, b"node-3", number)
            self.assertEqual(info.hex(), vector["hex"])
            self.assertEqual(records.SECRET_SALT.decode(), vector["salt"])
            secret = records.enrollment_secret(unhex(vector["master"]), info)
            self.assertEqual(secret.hex(), vector["secret"])
        secret = unhex(EDITION["TS-ESEC-01"]["secret"])
        for name in ("TS-ENROLL-01", "TS-ROTATE-01"):
            code = primitives.hmac_sha384(secret, unhex(EDITION[name]["hex"]))
            self.assertEqual(code.hex(), EDITION[name]["mac"])

    def test_lengths(self):
        for name, over in (("TS-OPENLEN-01", False), ("TS-OPENLEN-02", True)):
            length = int.from_bytes(unhex(EDITION[name]["prefix"]), "big")
            self.assertEqual(length, EDITION[name]["length"])
            self.assertEqual(length > records.OPENING_BOUND, over)

    def test_malformed_records(self):
        machine = [42, 1, DEPLOYMENT, 1, 4, ONE, [[1, 3], [7, b"x"]], b"key"]
        floor = [43, 1, DEPLOYMENT, 1, 12, 3, [bytes(48), b"\1" * 48], [2]]
        statement = [44, 1, DEPLOYMENT, 1, 3, bytes(48), [None] * 3, [2, 9], [1, 9]]
        for kind, good, changes in (
            (Machine, machine, [
                (6, [[8, None]]), (6, [[7, b"x"], [1, 3]]), (6, [[1, 3], [1, 3]]), (6, [[2, 1]]),
                (6, [[True, 3]]), (6, [[1, None]]), (6, [[9, None]]), (6, [[7, 3]]), (4, -1),
                (4, 1 << 64), (5, None), (3, True), (0, 41), (7, 5), (6, None),
            ]),
            (Floor, floor, [
                (6, [b"\1" * 48, bytes(48)]), (6, [bytes(48)] * 2), (6, [bytes(47)]), (7, [2, 1]),
                (6, [n.to_bytes(48, "big") for n in range(1025)]), (4, None),
            ]),
            (Statement, statement, [
                (4, 4), (4, 15), (5, bytes(47)), (6, [None] * 2), (7, [8, 1]), (8, [9, 1]),
                (8, [1]), (4, 13), (4, 14), (4, 10), (4, 1),
            ]),
        ):  # fmt: skip
            kind.parse(tce.encode(good))
            for at, value in changes:
                with self.subTest(kind=kind.__name__, at=at, value=str(value)[:40]):
                    changed = [*good[:at], value, *good[at + 1 :]]
                    with self.assertRaises(tce.Malformed):
                        kind.parse(tce.encode(changed))
            with self.assertRaises(tce.Malformed):
                kind.parse(tce.encode([*good, None]))
        Floor.parse(tce.encode([*floor[:6], [n.to_bytes(48, "big") for n in range(1024)], []]))

    def test_floors_that_follow(self):
        one, two = b"\1" * 48, b"\2" * 48

        def floor(epoch, *revoked, retired=(2,)):
            return Floor(DEPLOYMENT, 1, 5, epoch, revoked, retired)

        held = floor(3, one)
        self.assertIsNone(floor(3, one, two).follows(held))
        self.assertIsNone(floor(3, one, retired=(2, 3)).follows(held))
        self.assertIsNone(floor(4).follows(held))  # only the issuer knows the epoch of `one`
        self.assertIn("lowers", floor(2, one).follows(held))
        self.assertIn("drops", floor(3, two).follows(held))
        for epoch in (3, 4):
            self.assertIn("retired", floor(epoch, one, retired=(3,)).follows(held))


@needs_suite
class Primitives(unittest.TestCase):
    """The primitives against the known answers that were published with their standards."""

    def judge(self, case):
        kind, name = case["kind"], case.get("algorithm", "").encode()
        value = {field: unhex(text) for field, text in case.items()
                 if field not in ("source", "kind", "algorithm", "passed")}  # fmt: skip
        if kind == "keygen":
            made = primitives.Key.generate(name, value["seed"])
            self.assertEqual(made.public_bytes(), value["public"])
        elif kind == "sign":
            key = primitives.Key.private(name, value["private"])
            made = key.sign(value["message"], value["context"], deterministic=True)
            self.assertEqual(made, value["signature"])
        elif kind == "verify":
            key = primitives.Key.public(name, value["public"])
            good = key.verifies(value["message"], value["signature"], value["context"])
            self.assertEqual(good, case["passed"])
        else:
            self.composite(value)

    def composite(self, value):
        public, message, context = value["public"], value["message"], value["context"]
        plain, bound = value["signature"], value["signature_with_context"]
        verifies = primitives.composite_verifies
        self.assertTrue(verifies(public, message, plain, b""))
        self.assertTrue(verifies(public, message, bound, context))
        self.assertFalse(verifies(public, message, plain, context))
        key = primitives.CompositeKey(value["private"])
        self.assertEqual(key.public, public)
        self.assertTrue(verifies(public, message, key.sign(message, context), context))

    def test_official_cases(self):
        for case in DATA["cases"]:
            with self.subTest(case["source"]):
                self.judge(case)

    @unittest.skipUnless(OFFICIAL, "TESSERA_OFFICIAL_VECTORS names no directory")
    def test_official_files_whole(self):
        def groups(name, parameters):
            file = json.loads(Path(OFFICIAL, "acvp", f"{name}.json").read_text())
            for group in file["testGroups"]:
                pure = group.get("preHash", "pure") == "pure"
                outside = group.get("signatureInterface", "external") == "external"
                if group["parameterSet"] == parameters and pure and outside:
                    yield group

        names = {"public": "pk", "private": "sk", "message": "message", "context": "context",
                 "signature": "signature", "seed": "seed"}  # fmt: skip
        judged = 0
        for algorithm, prefix, number in (
            ("ML-DSA-65", "ML-DSA", "204"),
            ("SLH-DSA-SHA2-192s", "SLH-DSA", "205"),
        ):
            for kind, file in (("keygen", "keyGen"), ("sign", "sigGen"), ("verify", "sigVer")):
                for group in groups(f"{prefix}-{file}-FIPS{number}", algorithm):
                    if kind == "sign" and not group["deterministic"]:
                        continue
                    # A signature of the trust root's scheme takes a third of a second.
                    few = 1 if (prefix, kind) == ("SLH-DSA", "sign") else None
                    for test in group["tests"][:few]:
                        if "skSeed" in test:
                            test["seed"] = test["skSeed"] + test["skPrf"] + test["pkSeed"]
                        case = {ours: test[theirs] for ours, theirs in names.items()
                                if theirs in test}  # fmt: skip
                        case |= {"kind": kind, "algorithm": algorithm}
                        case["passed"] = test.get("testPassed")
                        with self.subTest(file=file, case=test["tcId"]):
                            self.judge(case)
                            judged += 1
        self.assertGreater(judged, 60)
        file = json.loads(Path(OFFICIAL, "composite", "testvectors.json").read_text())
        found = [test for test in file["tests"] if test["tcId"] == "id-MLDSA65-Ed25519-SHA512"]
        self.assertEqual(len(found), 1)
        value = {"public": found[0]["pk"], "private": found[0]["sk"], "message": file["m"],
                 "context": file["ctx"], "signature": found[0]["s"],
                 "signature_with_context": found[0]["sWithContext"]}  # fmt: skip
        self.composite({name: base64.b64decode(text) for name, text in value.items()})

    def test_both_halves_are_checked_always(self):
        key = primitives.CompositeKey.generate()
        signature = key.sign(b"message", b"context")
        cut = primitives.MLDSA65_SIGNATURE
        calls = []
        real = primitives.Key.verifies

        def counted(self, *arguments):
            calls.append(self.algorithm)
            return real(self, *arguments)

        with mock.patch.object(primitives.Key, "verifies", counted):
            for at in (0, cut - 1, cut, len(signature) - 1):
                changed = bytearray(signature)
                changed[at] ^= 1
                calls.clear()
                changed = bytes(changed)
                good = primitives.composite_verifies(key.public, b"message", changed, b"context")
                self.assertFalse(good)
                self.assertEqual(calls, [primitives.MLDSA65, primitives.ED25519])
        for cut_short in (signature[:cut], signature[cut:], signature + b"\0", b""):
            self.assertFalse(
                primitives.composite_verifies(key.public, b"message", cut_short, b"context")
            )

    def test_hmac_and_hkdf(self):
        # RFC 4231, test case 1.
        code = primitives.hmac_sha384(b"\x0b" * 20, b"Hi There")
        self.assertEqual(code.hex(), (
            "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59c"
            "faea9ea9076ede7f4af152e8b2fa9cb6"))  # fmt: skip
        # RFC 5869 has no case with SHA-384. More than one block is held to its definition.
        first = primitives.hmac_sha384(b"key", b"info\1")
        second = primitives.hmac_sha384(b"key", first + b"info\2")
        self.assertEqual(primitives.hkdf_expand(b"key", b"info", 60), (first + second)[:60])


# A small deployment, made once: an issuer with its machine, and two replicas of one group.


class World:
    """An issuer in a directory of its own and three sides in memory, for one test alone."""

    template: Path
    sides: dict

    @classmethod
    def build(cls, directory: Path) -> None:
        cls.template = directory / "template"
        root = directory / "root.json"
        public = issuer.make_root(root)
        house = IssuerHouse.found(cls.template, root, DEPLOYMENT, 1, [ADMIN], retired=(2,))
        cls.sides = {}
        for machine, roles in (
            (AUTHORITY, [AUTHORITY_ROLE]),
            (ONE, [REPLICA]),
            (TWO, [REPLICA, CALLER]),
        ):
            side = provision(house, public, machine, roles)
            with house.open() as book:
                side.install(book.issue_here(machine, side.key().public), house.signed)
                side.take_floor(book.signed_floor, house.credential)
            cls.sides[machine] = side.fields

    def __init__(self, case: unittest.TestCase):
        directory = Path(tempfile.mkdtemp())
        case.addCleanup(shutil.rmtree, directory)
        shutil.copytree(self.template, directory / "issuer")
        self.house = IssuerHouse(directory / "issuer")
        self.public = unhex(self.sides[ONE]["trust_root"])
        made = {machine: Side(None, dict(fields)) for machine, fields in self.sides.items()}
        self.authority, self.one, self.two = made[AUTHORITY], made[ONE], made[TWO]

    def state(self) -> dict:
        return json.loads((self.house.directory / "state.json").read_text())

    def record(self, machine: bytes) -> dict:
        return self.state()["records"][machine.hex()]

    def act(self, name: str, *arguments):
        with self.house.open() as book:
            return getattr(book, name)(*arguments)

    @property
    def floor(self) -> Floor:
        return Floor.parse(self.signed_floor.tbs)

    @property
    def signed_floor(self) -> Signed:
        return Signed.parse(unhex(self.state()["floor"]))

    def revoke(self, side: Side) -> Signed:
        """Revoke the credential that a side holds. Answers the floor that lists it."""
        self.act("revoke", ADMIN, b"key", side.credential.identity)
        return self.signed_floor

    def new_secret(self, side: Side) -> None:
        """Give a machine its number and secret again, out of band."""
        number, secret = self.act("secret", side.machine)
        side.update(provisioning=number, enrollment_secret=secret.hex())

    def order(self, machine: bytes, key: bytes = b"1") -> bytes:
        return unhex(self.act("order", ADMIN, key, machine))

    def newcomer(self, machine=b"node-3", roles=(REPLICA,)) -> Side:
        return provision(self.house, self.public, machine, roles)

    def renew(self, side: Side) -> None:
        """A credential at the current epoch. R9 fixes no bytes of a renewal, so not in band."""
        side.install(self.act("issue_here", side.machine, side.key().public), self.house.signed)

    # The exchanges, each with an honest answerer unless a play is given.

    def enroll(self, side: Side, **options):
        options.setdefault("answerer", self.authority)
        return meet(lambda c: exchanges.enroll(side, c), house=self.house, **options)

    def rotate(self, side: Side, order: bytes | None = None, **options):
        options.setdefault("answerer", self.authority)
        return meet(lambda c: exchanges.rotate(side, c, order), house=self.house, **options)

    def open(self, side: Side, answerer: Side, role=REPLICA, peer_role=REPLICA, **options):
        def ask(connection):
            channel = exchanges.open_channel(side, connection, answerer.machine, role, peer_role)
            try:
                for data in (b"one", b"", bytes(40000)):
                    channel.key_update()
                    channel.send(data)
                    if channel.receive() != data:
                        raise AssertionError("another frame came back")
                return channel
            finally:
                side.leave(channel)

        return meet(ask, answerer=answerer, **options)


def provision(house: IssuerHouse, public: bytes, machine: bytes, roles) -> Side:
    with house.open() as book:
        number, secret = book.provision(machine, roles)
    return Side(None, {
        "profile": records.PROFILE.hex(), "deployment": DEPLOYMENT.hex(), "lineage": 1,
        "machine": machine.hex(), "trust_root": public.hex(), "authority": AUTHORITY.hex(),
        "provisioning": number, "enrollment_secret": secret.hex(),
    })  # fmt: skip


@dataclasses.dataclass
class End:
    """What one side of a connection came to: a result, or the check that refused."""

    result: object = None
    check: str | None = None
    connection: Connection | None = None


def one_end(sock, responder, seconds, play, exchange) -> End:
    end = End()
    try:
        deadline = time.monotonic() + seconds
        end.connection = Connection(sock, responder, deadline, play)
        end.result = exchange(end.connection.handshake())
    except Refused as refusal:
        end.check = refusal.check
    finally:
        if end.connection:
            end.connection.carrier.close()
        sock.close()
    return end


def meet(ask, answerer=None, house=None, seconds=8.0, answer_seconds=8.0, ask_play=None,
         answer_play=None, through=None):  # fmt: skip
    """Run one exchange between two sides over loopback. Answers what each came to."""
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(8)

        def answer(connection):
            result = exchanges.respond(answerer, connection, house, idle=answer_seconds)
            if isinstance(result, Channel):
                try:
                    return result, result.echo()
                finally:
                    answerer.leave(result)
            return result

        def serve():
            sock, _ = server.accept()
            return one_end(sock, True, answer_seconds, answer_play or hostile.Play(), answer)

        with ThreadPoolExecutor(2) as pool:
            serving = pool.submit(serve)
            port = server.getsockname()[1]
            sock = socket.create_connection(("127.0.0.1", through(port) if through else port))
            asked = one_end(sock, False, seconds, ask_play or hostile.Play(), ask)
            return asked, serving.result()


def setUpModule():
    if not LACKING:
        World.scratch = tempfile.TemporaryDirectory()
        World.build(Path(World.scratch.name))


def tearDownModule():
    if not LACKING:
        World.scratch.cleanup()


@needs_suite
class Channels(unittest.TestCase):
    """The carrier and the opening (R9.4)."""

    def setUp(self):
        self.world = World(self)

    def opened(self, asked, answered, frames=3):
        self.assertIsNone(asked.check)
        self.assertIsNone(answered.check)
        self.assertEqual(answered.result[1], frames)

    def test_a_channel_and_what_it_was_opened_with(self):
        world = self.world
        asked, answered = world.open(world.one, world.two)
        self.opened(asked, answered)
        self.assertEqual(asked.result.peer, world.two.credential)
        self.assertEqual(answered.result[0].peer, world.one.credential)
        one, two = asked.connection, answered.connection
        self.assertEqual(one.transcript["exporter"], two.transcript["exporter"])
        negotiated = {"version": 0x0304, "group": "X25519MLKEM768",
                      "suite": "TLS_AES_256_GCM_SHA384", "resumed": False}  # fmt: skip
        for end in (one, two):
            self.assertEqual(end.transcript["carrier"], negotiated)
            self.assertEqual(end.carrier.key_updates_sent, 3)
            self.assertEqual(end.carrier.key_updates_received, 3)
            self.assertEqual(end.carrier.tickets_received, 0)
        turned = {"sent": "received", "received": "sent"}
        passed = [(turned[e["direction"]], e["bytes"]) for e in one.transcript["passed"]]
        self.assertEqual(passed, [(e["direction"], e["bytes"]) for e in two.transcript["passed"]])

    def test_a_first_contact_and_one_after_a_renewal(self):
        """Nothing is known of the other's credential, and an initiator names its own alone."""
        world = self.world
        for renewed in (None, world.two, world.one):
            if renewed:
                before = renewed.credential.identity
                if renewed is world.two:
                    world.act("advance")
                world.renew(renewed)
                self.assertNotEqual(renewed.credential.identity, before)
            for first, second in ((world.one, world.two), (world.two, world.one)):
                asked, answered = world.open(first, second)
                self.opened(asked, answered)
                for end, side, peer in ((asked, first, None), (answered, second, first)):
                    sent = next(entry["bytes"] for entry in end.connection.transcript["passed"]
                                if entry["direction"] == "sent")  # fmt: skip
                    signed = Signed.of(tce.decode(unhex(sent)[4:])[3])
                    proof = records.Proof.parse(signed.tbs)
                    self.assertEqual(proof.own, side.credential.identity)
                    self.assertEqual(proof.peer, peer and peer.credential.identity)

    def test_the_certificate_of_the_carrier_changes_nothing(self):
        for kind in carrier.CERTIFICATES:
            for compatible in (True, False):
                with self.subTest(kind, compatible=compatible):
                    play = hostile.Play()
                    play.settings = {"certificate": kind, "middlebox_compatible": compatible}
                    world = self.world
                    asked, answered = world.open(world.one, world.two, answer_play=play)
                    self.opened(asked, answered)
                    self.assertEqual(asked.result.peer, world.two.credential)

    def test_roles(self):
        world = self.world
        self.opened(*world.open(world.two, world.one, role=CALLER))
        asked, answered = world.open(world.one, world.two, role=CALLER)
        self.assertEqual((asked.check, answered.check), ("closed", "role"))
        asked, answered = world.open(world.one, world.two, peer_role=(records.DIRECTORY, None))
        self.assertEqual((asked.check, answered.check), ("closed", "context-role"))
        asked, answered = world.open(world.one, world.two, role=(records.REPLICA, 4))
        self.assertEqual((asked.check, answered.check), ("closed", "role"))

    def test_new_keys_after_the_records_that_a_profile_allows(self):
        world = self.world

        def ask(connection):
            channel = exchanges.open_channel(world.one, connection, TWO, REPLICA, REPLICA)
            channel.rekey_records = 3
            for _ in range(8):
                channel.send(b"frame")
                channel.receive()
            world.one.leave(channel)

        asked, answered = meet(ask, answerer=world.two)
        self.assertIsNone(asked.check)
        # The two records of the opening count: before the second frame, the fifth and the eighth.
        self.assertEqual(asked.connection.carrier.key_updates_sent, 3)
        self.assertEqual(answered.connection.carrier.key_updates_sent, 3)

    def test_a_peer_that_does_not_read(self):
        """It is not heard while it takes nothing, holds up nobody else, and is closed in time."""
        world, sent = self.world, []

        def ask(connection):
            channel = exchanges.open_channel(world.one, connection, TWO, REPLICA, REPLICA)
            try:
                while True:
                    channel.send(bytes(exchanges.FRAME_BOUND))
                    sent.append(time.monotonic())
            finally:
                world.one.leave(channel)

        with ThreadPoolExecutor(1) as pool:
            running = pool.submit(meet, ask, answerer=world.two, answer_seconds=2.0)
            while not world.two.channels and not running.done():
                time.sleep(0.01)
            self.opened(*world.open(world.one, world.two))
            self.assertFalse(running.done())
            asked, answered = running.result()
        self.assertEqual((asked.check, answered.check), ("closed", "deadline"))
        heard = [entry for entry in answered.connection.transcript["passed"]
                 if entry["direction"] == "received"]  # fmt: skip
        # Its opening, and what the buffers of the two sockets took off the responder's hands.
        self.assertLessEqual(len(heard), 1 + 8)
        self.assertLessEqual(len(sent), 16)

    def test_a_machine_in_the_middle(self):
        world = self.world
        with socket.create_server(("127.0.0.1", 0)) as middle:
            relayed = []

            def through(port):
                def run():
                    relayed.append(hostile.relay(middle, port, 5))

                self.thread = threading.Thread(target=run)
                self.thread.start()
                return middle.getsockname()[1]

            asked, answered = world.open(world.one, world.two, through=through)
            self.thread.join()
            self.assertEqual((asked.check, answered.check), ("closed", "proof-binding"))
            self.assertEqual(relayed.pop()["from_responder"], 0)
            before = world.state()
            asked, answered = world.enroll(world.one, through=through)
            self.thread.join()
            self.assertEqual((asked.check, answered.check), ("closed", "request-binding"))
            self.assertEqual(world.state(), before)

    def test_no_floor_no_peer(self):
        world = self.world
        world.two.update(floor=None)
        asked, answered = world.open(world.one, world.two)
        self.assertEqual((asked.check, answered.check), ("closed", "no-floor"))
        self.assertIsNone(world.two.floor)
        asked, answered = world.open(world.two, world.one)
        self.assertEqual((asked.check, answered.check), ("no-floor", "closed"))

    def test_a_floor_spreads_with_an_opening(self):
        """An old floor (§7.10): installed before the peer is judged, by either side."""
        world = self.world
        floor = world.revoke(world.two)
        self.opened(*world.open(world.two, world.one))  # neither has seen it
        world.authority.take_floor(floor, world.house.credential)
        asked, answered = world.open(
            world.authority, world.one, role=AUTHORITY_ROLE, peer_role=REPLICA
        )
        self.opened(asked, answered)
        self.assertEqual(world.one.floor.sequence, 2)
        asked, answered = world.open(world.two, world.one)
        self.assertEqual((asked.check, answered.check), ("closed", "standing"))
        asked, answered = world.open(world.one, world.two)
        self.assertEqual((asked.check, answered.check), ("closed", "own-standing"))
        self.assertEqual(world.two.floor.sequence, 2)
        asked, answered = world.open(world.two, world.one)
        self.assertEqual((asked.check, answered.check), ("own-standing", "closed"))

    def test_a_floor_that_rises_without_the_revocations_below_it(self):
        """What a correct issuer signs at a rise is installed, whoever's revocation it dropped."""
        world = self.world
        floor = world.revoke(world.one)
        for side in (world.one, world.two):
            side.take_floor(floor, world.house.credential)
        self.assertEqual(world.floor.revoked, (world.one.credential.identity,))
        world.act("advance")
        world.renew(world.authority)
        world.act("raise_floor", 2)
        self.assertEqual((world.floor.epoch, world.floor.revoked), (2, ()))
        world.authority.take_floor(world.signed_floor, world.house.credential)
        asked, answered = world.open(world.authority, world.two, AUTHORITY_ROLE)
        self.assertEqual((asked.check, answered.check), ("closed", "own-standing"))
        self.assertEqual(world.two.floor, world.floor)
        self.assertTrue(world.one.take_floor(world.signed_floor, world.house.credential))

    def long_lived(self, revoked: Side) -> None:
        """An open channel in use, while its initiator installs a floor that refuses a side."""
        world = self.world
        steps = threading.Barrier(2, timeout=5)

        def ask(connection):
            channel = exchanges.open_channel(world.one, connection, TWO, REPLICA, REPLICA)
            channel.send(b"before")
            channel.receive()
            channel.send(b"unread")
            time.sleep(0.05)  # the answer to this frame has arrived, and nobody has read it
            steps.wait()
            steps.wait()
            channel.receive()

        def install():
            steps.wait()
            world.one.take_floor(world.revoke(revoked), world.house.credential)
            steps.wait()

        thread = threading.Thread(target=install)
        thread.start()
        asked, _ = meet(ask, answerer=world.two)
        thread.join()
        self.assertEqual(asked.check, "standing")

    def test_an_open_channel_and_a_floor_that_refuses_the_peer(self):
        self.long_lived(self.world.two)

    def test_an_open_channel_and_a_floor_that_refuses_the_side_itself(self):
        self.long_lived(self.world.one)

    def test_the_pools(self):
        world = self.world
        world.one.update(pools={"callers": 1})
        steps = threading.Barrier(2, timeout=5)

        def hold(connection):
            channel = exchanges.open_channel(world.two, connection, ONE, CALLER, REPLICA)
            steps.wait()
            steps.wait()
            channel.close()

        with ThreadPoolExecutor(1) as pool:
            held = pool.submit(meet, hold, answerer=world.one)
            steps.wait()
            asked, answered = world.open(world.two, world.one, role=CALLER)
            self.assertEqual((asked.check, answered.check), ("closed", "pool"))
            self.opened(*world.open(world.two, world.one))  # the other pool has places
            steps.wait()
            self.assertIsNone(held.result()[0].check)
        self.opened(*world.open(world.two, world.one, role=CALLER))


@needs_suite
class Enrollments(unittest.TestCase):
    """Enrollment (R9.5) and the issuer's record."""

    def setUp(self):
        self.world = World(self)

    def test_a_first_enrollment_and_what_follows(self):
        world, side = self.world, self.world.newcomer()
        asked, answered = world.enroll(side)
        self.assertEqual((asked.check, answered.check), (None, None))
        self.assertEqual(answered.result.judged, "enrolled")
        self.assertFalse(answered.result.further)
        self.assertEqual(asked.result.roles, (REPLICA,))
        self.assertEqual(side.credential, asked.result)
        self.assertEqual(side.floor.sequence, 1)
        record = world.record(side.machine)
        self.assertEqual(record["certified_key"], side.key().public.hex())
        self.assertFalse(record["contested"])
        self.assertIsNone(world.open(side, world.one)[0].check)

    def test_a_lost_answer(self):
        world, side = self.world, self.world.newcomer()
        lost = hostile.Play(["lose-answer"], side)
        asked, answered = world.enroll(side, answer_play=lost)
        self.assertEqual((asked.check, answered.check), ("closed", "played"))
        self.assertIsNone(side.credential)
        issued = world.state()["issued"]
        asked, _ = world.enroll(side)
        self.assertIsNone(asked.check)
        self.assertEqual(world.state()["issued"], issued)
        self.assertEqual(side.signed_credential.encoded().hex(), issued[-1])

    def test_a_key_is_durable_before_it_is_used(self):
        with tempfile.TemporaryDirectory() as directory:
            fields = self.world.newcomer().fields
            side = Side(Path(directory, "side.json"), fields)
            side.key()
            self.assertEqual(Side.load(side.path).private_key, side.private_key)
            self.assertEqual(stat.S_IMODE(side.path.stat().st_mode), 0o600)

    def test_the_secret_is_not_enough(self):
        """A copy of the secret marks the record, once, and yields nothing at any time."""
        world = self.world
        thief = Side(None, {**world.one.fields, "private_key": None, "credential": None})
        thief.update()
        files = []
        for _ in range(2):
            asked, answered = world.enroll(thief)
            self.assertEqual((asked.check, answered.check), ("closed", "certified-key"))
            files.append((world.house.directory / "state.json").stat())
        self.assertEqual(files[0].st_ino, files[1].st_ino)  # the second time wrote nothing
        self.assertTrue(world.record(ONE)["contested"])
        self.assertIsNone(world.enroll(world.one)[0].check)
        for _ in range(2):
            world.act("advance")
        self.assertEqual(world.floor.epoch, 2)
        world.act("raise_floor", 3)
        self.assertEqual(world.enroll(thief)[1].check, "certified-key")
        self.assertIsNone(world.enroll(world.one)[0].check)
        self.assertEqual((world.one.credential.epoch, world.one.floor.epoch), (3, 3))

    def test_a_lapse(self):
        world = self.world
        for _ in range(2):
            world.act("advance")  # the second raises the floor past the first epoch before it
        world.renew(world.two)
        world.two.take_floor(world.signed_floor, world.house.credential)
        self.assertEqual(world.open(world.one, world.two)[1].check, "standing")
        # The authority's own machine lapsed as well, and is issued its credential at home.
        self.assertIsNone(world.enroll(world.one)[0].check)
        self.assertEqual(world.authority.credential.epoch, 3)
        self.assertIsNone(world.open(world.one, world.two)[0].check)

    def test_no_signature_is_verified_before_the_code(self):
        world = self.world
        before = world.state()
        side = Side(None, dict(world.one.fields))
        world.act("new_master")
        world.new_secret(side)  # its number is 2, and it keeps its key
        stranger = Side(None, {**side.fields, "machine": b"nobody".hex()})
        plays = [(side, name) for name in ("code-wrong", "secret-other", "number-earlier")]
        with mock.patch.object(issuer, "composite_verifies") as verified:
            for of, name in [*plays, (stranger, None), (world.one, None)]:
                with self.subTest(name):
                    # The last of these has the secret of an earlier provisioning number.
                    play = hostile.Play([name] if name else [], of, secret=world.two.secret)
                    if of is world.one:
                        of.update(provisioning=2)
                    asked, answered = world.enroll(of, ask_play=play)
                    self.assertEqual(asked.check, "closed")
                    self.assertIn(answered.check, ("code", "record"))
            verified.assert_not_called()
        self.assertEqual(world.state()["issued"], before["issued"])
        self.assertFalse(world.record(ONE)["contested"])

    def test_exclusion_and_provisioning_again(self):
        world, identity = self.world, self.world.one.credential.identity
        world.act("revoke", ADMIN, b"key", identity)
        self.assertFalse(world.record(ONE)["enabled"])
        self.assertEqual(world.enroll(world.one)[1].check, "record")
        world.act("revoke", ADMIN, b"key", identity)  # the same again
        self.assertEqual(len(world.state()["revocations"]), 1)
        with self.assertRaises(Refused):
            world.act("revoke", b"somebody", b"key", world.two.credential.identity)
        with self.assertRaises(Refused):
            world.act("revoke", ADMIN, b"key", b"node-2")
        again = world.newcomer(machine=ONE)
        self.assertEqual(world.enroll(world.one)[1].check, "record")
        # The old key under the new number: refused before the floor has passed its credential and
        # after, when nothing at the issuer but a digest still knows the key.
        old = Side(None, {**again.fields, "private_key": world.one.private_key.hex()})
        self.assertEqual(world.enroll(old)[1].check, "certified-key")
        self.assertTrue(world.record(ONE)["contested"])
        for _ in range(2):
            world.act("advance")
        kept = [Machine.parse(Signed.parse(unhex(one)).tbs) for one in world.state()["issued"]]
        self.assertNotIn(world.one.key().public, [one.public_key for one in kept])
        self.assertEqual(world.enroll(old)[1].check, "certified-key")
        world.act("revoke", ADMIN, b"key", identity)  # and again, though it is dropped
        self.assertTrue(world.record(ONE)["enabled"])
        self.assertIsNone(world.enroll(again)[0].check)
        self.assertEqual(world.record(ONE)["certified_key"], again.key().public.hex())

    def test_a_departure_in_good_order(self):
        """A machine is provisioned again only once no credential of it stands at the floor."""
        for passed in (False, True):
            with self.subTest(passed=passed):
                world = World(self)
                world.act("disable", ONE)
                self.assertEqual(world.enroll(world.one)[1].check, "record")
                self.assertEqual(world.floor.sequence, 1)  # nothing is revoked for it
                before = world.state()
                with self.assertRaises(Refused) as refused:
                    world.newcomer(machine=ONE)
                self.assertEqual(refused.exception.check, "provision")
                self.assertEqual(world.state(), before)
                if passed:
                    world.act("advance")
                    world.act("raise_floor", 2)
                    self.assertEqual(world.floor.revoked, ())
                else:
                    world.revoke(world.one)
                again = world.newcomer(machine=ONE)
                self.assertIsNone(world.enroll(again)[0].check)
                self.assertFalse(world.record(ONE)["contested"])

    def test_one_holder(self):
        """What the rule still guards, where an issuer provisioned too early all the same."""
        world = self.world
        with world.house.open() as book:
            book.record(ONE)["certified_key"] = None
            book.commit()
        newcomer = Side(None, {**world.one.fields, "private_key": None})
        newcomer.update()
        self.assertEqual(world.enroll(newcomer)[1].check, "one-holder")
        self.assertTrue(world.record(ONE)["contested"])

    def test_a_new_secret(self):
        """A lost master secret: the numbers rise, and the keys, marks and orders stay."""
        world = self.world
        one, two, fresh = world.one, world.two, world.newcomer()
        thief = Side(None, {**two.fields, "private_key": None, "credential": None})
        thief.update()
        world.enroll(thief)
        world.newcomer(b"node-4")
        world.act("disable", b"node-4")
        order, before = world.order(ONE), world.state()
        lost = hostile.Play(["stop-before-commit"], world.authority)
        world.rotate(one, order, answer_play=lost)  # a rotation under way
        self.assertEqual(world.state(), before)
        old_master = world.house.secret(ONE, 1)
        raised = world.act("new_master")
        self.assertEqual(raised, {of.hex(): 2 for of in (AUTHORITY, ONE, TWO, b"node-3")})
        self.assertNotEqual(IssuerHouse(world.house.directory).secret(ONE, 1), old_master)
        after = world.state()
        for machine in raised:
            before["records"][machine]["provisioning"] = 2
        self.assertEqual(after, before)
        self.assertTrue(world.record(TWO)["contested"])
        # Under the old secret, with the old number and with the new one, nothing and no mark.
        for number, check in ((1, "record"), (2, "code")):
            one.update(provisioning=number)
            self.assertEqual(world.rotate(one)[1].check, check)
        self.assertFalse(world.record(ONE)["contested"])
        world.new_secret(two)
        copy = Side(None, {**two.fields, "private_key": None, "credential": None})
        copy.update()
        self.assertEqual(world.enroll(copy)[1].check, "certified-key")  # beside a credential
        self.assertIsNone(world.enroll(two)[0].check)
        for _ in range(2):
            world.act("advance")
        self.assertEqual(world.enroll(copy)[1].check, "certified-key")  # and at a lapse
        two.take_floor(world.signed_floor, world.house.credential)
        self.assertEqual(world.open(one, two)[1].check, "own-standing")
        world.renew(two)
        self.assertEqual(world.open(one, two)[1].check, "standing")
        # The rotation comes back by itself once the secret is there, and a first enrollment under
        # the second number is still a first one.
        world.new_secret(one)
        self.assertEqual(world.rotate(one)[0].result[0], "new-key")
        self.assertIsNone(world.open(one, two)[0].check)
        world.new_secret(fresh)
        self.assertIsNone(world.enroll(fresh)[0].check)
        self.assertEqual([world.record(of)["contested"] for of in (ONE, b"node-3")], [False] * 2)
        with self.assertRaises(Refused):
            world.act("secret", b"node-4")  # its record is disabled

    def test_the_largest_names(self):
        """Names at the bounds of Appendix A, under the largest floor, fit every message."""
        scratch = Path(World.scratch.name)
        directory, root = Path(tempfile.mkdtemp(dir=scratch)), scratch / "root.json"
        with self.assertRaises(Refused):
            IssuerHouse.found(directory / "over", root, bytes(257), 1)
        house = IssuerHouse.found(directory / "issuer", root, bytes(256), 1)
        # Four bytes are the roles, one without a scope, and three the head of the identity.
        names = {of: of.ljust(4096 - 4 - 3, b"-") for of in (AUTHORITY, b"node-3")}
        sides = []
        for role, machine in zip((AUTHORITY_ROLE, (records.DIRECTORY, None)), names.values()):
            with self.assertRaises(Refused) as refused:
                provision(house, self.world.public, machine + b"-", [role])
            self.assertEqual(refused.exception.check, "names")
            side = provision(house, self.world.public, machine, [role])
            side.update(deployment=bytes(256).hex(), authority=names[AUTHORITY].hex())
            sides.append(side)
        with house.open() as book:
            most = tuple(number.to_bytes(48, "big") for number in range(1024))
            floor = Floor(bytes(256), 1, 2, 1, most)
            book.state["floor"] = records.signed_by(
                house.key, floor, records.FLOOR_CONTEXT
            ).encoded().hex()
            book.commit()
        exchanges.stand_at_home(sides[0], house)
        asked, _ = meet(lambda c: exchanges.enroll(sides[1], c), answerer=sides[0], house=house)
        self.assertIsNone(asked.check)

        def ask(connection):
            role = (records.DIRECTORY, None)
            exchanges.open_channel(sides[1], connection, names[AUTHORITY], role, AUTHORITY_ROLE)

        opened, _ = meet(ask, answerer=sides[0])
        self.assertIsNone(opened.check)
        largest = [max(len(entry["bytes"]) // 2 for entry in end.connection.transcript["passed"])
                   for end in (opened, asked)]  # fmt: skip
        # The figures of Appendix A: about 93 KiB and about 102 KiB.
        self.assertEqual([round(size / 1024) for size in largest], [93, 102])

    def test_a_replayed_request(self):
        world = self.world
        asked, _ = world.enroll(world.one)
        sent = unhex(asked.connection.transcript["passed"][0]["bytes"])
        before = world.state()
        play = hostile.Play(["recorded"], world.one, sent)
        asked, answered = world.enroll(world.one, ask_play=play)
        self.assertEqual((asked.check, answered.check), ("closed", "request-binding"))
        self.assertEqual(world.state(), before)

    def test_a_false_issuer_with_a_recorded_answer(self):
        world, side = self.world, self.world.newcomer()
        lost = hostile.Play(["lose-answer"], side)
        world.enroll(side, ask_play=lost)
        asked, _ = world.enroll(Side(None, dict(side.fields)))
        answer = unhex(asked.connection.transcript["passed"][1]["bytes"])
        play = hostile.Play(["recorded"], world.two, answer)
        asked, _ = world.enroll(side, answer_play=play)
        self.assertEqual(asked.check, "proof-binding")
        self.assertIsNone(side.credential)
        self.assertEqual(side.floor.sequence, 1)  # true, so installed, as R9.5 lets it be

    def test_a_request_where_no_issuer_is(self):
        world = self.world
        world.one.update(authority=TWO.hex())
        asked, answered = world.enroll(world.one, answerer=world.two)
        self.assertEqual((asked.check, answered.check), ("closed", "context-role"))
        asked, answered = meet(
            lambda c: exchanges.enroll(world.one, c), answerer=world.two, house=None
        )
        self.assertEqual((asked.check, answered.check), ("closed", "not-authority"))


@needs_suite
class Rotations(unittest.TestCase):
    """Key rotation (R9.6)."""

    def setUp(self):
        self.world = World(self)

    def test_a_rotation(self):
        for renewed in (False, True):
            with self.subTest(renewed=renewed):
                world = World(self)
                side = world.one
                old = side.credential
                if renewed:
                    world.act("advance")
                    world.renew(side)
                key = side.key().public
                asked, answered = world.rotate(side, world.order(ONE))
                self.assertEqual((asked.result[0], answered.result.judged), ("new-key", "rotated"))
                self.assertEqual(side.floor.sequence, 2)
                self.assertEqual(len(side.floor.revoked), 2 if renewed else 1)
                self.assertIn(old.identity, side.floor.revoked)
                self.assertNotIn("rotation", side.fields)
                self.assertNotEqual(side.key().public, key)
                self.assertEqual(side.credential.public_key, side.key().public)
                record, state = world.record(ONE), world.state()
                self.assertEqual(record["certified_key"], side.key().public.hex())
                digests = [primitives.sha384(of).hex() for of in (key, side.key().public)]
                self.assertLess(set(digests), set(state["certified_keys"]))
                self.assertEqual((record["provisioning"], record["contested"]), (1, False))
                (order,) = state["orders"].values()
                self.assertEqual(order["state"], "used")
                self.assertEqual((order["caller"], order["key"]), (ADMIN.hex(), b"1".hex()))
                self.assertIsNone(world.open(side, world.two)[0].check)
                self.assertEqual(world.two.floor.sequence, 2)

    def test_a_lost_answer(self):
        """Before the transition is durable and after it, the order kept or withdrawn, and with
        the floor past the epoch of the old credential: asking again says which key it is."""
        for name, withdrawn, lapsed, outcome in (
            ("lose-answer", False, False, "new-key"),
            ("lose-answer", False, True, "new-key"),
            ("lose-answer", True, False, "new-key"),
            ("stop-before-commit", False, False, "new-key"),
            ("stop-before-commit", False, True, "new-key"),
            ("stop-before-commit", True, False, "old-key"),
            ("stop-before-commit", True, True, "old-key"),
        ):
            with self.subTest(name, withdrawn=withdrawn, lapsed=lapsed):
                world = World(self)
                side, order, before = world.one, world.order(ONE), None
                before = world.state()
                play = hostile.Play([name], world.authority)
                asked, answered = world.rotate(side, order, answer_play=play)
                self.assertEqual((asked.check, answered.check), ("closed", "played"))
                committed = name == "lose-answer"
                self.assertEqual(world.state() == before, not committed)
                pending = side.fields["rotation"]
                with self.assertRaises(Refused) as refused:
                    side.rotation(bytes(16))
                self.assertEqual(refused.exception.check, "rotation-pending")
                self.assertEqual(world.enroll(side)[0].check, "rotation-pending")
                self.assertEqual(side.fields["rotation"], pending)
                if withdrawn:
                    used = world.act("withdraw", ADMIN, order)
                    self.assertEqual(used, "used" if committed else "withdrawn")
                if lapsed:
                    world.act("advance")
                    world.act("raise_floor", 2)
                sequence = world.act("__getattribute__", "floor").sequence
                asked, _ = world.rotate(side)
                self.assertEqual(asked.result[0], outcome)
                self.assertIsNone(side.floor.refuses(side.credential))
                self.assertEqual(side.credential.epoch, 2 if lapsed else 1)
                again = sequence if committed or withdrawn else sequence + 1
                self.assertEqual(side.floor.sequence, again)
                self.assertFalse(world.record(ONE)["contested"])

    def test_the_order_is_stored_with_the_new_key(self):
        """In one step: a machine that stopped at any instant can ask again, or never asked."""
        world = self.world
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory, "side.json")
            side, order = Side(path, dict(world.one.fields)), world.order(ONE)
            side.update()
            seen = []

            def replace(draft, target):
                seen.append(json.loads(Path(draft).read_text()).get("rotation"))
                raise OSError("stopped before the file was replaced")

            with mock.patch.object(os, "replace", replace), self.assertRaises(OSError):
                side.rotation(order)
            self.assertEqual([set(one) for one in seen], [{"order", "private_key"}])
            self.assertNotIn("rotation", Side.load(path).fields)
            lost = hostile.Play(["lose-answer"], world.authority)
            world.rotate(side, order, answer_play=lost)
            again = Side.load(path)  # after a crash it knows its order, and no one tells it again
            asked, answered = world.rotate(again)
            self.assertEqual(asked.result[0], "new-key")
            self.assertEqual(answered.result.judged, "already-rotated")

    def test_no_order_no_rotation(self):
        world = self.world
        other, withdrawn = world.order(TWO), world.order(ONE, b"2")
        self.assertEqual(world.order(ONE, b"2"), withdrawn)  # the same request again
        world.act("withdraw", ADMIN, withdrawn)
        for caller, machine in ((b"somebody", ONE), (ADMIN, b"nobody")):
            with self.assertRaises(Refused):
                world.act("order", caller, b"3", machine)
        before = world.state()
        key = world.one.key().public
        for order in (bytes(16), other, withdrawn):
            asked, answered = world.rotate(world.one, order)
            self.assertEqual((asked.result[0], answered.result.judged), ("old-key", "not-rotated"))
            self.assertEqual(world.one.key().public, key)
            self.assertEqual(world.state(), before)
        order = world.order(ONE, b"4")
        self.assertEqual(world.rotate(world.one, order)[0].result[0], "new-key")
        self.assertEqual(world.rotate(world.one, order)[1].result.judged, "not-rotated")

    def test_two_requests_at_once(self):
        world = self.world
        order = world.order(ONE)
        copies = [Side(None, dict(world.one.fields)) for _ in range(2)]
        with ThreadPoolExecutor(2) as pool:
            ends = list(pool.map(lambda side: world.rotate(side, order), copies))
        self.assertEqual({asked.check for asked, _ in ends}, {None, "closed"})
        self.assertEqual({answered.check for _, answered in ends}, {None, "certified-key"})
        self.assertTrue(world.record(ONE)["contested"])
        self.assertEqual(world.act("__getattribute__", "floor").sequence, 2)
        self.assertEqual(len(world.state()["issued"]), 4)

    def test_a_replaced_key(self):
        """Beside a credential and at a lapse, to enroll and to rotate, for any machine."""
        world = self.world
        old = Side(None, dict(world.one.fields))
        world.rotate(world.one, world.order(ONE))
        fresh = world.order(ONE, b"2")
        for _ in range(2):
            self.assertEqual(world.enroll(old)[1].check, "certified-key")
            copy = Side(None, dict(old.fields))
            self.assertEqual(world.rotate(copy, fresh)[1].check, "certified-key")
            world.act("advance")
            world.act("raise_floor", world.act("__getattribute__", "epoch"))
        self.assertTrue(world.record(ONE)["contested"])
        self.assertIsNone(world.enroll(world.one)[0].check)
        third = world.newcomer()
        third.update(private_key=old.private_key.hex())
        self.assertEqual(world.enroll(third)[1].check, "certified-key")
        # And not as the new key of a rotation, to which the answer is over the old one.
        order = world.order(TWO, b"3")
        pending = {"order": order.hex(), "private_key": old.private_key.hex()}
        world.two.update(rotation=pending)
        asked, answered = world.rotate(world.two)
        self.assertEqual((asked.result[0], answered.result.judged), ("old-key", "not-rotated"))

    def test_the_list_of_a_floor(self):
        """The epoch advances once at half of the bound, and the floor is forced up beyond it."""
        world = self.world
        with world.house.open() as book:
            book.state["most_revoked"] = 4
            book.commit()
        seen = []
        for number in range(6):
            world.rotate(world.one, world.order(ONE, bytes([number])))
            floor = world.one.floor
            self.assertEqual(floor.retired, (2,))  # carried on, at a forced rise as well
            seen.append((len(floor.revoked), floor.epoch, world.act("__getattribute__", "epoch")))
            self.assertIsNone(floor.refuses(world.one.credential))
        self.assertEqual(seen[:4], [(1, 1, 1), (2, 1, 2), (3, 1, 2), (4, 1, 2)])
        self.assertEqual(seen[4][1:], (2, 2 + (2 * seen[4][0] >= 4)))
        self.assertLessEqual(max(length for length, _, _ in seen), 4)
        self.assertEqual(world.authority.floor, world.one.floor)
        self.assertIsNone(world.enroll(world.two)[0].check)


    def test_three_epochs(self):
        """The rotation period runs from the last advance, and the floor rises when it is due."""
        world, now = self.world, 0
        world.house.clock = lambda: now
        with world.house.open() as book:
            book.state.update(period=60, began={"1": 0}, most_revoked=4)
            book.commit()
        began, passed, seen = {1: 0}, {}, []
        for now in range(260):
            if now in (70, 75, 125):  # the second fills half of the list, and the third again
                side = world.newcomer(b"node-%d" % now)
                world.renew(side)
                world.revoke(side)
            epoch, floor = world.act("__getattribute__", "epoch"), world.floor
            self.assertEqual(floor.retired, (2,))
            self.assertLessEqual(epoch - floor.epoch, 2)
            for of in range(1, epoch + 1):
                began.setdefault(of, now)
                if of < floor.epoch:
                    passed.setdefault(of, now)
            if (epoch, floor.epoch) not in seen:
                seen.append((epoch, floor.epoch))
        # Epochs 3 and 4 came early. Each other one came a whole period after the last.
        self.assertEqual(began, {1: 0, 2: 60, 3: 75, 4: 125, 5: 185, 6: 245})
        self.assertEqual(passed, {of: began[of + 1] + 60 for of in range(1, 5)})
        self.assertTrue(all(passed[of] - began[of] <= 120 for of in passed))
        self.assertEqual(seen[:5], [(1, 1), (2, 1), (3, 1), (3, 2), (4, 2)])
        self.assertEqual([len(entry) for entry in (began, world.state()["began"])], [6, 2])

    def test_an_advance_by_hand_raises_the_floor_first(self):
        world = self.world
        for epoch in range(2, 5):
            self.assertEqual(world.act("advance"), epoch)
            self.assertEqual(world.floor.epoch, epoch - 1)
        with self.assertRaises(Refused):
            world.act("raise_floor", 3)
        world.act("raise_floor", 4)


@needs_suite
class Statements(unittest.TestCase):
    """Signed statements of the types of Phase 0 (R9.3), each refused with one byte changed."""

    def test_statements(self):
        world = World(self)
        publisher = world.newcomer(b"publisher-1", [(records.PUBLISHER, None)])
        world.enroll(publisher)
        digest, nothing = primitives.sha384(b"content"), (None,) * 3
        item = [1, bytes(16), 9, digest]
        items = tce.encode([item, [2, b"\1" * 16, 4], [3, b"\2" * 16, 5, 100]])
        staged = [3, primitives.sha384(items)]
        lease = [ONE, bytes(16), 1000]
        for kind, side, subject, fence, body in (
            (1, world.authority, nothing, (2, 7), [7, b"someone"]),
            (2, world.authority, nothing, (2, 7), [7]),
            (3, world.authority, nothing, (2, 9), [1, 9]),
            (10, publisher, (1, 7, None), (5, 2), digest),
            (11, world.one, (1, None, 3), (5, 2), digest),
            (13, world.authority, (None, None, 3), (7, 1), lease),
            (14, world.one, (1, 7, 3), (5, 2), staged),
        ):
            with self.subTest(type=kind):
                signer, floor = side.credential, world.two.floor
                made = Statement(DEPLOYMENT, 1, kind, signer.identity, subject, fence, body)
                signed = records.signed_by(side.key(), made, records.STATEMENT_CONTEXT)
                found = records.check_statement(signed, signer, floor)
                self.assertEqual(found, made)
                for at in range(0, len(signed.tbs), 7):
                    changed = bytearray(signed.tbs)
                    changed[at] ^= 1
                    with self.assertRaises(Refused):
                        other = Signed(bytes(changed), signed.signature)
                        records.check_statement(other, signer, floor)
                for at in (0, len(signed.signature) - 1):
                    changed = bytearray(signed.signature)
                    changed[at] ^= 1
                    with self.assertRaises(Refused):
                        records.check_statement(Signed(signed.tbs, bytes(changed)), signer, floor)
                other = publisher if side is not publisher else world.one
                claimed = dataclasses.replace(made, signer=other.credential.identity)
                signed = records.signed_by(other.key(), claimed, records.STATEMENT_CONTEXT)
                with self.assertRaises(Refused) as refused:
                    records.check_statement(signed, other.credential, floor)
                self.assertEqual(refused.exception.check, "role")
        self.assertEqual(len(records.check_items(found, items)), 3)
        for wrong in ([item], [item, [2, bytes(16), 4], [3, b"\2" * 16, 5, 100]]):
            with self.assertRaises(Refused):
                records.check_items(found, tce.encode(wrong))
            count = dataclasses.replace(found, body=[3, primitives.sha384(tce.encode(wrong))])
            with self.assertRaises(Refused):
                records.check_items(count, tce.encode(wrong))


@needs_suite
class Hostile(unittest.TestCase):
    """Every variant by each side and in each exchange that it is named for, at its check."""

    APART = {"recorded", "enroll-while-rotating"}  # each has a test of its own, below or above

    def play(self, variant, side: str, exchange: str):
        world = World(self)
        one, two, authority = world.one, world.two, world.authority
        # A new secret, so that there is an earlier number to name.
        world.act("new_master")
        world.new_secret(one)
        order = world.order(ONE) if exchange == ROTATION else None
        answerer, peer_role = two if exchange == OPEN else authority, REPLICA
        hostile_side = one if side == INITIATOR else answerer
        if variant.name == "false-issuer":
            hostile_side = answerer = two
            one.update(authority=TWO.hex())
        if variant.name == "role-not-held-responder":
            peer_role = (records.DIRECTORY, None)
        if variant.name == "refused-credential":
            hostile_side.take_floor(world.revoke(hostile_side), world.house.credential)
        if hostile.NEEDS.get(variant.name) == "issuer":
            revoked = world.newcomer()
            world.renew(revoked)
            floor = world.revoke(revoked)
            for side_of in (one, two, authority):
                side_of.take_floor(floor, world.house.credential)
        play = hostile.Play([variant.name], hostile_side, secret=two.secret, house=world.house,
                            peer_credential=answerer.credential.identity)  # fmt: skip
        waits = variant.name in ("silent", "length-at-bound")
        options = {"seconds": 1.0 if waits and side == RESPONDER else 8.0,
                   "answer_seconds": 1.0 if waits and side == INITIATOR else 8.0,
                   "answerer": answerer}  # fmt: skip
        options["ask_play" if side == INITIATOR else "answer_play"] = play
        before, held = world.state(), dict(one.fields)
        honest_side = answerer if side == INITIATOR else one
        floor = honest_side.floor
        if exchange == OPEN:
            asked, answered = world.open(one, peer_role=peer_role, **options)
        elif exchange == ENROLLMENT:
            asked, answered = world.enroll(one, **options)
        else:
            asked, answered = world.rotate(one, order, **options)
        self.assertEqual(play.played, {variant.name})
        honest = answered if side == INITIATOR else asked
        self.assertEqual(honest.check, variant.refused.get(side))
        if honest.check is None:
            if variant.name == "tickets-given":
                self.assertEqual(asked.connection.carrier.tickets_received, 2)
            if variant.name == "message-behind-answer":
                self.assertTrue(answered.result.further)
            return
        if side == INITIATOR and exchange != OPEN:
            after = world.state()
            marked = honest.check == "certified-key"
            self.assertEqual(world.record(ONE)["contested"], marked)
            before["records"][ONE.hex()]["contested"] = marked
            self.assertEqual(after, before)
        if honest.check == "floor":
            self.assertEqual(honest_side.floor, floor)
        if exchange != OPEN:
            self.assertEqual(one.fields["credential"], held["credential"])
            self.assertEqual(one.fields["private_key"], held["private_key"])
        if honest.check == "length":
            received = [entry for entry in honest.connection.transcript["passed"]
                        if entry["direction"] == "received"]  # fmt: skip
            self.assertEqual([entry["bytes"] for entry in received], ["00020001"])

    def test_every_variant(self):
        cases = [
            (variant, *where)
            for variant in hostile.VARIANTS.values()
            for where in sorted(variant.where)
            if variant.name not in self.APART
        ]
        self.assertGreater(len(cases), 150)
        with ThreadPoolExecutor(12) as pool:
            running = [(case, pool.submit(self.play, *case)) for case in cases]
            for (variant, side, exchange), future in running:
                with self.subTest(variant.name, side=side, exchange=exchange):
                    future.result()

    def test_an_enrollment_over_the_new_key_of_a_lost_rotation(self):
        """The counterexample of §7.10: a refusal of the old credential proves no rotation."""
        world = World(self)
        stopped = hostile.Play(["stop-before-commit"], world.authority)
        world.rotate(world.one, world.order(ONE), answer_play=stopped)
        world.act("advance")
        world.act("raise_floor", 2)
        play = hostile.Play(["enroll-while-rotating"], world.one)
        asked, answered = world.enroll(world.one, ask_play=play)
        self.assertEqual((asked.check, answered.check), ("closed", "certified-key"))
        self.assertTrue(world.record(ONE)["contested"])

    def test_a_replayed_opening(self):
        world = World(self)
        asked, answered = world.open(world.one, world.two)
        for end, side in ((asked, INITIATOR), (answered, RESPONDER)):
            sent = [entry["bytes"] for entry in end.connection.transcript["passed"]
                    if entry["direction"] == "sent"]  # fmt: skip
            play = hostile.Play(["recorded"], None, unhex(sent[0]))
            option = "ask_play" if side == INITIATOR else "answer_play"
            ends = world.open(world.one, world.two, **{option: play})
            honest = ends[1] if side == INITIATOR else ends[0]
            self.assertEqual(honest.check, "proof-binding")

    def test_the_readme_names_every_variant(self):
        text = (TOOLS / "second_peer/README.md").read_text(encoding="utf-8")
        for name in hostile.VARIANTS:
            with self.subTest(name):
                self.assertIn(f"`{name}`", text)


@needs_suite
class CommandLine(unittest.TestCase):
    """One process for each side, as the gate runs them."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.at = Path(directory.name)
        self.printed: list[str] = []

    def call(self, *words, status=0) -> list[dict]:
        done = subprocess.run(
            [sys.executable, "-B", "-m", "second_peer", *map(str, words)],
            cwd=TOOLS, capture_output=True, text=True, timeout=30, check=False,
        )  # fmt: skip
        self.assertEqual((done.returncode, done.stderr), (status, ""), done.stdout)
        self.printed.append(done.stdout)
        return [json.loads(line) for line in done.stdout.splitlines()]

    def listen(self, *words):
        process = subprocess.Popen(
            [sys.executable, "-B", "-m", "second_peer", "listen", *map(str, words)],
            cwd=TOOLS, stdout=subprocess.PIPE, text=True,
        )  # fmt: skip
        self.addCleanup(process.stdout.close)
        self.addCleanup(process.wait)
        self.addCleanup(process.kill)
        return process, json.loads(process.stdout.readline())["port"]

    def ended(self, process, status=0) -> list[dict]:
        out = process.stdout.read()
        self.assertEqual(process.wait(timeout=30), status, out)
        self.printed.append(out)
        return [json.loads(line) for line in out.splitlines()]

    def provision(self, name: str, machine: bytes, status=0) -> list[dict]:
        role = "authority" if machine == AUTHORITY else "replica:3"
        return self.call("provision", "--dir", self.at / "issuer", "--root", self.at / "root.json",
                         "--side", self.at / f"{name}.json", "--machine", machine.hex(),
                         "--role", role, "--authority", AUTHORITY.hex(), status=status)  # fmt: skip

    def deployment(self) -> tuple[Path, dict]:
        """An issuer whose own machine has its credential, and two machines that are provisioned."""
        house, root = self.at / "issuer", self.at / "root.json"
        self.call("root", "--out", root)
        self.call("found", "--dir", house, "--root", root, "--deployment", DEPLOYMENT.hex(),
                  "--lineage", 1, "--administrator", ADMIN.hex(), "--retired-suite", 2)
        machines = {"authority": AUTHORITY, "one": ONE, "two": TWO}
        for name, machine in machines.items():
            self.provision(name, machine)
        sides = {name: self.at / f"{name}.json" for name in machines}
        self.call("issue", "--dir", house, "--side", sides["authority"])
        return house, sides

    def test_a_deployment_by_hand(self):
        call, seen = self.call, self.at / "transcripts"
        house, sides = self.deployment()
        at_issuer = ("--side", sides["authority"], "--issuer", house, "--transcript", seen)
        process, port = self.listen(*at_issuer, "--connections", 3)
        for name in ("one", "two"):
            (done,) = call("enroll", "--side", sides[name], "--port", port, "--transcript", seen)
            self.assertEqual(done["outcome"], "installed")
        (wrong,) = call("enroll", "--side", sides["one"], "--port", port, "--hostile",
                        "code-wrong", status=3)  # fmt: skip
        self.assertEqual((wrong["check"], wrong["played"]), ("closed", ["code-wrong"]))
        ended = self.ended(process, status=3)
        self.assertEqual([one.get("outcome", one.get("check")) for one in ended],
                         ["enrolled", "enrolled", "code"])  # fmt: skip
        reach = ("--peer", TWO.hex(), "--role", "replica:3", "--peer-role", "replica:3")
        process, port = self.listen("--side", sides["two"], "--transcript", seen)
        opened, done = call("connect", "--side", sides["one"], "--port", port, *reach,
                            "--key-update")  # fmt: skip
        self.assertEqual((done["echoed"], done["key_updates_received"]), (2, 1))
        there, closed = self.ended(process)
        self.assertEqual((there["binding"], closed["echoed"]), (opened["binding"], 2))
        ordered = ("--dir", house, "--caller", ADMIN.hex(), "--key", "01", "--machine", ONE.hex())
        order = call("order", *ordered)[0]["order"]
        self.assertEqual(call("order", *ordered)[0]["order"], order)
        process, port = self.listen(*at_issuer)
        words = ("--side", sides["one"], "--port", port, "--transcript", seen)
        (done,) = call("rotate", *words, "--order", order)
        self.assertEqual((done["outcome"], self.ended(process)[0]["outcome"]),
                         ("new-key", "rotated"))  # fmt: skip
        words = ("--type", 11, "--subject", "1,null,3", "--fence", "5,2", "--body")
        body = tce.encode(bytes(48)).hex()
        (signed,) = call("sign", "--side", sides["one"], *words, body)
        given = ("--credential", signed["credential"], "--issuer-credential", signed["issuer"])
        call("verify", "--side", sides["two"], *given, "--statement", signed["statement"])
        self.secrets_stay(seen)

    def test_the_acts_of_an_issuer_and_its_faults(self):
        call = self.call
        house, sides = self.deployment()
        two = call("issue", "--dir", house, "--side", sides["two"])[0]["identity"]
        call("issue", "--dir", house, "--side", sides["one"])
        reach = ("--peer", TWO.hex(), "--peer-role", "replica:3", "--hostile")
        one = ("connect", "--side", sides["one"], *reach, "proof-names-responder")
        (said,) = call(*one, "--port", 1, "--role", "replica:3", status=2)
        self.assertIn("--peer-credential", said["why"])
        for words, check in (
            ((*one, "--peer-credential", two, "--role", "replica:3"), "proof-peer"),
            (("connect", "--side", sides["authority"], *reach, "floor-suites-dropped",
              "--issuer", house, "--role", "authority"), "floor"),
        ):  # fmt: skip
            process, port = self.listen("--side", sides["two"])
            (closed,) = call(*words, "--port", port, status=3)
            self.assertEqual((closed["check"], closed["played"]), ("closed", [words[words.index(
                "--hostile") + 1]]))  # fmt: skip
            self.assertEqual(self.ended(process, status=3)[0]["check"], check)
        call("disable", "--dir", house, "--machine", TWO.hex())
        before = sides["two"].read_text()
        self.assertEqual(self.provision("two", TWO, status=3)[0]["check"], "provision")
        self.assertEqual(sides["two"].read_text(), before)
        (raised,) = call("new-master", "--dir", house)
        self.assertEqual(raised["provisioning"], {AUTHORITY.hex(): 2, ONE.hex(): 2})
        (told,) = call("new-secret", "--dir", house, "--side", sides["one"])
        self.assertEqual(told["provisioning"], 2)
        call("new-secret", "--dir", house, "--side", sides["two"], status=3)
        process, port = self.listen("--side", sides["authority"], "--issuer", house)
        self.assertEqual(call("enroll", "--side", sides["one"], "--port", port)[0]["epoch"], 1)
        self.ended(process)
        for name, epoch in (("advance", 1), ("advance", 2)):
            self.assertEqual(call(name, "--dir", house)[0]["floor_epoch"], epoch)
        (state,) = call("state", "--dir", house)
        self.assertEqual((state["epoch"], len(state["certified_keys"])), (3, 3))
        self.provision("two", TWO)  # the floor has passed its credential

    def secrets_stay(self, transcripts: Path) -> None:
        """No private key and no secret is printed or in a transcript, and files are private."""
        kept = {}
        for path in self.at.rglob("*.json"):
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600, path.name)
            fields = json.loads(path.read_text())
            for name in ("private_key", "enrollment_secret", "master_secret"):
                if name in fields:
                    kept[path.name, name] = fields[name]
        self.assertEqual(len(kept), 9)
        written = [path.read_text() for path in transcripts.iterdir()]
        self.assertGreaterEqual(len(written), 7)
        self.assertTrue(any('"signature"' in text for text in written))
        for text in [*written, *self.printed, (self.at / "issuer/state.json").read_text()]:
            for name, value in kept.items():
                for half in (value, value[:64], value[64:]):
                    self.assertFalse(half and half in text, name)

    def test_what_cannot_start(self):
        path = self.at / "side.json"
        path.write_text("{}")
        for mode in (0o644, 0o600):
            path.chmod(mode)
            (said,) = self.call("key", "--side", path, status=2)
            self.assertEqual(said["event"], "unusable")
        names = [one["name"] for one in self.call("variants")]
        self.assertEqual(names, list(hostile.VARIANTS))
        self.assertEqual(self.call("probe")[0]["lacking"], [])


if __name__ == "__main__":
    unittest.main()
