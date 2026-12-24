"""The command line of the second peer: `python3 -m second_peer …`, from `tessera/tools`.

One process plays one side, on 127.0.0.1 unless --address names another address. It prints one JSON
object a line. The last line of an exchange says what came of it, and a refusal names the check that
refused. The exit status is 0 when the exchange went through, 3 when it was refused and 2 when it
could not start.
"""

import argparse
import json
import os
import socket
import sys
import threading
import time
from pathlib import Path

from . import carrier, exchanges, hostile, primitives, tce
from .exchanges import OPENING_SECONDS, Channel, Connection
from .hostile import Play
from .issuer import ROTATION_SECONDS, IssuerHouse, make_root
from .records import (
    AUTHORITY,
    CALLER,
    DIRECTORY,
    ENROLLEE,
    JOURNAL,
    PROFILE,
    PUBLISHER,
    RECIPIENT,
    REPLICA,
    STATEMENT_CONTEXT,
    Refused,
    Signed,
    Statement,
    check_issuer,
    check_items,
    check_machine,
    check_statement,
    read,
    signed_by,
)
from .side import Side, Unusable, read_owner_only, write_owner_only
from .tce import Malformed

PENDING = 64  # Appendix A: accepted connections on which both proofs have not verified
ROLES = {
    "replica": REPLICA,
    "authority": AUTHORITY,
    "directory": DIRECTORY,
    "journal": JOURNAL,
    "recipient": RECIPIENT,
    "publisher": PUBLISHER,
    "caller": CALLER,
}
_printing = threading.Lock()


def say(event: str, **fields) -> None:
    line = json.dumps({"event": event, **fields})
    with _printing:
        print(line, flush=True)


def octets(text: str) -> bytes:
    try:
        return bytes.fromhex(text)
    except ValueError as failure:
        raise argparse.ArgumentTypeError("not hexadecimal") from failure


def role(text: str) -> tuple:
    """`replica:3`, `caller:<hexadecimal identity>`, or the bare name of another role."""
    name, _, scope = text.partition(":")
    number = ROLES.get(name)
    if number == REPLICA and scope.isdecimal():
        return number, int(scope)
    if number == CALLER and scope:
        return number, octets(scope)
    if number is None or number in (REPLICA, CALLER) or scope:
        raise argparse.ArgumentTypeError(f"no role: {text}")
    return number, None


def role_text(pair: tuple) -> str:
    number, scope = pair
    name = "enrollee" if number == ENROLLEE else next(n for n, of in ROLES.items() if of == number)
    return name if scope is None else f"{name}:{scope.hex() if type(scope) is bytes else scope}"


# Transcripts.


def _objects(message) -> list:
    """The signed objects of an opening, a request or an answer, with their signature values."""
    found = []
    if type(message) is not list:
        return found
    if len(message) in (5, 6):
        signed = [item for at, item in enumerate(message) if at != 2]
    elif len(message) == 4:
        several = message[2] if type(message[2]) is list else [message[2]]
        signed = [[message[1], signature] for signature in several]
    else:
        return found
    for item in signed:
        try:
            one = Signed.of(item)
            number = tce.decode(one.tbs)[0]
        except (Malformed, TypeError, IndexError):
            continue
        found.append({"record": number, "tbs": one.tbs.hex(), "signature": one.signature.hex()})
    return found


def write_transcript(directory: Path, number: int, connection: Connection, end: dict) -> None:
    """One connection's transcript: what passed above TLS, and nothing that a side keeps secret."""
    transcript = dict(connection.transcript)
    for entry in transcript["passed"]:
        try:
            objects = _objects(tce.decode(bytes.fromhex(entry["bytes"])[4:]))
        except Malformed:
            objects = []
        if objects:
            entry["signed"] = objects
    transcript["end"] = end
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    name = f"{transcript['role']}-{os.getpid()}-{number}.json"
    write_owner_only(directory / name, transcript)


