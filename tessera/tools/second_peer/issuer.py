"""The issuer of a lineage: its keys, its enrollment records, and what it signs (TESSERA §6.5.3).

A directory holds two files. `keys.json` has the issuer's private key and the enrollment master
secret, and is written again only for a new master secret. `state.json` is everything else, holds
no secret, and is replaced whole by each transition, before anything that it made is given out.
"""

import contextlib
import json
import os
import secrets
import threading
import time
from pathlib import Path

from . import tce
from .primitives import SLHDSA192S, CompositeKey, Key, composite_verifies, hmac_sha384
from .primitives import same_bytes, sha384
from .records import (
    DEPLOYMENT_BOUND,
    ENROLL_CONTEXT,
    FLOOR_CONTEXT,
    ISSUER_CONTEXT,
    MACHINE_CONTEXT,
    MOST_REVOKED,
    NAMES_BOUND,
    PROFILE,
    ROTATE_CONTEXT,
    SECRET_BYTES,
    Enroll,
    Floor,
    Issuer,
    Machine,
    Refused,
    Rotate,
    Signed,
    enrollment_secret,
    secret_info,
    signed_by,
)
from .side import Unusable, read_owner_only, write_owner_only

try:
    import fcntl
except ImportError:  # no such module on Windows: there one process serves an issuer at a time
    fcntl = None

ROTATION_SECONDS = 30 * 24 * 3600.0  # the rotation period of Appendix A, "Credentials"


def make_root(path: Path) -> bytes:
    """Make the trust root's key pair, in a file of its own. Answers the public key."""
    key = Key.generate(SLHDSA192S)
    public = key.public_bytes()
    write_owner_only(path, {"public_key": public.hex(), "private_key": key.private_bytes().hex()})
    return public


class Book:
    """The issuer's state while one connection or one command holds it."""

    def __init__(self, issuer: "IssuerHouse", state: dict):
        self.issuer, self.state = issuer, state

    def commit(self) -> None:
        """Make the state durable, whole. Everything given out afterwards rests on this."""
        write_owner_only(self.issuer.directory / "state.json", self.state)

    # Reading it.

    @property
    def epoch(self) -> int:
        return self.state["epoch"]

    @property
    def signed_floor(self) -> Signed:
        return Signed.parse(bytes.fromhex(self.state["floor"]))

    @property
    def floor(self) -> Floor:
        return Floor.parse(self.signed_floor.tbs)

    def record(self, machine: bytes) -> dict | None:
        return self.state["records"].get(machine.hex())

    def _issued(self) -> list[tuple[Signed, Machine]]:
        signed = [Signed.parse(bytes.fromhex(entry)) for entry in self.state["issued"]]
        return [(one, Machine.parse(one.tbs)) for one in signed]

    def _standing(self, machine: bytes) -> list[Machine]:
        floor = self.floor
        issued = [credential for _, credential in self._issued()]
        return [one for one in issued if one.machine == machine and not floor.refuses(one)]

    def _was_certified(self, public_key: bytes) -> bool:
        """Whether the issuer has ever certified this key, for any machine."""
        return sha384(public_key).hex() in self.state["certified_keys"]

    def secret(self, machine: bytes) -> tuple[int, bytes]:
        """The provisioning number and the secret of a machine, to be given to it out of band."""
        record = self.record(machine)
        if record is None or not record["enabled"]:
            raise Refused("record", "no enabled record of this machine")
        number = record["provisioning"]
        return number, self.issuer.secret(machine, number)

    # Changing it.

    def _credential(self, machine: bytes, public_key: bytes) -> Signed:
        """The credential over a key at the current epoch: the one that was issued, or a new one."""
        roles = tuple((number, _scope(scope)) for number, scope in self.record(machine)["roles"])
        house = self.issuer
        made = Machine(house.deployment, house.lineage, self.epoch, machine, roles, public_key)
        for signed, issued in self._issued():
            if issued.identity == made.identity:
                return signed
        signed = signed_by(house.key, made, MACHINE_CONTEXT)
        self.state["issued"].append(signed.encoded().hex())
        return signed

    def _certify(self, machine: bytes, public_key: bytes) -> None:
        """Make a key the record's own. Its digest is kept for good: no key is certified twice."""
        self.record(machine)["certified_key"] = public_key.hex()
        self.state["certified_keys"].append(sha384(public_key).hex())

    def _next_epoch(self) -> None:
        """Begin to issue at the next epoch. The rotation period runs from here, early or not."""
        self.state["epoch"] += 1
        self.state["began"][str(self.epoch)] = self.issuer.clock()

    def _sign_floor(self, epoch: int, revoked) -> None:
        """Sign the next floor. It carries on every suite that an earlier one retired."""
        held, house = self.floor, self.issuer
        names = house.deployment, house.lineage, held.sequence + 1, epoch
        floor = Floor(*names, tuple(revoked), held.retired)
        self.state["floor"] = signed_by(house.key, floor, FLOOR_CONTEXT).encoded().hex()
        if epoch > held.epoch:
            self.state["advanced_early"] = False
            # What the floor has passed is dropped (§6.4.1, item 9). The digests of the keys stay.
            standing = [one for one, issued in self._issued() if issued.epoch >= epoch]
            self.state["issued"] = [one.encoded().hex() for one in standing]
            began = self.state["began"].items()
            self.state["began"] = {of: when for of, when in began if int(of) >= epoch}

    def _raise_floor(self, epoch: int) -> None:
        """Raise the floor's epoch, and drop the revocations that fall below it."""
        epochs = {credential.identity: credential.epoch for _, credential in self._issued()}
        self._sign_floor(epoch, {one for one in self.floor.revoked if epochs[one] >= epoch})

    def _add_revocations(self, identities: set[bytes]) -> None:
        """Sign the next floor with these revocations, by a forced rise if they do not fit."""
        held, bound = self.floor, self.state["most_revoked"]
        rises_to, revoked = held.epoch, set(held.revoked) | identities
        if len(revoked) > bound:
            epochs = {credential.identity: credential.epoch for _, credential in self._issued()}
            while len(kept := {one for one in revoked if epochs[one] >= self.epoch}) > bound:
                self._next_epoch()
            rises_to, revoked = self.epoch, kept
        self._sign_floor(rises_to, revoked)
        if 2 * len(revoked) >= bound and not self.state["advanced_early"]:
            self._next_epoch()
            self.state["advanced_early"] = True

    def contest(self, machine: bytes) -> None:
        """Set the contested mark, once, durably."""
        record = self.record(machine)
        if not record["contested"]:
            record["contested"] = True
            self.commit()

    def enroll(self, machine: bytes, public_key: bytes) -> Signed:
        """Checks 6 and 7 of R9.5, and the credential, recorded but not yet durable."""
        # The record decides whether this is a first enrollment, and not the provisioning number,
        # which a new secret raises too (§6.5.3).
        certified = self.record(machine)["certified_key"]
        if certified is None and self._was_certified(public_key):
            self.contest(machine)
            raise Refused("certified-key", "the issuer has certified this key before")
        if certified not in (None, public_key.hex()):
            self.contest(machine)
            raise Refused("certified-key", "not the record's certified key")
        standing = self._standing(machine)
        if standing and not any(one.public_key == public_key for one in standing):
            self.contest(machine)
            raise Refused("one-holder", "a credential over another key stands")
        signed = self._credential(machine, public_key)
        if why := self.floor.refuses(Machine.parse(signed.tbs)):
            raise Refused("floor-refuses", why)
        if certified is None:
            self._certify(machine, public_key)
        return signed

    def rotate(self, request: Rotate) -> tuple[str, Signed]:
        """Judge a rotation request that has passed its checks (R9.6), and make its transition."""
        machine, old, new = request.machine, request.old_key, request.new_key
        order = self.state["orders"].get(request.order.hex())
        certified = self.record(machine)["certified_key"]
        mine = order is not None and order["machine"] == machine.hex()
        if (
            mine
            and order["state"] == "used"
            and (order["old_key"], order["new_key"]) == (old.hex(), new.hex())
            and certified == new.hex()
        ):
            return "already-rotated", self.enroll(machine, new)
        if certified != old.hex():
            self.contest(machine)
            raise Refused("certified-key", "the old key is not the record's certified key")
        if not (mine and order["state"] == "placed" and not self._was_certified(new)):
            return "not-rotated", self.enroll(machine, old)
        self._add_revocations({one.identity for one in self._standing(machine)})
        self._certify(machine, new)
        order.update(state="used", old_key=old.hex(), new_key=new.hex())
        return "rotated", self._credential(machine, new)

    # What an operator asks for.

    def _authorized(self, caller: bytes) -> None:
        if caller.hex() not in self.state["administrators"]:
            raise Refused("authorization", "the caller is not authorized for this act")

    def provision(self, machine: bytes, roles) -> tuple[int, bytes]:
        """Make or renew an enrollment record. Answers the provisioning number and the secret.

        While a credential of the machine stands, its first enrollment would be refused under the
        rule of one holder and would mark its record, so it is not provisioned again until then.
        """
        size = len(tce.encode(machine)) + len(tce.encode(list(roles)))
        if size > NAMES_BOUND:
            raise Refused("names", f"an identity and roles of {size} bytes, over {NAMES_BOUND}")
        if self._standing(machine):
            raise Refused("provision", "a credential of this machine stands at the floor")
        before = self.record(machine)
        number = before["provisioning"] + 1 if before else 1
        self.state["records"][machine.hex()] = {
            "roles": [[role, _text(scope)] for role, scope in roles],
            "provisioning": number,
            "enabled": True,
            "certified_key": None,
            "contested": False,
        }
        self.commit()
        return self.secret(machine)

    def disable(self, machine: bytes) -> None:
        """Exclude a machine that leaves in good order (§6.5.3). Nothing is revoked for it."""
        if self.record(machine) is None:
            raise Refused("record", "no record of this machine")
        self.record(machine)["enabled"] = False
        self.commit()

    def new_master(self, master: bytes | None = None) -> dict[str, int]:
        """Answer the loss of the master secret. Answers the new number of each enabled record.

        A record keeps all but its number: this is not provisioning again. The master is durable
        first. An issuer that stops before the numbers are grants nothing, since no machine has a
        secret under that master, until the act is done again.
        """
        self.issuer.replace_master(master)
        enabled = {of: record for of, record in self.state["records"].items() if record["enabled"]}
        for record in enabled.values():
            record["provisioning"] += 1
        self.commit()
        return {of: record["provisioning"] for of, record in enabled.items()}

    def issue_here(self, machine: bytes, public_key: bytes) -> Signed:
        """A credential for a machine that asks at the issuer itself, under the same rules."""
        record = self.record(machine)
        if record is None or not record["enabled"]:
            raise Refused("record", "no enabled record of this machine")
        signed = self.enroll(machine, public_key)
        self.commit()
        return signed

    def order(self, caller: bytes, key: bytes, machine: bytes) -> str:
        """Place a rotation order. The same caller and key again get the same order."""
        self._authorized(caller)
        for identifier, order in self.state["orders"].items():
            if (order["caller"], order["key"]) == (caller.hex(), key.hex()):
                if order["machine"] != machine.hex():
                    raise Refused("order", "this key placed an order for another machine")
                return identifier
        if self.record(machine) is None:
            raise Refused("record", "no record of this machine")
        identifier = secrets.token_hex(16)
        made = {"machine": machine.hex(), "caller": caller.hex(), "key": key.hex()}
        self.state["orders"][identifier] = {**made, "state": "placed"}
        self.commit()
        return identifier

    def withdraw(self, caller: bytes, identifier: bytes) -> str:
        self._authorized(caller)
        order = self.state["orders"].get(identifier.hex())
        if order is None:
            raise Refused("order", "no such order")
        if order["state"] == "placed":
            order["state"] = "withdrawn"
            self.commit()
        return order["state"]

    def revoke(self, caller: bytes, key: bytes, identity: bytes) -> None:
        """Revoke a credential, and disable its machine's record in the same step."""
        self._authorized(caller)
        done = [act["credential"] for act in self.state["revocations"]]
        if identity in self.floor.revoked or identity.hex() in done:
            return
        found = [issued for _, issued in self._issued() if issued.identity == identity]
        if not found:
            raise Refused("credential", "no credential of this identity stands")
        self.record(found[0].machine)["enabled"] = False
        act = {"credential": identity.hex(), "caller": caller.hex(), "key": key.hex()}
        self.state["revocations"].append(act)
        self._add_revocations({identity})
        self.commit()

    # The credential epoch and the floor.

    def keep_schedule(self) -> None:
        """Do what the rotation period asks of the issuer by now (§6.5.3).

        The floor passes an epoch once a period has gone by since the next one began. The epoch
        advances once a period has gone by since it last did, whether that was early or not.
        """
        by, began = self.issuer.clock() - self.state["period"], self.state["began"]
        due = max((int(epoch) for epoch, when in began.items() if when <= by), default=0)
        if due == self.epoch:
            self.advance()
        elif due > self.floor.epoch:
            self.raise_floor(due)

    def advance(self) -> int:
        """Advance the epoch, as a rotation period after it last advanced.

        By then the floor may rise to the epoch that is left behind, and it does so first. Two
        epochs therefore stand afterwards, and three after an early advance.
        """
        if self.floor.epoch < self.epoch:
            self._raise_floor(self.epoch)
        self._next_epoch()
        self.commit()
        return self.epoch

    def raise_floor(self, epoch: int) -> None:
        """Raise the floor to `epoch`, as a rotation period after that epoch began."""
        held = self.floor
        if not held.epoch < epoch <= self.epoch:
            raise Refused("floor", f"the floor rises from {held.epoch} to at most {self.epoch}")
        self._raise_floor(epoch)
        self.commit()


