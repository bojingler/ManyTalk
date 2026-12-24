"""What two sides say to each other: the opening of a channel (R9.4), an enrollment (R9.5) and a
key rotation (R9.6), each as both of its sides, and the frames of an open channel.

Every function runs one exchange on one connection. It returns what came of it, or raises
`Refused` with the name of the check that did not hold. `play` is what a hostile side changes on
its way (hostile.py): an honest side's `play` hands every value back as it is.
"""

import time
from dataclasses import replace

from . import primitives, tce
from .carrier import HONEST, Carrier
from .hostile import HONEST_PLAY
from .issuer import IssuerHouse, check_request
from .records import (
    AUTHORITY,
    CHANNEL_CONTEXT,
    ENROLL_CONTEXT,
    ENROLLEE,
    EXPORTER_LABEL,
    OPENING_BOUND,
    ROTATE_CONTEXT,
    SUITE,
    Context,
    Enroll,
    Machine,
    Proof,
    Refused,
    Rotate,
    Signed,
    check_issuer,
    check_machine,
    read,
    signed_by,
)
from .side import Side, shut
from .tce import Malformed

OPENING_SECONDS = 10.0  # the opening deadline of Appendix A
# A frame of an open channel. The specification fixes none, so this is the gate's own: a length as
# before an opening, and that many bytes, which the responder sends back as they are.
FRAME_BOUND = 1 << 20
REKEY_RECORDS, REKEY_SECONDS = 1 << 24, 3600.0


def frame(data: bytes) -> bytes:
    return len(data).to_bytes(4, "big") + data


class Connection:
    """One carrier connection, and the transcript of what passed above TLS on it."""

    def __init__(self, sock, responder: bool, deadline=None, play=HONEST_PLAY):
        """`deadline` is on the monotonic clock: by default the opening deadline from now."""
        self.play = play
        deadline = deadline or time.monotonic() + OPENING_SECONDS
        settings = play.at("settings", replace(HONEST, **play.settings))
        self.carrier = Carrier(sock, responder, deadline, settings)
        self.transcript = {"role": "responder" if responder else "initiator", "passed": []}

    def handshake(self) -> "Connection":
        """Complete the carrier. Whoever made the connection closes it, also after a refusal."""
        self.carrier.handshake()
        self.transcript["carrier"] = self.carrier.negotiated
        return self

    def _log(self, direction: str, data: bytes) -> None:
        self.transcript["passed"].append({"direction": direction, "bytes": data.hex()})

    def send(self, data: bytes) -> None:
        if data:
            self._log("sent", data)
            self.carrier.send(data)

    def send_message(self, message: list, more: bytes = b"") -> None:
        data = tce.encode(message)
        if len(data) > OPENING_BOUND:
            raise Refused("length", "this side would send more than the opening bound")
        self.send(self.play.at("first-bytes", frame(data)) + more)

    def _length(self, bound: int) -> int:
        prefix = self.carrier.receive(4)
        length = int.from_bytes(prefix, "big")
        if length > bound:
            self._log("received", prefix)
            raise Refused("length", f"a length of {length}, over the bound of {bound}")
        return length

    def read_bytes(self, bound: int) -> bytes:
        length = self._length(bound)
        data = self.carrier.receive(length)
        self._log("received", frame(data))
        return data

    def read_message(self, *sizes: int) -> list:
        data = self.read_bytes(OPENING_BOUND)
        try:
            message = tce.decode(data)
        except Malformed as failure:
            raise Refused("shape", str(failure)) from failure
        if type(message) is not list or len(message) not in sizes:
            raise Refused("shape", f"not an array of {' or '.join(map(str, sizes))}")
        return message

    def exported(self, context: Context) -> bytes:
        return self.carrier.exporter(context.exporter_context())

    def binding(self, context: Context) -> bytes:
        """The exporter of this connection over a context (R9.4), noted in the transcript."""
        binding = self.exported(context)
        self.transcript["exporter"] = {
            "label": EXPORTER_LABEL.decode(),
            "context": context.tbs().hex(),
            "context_digest": context.exporter_context().hex(),
            "binding": binding.hex(),
        }
        return binding