def recorded_bytes(path: Path, direction: str) -> bytes:
    """The first bytes that passed in one direction, by a transcript."""
    for entry in read_owner_only(path)["passed"]:
        if entry["direction"] == direction:
            return bytes.fromhex(entry["bytes"])
    raise Unusable(f"nothing was {direction} by this transcript")


# Running an exchange.


def play_of(arguments, side: Side) -> Play:
    names = arguments.hostile or []
    if unknown := [name for name in names if name not in hostile.VARIANTS]:
        raise Unusable(f"no hostile variant: {', '.join(unknown)}")
    for name in names:
        needed = hostile.NEEDS.get(name)
        if needed and getattr(arguments, needed, None) is None:
            raise Unusable(f"the variant `{name}` needs --{needed.replace('_', '-')}")
    recorded = recorded_bytes(arguments.recorded, "sent") if "recorded" in names else b""
    secret = Side.load(arguments.secret_of).secret if arguments.secret_of else None
    issuer = getattr(arguments, "issuer", None)
    house = IssuerHouse(issuer) if issuer else None
    return Play(names, side, recorded, secret, getattr(arguments, "peer_credential", None), house)


def settings_of(arguments, play: Play) -> None:
    """Put the switches of the carrier that are not hostile where the carrier finds them."""
    changes = {"middlebox_compatible": not arguments.plain_hello}
    if getattr(arguments, "certificate", None):
        changes["certificate"] = arguments.certificate
    play.settings = changes


def met(channel: Channel) -> dict:
    """What a side knows of the peer of an open channel, for an event."""
    return {
        "peer": channel.peer.machine.hex(),
        "peer_role": role_text(channel.peer_role),
        "peer_credential": channel.peer.identity.hex(),
        "peer_epoch": channel.peer.epoch,
        "binding": channel.connection.transcript["exporter"]["binding"],
        "floor_sequence": channel.side.floor.sequence,
        "floor_epoch": channel.side.floor.epoch,
    }


def run(arguments, number: int, sock, responder: bool, play: Play, start: float, exchange) -> bool:
    """One connection, from its handshake to its close. Answers whether it went through."""
    connection, end = None, {}
    try:
        deadline = start + arguments.deadline
        connection = Connection(sock, responder, deadline, play)
        connection.handshake()
        end = {"event": "done", **exchange(connection)}
    except Refused as refusal:
        end = {"event": "refused", "check": refusal.check, "why": refusal.why}
        if echoed := getattr(refusal, "echoed", 0):
            end["echoed"] = echoed
    except (primitives.CryptoError, Unusable) as failure:
        end = {"event": "failed", "why": str(failure)}
    finally:
        if connection:
            connection.carrier.close()
        sock.close()
    if connection:
        end["key_updates_sent"] = connection.carrier.key_updates_sent
        end["key_updates_received"] = connection.carrier.key_updates_received
        end["tickets_received"] = connection.carrier.tickets_received
        if arguments.transcript:
            write_transcript(arguments.transcript, number, connection, end)
    if play.variants:
        end["played"] = sorted(play.played)
    event = end.pop("event")
    say(event, connection=number, seconds=round(time.monotonic() - start, 3), **end)
    return event == "done"


def listening_at(arguments, backlog: int) -> socket.socket:
    """A listener at the address and the port that were given; port 0 for one that is free."""
    family = socket.AF_INET6 if ":" in arguments.address else socket.AF_INET
    return socket.create_server((arguments.address, arguments.port), family=family, backlog=backlog)


