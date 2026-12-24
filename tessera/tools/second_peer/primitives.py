"""The primitives of trust suite `TS-1`, through `ctypes` over the libcrypto that Python loads.

Here are ML-DSA-65, Ed25519, SLH-DSA-SHA2-192s and SHA-384 behind the interfaces of their standards,
and what their RFCs build from them: the composite `id-MLDSA65-Ed25519-SHA512` (RFC 10073) and HKDF
(RFC 5869). Nothing here knows of TESSERA.
"""

import ctypes
import hashlib
import hmac
import secrets
from ctypes import POINTER, byref, c_char_p, c_int, c_size_t, c_uint, c_void_p

try:
    import _ssl

    # Symbols are looked up in the libraries that Python's own module is linked to, so this is the
    # very OpenSSL that Python runs with, wherever it lies.
    lib = ctypes.CDLL(_ssl.__file__)
except (ImportError, AttributeError, OSError) as failure:
    lib = None
    _why = f"no OpenSSL can be reached through Python's _ssl module: {failure}"

MLDSA65, ED25519, SLHDSA192S = b"ML-DSA-65", b"ED25519", b"SLH-DSA-SHA2-192s"
MLDSA65_PUBLIC, MLDSA65_SIGNATURE = 1952, 3309
ED25519_PUBLIC, ED25519_SIGNATURE = 32, 64
SLHDSA192S_PUBLIC, SLHDSA192S_PRIVATE, SLHDSA192S_SIGNATURE = 48, 96, 16224


class Unavailable(Exception):
    """The OpenSSL at hand lacks something that the suite needs."""


class CryptoError(Exception):
    """An operation of OpenSSL failed that does not fail on sound input."""


class _Param(ctypes.Structure):
    """OSSL_PARAM of <openssl/core.h>."""

    _fields_ = [
        ("key", c_char_p),
        ("data_type", c_uint),
        ("data", c_void_p),
        ("data_size", c_size_t),
        ("return_size", c_size_t),
    ]


_INTEGER, _OCTETS = 1, 5  # OSSL_PARAM_INTEGER, OSSL_PARAM_OCTET_STRING


def _params(**values):
    """An OSSL_PARAM array; a name's underscore is a hyphen. Keep it alive while C reads it."""
    array = (_Param * (len(values) + 1))()
    kept = []
    for slot, (name, value) in zip(array, values.items()):
        slot.key = name.replace("_", "-").encode()
        if isinstance(value, int):
            store, slot.data_type, slot.data_size = c_int(value), _INTEGER, ctypes.sizeof(c_int)
        else:
            store, slot.data_type = ctypes.create_string_buffer(value), _OCTETS
            slot.data_size = len(value)
        slot.data = ctypes.addressof(store)
        kept.append(store)
    array.kept = kept
    return array


def declare(name: str, result, *arguments) -> None:
    """State the C signature of one function, so that ctypes passes pointers whole."""
    try:
        function = getattr(lib, name)
    except AttributeError as failure:
        raise Unavailable(f"this OpenSSL has no {name}") from failure
    function.restype, function.argtypes = result, arguments


def _load() -> None:
    if lib is None:
        raise Unavailable(_why)
    pointer, size, text = c_void_p, c_size_t, c_char_p
    declare("OpenSSL_version", text, c_int)
    declare("ERR_get_error", ctypes.c_ulong)
    declare("ERR_clear_error", None)
    declare("ERR_error_string_n", None, ctypes.c_ulong, text, size)
    declare("EVP_PKEY_free", None, pointer)
    declare("EVP_PKEY_CTX_free", None, pointer)
    declare("EVP_PKEY_CTX_new_from_name", pointer, pointer, text, text)
    declare("EVP_PKEY_CTX_new_from_pkey", pointer, pointer, pointer, text)
    declare("EVP_PKEY_CTX_set_params", c_int, pointer, pointer)
    declare("EVP_PKEY_keygen_init", c_int, pointer)
    declare("EVP_PKEY_generate", c_int, pointer, POINTER(pointer))
    raw = (pointer, text, text, text, size)
    declare("EVP_PKEY_new_raw_private_key_ex", pointer, *raw)
    declare("EVP_PKEY_new_raw_public_key_ex", pointer, *raw)
    declare("EVP_PKEY_get_raw_public_key", c_int, pointer, text, POINTER(size))
    declare("EVP_PKEY_get_raw_private_key", c_int, pointer, text, POINTER(size))
    declare("EVP_SIGNATURE_fetch", pointer, pointer, text, text)
    declare("EVP_PKEY_sign_message_init", c_int, pointer, pointer, pointer)
    declare("EVP_PKEY_verify_message_init", c_int, pointer, pointer, pointer)
    declare("EVP_PKEY_sign", c_int, pointer, text, POINTER(size), text, size)
    declare("EVP_PKEY_verify", c_int, pointer, text, size, text, size)


