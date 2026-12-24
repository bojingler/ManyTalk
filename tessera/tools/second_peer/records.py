"""The records 41 to 49 of edition 17 (R9): their shapes, their signatures, and what they imply.

Every `parse` is strict: it takes the canonical bytes of a well-formed record and nothing else. A
record's `suite` is kept as it was read, because refusing a foreign suite is a check of its own.
"""

from dataclasses import dataclass, field

from . import primitives, tce
from .tce import Malformed

SUITE = 1
PROFILE = b"MT-P0-1-v6"
REPLICA, AUTHORITY, DIRECTORY, JOURNAL, RECIPIENT, PUBLISHER, CALLER, ENROLLEE = range(1, 9)
MOST_REVOKED = 1024  # Appendix A, "Credentials", as the next two
NAMES_BOUND, DEPLOYMENT_BOUND = 4096, 256
OPENING_BOUND = 131072  # Appendix A, "Channels and pending connections"
SECRET_BYTES = 48

ISSUER_CONTEXT = b"TESSERA-TS1:issuer"
MACHINE_CONTEXT = b"TESSERA-TS1:machine"
FLOOR_CONTEXT = b"TESSERA-TS1:floor"
STATEMENT_CONTEXT = b"TESSERA-TS1:statement"
CHANNEL_CONTEXT = b"TESSERA-TS1:channel"
ENROLL_CONTEXT = b"TESSERA-TS1:enroll"
ROTATE_CONTEXT = b"TESSERA-TS1:rotate"
SECRET_SALT = b"TESSERA-TS1:enroll-secret"
EXPORTER_LABEL = b"EXPORTER-TESSERA-TS1-channel"


class Refused(Exception):
    """What this side does not accept. `check` names the check that refused, `why` says more."""

    def __init__(self, check: str, why: str):
        super().__init__(f"{check}: {why}")
        self.check, self.why = check, why


# Shapes.


def _number(value, least: int = 0) -> int:
    if type(value) is not int or not least <= value < 1 << 64:
        raise Malformed("not an unsigned integer of at most 64 bits")
    return value


def _octets(value, size: int | None = None) -> bytes:
    if type(value) is not bytes or (size is not None and len(value) != size):
        raise Malformed("not a byte string" if size is None else f"not {size} bytes")
    return value


def _array(value, size: int | None = None) -> list:
    if type(value) is not list or (size is not None and len(value) != size):
        raise Malformed("not an array" if size is None else f"not an array of {size}")
    return value


def _ascending(encodings: list[bytes]) -> None:
    if any(one >= other for one, other in zip(encodings, encodings[1:])):
        raise Malformed("an array that is not sorted, or that names a thing twice")


def _role(value, enrollee: bool = False) -> tuple:
    number, scope = _array(value, 2)
    if type(number) is not int or not REPLICA <= number <= (ENROLLEE if enrollee else CALLER):
        raise Malformed("no role that may stand here")
    if number == REPLICA:
        _number(scope)
    elif number == CALLER:
        _octets(scope)
    elif scope is not None:
        raise Malformed("a role with a scope that it does not have")
    return number, scope


def _record(tbs: bytes, code: int, size: int) -> list:
    fields = _array(tce.decode(tbs), size)
    if type(fields[0]) is not int or fields[0] != code:
        raise Malformed(f"not a record of type {code}")
    return fields[1:]


class _Record:
    """What the records share: their bytes come from `fields()`."""

    def tbs(self) -> bytes:
        return tce.encode(self.fields())


@dataclass(frozen=True)
class Issuer(_Record):
    deployment: bytes
    lineage: int
    public_key: bytes
    suite: int = SUITE

    def fields(self) -> list:
        return [41, self.suite, self.deployment, self.lineage, self.public_key]

    @classmethod
    def parse(cls, tbs: bytes) -> "Issuer":
        suite, deployment, lineage, key = _record(tbs, 41, 5)
        return cls(_octets(deployment), _number(lineage), _octets(key), _number(suite))