def listen(arguments) -> int:
    side = Side.load(arguments.side)
    play_of(arguments, side)  # what cannot be played is said here, and not in a thread
    house = IssuerHouse(arguments.issuer) if arguments.issuer else None
    if house:
        exchanges.stand_at_home(side, house)
    server = listening_at(arguments, backlog=128)
    server.settimeout(0.2)
    until = time.monotonic() + arguments.lifetime
    places = threading.Semaphore(arguments.pending)
    say("listening", port=server.getsockname()[1], pending=arguments.pending)
    outcomes: list[bool] = []

    def serve(sock, number: int, start: float) -> None:
        pending = True

        def release() -> None:
            nonlocal pending
            if pending:
                pending = False
                places.release()

        def answer(connection: Connection) -> dict:
            result = exchanges.respond(side, connection, house, arguments.idle)
            if isinstance(result, Channel):
                release()  # both proofs have verified: the connection is pending no longer
                try:
                    say("opened", connection=number, **met(result))
                    return {"outcome": "channel", "echoed": result.echo()}
                finally:
                    side.leave(result)
            issued = result.issued
            return {
                "outcome": result.judged,
                "machine": issued.machine.hex(),
                "credential": issued.identity.hex(),
                "epoch": issued.epoch,
                "further_bytes": result.further,
            }

        try:
            play = play_of(arguments, side)
            settings_of(arguments, play)
            outcomes.append(run(arguments, number, sock, True, play, start, answer))
        finally:
            release()

    threads = []
    number = 0
    while not arguments.connections or number < arguments.connections:
        left = until - time.monotonic()
        if left <= 0:
            break
        if not places.acquire(timeout=min(left, 0.2)):
            continue
        try:
            sock, _ = server.accept()
        except TimeoutError:
            places.release()
            continue
        number += 1
        thread = threading.Thread(target=serve, args=(sock, number, time.monotonic()), daemon=True)
        thread.start()
        threads.append(thread)
    server.close()
    for thread in threads:
        thread.join(max(0.0, until - time.monotonic()) + 1)
    return 0 if outcomes and all(outcomes) and len(outcomes) == number else 3


def reach(arguments, number: int, side: Side, exchange, play: Play | None = None) -> bool:
    """Connect to the port that was given, and run one exchange as the initiator."""
    play = play or play_of(arguments, side)
    settings_of(arguments, play)
    start = time.monotonic()
    try:
        place = (arguments.address, arguments.port)
        sock = socket.create_connection(place, timeout=arguments.deadline)
    except OSError as failure:
        say("refused", connection=number, check="connect", why=str(failure))
        return False
    return run(arguments, number, sock, False, play, start, exchange)