class Channel:
    """An open secure channel: bound to the two credentials that opened it, and never to others."""

    def __init__(self, side, connection: Connection, own, peer, peer_role, idle=OPENING_SECONDS):
        self.side, self.connection, self.idle = side, connection, idle
        self.own, self.peer, self.peer_role = own, peer, peer_role
        self.refused: str | None = None
        self.rekey_records = REKEY_RECORDS
        self._rekeyed = time.monotonic(), 0
        side.admit(self, connection.play.ignores("own-standing"))

    def refuse(self, why: str) -> None:
        """The side's floor refuses one of the two credentials: nothing more is acted on."""
        self.refused = why
        shut(self.connection.carrier.sock)

    def _alive(self) -> None:
        if self.refused:
            raise Refused("standing", self.refused)
        self.connection.carrier.deadline = time.monotonic() + self.idle

    def send(self, data: bytes) -> None:
        self._alive()
        carrier = self.connection.carrier
        since, records = self._rekeyed
        spent = carrier.records_sent - records >= self.rekey_records
        if spent or time.monotonic() - since >= REKEY_SECONDS:
            self.key_update()
        self.connection.send(frame(data))

    def receive(self) -> bytes:
        self._alive()
        try:
            data = self.connection.read_bytes(FRAME_BOUND)
        except Refused:
            self._alive()  # a floor that closed the channel is the reason, not the closed socket
            raise
        self._alive()  # what had arrived when the floor was installed is not acted on
        return data

    def key_update(self) -> None:
        carrier = self.connection.carrier
        carrier.key_update()
        self._rekeyed = time.monotonic(), carrier.records_sent

    def echo(self) -> int:
        """As the responder: send every frame back, until the peer closes. Answers how many."""
        echoed = 0
        try:
            while True:
                self.send(self.receive())
                echoed += 1
        except Refused as end:
            if end.check != "closed":
                end.echoed = echoed
                raise
            return echoed

    def close(self) -> None:
        self.side.leave(self)
        self.connection.carrier.close()


# What both kinds of answer share with an opening.


def _own(side: Side, play) -> Machine:
    """The side's own credential, which must stand at its own floor before it opens anything."""
    own, floor = side.credential, side.floor
    if own is None or side.signed_issuer is None or side.private_key is None:
        raise Refused("no-credential", "this side holds no credential with its key")
    if floor is None:
        raise Refused("no-floor", "a machine with no floor statement accepts no peer")
    if (why := floor.refuses(own)) and not play.ignores("own-standing"):
        raise Refused("own-standing", why)
    return own


def _opening(side: Side, play, context: Context, proof: Proof) -> list:
    """The five elements that prove a side (R9.4)."""
    proof = signed_by(side.key(), play.at("proof", proof), CHANNEL_CONTEXT)
    return [
        play.at("signed-credential", side.signed_credential).value(),
        play.at("signed-issuer", side.signed_issuer).value(),
        context.tbs(),
        play.at("signed-proof", proof).value(),
        play.at("signed-floor", side.signed_floor).value(),
    ]


def _signed(value) -> Signed:
    return read("shape", Signed.of, value)


