"""What a hostile side does otherwise than an honest one, each case by its name (TESSERA §7.10).

The exchanges hand every value that a hostile side may change to `Play.at`, with the name of the
stage. An honest side's play has no variant and changes nothing. A variant says which side can
play it, in which exchange, and at which check an honest peer of this implementation refuses it.
"""

import dataclasses
import hashlib
import secrets
import select
import socket
import time
from dataclasses import dataclass

from . import carrier
from .primitives import MLDSA65, MLDSA65_SIGNATURE, CompositeKey
from .records import CHANNEL_CONTEXT, DIRECTORY, FLOOR_CONTEXT, JOURNAL, MACHINE_CONTEXT
from .records import OPENING_BOUND, Floor, Machine, Refused, Signed, signed_by

INITIATOR, RESPONDER = "initiator", "responder"
OPEN, ENROLLMENT, ROTATION = "open", "enroll", "rotate"
OPENER, ACCEPTER = {(INITIATOR, OPEN)}, {(RESPONDER, OPEN)}
ASKER = {(INITIATOR, ENROLLMENT), (INITIATOR, ROTATION)}
ANSWERER = {(RESPONDER, ENROLLMENT), (RESPONDER, ROTATION)}
OPENING, INITIATING, RESPONDING = OPENER | ACCEPTER, OPENER | ASKER, ACCEPTER | ANSWERER
EVERYWHERE = INITIATING | RESPONDING


@dataclass(frozen=True)
class Variant:
    """`refused` has the check at which an honest peer refuses it, for each side that plays it.

    It is empty where the peer refuses nothing: it goes on as if the variant had not been played.
    """

    name: str
    where: frozenset
    refused: dict
    what: str
    stages: dict
    ignored: tuple


class Play:
    """The variants that one side plays, and what they need to be played."""

    def __init__(self, names=(), side=None, recorded: bytes = b"", secret: bytes | None = None,
                 peer_credential: bytes | None = None, house=None):  # fmt: skip
        self.variants = [VARIANTS[name] for name in names]
        self.side, self.recorded, self.secret = side, recorded, secret
        self.peer_credential, self.house = peer_credential, house
        self.settings: dict = {}  # switches of the carrier that are not hostile
        self.played: set[str] = set()  # a variant that had no occasion shows by its absence

    def at(self, stage: str, value):
        """What the side uses at this stage in the place of `value`."""
        for variant in self.variants:
            if change := variant.stages.get(stage):
                self.played.add(variant.name)
                value = change(self, value)
        return value

    def has(self, name: str) -> bool:
        found = any(variant.name == name for variant in self.variants)
        self.played |= {name} if found else set()
        return found

    def ignores(self, check: str) -> bool:
        """Whether the side passes over a check that it owes itself."""
        found = {variant.name for variant in self.variants if check in variant.ignored}
        self.played |= found
        return bool(found)

    def false_credential(self, request) -> Signed:
        """What a false issuer issues: a credential signed by a key that it made itself."""
        key = getattr(request, "new_key", None) or request.public_key
        names = request.deployment, request.lineage, 1 << 20, request.machine
        made = Machine(*names, ((DIRECTORY, None),), key)
        return signed_by(CompositeKey.generate(), made, MACHINE_CONTEXT)


VARIANTS: dict[str, Variant] = {}
# What a variant cannot be played without, by the name of the option that gives it.
NEEDS = {"recorded": "recorded", "proof-names-responder": "peer_credential"}
HONEST_PLAY = Play()


def _variant(name, where, refused, what, ignored=(), **stages) -> None:
    if isinstance(refused, str):
        refused = {INITIATOR: refused, RESPONDER: refused} if refused else {}
    named = {stage.replace("_", "-"): change for stage, change in stages.items()}
    VARIANTS[name] = Variant(name, frozenset(where), refused, what, named, ignored)


def _replaced(**changes):
    return lambda play, value: dataclasses.replace(value, **changes)


def _flipped(data: bytes) -> bytes:
    return bytes([data[0] ^ 1]) + data[1:]


# The carrier.


def _settings(name, where, refused, what, **changes) -> None:
    _variant(name, where, refused, what, settings=_replaced(**changes))