def side_by_side(actions: list) -> bool:
    """Run the actions at once. Answers whether every one of them went through."""
    outcomes: list[bool] = []
    threads = [
        threading.Thread(target=lambda action=action: outcomes.append(action()))
        for action in actions
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return len(outcomes) == len(actions) and all(outcomes)


def connect(arguments) -> int:
    side = Side.load(arguments.side)
    play_of(arguments, side)  # as in `listen`

    def one(number: int) -> bool:
        def exchange(connection: Connection) -> dict:
            own, wanted = arguments.role, arguments.peer_role
            channel = exchanges.open_channel(side, connection, arguments.peer, own, wanted)
            try:
                say("opened", connection=number, **met(channel))
                if arguments.rekey_records:
                    channel.rekey_records = arguments.rekey_records
                echoed = 0
                for data in arguments.frame or [b"hello", b"again"]:
                    if echoed and arguments.key_update:
                        channel.key_update()
                    channel.send(data)
                    if channel.receive() != data:
                        raise Refused("echo", "another frame came back than was sent")
                    echoed += 1
                if arguments.hold:
                    channel.idle = arguments.hold
                    try:
                        channel.receive()
                    except Refused as end:
                        if end.check != "deadline":
                            raise
                return {"outcome": "channel", "echoed": echoed}
            finally:
                side.leave(channel)

        return reach(arguments, number, side, exchange)

    actions = [lambda number=number: one(number) for number in range(1, arguments.times + 1)]
    return 0 if side_by_side(actions) else 3


def enroll(arguments) -> int:
    side = Side.load(arguments.side)

    def exchange(connection: Connection) -> dict:
        return {"outcome": "installed", **held(side, exchanges.enroll(side, connection))}

    return 0 if reach(arguments, 1, side, exchange) else 3


def held(side: Side, issued) -> dict:
    return {
        "machine": issued.machine.hex(),
        "credential": issued.identity.hex(),
        "epoch": issued.epoch,
        "floor_sequence": side.floor.sequence,
        "floor_epoch": side.floor.epoch,
    }


def rotate(arguments) -> int:
    side = Side.load(arguments.side)

    def action(number: int, of: Side):
        def exchange(connection: Connection) -> dict:
            outcome, issued = exchanges.rotate(of, connection, arguments.order)
            return {"outcome": outcome, **held(of, issued)}

        return lambda: reach(arguments, number, of, exchange)

    if not arguments.two_keys:
        return 0 if action(1, side)() else 3
    # Two requests on one order over two new keys, which no honest machine sends. Each is a side in
    # memory alone, so that the machine's own file stays as it was.
    copies = [Side(None, dict(side.fields)) for _ in range(2)]
    return 0 if side_by_side([action(number, of) for number, of in enumerate(copies, 1)]) else 3


def relay(arguments) -> int:
    server = socket.create_server(("127.0.0.1", 0))
    server.settimeout(arguments.lifetime)
    say("listening", port=server.getsockname()[1])
    try:
        say("relayed", **hostile.relay(server, arguments.port, arguments.lifetime))
    except (Refused, OSError) as failure:
        say("refused", check=getattr(failure, "check", "connect"), why=str(failure))
        return 3
    finally:
        server.close()
    return 0


# What is done by hand: keys, the trust root, the issuer, and statements.


def root(arguments) -> int:
    say("root", public_key=make_root(arguments.out).hex())
    return 0


def key(arguments) -> int:
    say("key", public_key=Side.load(arguments.side).key().public.hex())
    return 0


def found(arguments) -> int:
    house = IssuerHouse.found(
        arguments.dir,
        arguments.root,
        arguments.deployment,
        arguments.lineage,
        arguments.administrator or [],
        read_master(arguments.master),
        arguments.profile,
        arguments.most_revoked,
        arguments.period,
        tuple(sorted(set(arguments.retired_suite or []))),
    )
    public = house.credential.public_key.hex()
    say("issuer", public_key=public, signed=house.signed.encoded().hex())
    return 0


def read_master(path: Path | None) -> bytes | None:
    return None if path is None else bytes.fromhex(read_owner_only(path)["master_secret"])


def provision(arguments) -> int:
    """Write what a machine is provisioned with (TESSERA §6.5.3) to a new file of its side."""
    house = IssuerHouse(arguments.dir)
    trust_root = read_owner_only(arguments.root)["public_key"]
    if arguments.side.exists():
        before = read_owner_only(arguments.side)
        # Provisioned again: the old key pair is discarded, and with it all that rested on it.
        kept = {name: before[name] for name in ("floor", "pools") if name in before}
    else:
        kept = {}
    with house.open() as book:
        number, secret = book.provision(arguments.machine, arguments.role)
    fields = {
        "profile": house.profile.hex(),
        "deployment": house.deployment.hex(),
        "lineage": house.lineage,
        "machine": arguments.machine.hex(),
        "trust_root": trust_root,
        "authority": arguments.authority.hex(),
        "provisioning": number,
        "enrollment_secret": secret.hex(),
        **kept,
    }
    write_owner_only(arguments.side, fields)
    say("provisioned", machine=arguments.machine.hex(), provisioning=number)
    return 0


def new_master(arguments) -> int:
    with IssuerHouse(arguments.dir).open() as book:
        raised = book.new_master(read_master(arguments.master))
    say("new-master", provisioning=raised)
    return 0


def new_secret(arguments) -> int:
    """Give a machine its number and secret again. It keeps its keys, and a rotation under way."""
    side = Side.load(arguments.side)
    with IssuerHouse(arguments.dir).open() as book:
        number, secret = book.secret(side.machine)
    side.update(provisioning=number, enrollment_secret=secret.hex())
    say("new-secret", machine=side.machine.hex(), provisioning=number)
    return 0


def issue(arguments) -> int:
    """Give a machine its credential at the issuer itself, out of band."""
    house = IssuerHouse(arguments.dir)
    side = Side.load(arguments.side) if arguments.side else None
    machine = side.machine if side else arguments.machine
    public = side.key().public if side else arguments.public_key
    if machine is None or public is None:
        raise Unusable("give --side, or --machine with --public-key")
    with house.open() as book:
        signed, floor = book.issue_here(machine, public), book.signed_floor
    if side:
        side.take_floor(floor, house.credential)
        side.install(signed, house.signed)
    shown = {"credential": signed, "issuer": house.signed, "floor": floor}
    identity = primitives.sha384(signed.tbs).hex()
    say("issued", identity=identity, **{name: of.encoded().hex() for name, of in shown.items()})
    return 0


def administer(arguments) -> int:
    """The acts of an operator at the issuer: each one durable step."""
    house = IssuerHouse(arguments.dir)
    act = arguments.command
    with house.open() as book:
        if act == "order":
            say("order", order=book.order(arguments.caller, arguments.key, arguments.machine))
        elif act == "withdraw":
            say("withdraw", state=book.withdraw(arguments.caller, arguments.order))
        elif act == "revoke":
            book.revoke(arguments.caller, arguments.key, arguments.credential)
        elif act == "disable":
            book.disable(arguments.machine)
        elif act == "advance":
            book.advance()
        elif act == "raise-floor":
            book.raise_floor(arguments.epoch)
        floor = book.floor
        say(
            "state",
            epoch=book.epoch,
            floor_sequence=floor.sequence,
            floor_epoch=floor.epoch,
            floor=book.signed_floor.encoded().hex(),
            revoked=[identity.hex() for identity in floor.revoked],
            records=book.state["records"],
            certified_keys=book.state["certified_keys"],
            orders=book.state["orders"],
            revocations=book.state["revocations"],
        )
    return 0


def parts(text: str) -> tuple:
    """Unsigned integers with commas between them; `null` for none."""
    try:
        return tuple(None if part == "null" else int(part) for part in text.split(","))
    except ValueError as failure:
        raise argparse.ArgumentTypeError("not integers") from failure


def sign(arguments) -> int:
    side = Side.load(arguments.side)
    own = side.credential
    if own is None:
        raise Unusable("this side holds no credential")
    names = side.deployment, side.lineage, arguments.type, own.identity
    body = read("statement", tce.decode, arguments.body)
    made = Statement(*names, arguments.subject, arguments.fence, body)
    read("statement", Statement.parse, made.tbs())
    signed = signed_by(side.key(), made, STATEMENT_CONTEXT)
    shown = {"credential": side.signed_credential, "issuer": side.signed_issuer}
    of = {name: value.encoded().hex() for name, value in shown.items()}
    say("signed", statement=signed.encoded().hex(), **of)
    return 0


def verify(arguments) -> int:
    side = Side.load(arguments.side)
    if side.floor is None:
        raise Refused("no-floor", "a machine with no floor statement relies on no statement")
    given = [
        read("shape", Signed.parse, data)
        for data in (arguments.issuer_credential, arguments.credential, arguments.statement)
    ]
    issuer = check_issuer(given[0], side.trust_root, side.deployment, side.lineage)
    signer = check_machine(given[1], issuer)
    statement = check_statement(given[2], signer, side.floor)
    if arguments.items is not None and statement.type == 14:
        check_items(statement, arguments.items)
    say("accepted", type=statement.type, signer=signer.machine.hex())
    return 0


def variants(_arguments) -> int:
    for one in hostile.VARIANTS.values():
        where = sorted(" ".join(pair) for pair in one.where)
        say("variant", name=one.name, where=where, refused=one.refused, what=one.what)
    return 0


def probe(_arguments) -> int:
    lacking = carrier.missing()
    say("probe", openssl=primitives.version() if primitives.lib else None, lacking=lacking)
    return 3 if lacking else 0


# The arguments.


def parser() -> argparse.ArgumentParser:
    top = argparse.ArgumentParser(prog="second_peer", description=__doc__.split("\n", 1)[0])
    commands = top.add_subparsers(dest="command", required=True)

    def command(name: str, action, what: str, *parents) -> argparse.ArgumentParser:
        made = commands.add_parser(name, help=what, description=what, parents=parents)
        made.set_defaults(action=action)
        return made

    side = argparse.ArgumentParser(add_help=False)
    side.add_argument("--side", type=Path, required=True, help="the side's file")
    playing = argparse.ArgumentParser(add_help=False)
    playing.add_argument("--address", default="127.0.0.1", help="where to listen, or to connect to")
    playing.add_argument("--deadline", type=float, default=OPENING_SECONDS, help="opening deadline")
    playing.add_argument("--transcript", type=Path, help="write transcripts to this directory")
    playing.add_argument("--hostile", action="append", help="a variant; see the command variants")
    playing.add_argument("--recorded", type=Path, help="the transcript whose bytes are sent again")
    playing.add_argument("--secret-of", type=Path, help="the side whose secret `secret-other` uses")
    playing.add_argument("--plain-hello", action="store_true", help="no middlebox compatibility")
    reaching = argparse.ArgumentParser(add_help=False, parents=[playing])
    reaching.add_argument("--port", type=int, required=True)
    house = argparse.ArgumentParser(add_help=False)
    house.add_argument("--dir", type=Path, required=True, help="the issuer's directory")
    asked = argparse.ArgumentParser(add_help=False)
    asked.add_argument("--caller", type=octets, required=True, help="who asks for the act")
    asked.add_argument("--key", type=octets, required=True, help="the key of the request")

    what = "listen and answer what comes"
    made = command("listen", listen, what, side, playing)
    made.add_argument("--port", type=int, default=0, help="0 for one that is free")
    made.add_argument("--issuer", type=Path, help="act as the authority, with this issuer")
    made.add_argument("--connections", type=int, default=1, help="end after so many; 0 for no end")
    made.add_argument("--lifetime", type=float, default=120.0, help="end after so many seconds")
    made.add_argument("--pending", type=int, default=PENDING, help="bound on pending connections")
    made.add_argument("--idle", type=float, default=OPENING_SECONDS, help="wait for a frame")
    made.add_argument("--certificate", choices=carrier.CERTIFICATES, help="the carrier's own")

    what = "open a secure channel and send frames"
    made = command("connect", connect, what, side, reaching)
    made.add_argument("--peer", type=octets, required=True, help="the machine at the port")
    made.add_argument("--role", type=role, required=True, help="the role that this side acts in")
    made.add_argument("--peer-role", type=role, required=True)
    made.add_argument("--peer-credential", type=octets,
                      help="its credential's identity, which only `proof-names-responder` uses")
    made.add_argument("--issuer", type=Path, help="the issuer whose key signs a hostile floor")
    made.add_argument("--frame", type=octets, action="append", help="a frame; may be repeated")
    made.add_argument("--key-update", action="store_true", help="update keys between frames")
    made.add_argument("--rekey-records", type=int, help="update keys after so many records")
    made.add_argument("--hold", type=float, help="keep the channel open so many seconds")
    made.add_argument("--times", type=int, default=1, help="so many connections at once")

    command("enroll", enroll, "ask for a credential", side, reaching)
    made = command("rotate", rotate, "ask for a key rotation", side, reaching)
    made.add_argument("--order", type=octets, help="the order; none to ask again")
    made.add_argument("--two-keys", action="store_true", help="hostile: two requests at once")
    made = command("relay", relay, "hostile: stand between two sides")
    made.add_argument("--port", type=int, required=True)
    made.add_argument("--lifetime", type=float, default=30.0)

    made = command("root", root, "make the trust root's key pair")
    made.add_argument("--out", type=Path, required=True)
    command("key", key, "make the side's key pair, if it has none", side)
    made = command("found", found, "make an issuer, with the trust root's key", house)
    made.add_argument("--root", type=Path, required=True, help="the trust root's file")
    made.add_argument("--deployment", type=octets, required=True)
    made.add_argument("--lineage", type=int, required=True)
    made.add_argument("--administrator", type=octets, action="append", help="may order and revoke")
    made.add_argument("--master", type=Path, help="a file with `master_secret`, to be used")
    made.add_argument("--profile", type=octets, default=PROFILE)
    made.add_argument("--most-revoked", type=int, default=1024, help="scaled for a unit test")
    made.add_argument("--period", type=float, default=ROTATION_SECONDS,
                      help="the rotation period, in seconds")
    made.add_argument("--retired-suite", type=int, action="append",
                      help="a suite that the first floor retires, for a run on such a floor")
    made = command("provision", provision, "make or renew a machine's record", house)
    made.add_argument("--root", type=Path, required=True, help="the trust root's file")
    made.add_argument("--side", type=Path, required=True, help="the side's file to write")
    made.add_argument("--machine", type=octets, required=True)
    made.add_argument("--role", type=role, action="append", required=True)
    made.add_argument("--authority", type=octets, required=True, help="the issuer's machine")
    made = command("disable", administer, "exclude a machine, with nothing revoked", house)
    made.add_argument("--machine", type=octets, required=True)
    made = command("new-master", new_master, "replace a master secret that is lost", house)
    made.add_argument("--master", type=Path, help="a file with `master_secret`, to be used")
    command("new-secret", new_secret, "give a machine its number and secret again", house, side)
    made = command("issue", issue, "issue a credential out of band", house)
    made.add_argument("--side", type=Path, help="install it here; or give the next two")
    made.add_argument("--machine", type=octets)
    made.add_argument("--public-key", type=octets)
    made = command("order", administer, "place a rotation order", house, asked)
    made.add_argument("--machine", type=octets, required=True)
    made = command("withdraw", administer, "withdraw a rotation order", house, asked)
    made.add_argument("--order", type=octets, required=True)
    made = command("revoke", administer, "revoke a credential", house, asked)
    made.add_argument("--credential", type=octets, required=True, help="its identity")
    what = "advance the credential epoch, as when a rotation period has passed"
    command("advance", administer, what, house)
    what = "raise the floor's epoch, as when a rotation period has passed"
    made = command("raise-floor", administer, what, house)
    made.add_argument("--epoch", type=int, required=True)
    command("state", administer, "show the issuer's state", house)

    made = command("sign", sign, "sign a statement", side)
    made.add_argument("--type", type=int, required=True)
    made.add_argument("--subject", type=parts, required=True, help="timeline,home,group")
    made.add_argument("--fence", type=parts, required=True, help="kind,value")
    made.add_argument("--body", type=octets, required=True, help="its encoding in TCE-1")
    made = command("verify", verify, "verify a statement of another machine", side)
    made.add_argument("--statement", type=octets, required=True)
    made.add_argument("--credential", type=octets, required=True, help="the signer's")
    made.add_argument("--issuer-credential", type=octets, required=True)
    made.add_argument("--items", type=octets, help="the staged items beside a type 14")
    command("variants", variants, "list the hostile variants")
    command("probe", probe, "say what this OpenSSL lacks")
    return top


def main(words=None) -> int:
    arguments = parser().parse_args(words)
    try:
        return arguments.action(arguments)
    except Refused as refusal:
        say("refused", check=refusal.check, why=refusal.why)
        return 3
    except (Unusable, primitives.Unavailable, primitives.CryptoError, Malformed) as failure:
        say("unusable", why=str(failure))
        return 2


if __name__ == "__main__":
    sys.exit(main())