def errors() -> str:
    """What OpenSSL has to say of the last failure of this thread; the queue is empty afterwards."""
    found = []
    while code := lib.ERR_get_error():
        text = ctypes.create_string_buffer(256)
        lib.ERR_error_string_n(code, text, len(text))
        found.append(text.value.decode("ascii", "replace"))
    return "; ".join(found) or "no reason given"


_algorithms: dict[bytes, int] = {}
_load_failure: str | None = None
try:
    _load()
except Unavailable as failure:
    _load_failure = str(failure)


def missing() -> list[str]:
    """What the suite needs and this OpenSSL lacks: empty where everything is there."""
    if _load_failure:
        return [_load_failure]
    found = []
    for name in (MLDSA65, ED25519, SLHDSA192S):
        try:
            _algorithm(name)
        except Unavailable as failure:
            found.append(str(failure))
    return found


def version() -> str:
    return lib.OpenSSL_version(0).decode()


def _algorithm(name: bytes) -> int:
    if _load_failure:
        raise Unavailable(_load_failure)
    if name not in _algorithms:
        fetched = lib.EVP_SIGNATURE_fetch(None, name, None)
        if not fetched:
            lib.ERR_clear_error()
            raise Unavailable(f"{version()} has no {name.decode()}")
        _algorithms[name] = fetched
    return _algorithms[name]


class Key:
    """An EVP_PKEY of one algorithm: a private key with its public part, or a public key alone."""

    def __init__(self, algorithm: bytes, handle: int | None):
        if not handle:
            raise CryptoError(f"no {algorithm.decode()} key: {errors()}")
        self.algorithm, self.handle = algorithm, handle

    def __del__(self):
        if getattr(self, "handle", None):
            lib.EVP_PKEY_free(self.handle)

    @classmethod
    def private(cls, algorithm: bytes, raw: bytes) -> "Key":
        _algorithm(algorithm)
        make = lib.EVP_PKEY_new_raw_private_key_ex
        return cls(algorithm, make(None, algorithm, None, raw, len(raw)))

    @classmethod
    def public(cls, algorithm: bytes, raw: bytes) -> "Key":
        _algorithm(algorithm)
        make = lib.EVP_PKEY_new_raw_public_key_ex
        return cls(algorithm, make(None, algorithm, None, raw, len(raw)))

    @classmethod
    def generate(cls, algorithm: bytes, seed: bytes | None = None) -> "Key":
        """A new key pair: from OpenSSL's own random source, or the one that `seed` gives."""
        _algorithm(algorithm)
        context, handle = lib.EVP_PKEY_CTX_new_from_name(None, algorithm, None), c_void_p()
        params = _params(seed=seed) if seed else _params()
        try:
            if (
                lib.EVP_PKEY_keygen_init(context) == 1
                and lib.EVP_PKEY_CTX_set_params(context, params) == 1
            ):
                lib.EVP_PKEY_generate(context, byref(handle))
            return cls(algorithm, handle.value)
        finally:
            lib.EVP_PKEY_CTX_free(context)

    def _raw(self, read) -> bytes:
        size = c_size_t()
        if read(self.handle, None, byref(size)) != 1:
            raise CryptoError(f"the key gives no bytes: {errors()}")
        out = ctypes.create_string_buffer(size.value)
        if read(self.handle, out, byref(size)) != 1:
            raise CryptoError(f"the key gives no bytes: {errors()}")
        return out.raw[: size.value]

    def public_bytes(self) -> bytes:
        return self._raw(lib.EVP_PKEY_get_raw_public_key)

    def private_bytes(self) -> bytes:
        return self._raw(lib.EVP_PKEY_get_raw_private_key)

    def _begin(self, start, context: bytes | None, **more) -> tuple[int, object]:
        """An EVP_PKEY_CTX over a whole message, with the scheme's context string if it has one."""
        params = _params(**more) if context is None else _params(context_string=context, **more)
        handle = lib.EVP_PKEY_CTX_new_from_pkey(None, self.handle, None)
        if not handle or start(handle, _algorithm(self.algorithm), params) != 1:
            lib.EVP_PKEY_CTX_free(handle)
            raise CryptoError(f"{self.algorithm.decode()} does not start: {errors()}")
        return handle, params

    def sign(self, message: bytes, context: bytes | None = None, deterministic=False) -> bytes:
        """A signature of `message`. `context` is None for Ed25519, which has no context string."""
        more = {"deterministic": 1} if deterministic else {}
        handle, _kept = self._begin(lib.EVP_PKEY_sign_message_init, context, **more)
        try:
            size = c_size_t()
            if lib.EVP_PKEY_sign(handle, None, byref(size), message, len(message)) == 1:
                out = ctypes.create_string_buffer(size.value)
                if lib.EVP_PKEY_sign(handle, out, byref(size), message, len(message)) == 1:
                    return out.raw[: size.value]
            raise CryptoError(f"{self.algorithm.decode()} does not sign: {errors()}")
        finally:
            lib.EVP_PKEY_CTX_free(handle)

    def verifies(self, message: bytes, signature: bytes, context: bytes | None = None) -> bool:
        handle, _kept = self._begin(lib.EVP_PKEY_verify_message_init, context)
        try:
            length = len(message)
            good = lib.EVP_PKEY_verify(handle, signature, len(signature), message, length) == 1
            lib.ERR_clear_error()
            return good
        finally:
            lib.EVP_PKEY_CTX_free(handle)