def _judge(side: Side, message: list, named: tuple, number: int, binding: bytes, own, play):
    """Judge the peer by its opening: the issuer, the floor, the credential, then the proof.

    `named` is the machine and the role that the context gives the peer, `number` its side in the
    proof, and `own` this side's credential, or None for an enrollee. Answers the peer's
    credential and the issuer.
    """
    met = own.identity if own and (number or side.initiator_names) else None
    signed = (message[0], message[1], message[3], message[4])
    signed_machine, signed_issuer, signed_proof, signed_floor = map(_signed, signed)
    issuer = check_issuer(signed_issuer, side.trust_root, side.deployment, side.lineage)
    side.take_floor(signed_floor, issuer)
    peer = check_machine(signed_machine, issuer)
    machine, role = named
    if peer.machine != machine:
        raise Refused("credential", "of another machine than the context names")
    if role not in peer.roles:
        raise Refused("role", "the credential does not hold the role that the context claims")
    if why := side.floor.refuses(peer):
        raise Refused("standing", why)
    if own and (why := side.floor.refuses(own)) and not play.ignores("own-standing"):
        raise Refused("own-standing", why)
    key, context = peer.public_key, CHANNEL_CONTEXT
    if not primitives.composite_verifies(key, signed_proof.tbs, signed_proof.signature, context):
        raise Refused("proof", "not signed by the peer's credential")
    proof = read("proof", Proof.parse, signed_proof.tbs)
    for check, found, wanted in (
        ("proof-side", proof.side, number),
        ("proof-binding", proof.binding, binding),
        ("proof-own", proof.own, peer.identity),
        ("proof-peer", proof.peer, met),
    ):
        if found != wanted:
            raise Refused(check, "the proof is of another channel")
    return peer, issuer


# The opening of a secure channel.


def open_channel(side: Side, connection: Connection, machine: bytes, role, peer_role) -> Channel:
    """As the initiator: open a channel to `machine`, acting in `role`, with it in `peer_role`."""
    play = connection.play
    own = _own(side, play)
    # R9.4 has the initiator prove itself first, over the identity of the responder's credential.
    # It must therefore know that credential before it hears from the responder (README.md).
    known = side.peer_credential(machine) if side.initiator_names else None
    if known is None and side.initiator_names:
        raise Refused("peer-unknown", "no credential identity is known of this peer")
    names = side.profile, side.deployment, side.lineage
    context = Context(*names, (side.machine, role), (machine, peer_role))
    sent = play.at("context", context)
    binding = connection.binding(play.at("bound-context", sent))
    message = _opening(side, play, sent, Proof(0, binding, own.identity, known))
    connection.send_message(message)
    answer = connection.read_message(5)
    if answer[2] != sent.tbs():
        raise Refused("context", "the responder sends another context back")
    peer, _ = _judge(side, answer, sent.responder, 1, binding, own, play)
    side.remember_peer(peer)
    return Channel(side, connection, own, peer, peer_role)


def _check_context(side: Side, data, play, enrollment: bool) -> Context:
    """What a responder asks of the context that it is given (R9.4, and check 1 of R9.5)."""
    context = read("context", Context.parse, data if type(data) is bytes else b"")
    if context.suite != SUITE:
        raise Refused("context-suite", f"suite {context.suite}")
    if context.profile != side.profile:
        raise Refused("context-profile", "another profile version")
    if (context.deployment, context.lineage) != (side.deployment, side.lineage):
        raise Refused("context-lineage", "another deployment or lineage")
    machine, role = context.responder
    if machine != side.machine and not play.ignores("own-name"):
        raise Refused("context-responder", "it names another responder")
    held = side.credential.roles if side.credential else ()
    if role not in held and not play.ignores("own-role"):
        raise Refused("context-role", "this side does not hold the role that it is named in")
    if enrollment and (role[0] != AUTHORITY or context.initiator[1] != (ENROLLEE, None)):
        raise Refused("context-role", "not an enrollee and the identity authority")
    if not enrollment and context.initiator[1][0] == ENROLLEE:
        raise Refused("context-role", "an enrollee opens no channel")
    return context