# OpenSSL answers with nothing that the initiator did not offer. A responder that would use another
# group, suite or scheme therefore ends the handshake itself, and the initiator is told of it.
_settings(
    "group-classical", EVERYWHERE, {INITIATOR: "hello-group", RESPONDER: "carrier"},
    "X25519 alone as the group", groups=b"X25519",
)
_settings(
    "group-beside", INITIATING, "hello-group", "X25519 beside the hybrid group",
    groups=b"X25519MLKEM768:X25519",
)
_settings(
    "suite-other", EVERYWHERE, {INITIATOR: "hello-suite", RESPONDER: "carrier"},
    "TLS_AES_128_GCM_SHA256 alone as the cipher suite", suites=b"TLS_AES_128_GCM_SHA256",
)
_settings(
    "scheme-other", INITIATING, "hello-scheme", "ECDSA with P-256 alone as the signature scheme",
    schemes=b"ecdsa_secp256r1_sha256",
)
_settings(
    "scheme-other-responder", RESPONDING, "carrier", "ML-DSA-65 as certificate and scheme",
    schemes=b"mldsa65", key=MLDSA65,
)
_settings("ticket", INITIATING, "hello-ticket", "a ticket offered", offered_ticket=True)
_settings(
    "early-data", INITIATING, "hello-early-data", "early data under a ticket",
    early_data=b"early",
)
_settings("tickets-given", RESPONDING, "", "two tickets given after the handshake", tickets=2)


# Signatures.


def _half(what: str, half: str, how: str):
    """A change of one half of a composite signature: `mldsa`, the first, or `ed25519`."""

    def change(signature: bytes) -> bytes:
        parts = [signature[:MLDSA65_SIGNATURE], signature[MLDSA65_SIGNATURE:]]
        at = 0 if half == "mldsa" else 1
        parts[at] = b"" if how == "missing" else _flipped(parts[at])
        return b"".join(parts)

    if what == "request":
        return lambda play, signatures: [change(signatures[0]), *signatures[1:]]
    return lambda play, signed: Signed(signed.tbs, change(signed.signature))


for _what, _where, _check in (
    ("credential", OPENING | ANSWERER, "credential"),
    ("floor", OPENING | ANSWERER, "floor"),
    ("proof", OPENING | ANSWERER, "proof"),
    ("issued", ANSWERER, "issued"),
    ("request", ASKER, "signature"),
):
    for _name in ("mldsa", "ed25519"):
        for _how in ("missing", "altered"):
            _stage = {"issued": "issued", "request": "signatures"}.get(_what, f"signed_{_what}")
            _variant(
                f"{_what}-{_name}-{_how}", _where, _check,
                f"the {_name} half {_how} in the signature of the {_what}",
                **{_stage: _half(_what, _name, _how)},
            )


def _prehashed_otherwise(play, signed: Signed) -> Signed:
    key = play.side.key()
    return Signed(signed.tbs, key.sign(signed.tbs, CHANNEL_CONTEXT, hashlib.sha384))


_variant(
    "composite-sha384", OPENING | ANSWERER, "proof", "the composite over SHA-384 of the proof",
    signed_proof=_prehashed_otherwise,
)
_variant(
    "digest-sha512", OPENING | ANSWERER, "proof-own", "a credential identity by SHA-512, cut to 48",
    proof=lambda play, proof: dataclasses.replace(
        proof, own=hashlib.sha512(play.side.signed_credential.tbs).digest()[:48]
    ),
)


# Floors that a faulty issuer signs: true signatures, of the next sequence. A machine can refuse
# one only by the floor that it holds: it must have met the revocation, or the suite, before.


def _next_floor(change):
    def resigned(play, signed: Signed) -> Signed:
        held = Floor.parse(signed.tbs)
        made = dataclasses.replace(change(held), sequence=held.sequence + 1)
        return signed_by(play.house.key, made, FLOOR_CONTEXT)

    return resigned


def _without(name: str):
    def dropped(held: Floor) -> Floor:
        if not getattr(held, name):
            raise Refused("played", f"the floor has nothing to drop: its {name} are none")
        return dataclasses.replace(held, **{name: ()})

    return dropped


for _name, _what, _change in (
    ("lowered", "its epoch lowered", lambda held: dataclasses.replace(held, epoch=held.epoch - 1)),
    ("revocations-dropped", "its epoch kept and its revocations dropped", _without("revoked")),
    ("suites-dropped", "its retired suites dropped", _without("retired")),
):
    NEEDS[f"floor-{_name}"] = "issuer"
    _variant(
        f"floor-{_name}", OPENING | ANSWERER, "floor", f"the issuer's next floor with {_what}",
        signed_floor=_next_floor(_change),
    )