def _scope(value):
    """The scope of a role as the state keeps it, with a caller's identity in hexadecimal."""
    return bytes.fromhex(value) if isinstance(value, str) else value


def _text(scope):
    return scope.hex() if isinstance(scope, bytes) else scope


class IssuerHouse:
    """The issuer's directory. `open()` lends its state to one holder at a time."""

    # The rotation period is measured on the machine's monotonic timer, which its processes share.
    # After a restart of the machine it can only seem shorter than it was: the issuer then waits.
    clock = staticmethod(time.monotonic)

    def __init__(self, directory: Path):
        self.directory = directory
        self._lock = threading.Lock()
        with self._held() as book:
            self.key = CompositeKey(bytes.fromhex(self._keys["private_key"]))
            self.signed = Signed.parse(bytes.fromhex(book.state["issuer"]))
            self.profile = bytes.fromhex(book.state["profile"])
        self.credential = Issuer.parse(self.signed.tbs)
        self.deployment, self.lineage = self.credential.deployment, self.credential.lineage

    @classmethod
    def found(
        cls,
        directory: Path,
        root: Path,
        deployment: bytes,
        lineage: int,
        administrators=(),
        master: bytes | None = None,
        profile: bytes = PROFILE,
        most_revoked: int = MOST_REVOKED,
        period: float = ROTATION_SECONDS,
        retired: tuple = (),
    ) -> "IssuerHouse":
        """Make an issuer out of band, with the trust root's key, and its first floor statement."""
        if len(deployment) > DEPLOYMENT_BOUND:
            raise Refused("names", f"a deployment identity over {DEPLOYMENT_BOUND} bytes")
        directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        if (directory / "keys.json").exists():
            raise Unusable("this directory holds an issuer already")
        master = _master_secret(master)
        root_key = Key.private(SLHDSA192S, bytes.fromhex(read_owner_only(root)["private_key"]))
        key = CompositeKey.generate()
        tbs = Issuer(deployment, lineage, key.public).tbs()
        signed = Signed(tbs, root_key.sign(tbs, ISSUER_CONTEXT))
        floor = signed_by(key, Floor(deployment, lineage, 1, 1, (), retired), FLOOR_CONTEXT)
        keys = {"private_key": key.raw.hex(), "master_secret": master.hex()}
        write_owner_only(directory / "keys.json", keys)
        write_owner_only(
            directory / "state.json",
            {
                "profile": profile.hex(),
                "issuer": signed.encoded().hex(),
                "epoch": 1,
                "began": {"1": cls.clock()},
                "period": period,
                "advanced_early": False,
                "most_revoked": most_revoked,
                "floor": floor.encoded().hex(),
                "administrators": [caller.hex() for caller in administrators],
                "records": {},
                "issued": [],
                "certified_keys": [],
                "orders": {},
                "revocations": [],
            },
        )
        return cls(directory)

    def secret(self, machine: bytes, provisioning: int) -> bytes:
        info = secret_info(self.deployment, self.lineage, machine, provisioning)
        return enrollment_secret(bytes.fromhex(self._keys["master_secret"]), info)

    def replace_master(self, master: bytes | None = None) -> None:
        """Put another master secret in the place of the one that is lost. Only a book asks it."""
        self._keys = {**self._keys, "master_secret": _master_secret(master).hex()}
        write_owner_only(self.directory / "keys.json", self._keys)

    @contextlib.contextmanager
    def open(self):
        """The state, for one holder. What the rotation period asks for by now is done first."""
        with self._held() as book:
            book.keep_schedule()
            yield book

    @contextlib.contextmanager
    def _held(self):
        """The files as they are on the disk, for this holder alone, in this process and others."""
        with self._lock, open(self.directory / "lock", "a", opener=_owner_only) as file:
            if fcntl:
                fcntl.flock(file, fcntl.LOCK_EX)
            self._keys = read_owner_only(self.directory / "keys.json")
            state = json.loads((self.directory / "state.json").read_text(encoding="ascii"))
            yield Book(self, state)