def _accept_channel(side: Side, connection: Connection, message: list, idle: float) -> Channel:
    play = connection.play
    own = _own(side, play)
    context = _check_context(side, message[2], play, enrollment=False)
    binding = connection.binding(context)
    peer, _ = _judge(side, message, context.initiator, 0, binding, own, play)
    side.remember_peer(peer)
    channel = Channel(side, connection, own, peer, context.initiator[1], idle)
    # A hostile side may prove itself over another context than the one that it was sent.
    sent = play.at("context", context)
    bound = connection.exported(play.at("bound-context", sent))
    proof = Proof(1, bound, own.identity, peer.identity)
    try:
        connection.send_message(_opening(side, play, sent, proof))
    except BaseException:
        side.leave(channel)
        raise
    return channel


def respond(side: Side, connection: Connection, house: IssuerHouse | None, idle=OPENING_SECONDS):
    """As the responder: answer whatever comes first. An open channel, or what was granted."""
    play = connection.play
    if play.has("recorded") or play.has("silent"):
        connection.read_bytes(OPENING_BOUND)
        connection.send(play.at("first-bytes", b""))
        connection.carrier.more(wait=True)
        raise Refused("played", "a hostile side's part ends here")
    message = connection.read_message(4, 5)
    if len(message) == 5:
        return _accept_channel(side, connection, message, idle)
    return _grant(side, connection, message, house)


# Enrollment and key rotation.


def _request_context(side: Side) -> Context:
    if side.authority is None or side.secret is None or "provisioning" not in side.fields:
        raise Refused("not-provisioned", "no authority, number or enrollment secret")
    names = side.profile, side.deployment, side.lineage
    return Context(*names, (side.machine, (ENROLLEE, None)), (side.authority, (AUTHORITY, None)))


def _ask(side: Side, connection: Connection, request, keys, context_string: bytes, own_keys):
    """Send a request and judge the answer. `request` makes the record from the binding."""
    play = connection.play
    context = play.at("context", _request_context(side))
    binding = connection.binding(play.at("bound-context", context))
    record = play.at("request", request(binding))
    tbs = record.tbs()
    signing = play.at("signing-keys", keys)
    signatures = play.at("signatures", [key.sign(tbs, context_string) for key in signing])
    code = play.at("code", primitives.hmac_sha384(play.at("secret", side.secret), tbs))
    signature = signatures[0] if len(keys) == 1 else signatures
    connection.send_message(
        [context.tbs(), tbs, signature, code], play.at("behind-request", b"")
    )
    if play.has("lose-answer"):
        raise Refused("played", "the answer is lost on purpose")
    answer = connection.read_message(6)
    connection.send(play.at("behind-answer", b""))
    if answer[2] != context.tbs():
        raise Refused("context", "the issuer's machine sends another context back")
    _, issuer = _judge(side, answer, context.responder, 1, binding, None, play)
    signed = _signed(answer[5])
    issued = check_machine(signed, issuer, "issued")
    if issued.machine != side.machine or issued.public_key not in own_keys:
        raise Refused("issued", "a credential of another machine or over another key")
    if why := side.floor.refuses(issued):
        raise Refused("issued", why)
    return issued, signed, _signed(answer[1])


def _names_of(side: Side) -> tuple:
    return side.deployment, side.lineage, side.machine, side.fields["provisioning"]


def enroll(side: Side, connection: Connection) -> Machine:
    """As the enrollee: ask over the key that the side holds, and install what is issued."""
    play = connection.play
    if "rotation" in side.fields and not play.ignores("rotation-pending"):
        raise Refused("rotation-pending", "a rotation waits for its answer: ask for it again")
    _request_context(side)
    key = play.at("key", side.key())

    def request(binding: bytes) -> Enroll:
        return Enroll(*_names_of(side), key.public, binding)

    mine = (key.public,)
    issued, signed, issuer = _ask(side, connection, request, [key], ENROLL_CONTEXT, mine)
    side.install(signed, issuer)
    return issued