# The composite signature: id-MLDSA65-Ed25519-SHA512 of RFC 10073.

COMPOSITE_PUBLIC = MLDSA65_PUBLIC + ED25519_PUBLIC
COMPOSITE_PRIVATE = 32 + 32  # the seed of ML-DSA-65, then the private key of Ed25519
COMPOSITE_SIGNATURE = MLDSA65_SIGNATURE + ED25519_SIGNATURE
_PREFIX = b"CompositeAlgorithmSignatures2025"
_LABEL = b"COMPSIG-MLDSA65-Ed25519-SHA512"


def _representative(message: bytes, context: bytes, prehash=hashlib.sha512) -> bytes:
    """M' of RFC 10073: what both components sign. The message is hashed here, with SHA-512."""
    if len(context) > 255:
        raise CryptoError("a context string of more than 255 bytes")
    length = bytes([len(context)])
    return _PREFIX + _LABEL + length + context + prehash(message).digest()


class CompositeKey:
    """A key pair of the composite, kept as the 64 bytes that RFC 10073 serializes."""

    def __init__(self, raw: bytes):
        if len(raw) != COMPOSITE_PRIVATE:
            raise CryptoError("a composite private key has 64 bytes")
        self.raw = raw
        self._mldsa = Key.generate(MLDSA65, raw[:32])
        self._ed25519 = Key.private(ED25519, raw[32:])
        self.public = self._mldsa.public_bytes() + self._ed25519.public_bytes()

    @classmethod
    def generate(cls) -> "CompositeKey":
        return cls(secrets.token_bytes(COMPOSITE_PRIVATE))

    def sign(self, message: bytes, context: bytes, prehash=hashlib.sha512) -> bytes:
        """The composite signature. Only a hostile side names another `prehash`."""
        both = _representative(message, context, prehash)
        return self._mldsa.sign(both, _LABEL) + self._ed25519.sign(both)


def composite_verifies(public: bytes, message: bytes, signature: bytes, context: bytes) -> bool:
    """Whether both components verify. Both are checked, whatever the first one says."""
    if len(public) != COMPOSITE_PUBLIC or len(signature) != COMPOSITE_SIGNATURE:
        return False
    both = _representative(message, context)
    try:
        mldsa = Key.public(MLDSA65, public[:MLDSA65_PUBLIC])
        ed25519 = Key.public(ED25519, public[MLDSA65_PUBLIC:])
    except CryptoError:
        return False
    first = mldsa.verifies(both, signature[:MLDSA65_SIGNATURE], _LABEL)
    second = ed25519.verifies(both, signature[MLDSA65_SIGNATURE:])
    return first and second


def root_verifies(public: bytes, message: bytes, signature: bytes, context: bytes) -> bool:
    """Whether SLH-DSA-SHA2-192s verifies, as the trust root signs: pure, with a context."""
    if len(public) != SLHDSA192S_PUBLIC or len(signature) != SLHDSA192S_SIGNATURE:
        return False
    return Key.public(SLHDSA192S, public).verifies(message, signature, context)


# Hashes and what is built from them. hashlib and hmac run in the same libcrypto.


def sha384(data: bytes) -> bytes:
    return hashlib.sha384(data).digest()


def hmac_sha384(key: bytes, data: bytes) -> bytes:
    return hmac.digest(key, data, "sha384")


def hkdf_extract(salt: bytes, material: bytes) -> bytes:
    """HKDF-Extract of RFC 5869, over HMAC with SHA-384."""
    return hmac_sha384(salt, material)


def hkdf_expand(key: bytes, info: bytes, length: int) -> bytes:
    """HKDF-Expand of RFC 5869, over HMAC with SHA-384."""
    if length > 255 * 48:
        raise CryptoError("HKDF gives at most 255 blocks")
    block, out = b"", b""
    for counter in range(1, (length + 47) // 48 + 1):
        block = hmac_sha384(key, block + info + bytes([counter]))
        out += block
    return out[:length]


def same_bytes(one: bytes, other: bytes) -> bool:
    """Equality in a time that does not tell where two byte strings of one length differ."""
    return hmac.compare_digest(one, other)