def _master_secret(given: bytes | None) -> bytes:
    if given is not None and len(given) != SECRET_BYTES:
        raise Unusable(f"an enrollment master secret has {SECRET_BYTES} bytes")
    return given or secrets.token_bytes(SECRET_BYTES)


def _owner_only(path, flags):
    return os.open(path, flags, 0o600)


def check_request(book: Book, request: Enroll | Rotate, signatures: list, code: bytes) -> None:
    """Checks 3 to 5 of R9.5 and of R9.6. No signature is looked at before the code has passed."""
    record = book.record(request.machine)
    if record is None or not record["enabled"]:
        raise Refused("record", "no enabled record of this machine")
    if record["provisioning"] != request.provisioning:
        raise Refused("record", "another provisioning number")
    tbs, secret = request.tbs(), book.issuer.secret(request.machine, request.provisioning)
    if not same_bytes(hmac_sha384(secret, tbs), code):
        raise Refused("code", "not the code of this request under the machine's secret")
    if isinstance(request, Enroll):
        keys, context = [request.public_key], ENROLL_CONTEXT
    else:
        keys, context = [request.old_key, request.new_key], ROTATE_CONTEXT
    for key, signature in zip(keys, signatures, strict=True):
        if not composite_verifies(key, tbs, signature, context):
            raise Refused("signature", "not signed by the key that the request names")