def rotate(side: Side, connection: Connection, order: bytes | None = None) -> tuple[str, Machine]:
    """As the machine: ask for a key rotation, and keep the key pair that the answer names."""
    if side.private_key is None:
        raise Refused("no-credential", "this side holds no key to rotate")
    _request_context(side)
    identifier, new = side.rotation(order)
    old = connection.play.at("key", side.key())

    def request(binding: bytes) -> Rotate:
        return Rotate(*_names_of(side), old.public, new.public, identifier, binding)

    keys, mine = [old, new], (old.public, new.public)
    issued, signed, issuer = _ask(side, connection, request, keys, ROTATE_CONTEXT, mine)
    rotated = issued.public_key == new.public
    side.install(signed, issuer, rotated)
    return "new-key" if rotated else "old-key", issued


def stand_at_home(side: Side, house: IssuerHouse) -> Machine:
    """Bring the issuer's own machine up to the issuer's floor, and answer its credential.

    It needs no connection for that (TESSERA §6.5.3): it takes the newest floor, and where that
    refuses its credential, one at the current epoch, under its own record and over its own key.
    """
    with house.open() as book:
        side.take_floor(book.signed_floor, house.credential)
        own = side.credential
        if own is None or book.floor.refuses(own):
            side.install(book.issue_here(side.machine, side.key().public), house.signed)
    return side.credential


class Granted:
    """What an issuer's machine answered: how it judged the request, and what it issued."""

    def __init__(self, judged: str, issued: Machine, further: bool):
        self.judged, self.issued, self.further = judged, issued, further


def _request_of(message: list) -> tuple:
    """The request, its signatures and its code, told apart by the type code of its `tbs`."""
    _, tbs, signatures, code = message

    def parse(data):
        fields = tce.decode(data) if type(data) is bytes else None
        kind = fields[0] if type(fields) is list and fields else None
        if type(kind) is not int or kind not in (47, 49):
            raise Malformed("neither an enrollment nor a rotation")
        record = (Enroll if kind == 47 else Rotate).parse(data)
        listed = [signatures] if kind == 47 else signatures
        if type(listed) is not list or len(listed) != (1 if kind == 47 else 2):
            raise Malformed("not the signatures of this request")
        if any(type(value) is not bytes for value in [*listed, code]):
            raise Malformed("a signature or a code that is no byte string")
        return record, listed

    return *read("request", parse, tbs), code


def _grant(side: Side, connection: Connection, message: list, house: IssuerHouse | None) -> Granted:
    """As the issuer's machine: the checks of R9.5 or R9.6 in their order, and the answer."""
    play = connection.play
    false = play.has("false-issuer")
    if house is None and not false:
        raise Refused("not-authority", "this side does not act as the identity authority")
    context = _check_context(side, message[0], play, enrollment=True)
    request, signatures, code = _request_of(message)
    named = context.deployment, context.lineage, context.initiator[0]
    if request.suite != context.suite or named != (
        request.deployment,
        request.lineage,
        request.machine,
    ):
        raise Refused("request", "it names other than its context does")
    binding = connection.binding(play.at("bound-context", context))
    if request.binding != connection.exported(context):
        raise Refused("request-binding", "a request of another connection")
    if connection.carrier.more(wait=False):
        raise Refused("further-bytes", "more than the request on an enrollment connection")
    if false:
        own = _own(side, play)
        judged, signed = "falsely", play.false_credential(request)
    else:
        with house.open() as book:
            check_request(book, request, signatures, code)
            judged, signed = (
                ("enrolled", book.enroll(request.machine, request.public_key))
                if isinstance(request, Enroll)
                else book.rotate(request)
            )
            play.at("before-commit", None)
            book.commit()
        own = stand_at_home(side, house)
    if play.has("lose-answer"):
        raise Refused("played", f"{judged}, and the answer is lost on purpose")
    opening = _opening(side, play, context, Proof(1, binding, own.identity, None))
    signed = play.at("issued", signed)
    connection.send_message([*opening, signed.value()], play.at("behind-request", b""))
    further = connection.carrier.more(wait=True)
    return Granted(judged, Machine.parse(signed.tbs), further)