@dataclass(frozen=True)
class Machine(_Record):
    """`MCRED`, a machine credential. Roles are pairs of a number and a scope."""

    deployment: bytes
    lineage: int
    epoch: int
    machine: bytes
    roles: tuple
    public_key: bytes
    suite: int = SUITE

    def fields(self) -> list:
        head = [42, self.suite, self.deployment, self.lineage, self.epoch, self.machine]
        roles = sorted((list(role) for role in self.roles), key=tce.encode)
        return head + [roles, self.public_key]

    @classmethod
    def parse(cls, tbs: bytes) -> "Machine":
        suite, deployment, lineage, epoch, machine, roles, key = _record(tbs, 42, 8)
        _ascending([tce.encode(role) for role in _array(roles)])
        held = tuple(_role(role) for role in roles)
        names = _octets(deployment), _number(lineage), _number(epoch), _octets(machine)
        return cls(*names, held, _octets(key), _number(suite))

    @property
    def identity(self) -> bytes:
        """The credential's identity: H(tbs)."""
        return primitives.sha384(self.tbs())


@dataclass(frozen=True)
class Floor(_Record):
    deployment: bytes
    lineage: int
    sequence: int
    epoch: int
    revoked: tuple = ()
    retired: tuple = ()
    suite: int = SUITE

    def fields(self) -> list:
        head = [43, self.suite, self.deployment, self.lineage, self.sequence, self.epoch]
        return head + [sorted(self.revoked), sorted(self.retired)]

    @classmethod
    def parse(cls, tbs: bytes) -> "Floor":
        suite, deployment, lineage, sequence, epoch, revoked, retired = _record(tbs, 43, 8)
        _ascending([_octets(identity, 48) for identity in _array(revoked)])
        _ascending([tce.encode(_number(number)) for number in _array(retired)])
        if len(revoked) > MOST_REVOKED:
            raise Malformed(f"a floor statement that lists more than {MOST_REVOKED} credentials")
        numbers = _number(lineage), _number(sequence), _number(epoch)
        lists = tuple(revoked), tuple(retired)
        return cls(_octets(deployment), *numbers, *lists, _number(suite))

    def refuses(self, credential: Machine) -> str | None:
        """Why this floor does not accept `credential`, or None if it stands."""
        if credential.suite in self.retired:
            return "its suite is retired"
        if credential.epoch < self.epoch:
            return f"its epoch {credential.epoch} is below the floor's {self.epoch}"
        if credential.identity in self.revoked:
            return "it is revoked"
        return None

    def follows(self, held: "Floor") -> str | None:
        """Why this statement, of higher sequence, may not replace `held`, or None if it may.

        A revocation names no epoch. Where the floor's epoch rises, nobody but the issuer can tell
        one that fell below it from one withdrawn, and nothing is refused for it (§6.5.3).
        """
        if self.epoch < held.epoch:
            return "it lowers the epoch"
        if self.epoch == held.epoch and set(held.revoked) - set(self.revoked):
            return "it keeps the epoch and drops a revocation"
        if set(held.retired) - set(self.retired):
            return "it brings a retired suite back"
        return None


@dataclass(frozen=True)
class Context(_Record):
    """`CHCTX`, the context of a channel: each side is a machine with the role it acts in."""

    profile: bytes
    deployment: bytes
    lineage: int
    initiator: tuple
    responder: tuple
    suite: int = SUITE

    def fields(self) -> list:
        sides = [[machine, list(role)] for machine, role in (self.initiator, self.responder)]
        return [45, self.suite, self.profile, self.deployment, self.lineage, *sides]

    @classmethod
    def parse(cls, tbs: bytes) -> "Context":
        suite, profile, deployment, lineage, *sides = _record(tbs, 45, 7)
        pairs = []
        for side in sides:
            machine, role = _array(side, 2)
            pairs.append((_octets(machine), _role(role, enrollee=True)))
        names = _octets(profile), _octets(deployment), _number(lineage)
        return cls(*names, *pairs, _number(suite))

    def exporter_context(self) -> bytes:
        return primitives.sha384(self.tbs())


@dataclass(frozen=True)
class Proof(_Record):
    """`CHPROOF`. `peer` is the initiator's credential in a responder's proof. It is None in an
    initiator's, which has seen no credential of the responder, and in the answer to an enrollee."""

    side: int
    binding: bytes
    own: bytes
    peer: bytes | None

    def fields(self) -> list:
        return [46, self.side, self.binding, self.own, self.peer]

    @classmethod
    def parse(cls, tbs: bytes) -> "Proof":
        side, binding, own, peer = _record(tbs, 46, 5)
        if _number(side) > 1:
            raise Malformed("a side is 0 or 1")
        named = peer if peer is None else _octets(peer, 48)
        return cls(side, _octets(binding, 48), _octets(own, 48), named)


