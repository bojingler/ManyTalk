"""One side of a run: a machine, what it was provisioned with, and what it holds since.

All of it is one JSON file, which only its owner may read, because it holds the machine's private
key and its enrollment secret. README.md lists the fields. The file is replaced whole at every
change, so that a machine stopped at any instant holds the old state or the new one.
"""

import json
import os
import secrets
import socket
import threading
from pathlib import Path

from .primitives import CompositeKey
from .records import CALLER, Floor, Issuer, Machine, Refused, Signed, check_floor

# At most this many channels open at one time, with callers and with others (Appendix A).
CALLER_POOL, PEER_POOL = 1024, 32


class Unusable(Exception):
    """A file or an argument that a run cannot start from."""


def write_owner_only(path: Path, value) -> None:
    """Replace the file at `path` whole, with owner-only access, durably before this returns."""
    draft = path.with_name(f".{path.name}.{os.getpid()}.{secrets.token_hex(4)}")
    descriptor = os.open(draft, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    try:
        with os.fdopen(descriptor, "w", encoding="ascii") as out:
            json.dump(value, out, indent=1)
            out.write("\n")
            out.flush()
            os.fsync(out.fileno())
        os.replace(draft, path)
    except BaseException:
        draft.unlink(missing_ok=True)
        raise
    if os.name == "posix":
        folder = os.open(path.parent, os.O_RDONLY)
        try:
            os.fsync(folder)
        finally:
            os.close(folder)


def read_owner_only(path: Path):
    """The JSON of a file that may hold secrets: refused where others than its owner can read it."""
    try:
        if os.name == "posix" and path.stat().st_mode & 0o077:
            raise Unusable(f"{path.name} can be read by others than its owner: set its mode to 600")
        return json.loads(path.read_text(encoding="ascii"))
    except (OSError, ValueError) as failure:
        raise Unusable(f"{path.name} cannot be read: {failure}") from failure


def _octets(name: str):
    def read(self) -> bytes | None:
        value = self.fields.get(name)
        return None if value is None else bytes.fromhex(value)

    return property(read, doc=f"The bytes of the field `{name}`, or None.")


class Side:
    """A machine. Its methods may be called from the threads of several connections."""

    profile, deployment = _octets("profile"), _octets("deployment")
    machine, trust_root = _octets("machine"), _octets("trust_root")
    secret, authority = _octets("enrollment_secret"), _octets("authority")
    private_key = _octets("private_key")

    def __init__(self, path: Path | None, fields: dict):
        """`path` is None for a side that lives in memory alone, as tests and hostile sides do."""
        self.path, self.fields = path, fields
        self.lock = threading.RLock()
        self.channels: set = set()
        # Whether an initiator's proof names the responder's credential (README.md, the readings).
        self.initiator_names = True
        for name in ("profile", "deployment", "lineage", "machine", "trust_root"):
            if name not in fields:
                raise Unusable(f"the side's file lacks `{name}`")

    @classmethod
    def load(cls, path: Path) -> "Side":
        return cls(path, read_owner_only(path))

    def update(self, **changes) -> None:
        """Change fields and make the whole durable. A field set to None is removed."""
        with self.lock:
            merged = {**self.fields, **changes}
            fields = {name: value for name, value in merged.items() if value is not None}
            if self.path:
                write_owner_only(self.path, fields)
            self.fields = fields

    @property
    def lineage(self) -> int:
        return self.fields["lineage"]

    def _signed(self, name: str) -> Signed | None:
        value = self.fields.get(name)
        return None if value is None else Signed.parse(bytes.fromhex(value))

    @property
    def signed_credential(self) -> Signed | None:
        return self._signed("credential")

    @property
    def signed_issuer(self) -> Signed | None:
        return self._signed("issuer")

    @property
    def signed_floor(self) -> Signed | None:
        return self._signed("floor")

    @property
    def credential(self) -> Machine | None:
        held = self.signed_credential
        return Machine.parse(held.tbs) if held else None

    @property
    def floor(self) -> Floor | None:
        held = self.signed_floor
        return Floor.parse(held.tbs) if held else None

    # Its key.

    def key(self) -> CompositeKey:
        """The key pair that the side holds. A new one is durable before anyone learns of it."""
        with self.lock:
            if self.private_key is None:
                self.update(private_key=CompositeKey.generate().raw.hex())
            return CompositeKey(self.private_key)

    def rotation(self, order: bytes | None) -> tuple[bytes, CompositeKey]:
        """The order and the new key pair of the rotation that runs, or that starts here.

        A machine asks with one new key pair until it has an answer, and never with two (R9.6).
        """
        with self.lock:
            pending = self.fields.get("rotation")
            if pending is None:
                if order is None:
                    raise Refused("no-order", "no rotation runs, and no order was given")
                pending = {"order": order.hex(), "private_key": CompositeKey.generate().raw.hex()}
                self.update(rotation=pending)
            elif order is not None and order.hex() != pending["order"]:
                raise Refused("rotation-pending", "a rotation on another order has no answer yet")
            raw = bytes.fromhex(pending["private_key"])
            return bytes.fromhex(pending["order"]), CompositeKey(raw)

    # Its floor, its credential, and its channels.

    def take_floor(self, signed: Signed, issuer: Issuer) -> bool:
        """Verify a floor statement and install it if its sequence is higher; whether it was."""
        with self.lock:
            offered, held = check_floor(signed, issuer), self.floor
            if held and offered.sequence <= held.sequence:
                return False
            own = self.credential
            if held and (why := offered.follows(held, {own.identity: own.epoch} if own else {})):
                raise Refused("floor", why)
            self.update(floor=signed.encoded().hex())
            for channel in list(self.channels):
                if why := offered.refuses(channel.peer) or offered.refuses(channel.own):
                    channel.refuse(why)
            return True

    def install(self, issued: Signed, issuer: Signed, rotated: bool | None = None) -> None:
        """Install a credential. After a rotation, `rotated` tells which key pair survives."""
        changes = {"credential": issued.encoded().hex(), "issuer": issuer.encoded().hex()}
        if rotated:
            changes["private_key"] = self.fields["rotation"]["private_key"]
        if rotated is not None:
            changes["rotation"] = None
        self.update(**changes)

    def peer_credential(self, machine: bytes) -> bytes | None:
        """The identity of the credential under which the side last met `machine`."""
        value = self.fields.get("peers", {}).get(machine.hex())
        return None if value is None else bytes.fromhex(value)

    def remember_peer(self, peer: Machine) -> None:
        with self.lock:
            if self.peer_credential(peer.machine) != peer.identity:
                known = {**self.fields.get("peers", {}), peer.machine.hex(): peer.identity.hex()}
                self.update(peers=known)

    def admit(self, channel, though_refused: bool = False) -> None:
        """Count a channel among the open ones, if both credentials stand and its pool has a place.

        A floor may have come since the peer was judged, by another connection. Only a hostile
        side asks to be let in though its own credential is refused.
        """
        with self.lock:
            floor = self.floor
            if why := floor.refuses(channel.peer):
                raise Refused("standing", why)
            if (why := floor.refuses(channel.own)) and not though_refused:
                raise Refused("own-standing", why)
            as_caller = channel.peer_role[0] == CALLER
            name, places = ("callers", CALLER_POOL) if as_caller else ("others", PEER_POOL)
            taken = [(other.peer_role[0] == CALLER) == as_caller for other in self.channels]
            if sum(taken) >= self.fields.get("pools", {}).get(name, places):
                raise Refused("pool", f"every place for {name} is taken")
            self.channels.add(channel)

    def leave(self, channel) -> None:
        with self.lock:
            self.channels.discard(channel)


def shut(sock: socket.socket) -> None:
    """End a connection from another thread than its own, which then finds it closed."""
    try:
        sock.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass
