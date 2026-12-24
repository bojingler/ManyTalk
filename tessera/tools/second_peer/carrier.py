"""The carrier of a secure channel (R9.4): TLS 1.3 over OpenSSL's libssl, as edition 17 fixes it.

One group, one cipher suite, one signature scheme, no ticket, no resumption, no early data. The
initiator completes the handshake's own checks and takes nothing else from the certificate. TLS
runs over memory buffers, so that every wait is on the socket and under a deadline.
"""

import ctypes
import dataclasses
import secrets
import select
import socket
import time
from ctypes import CFUNCTYPE, POINTER, byref, c_char_p, c_int, c_long, c_size_t, c_ubyte, c_uint
from ctypes import c_uint64, c_void_p

from . import primitives
from .primitives import CryptoError, Unavailable, declare, lib
from .records import EXPORTER_LABEL, Refused

TLS13 = 0x0304
GROUP, SUITE, SCHEME = 0x11EC, 0x1302, 0x0807

_HELLO_CALLBACK = CFUNCTYPE(c_int, c_void_p, POINTER(c_int), c_void_p)
_MESSAGE_CALLBACK = CFUNCTYPE(
    None, c_int, c_int, c_int, POINTER(c_ubyte), c_size_t, c_void_p, c_void_p
)
_PSK_CALLBACK = CFUNCTYPE(
    c_int, c_void_p, c_void_p, POINTER(c_void_p), POINTER(c_size_t), POINTER(c_void_p)
)
# Commands of SSL_CTX_ctrl and options, from <openssl/ssl.h>.
_CACHE_MODE, _GROUPS, _SCHEMES, _LOWEST, _HIGHEST = 44, 92, 98, 123, 124
_NO_TICKET, _COMPATIBLE = 1 << 14, 1 << 20
_WANT_READ, _WANT_WRITE, _ZERO_RETURN = 2, 3, 6


def _load() -> None:
    pointer, size, text = c_void_p, c_size_t, c_char_p
    declare("TLS_method", pointer)
    declare("SSL_CTX_new", pointer, pointer)
    declare("SSL_CTX_free", None, pointer)
    declare("SSL_CTX_ctrl", c_long, pointer, c_int, c_long, pointer)
    declare("SSL_CTX_set_options", c_uint64, pointer, c_uint64)
    declare("SSL_CTX_clear_options", c_uint64, pointer, c_uint64)
    declare("SSL_CTX_set_ciphersuites", c_int, pointer, text)
    declare("SSL_CTX_set_num_tickets", c_int, pointer, size)
    declare("SSL_CTX_set_verify", None, pointer, c_int, pointer)
    declare("SSL_CTX_use_certificate", c_int, pointer, pointer)
    declare("SSL_CTX_use_PrivateKey", c_int, pointer, pointer)
    declare("SSL_CTX_set_client_hello_cb", None, pointer, _HELLO_CALLBACK, pointer)
    declare("SSL_CTX_set_msg_callback", None, pointer, _MESSAGE_CALLBACK)
    declare("SSL_CTX_set_psk_use_session_callback", None, pointer, _PSK_CALLBACK)
    declare("SSL_client_hello_get0_ciphers", size, pointer, POINTER(pointer))
    declare("SSL_client_hello_get0_ext", c_int, pointer, c_uint, POINTER(pointer), POINTER(size))
    declare("SSL_new", pointer, pointer)
    declare("SSL_free", None, pointer)
    declare("SSL_set_bio", None, pointer, pointer, pointer)
    declare("SSL_set_accept_state", None, pointer)
    declare("SSL_set_connect_state", None, pointer)
    declare("SSL_do_handshake", c_int, pointer)
    declare("SSL_get_error", c_int, pointer, c_int)
    declare("SSL_read", c_int, pointer, pointer, c_int)
    declare("SSL_peek", c_int, pointer, pointer, c_int)
    declare("SSL_write", c_int, pointer, text, c_int)
    declare("SSL_write_early_data", c_int, pointer, text, size, POINTER(size))
    declare("SSL_shutdown", c_int, pointer)
    declare("SSL_key_update", c_int, pointer, c_int)
    declare("SSL_version", c_int, pointer)
    declare("SSL_get_current_cipher", pointer, pointer)
    declare("SSL_CIPHER_get_name", text, pointer)
    declare("SSL_CIPHER_find", pointer, pointer, text)
    declare("SSL_get0_group_name", text, pointer)
    declare("SSL_session_reused", c_int, pointer)
    exported = (pointer, text, size, text, size, text, size, c_int)
    declare("SSL_export_keying_material", c_int, *exported)
    declare("SSL_SESSION_new", pointer)
    declare("SSL_SESSION_set1_master_key", c_int, pointer, text, size)
    declare("SSL_SESSION_set_cipher", c_int, pointer, pointer)
    declare("SSL_SESSION_set_protocol_version", c_int, pointer, c_int)
    declare("SSL_SESSION_set_max_early_data", c_int, pointer, c_uint)
    declare("BIO_s_mem", pointer)
    declare("BIO_new", pointer, pointer)
    declare("BIO_read", c_int, pointer, text, c_int)
    declare("BIO_write", c_int, pointer, text, c_int)
    declare("X509_new", pointer)
    declare("X509_free", None, pointer)
    declare("X509_set_version", c_int, pointer, c_long)
    declare("X509_get_serialNumber", pointer, pointer)
    declare("ASN1_INTEGER_set", c_int, pointer, c_long)
    declare("X509_getm_notBefore", pointer, pointer)
    declare("X509_getm_notAfter", pointer, pointer)
    declare("X509_gmtime_adj", pointer, pointer, c_long)
    declare("X509_set_pubkey", c_int, pointer, pointer)
    declare("X509_NAME_new", pointer)
    declare("X509_NAME_free", None, pointer)
    entry = (pointer, text, c_int, text, c_int, c_int, c_int)
    declare("X509_NAME_add_entry_by_txt", c_int, *entry)
    declare("X509_set_subject_name", c_int, pointer, pointer)
    declare("X509_set_issuer_name", c_int, pointer, pointer)
    declare("X509_sign", c_int, pointer, pointer, pointer)


_load_failure: str | None = None
try:
    if not primitives.missing():
        _load()
except Unavailable as failure:
    _load_failure = str(failure)


def missing() -> list[str]:
    """What the suite needs and this OpenSSL lacks, the group of the carrier among it."""
    found = primitives.missing()
    if found or _load_failure:
        return found or [_load_failure]
    context = lib.SSL_CTX_new(lib.TLS_method())
    try:
        group = ctypes.create_string_buffer(HONEST.groups)
        if lib.SSL_CTX_ctrl(context, _GROUPS, 0, group) != 1:
            lib.ERR_clear_error()
            return [f"{primitives.version()} has no X25519MLKEM768"]
        return []
    finally:
        lib.SSL_CTX_free(context)


@dataclasses.dataclass(frozen=True)
class Settings:
    """What a side puts into the handshake. The defaults are the carrier of R9.4.

    The rest is for the gate: `certificate` is one of the cases that must change nothing, and the
    other fields are what a hostile side alters.
    """

    groups: bytes = b"X25519MLKEM768"
    suites: bytes = b"TLS_AES_256_GCM_SHA384"
    schemes: bytes = b"ed25519"
    key: bytes = primitives.ED25519
    certificate: str = "fresh"
    tickets: int = 0
    offered_ticket: bool = False
    early_data: bytes = b""
    # RFC 9846 lets either side send what older middleboxes expect, and has the other ignore it.
    # OpenSSL sends it unless told otherwise, so a peer that stumbles over it is found here.
    middlebox_compatible: bool = True


HONEST = Settings()
CERTIFICATES = ("fresh", "other-name", "expired", "issued")


def _name(common: bytes) -> int:
    name = lib.X509_NAME_new()
    lib.X509_NAME_add_entry_by_txt(name, b"CN", 0x1001, common, -1, -1, 0)  # MBSTRING_ASC
    return name


def _certificate(kind: str, key: primitives.Key) -> int:
    """An X.509 certificate over `key`: self-signed, or signed by another authority's key."""
    day = 86400
    start, end = (-30 * day, -day) if kind == "expired" else (-day, 30 * day)
    subject = b"somebody.example" if kind == "other-name" else b"tessera-carrier"
    issuer, signer = subject, key
    if kind == "issued":
        issuer = b"Some Other Authority"
        signer = primitives.Key.generate(primitives.ED25519)
    made = lib.X509_new()
    names = _name(subject), _name(issuer)
    lib.X509_set_version(made, 2)  # X.509 version 3
    lib.ASN1_INTEGER_set(lib.X509_get_serialNumber(made), 1 + secrets.randbelow(1 << 30))
    lib.X509_gmtime_adj(lib.X509_getm_notBefore(made), start)
    lib.X509_gmtime_adj(lib.X509_getm_notAfter(made), end)
    lib.X509_set_subject_name(made, names[0])
    lib.X509_set_issuer_name(made, names[1])
    lib.X509_set_pubkey(made, key.handle)
    signed = lib.X509_sign(made, signer.handle, None)
    for name in names:
        lib.X509_NAME_free(name)
    if signed <= 0:
        raise CryptoError(f"no certificate for the carrier: {primitives.errors()}")
    return made


def _ready(sock: socket.socket, write: bool, seconds: float) -> bool:
    """Wait for a socket. `poll`, where there is one, holds for more than 1,024 descriptors."""
    if hasattr(select, "poll"):
        poll = select.poll()
        poll.register(sock, select.POLLOUT if write else select.POLLIN)
        return bool(poll.poll(max(1, seconds * 1000)))
    ready = select.select([] if write else [sock], [sock] if write else [], [], seconds)
    return bool(ready[0] or ready[1])


def _pairs(data: bytes) -> set[int]:
    return {int.from_bytes(data[at : at + 2], "big") for at in range(0, len(data), 2)}