# The context: sent altered, or sent as it should be and altered in the binding alone.


def _other_machine(end: str):
    def change(play, context):
        _, role = getattr(context, end)
        return dataclasses.replace(context, **{end: (b"somebody-else", role)})

    return change


for _name, _change, _at_responder in (
    ("suite", _replaced(suite=2), "context-suite"),
    ("profile", _replaced(profile=b"MT-P0-1-v6"), "context-profile"),
    ("lineage", lambda play, c: dataclasses.replace(c, lineage=c.lineage + 1), "context-lineage"),
    ("deployment", _replaced(deployment=b"another"), "context-lineage"),
    ("initiator", _other_machine("initiator"), "credential"),
    ("responder", _other_machine("responder"), "context-responder"),
):
    _variant(
        f"context-{_name}", OPENING, {INITIATOR: _at_responder, RESPONDER: "context"},
        f"another {_name} in the context that is sent",
        context=_change,
    )
    _variant(
        f"bound-{_name}", OPENING, "proof-binding", f"another {_name} in the binding alone",
        bound_context=_change,
    )


def _role_not_held(play, context):
    """Claim a role that the credential of the claiming side does not hold."""
    held = play.side.credential.roles
    role = next(role for role in ((DIRECTORY, None), (JOURNAL, None)) if role not in held)
    return dataclasses.replace(context, initiator=(context.initiator[0], role))


_variant(
    "role-not-held", OPENER, "role", "a role that its credential does not hold",
    context=_role_not_held,
)
_variant(
    "role-not-held-responder", ACCEPTER, "role",
    "a responder that answers in a role which its credential does not hold", ("own-role",),
)
_variant(
    "refused-credential", OPENING, "standing",
    "an opening under a credential that the side's own floor refuses", ("own-standing",),
)


# The proof.

_variant(
    "proof-side", OPENING | ANSWERER, "proof-side", "a proof of the other side",
    proof=lambda play, proof: dataclasses.replace(proof, side=1 - proof.side),
)
_variant(
    "proof-binding", OPENING | ANSWERER, "proof-binding", "a proof over another binding",
    proof=lambda play, proof: dataclasses.replace(proof, binding=secrets.token_bytes(48)),
)
_variant(
    "proof-peer", OPENING | ANSWERER, "proof-peer", "a proof that names a credential of nobody",
    proof=lambda play, proof: dataclasses.replace(proof, peer=secrets.token_bytes(48)),
)
_variant(
    "proof-names-responder", OPENER, "proof-peer",
    "an initiator's proof that names the responder's credential",
    proof=lambda play, proof: dataclasses.replace(proof, peer=play.peer_credential),
)
_variant(
    "proof-names-nobody", ACCEPTER, "proof-peer",
    "a responder's proof that names no credential of the initiator",
    proof=_replaced(peer=None),
)
_variant(
    "proof-own", OPENING | ANSWERER, "proof-own", "a proof of another credential",
    proof=lambda play, proof: dataclasses.replace(proof, own=secrets.token_bytes(48)),
)


# Lengths, and bytes out of their place.


def _prefix(length: int, more: bytes = b""):
    return lambda play, data: length.to_bytes(4, "big") + more


def _message(play, data: bytes) -> bytes:
    return b"\x00\x00\x00\x05hello" + data


_variant(
    "length-over", EVERYWHERE, "length", "a length one byte over the bound, and bytes after",
    first_bytes=_prefix(OPENING_BOUND + 1, bytes(64)),
)
_variant(
    "length-at-bound", EVERYWHERE, "deadline", "a length at the bound, and nothing after it",
    first_bytes=_prefix(OPENING_BOUND),
)
_variant(
    "deep-nesting", EVERYWHERE, "shape",
    "a message of the opening bound that is arrays in each other, deeper than R1 allows",
    first_bytes=_prefix(OPENING_BOUND, b"\x81" * (OPENING_BOUND - 1) + b"\x80"),
)
_variant(
    "silent", EVERYWHERE, "deadline", "the handshake, and nothing after it",
    first_bytes=lambda play, data: b"",
)
_variant(
    "early-message", EVERYWHERE, "shape", "a message before the opening or the request",
    first_bytes=_message,
)
_variant(
    "message-behind-request", ASKER, "further-bytes",
    "a message behind a request, before its answer",
    behind_request=lambda play, data: _message(play, b""),
)
_variant(
    "message-behind-answer", ASKER, "",
    "a message on an enrollment connection after the answer",
    behind_answer=lambda play, data: _message(play, b""),
)
_variant(
    "message-with-answer", ANSWERER, "", "a message behind the issuer's answer",
    behind_request=lambda play, data: _message(play, b""),
)
_variant(
    "recorded", EVERYWHERE, "proof-binding", "what an earlier connection carried, sent again",
    first_bytes=lambda play, data: play.recorded,
)