@dataclass(frozen=True)
class Enroll(_Record):
    deployment: bytes
    lineage: int
    machine: bytes
    provisioning: int
    public_key: bytes
    binding: bytes
    suite: int = SUITE

    def fields(self) -> list:
        head = [47, self.suite, self.deployment, self.lineage, self.machine, self.provisioning]
        return head + [self.public_key, self.binding]

    @classmethod
    def parse(cls, tbs: bytes) -> "Enroll":
        suite, deployment, lineage, machine, number, key, binding = _record(tbs, 47, 8)
        names = _octets(deployment), _number(lineage), _octets(machine), _number(number, 1)
        return cls(*names, _octets(key), _octets(binding, 48), _number(suite))


@dataclass(frozen=True)
class Rotate(_Record):
    deployment: bytes
    lineage: int
    machine: bytes
    provisioning: int
    old_key: bytes
    new_key: bytes
    order: bytes
    binding: bytes
    suite: int = SUITE

    def fields(self) -> list:
        head = [49, self.suite, self.deployment, self.lineage, self.machine, self.provisioning]
        return head + [self.old_key, self.new_key, self.order, self.binding]

    @classmethod
    def parse(cls, tbs: bytes) -> "Rotate":
        suite, deployment, lineage, machine, number, *rest = _record(tbs, 49, 10)
        names = _octets(deployment), _number(lineage), _octets(machine), _number(number, 1)
        keys = _octets(rest[0]), _octets(rest[1])
        return cls(*names, *keys, _octets(rest[2], 16), _octets(rest[3], 48), _number(suite))


def secret_info(deployment: bytes, lineage: int, machine: bytes, provisioning: int) -> bytes:
    """`TCE(ESEC)`, the `info` from which an enrollment secret is expanded."""
    return tce.encode([48, SUITE, deployment, lineage, machine, provisioning])


def enrollment_secret(master: bytes, info: bytes) -> bytes:
    key = primitives.hkdf_extract(SECRET_SALT, master)
    return primitives.hkdf_expand(key, info, SECRET_BYTES)


# Signed objects.


@dataclass(frozen=True)
class Signed:
    """`[tbs, signature]` of R9.2."""

    tbs: bytes
    signature: bytes

    def value(self) -> list:
        return [self.tbs, self.signature]

    def encoded(self) -> bytes:
        return tce.encode(self.value())

    @classmethod
    def of(cls, value) -> "Signed":
        tbs, signature = _array(value, 2)
        return cls(_octets(tbs), _octets(signature))

    @classmethod
    def parse(cls, data: bytes) -> "Signed":
        return cls.of(tce.decode(data))


def signed_by(key: primitives.CompositeKey, record, context: bytes) -> Signed:
    tbs = record.tbs()
    return Signed(tbs, key.sign(tbs, context))


def read(check: str, parse, data):
    """`parse(data)`, with a malformed record refused at `check`."""
    try:
        return parse(data)
    except Malformed as failure:
        raise Refused(check, str(failure)) from failure


def _names(check: str, record, deployment: bytes, lineage: int) -> None:
    if record.suite != SUITE:
        raise Refused(check, f"suite {record.suite}, not {SUITE}")
    if (record.deployment, record.lineage) != (deployment, lineage):
        raise Refused(check, "another deployment or lineage")


def check_issuer(signed: Signed, root: bytes, deployment: bytes, lineage: int) -> Issuer:
    """The issuer credential, verified under the trust root."""
    record = read("issuer", Issuer.parse, signed.tbs)
    if not primitives.root_verifies(root, signed.tbs, signed.signature, ISSUER_CONTEXT):
        raise Refused("issuer", "not signed by the trust root")
    _names("issuer", record, deployment, lineage)
    return record


def check_floor(signed: Signed, issuer: Issuer) -> Floor:
    record = read("floor", Floor.parse, signed.tbs)
    key = issuer.public_key
    if not primitives.composite_verifies(key, signed.tbs, signed.signature, FLOOR_CONTEXT):
        raise Refused("floor", "not signed by the issuer")
    _names("floor", record, issuer.deployment, issuer.lineage)
    return record


def check_machine(signed: Signed, issuer: Issuer, check: str = "credential") -> Machine:
    """A machine credential of the issuer. Whether it stands at a floor is asked apart."""
    record = read(check, Machine.parse, signed.tbs)
    key = issuer.public_key
    if not primitives.composite_verifies(key, signed.tbs, signed.signature, MACHINE_CONTEXT):
        raise Refused(check, "not signed by the issuer")
    _names(check, record, issuer.deployment, issuer.lineage)
    return record


# Statements.


@dataclass(frozen=True)
class Statement(_Record):
    """`STMT`. The shape of `body` is the one of its `type`."""

    deployment: bytes
    lineage: int
    type: int
    signer: bytes
    subject: tuple
    fence: tuple
    body: object = field(hash=False)
    suite: int = SUITE

    def fields(self) -> list:
        head = [44, self.suite, self.deployment, self.lineage, self.type, self.signer]
        return head + [list(self.subject), list(self.fence), self.body]

    @classmethod
    def parse(cls, tbs: bytes) -> "Statement":
        suite, deployment, lineage, kind, signer, subject, fence, body = _record(tbs, 44, 9)
        for part in _array(subject, 3):
            if part is not None:
                _number(part)
        fence_kind, value = _array(fence, 2)
        if not 1 <= _number(fence_kind) <= 7:
            raise Malformed("no kind of fence")
        _number(value)
        if type(kind) is not int or kind not in _BODIES:
            raise Malformed("no statement type of Phase 0")
        _BODIES[kind](body, subject, fence)
        names = _octets(deployment), _number(lineage), kind, _octets(signer, 48)
        return cls(*names, tuple(subject), tuple(fence), body, _number(suite))

    def role_that_may_sign(self) -> tuple:
        if self.type in (11, 14):
            return REPLICA, self.subject[2]
        return (PUBLISHER, None) if self.type == 10 else (AUTHORITY, None)


def _session(body, _subject, _fence) -> None:
    session, caller = _array(body, 2)
    _number(session), _octets(caller)


def _closed(body, _subject, _fence) -> None:
    _number(_array(body, 1)[0])


def _range(body, _subject, _fence) -> None:
    low, high = _array(body, 2)
    if _number(low) > _number(high):
        raise Malformed("a range that ends before it begins")


def _digest(body, _subject, _fence) -> None:
    _octets(body, 48)


def _lease(body, subject, fence) -> None:
    holder, request, duration = _array(body, 3)
    _octets(holder), _octets(request, 16), _number(duration)
    if subject[:2] != [None, None] or subject[2] is None or fence[0] != 7:
        raise Malformed("a lease names a group alone, under a serving epoch")


def _staged(body, subject, fence) -> None:
    count, digest = _array(body, 2)
    _number(count), _octets(digest, 48)
    if None in subject or fence[0] != 5:
        raise Malformed("staged items have a timeline, a home, a group and a home revision")


_BODIES = {1: _session, 2: _closed, 3: _range, 10: _digest, 11: _digest, 13: _lease, 14: _staged}


def check_items(statement: Statement, items: bytes) -> list:
    """The staged items that travel beside a statement of type 14, held to its digest."""
    count, digest = statement.body
    if primitives.sha384(items) != digest:
        raise Refused("items", "not the items that the statement digests")

    def parse(data: bytes) -> list:
        found = _array(tce.decode(data), count)
        for item in found:
            kind = _array(item)[0] if item else None
            size = {1: 4, 2: 3, 3: 4}.get(kind) if type(kind) is int else None
            if size is None:
                raise Malformed("no kind of staged item")
            _array(item, size), _octets(item[1], 16), _number(item[2])
            if kind == 1:
                _octets(item[3], 48)
            if kind == 3:
                _number(item[3])
        _ascending([item[1] for item in found])
        return found

    return read("items", parse, items)


def check_statement(signed: Signed, signer: Machine, floor: Floor) -> Statement:
    """A statement of `signer`, whose credential the caller has verified."""
    record = read("statement", Statement.parse, signed.tbs)
    _names("statement", record, signer.deployment, signer.lineage)
    if record.signer != signer.identity:
        raise Refused("statement", "it names another signer")
    if record.role_that_may_sign() not in signer.roles:
        raise Refused("role", "the signer's role does not permit this statement")
    if why := floor.refuses(signer):
        raise Refused("standing", why)
    key = signer.public_key
    if not primitives.composite_verifies(key, signed.tbs, signed.signature, STATEMENT_CONTEXT):
        raise Refused("statement", "not signed by the machine that it names")
    return record