class Carrier:
    """One TLS connection over a connected socket, of the initiator or of the responder.

    Every wait ends at `deadline`, a time of the monotonic clock, with a refusal.
    """

    def __init__(self, sock: socket.socket, responder: bool, deadline: float, settings=HONEST):
        if found := missing():
            raise Unavailable("; ".join(found))
        self.sock, self.responder, self.deadline = sock, responder, deadline
        self.settings = settings
        self.key_updates_sent = self.key_updates_received = self.tickets_received = 0
        self.records_sent = 0
        self.hello_refusal: tuple[str, str] | None = None
        self.context = self.ssl = None
        sock.setblocking(False)
        self._configure()

    # Set-up.

    def _configure(self) -> None:
        settings = self.settings
        self.context = context = lib.SSL_CTX_new(lib.TLS_method())
        for command, number in ((_LOWEST, TLS13), (_HIGHEST, TLS13), (_CACHE_MODE, 0)):
            lib.SSL_CTX_ctrl(context, command, number, None)
        if not settings.tickets:
            lib.SSL_CTX_set_options(context, _NO_TICKET)
        if not settings.middlebox_compatible:
            lib.SSL_CTX_clear_options(context, _COMPATIBLE)
        lib.SSL_CTX_set_num_tickets(context, settings.tickets)
        lib.SSL_CTX_set_verify(context, 0, None)  # no trust store and no name is asked (R9.4)
        done = lib.SSL_CTX_set_ciphersuites(context, settings.suites)
        for command, names in ((_GROUPS, settings.groups), (_SCHEMES, settings.schemes)):
            done &= lib.SSL_CTX_ctrl(context, command, 0, ctypes.create_string_buffer(names))
        if done != 1:
            raise CryptoError(f"the carrier cannot be configured: {primitives.errors()}")
        self._message = _MESSAGE_CALLBACK(self._saw)
        lib.SSL_CTX_set_msg_callback(context, self._message)
        if self.responder:
            self._hello = _HELLO_CALLBACK(self._judge_hello)
            lib.SSL_CTX_set_client_hello_cb(context, self._hello, None)
            # The key is made for this one connection, and is a key of no credential.
            key = primitives.Key.generate(settings.key)
            certificate = _certificate(settings.certificate, key)
            lib.SSL_CTX_use_certificate(context, certificate)
            lib.X509_free(certificate)
            lib.SSL_CTX_use_PrivateKey(context, key.handle)
        elif settings.offered_ticket or settings.early_data:
            self._psk = _PSK_CALLBACK(self._offer_ticket)
            lib.SSL_CTX_set_psk_use_session_callback(context, self._psk)
        self.ssl = lib.SSL_new(context)
        self.incoming, self.outgoing = lib.BIO_new(lib.BIO_s_mem()), lib.BIO_new(lib.BIO_s_mem())
        lib.SSL_set_bio(self.ssl, self.incoming, self.outgoing)
        state = lib.SSL_set_accept_state if self.responder else lib.SSL_set_connect_state
        state(self.ssl)

    def __del__(self):
        if getattr(self, "ssl", None):
            lib.SSL_free(self.ssl)
        if getattr(self, "context", None):
            lib.SSL_CTX_free(self.context)

    def _saw(self, sent, _version, content, data, length, _ssl, _argument) -> None:
        """OpenSSL's message callback: counts what the handshake protocol did after its end."""
        if content != 22 or not length:
            return
        if data[0] == 24:
            if sent:
                self.key_updates_sent += 1
            else:
                self.key_updates_received += 1
        elif data[0] == 4 and not sent:
            self.tickets_received += 1

    def _offer_ticket(self, ssl, _digest, identity, length, session) -> int:
        """A hostile initiator's: offer a ticket that nobody gave out."""
        self._ticket = ctypes.create_string_buffer(secrets.token_bytes(32), 32)
        made = lib.SSL_SESSION_new()
        lib.SSL_SESSION_set1_master_key(made, secrets.token_bytes(48), 48)
        lib.SSL_SESSION_set_cipher(made, lib.SSL_CIPHER_find(ssl, SUITE.to_bytes(2, "big")))
        lib.SSL_SESSION_set_protocol_version(made, TLS13)
        if self.settings.early_data:
            lib.SSL_SESSION_set_max_early_data(made, 1 << 14)
        identity[0], length[0], session[0] = ctypes.addressof(self._ticket), 32, made
        return 1

    def _judge_hello(self, ssl, alert, _argument) -> int:
        """Refuse a ClientHello that offers anything but the one carrier of R9.4."""

        def extension(kind: int) -> bytes | None:
            data, length = c_void_p(), c_size_t()
            if lib.SSL_client_hello_get0_ext(ssl, kind, byref(data), byref(length)) != 1:
                return None
            return ctypes.string_at(data, length.value)

        data = c_void_p()
        size = lib.SSL_client_hello_get0_ciphers(ssl, byref(data))
        suites = _pairs(ctypes.string_at(data, size)) - {0x00FF}  # no suite, but a signal
        offers = (
            ("hello-version", {TLS13}, _pairs((extension(43) or b"\0")[1:])),
            ("hello-group", {GROUP}, _pairs((extension(10) or b"")[2:])),
            ("hello-suite", {SUITE}, suites),
            ("hello-scheme", {SCHEME}, _pairs((extension(13) or b"")[2:])),
        )
        for check, wanted, offered in offers:
            if offered != wanted:
                listed = ", ".join(f"0x{code:04x}" for code in sorted(offered)) or "nothing"
                self.hello_refusal = (check, f"offers {listed}")
                break
        else:
            if extension(42) is not None:
                self.hello_refusal = ("hello-early-data", "offers early data")
            elif extension(41) is not None:
                self.hello_refusal = ("hello-ticket", "offers a pre-shared key")
        if self.hello_refusal:
            alert[0] = 40  # handshake_failure
            return 0
        return 1

    # The socket.

    def _flush(self) -> None:
        buffer = ctypes.create_string_buffer(1 << 16)
        while (got := lib.BIO_read(self.outgoing, buffer, len(buffer))) > 0:
            waiting = memoryview(buffer.raw[:got])
            while waiting:
                try:
                    waiting = waiting[self.sock.send(waiting) :]
                except BlockingIOError:
                    self._wait(write=True)
                except OSError as failure:
                    raise Refused("closed", "the peer closed the connection") from failure

    def _wait(self, write: bool = False) -> None:
        left = self.deadline - time.monotonic()
        try:
            if left > 0 and _ready(self.sock, write, left):
                return
        except (OSError, ValueError) as failure:
            raise Refused("closed", "the connection was closed") from failure
        raise Refused("deadline", "the time for this connection is over")

    def _fill(self, wait: bool = True) -> bool:
        """Take what the socket has; without `wait`, answer whether it had anything."""
        while True:
            try:
                data = self.sock.recv(1 << 16)
            except BlockingIOError:
                if not wait:
                    return False
                self._wait()
                continue
            except OSError as failure:
                raise Refused("closed", "the peer closed the connection") from failure
            if not data:
                raise Refused("closed", "the peer closed the connection")
            lib.BIO_write(self.incoming, data, len(data))
            return True

    def _run(self, action, *arguments, wait: bool = True) -> int:
        """Run one operation of libssl to its end, feeding it from the socket."""
        while True:
            lib.ERR_clear_error()
            result = action(self.ssl, *arguments)
            reason = lib.SSL_get_error(self.ssl, result) if result <= 0 else 0
            text = primitives.errors() if reason not in (0, _WANT_READ, _WANT_WRITE) else ""
            self._flush()
            if result > 0:
                return result
            if reason == _WANT_READ:
                if not self._fill(wait):
                    return 0
            elif reason == _ZERO_RETURN:
                raise Refused("closed", "the peer closed the connection")
            elif reason != _WANT_WRITE:
                raise Refused("carrier", text)

    # What the side does with it.

    def handshake(self) -> None:
        early = self.settings.early_data
        if early and not self.responder:
            written = c_size_t()
            lib.SSL_write_early_data(self.ssl, early, len(early), byref(written))
        try:
            self._run(lib.SSL_do_handshake)
        except Refused:
            if self.hello_refusal:
                raise Refused(*self.hello_refusal) from None
            raise
        # OpenSSL negotiates nothing that it was not configured for. This asks it what it did.
        cipher = lib.SSL_CIPHER_get_name(lib.SSL_get_current_cipher(self.ssl))
        self.negotiated = {
            "version": lib.SSL_version(self.ssl),
            "group": lib.SSL_get0_group_name(self.ssl).decode(),
            "suite": cipher.decode(),
            "resumed": bool(lib.SSL_session_reused(self.ssl)),
        }
        wanted = {
            "version": TLS13,
            "group": HONEST.groups.decode(),
            "suite": HONEST.suites.decode(),
            "resumed": False,
        }
        altered = (self.settings.groups, self.settings.suites) != (HONEST.groups, HONEST.suites)
        if self.negotiated != wanted and not altered:
            raise Refused("carrier", f"negotiated {self.negotiated}")

    def exporter(self, context: bytes) -> bytes:
        """The 48 bytes of the TLS exporter that bind a channel to this connection."""
        out = ctypes.create_string_buffer(48)
        label, size = EXPORTER_LABEL, len(EXPORTER_LABEL)
        export = lib.SSL_export_keying_material
        if export(self.ssl, out, 48, label, size, context, len(context), 1) != 1:
            raise CryptoError(f"no exporter: {primitives.errors()}")
        return out.raw

    def send(self, data: bytes) -> None:
        if data:
            self._run(lib.SSL_write, data, len(data))
            self.records_sent += (len(data) + 16383) // 16384

    def receive(self, count: int) -> bytes:
        """Exactly `count` bytes, and no byte after them."""
        out = ctypes.create_string_buffer(max(count, 1))
        have = 0
        while have < count:
            have += self._run(lib.SSL_read, byref(out, have), count - have)
        return out.raw[:count]

    def arrived(self, wait: bool = False) -> bool:
        """Whether a byte of the peer is there to be read; with `wait`, once there is one."""
        return self._run(lib.SSL_peek, ctypes.create_string_buffer(1), 1, wait=wait) > 0

    def more(self, wait: bool) -> bool:
        """Whether the peer has sent anything further; with `wait`, once it sends or closes."""
        try:
            return self.arrived(wait)
        except Refused:
            return False

    def key_update(self) -> None:
        """New traffic keys for this side, and a request that the peer renews its own."""
        if lib.SSL_key_update(self.ssl, 1) != 1:
            raise CryptoError(f"no key update: {primitives.errors()}")
        self._run(lib.SSL_do_handshake)

    def close(self) -> None:
        """Say goodbye to TLS if it listens, and close the socket. Never fails."""
        try:
            if self.ssl and self.sock.fileno() >= 0:
                self.deadline = min(self.deadline, time.monotonic() + 1)
                lib.SSL_shutdown(self.ssl)
                lib.ERR_clear_error()
                self._flush()
        except Refused:
            pass
        finally:
            self.sock.close()