# Enrollment and key rotation.

_variant(
    "code-wrong", ASKER, "code", "one byte of the code changed",
    code=lambda play, code: _flipped(code),
)
_variant(
    "secret-other", ASKER, "code", "the secret of another machine or number",
    secret=lambda play, secret: play.secret or secrets.token_bytes(48),
)
_variant(
    "number-earlier", ASKER, "record", "the provisioning number before this one",
    request=lambda play, request: dataclasses.replace(
        request, provisioning=max(1, request.provisioning - 1)
    ),
)
_variant(
    "request-binding", ASKER, "request-binding", "a binding of no connection",
    request=lambda play, request: dataclasses.replace(request, binding=secrets.token_bytes(48)),
)
_variant(
    "request-other-machine", ASKER, "request", "another machine than the context",
    request=_replaced(machine=b"somebody-else"),
)
_variant(
    "key-other", ASKER, "certified-key",
    "another key than the certified one, with the right secret and the key's own signature",
    key=lambda play, key: CompositeKey.generate(),
)
_variant(
    "old-signature-missing", {(INITIATOR, ROTATION)}, "signature", "no old signature",
    signatures=lambda play, signatures: [b"", signatures[1]],
)
_variant(
    "old-signature-other", {(INITIATOR, ROTATION)}, "signature", "an old signature by another key",
    signing_keys=lambda play, keys: [CompositeKey.generate(), keys[1]],
)
_variant(
    "order-unknown", {(INITIATOR, ROTATION)}, "", "an order that nobody placed",
    request=lambda play, request: dataclasses.replace(request, order=secrets.token_bytes(16)),
)
_variant(
    "enroll-while-rotating", {(INITIATOR, ENROLLMENT)}, "certified-key",
    "an enrollment over the new key of a rotation whose answer was lost", ("rotation-pending",),
    key=lambda play, key: play.side.rotation(None)[1],
)
_variant(
    "lose-answer", ASKER | ANSWERER, {RESPONDER: "closed"}, "the answer lost, by either side"
)
_variant(
    "issued-other-issuer", ANSWERER, "issued", "a credential that another key signed",
    issued=lambda play, signed: Signed(
        signed.tbs, CompositeKey.generate().sign(signed.tbs, MACHINE_CONTEXT)
    ),
)
_variant(
    "false-issuer", ANSWERER, "role",
    "an answer from a machine that is no identity authority, over a credential of its own making",
    ("own-role",),
)


def _stop(play, _value) -> None:
    raise Refused("played", "the issuer stops before its transition is durable")


_variant(
    "stop-before-commit", ANSWERER, "closed",
    "an issuer that stops before its transition is durable", before_commit=_stop,
)


# Cases that take more than one connection.


def relay(listener: socket.socket, port: int, seconds: float) -> dict:
    """A machine in the middle: complete a carrier with each side, and hand on what each sends."""
    deadline = time.monotonic() + seconds
    toward, _ = listener.accept()
    behind = socket.create_connection(("127.0.0.1", port))
    ends = [carrier.Carrier(toward, True, deadline), carrier.Carrier(behind, False, deadline)]
    passed = [0, 0]
    try:
        for end in ends:
            end.handshake()
        while time.monotonic() < deadline:
            ready = [at for at in (0, 1) if ends[at].arrived()]
            for at in ready:
                prefix = ends[at].receive(4)
                data = ends[at].receive(int.from_bytes(prefix, "big"))
                ends[1 - at].send(prefix + data)
                passed[at] += 1
            if not ready:
                left = max(0.0, deadline - time.monotonic())
                select.select([end.sock for end in ends], [], [], left)
    except Refused:
        pass  # one side has closed its connection, and so the other's is closed
    finally:
        for end in ends:
            end.close()
    return {"from_initiator": passed[0], "from_responder": passed[1]}
