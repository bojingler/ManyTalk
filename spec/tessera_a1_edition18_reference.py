#!/usr/bin/env python3
"""TESSERA reproducibility part (Appendix A.1), edition 18, published with profile P0-default-24.

Reference encoder, decoder, assembler, interpreter and vector generator.
It is the executable form of the rules in TESSERA-A1-edition-18.txt and
exists so that every vector in that document can be regenerated and checked.

    python3 tessera_a1_edition18_reference.py selftest
    python3 tessera_a1_edition18_reference.py json  > vectors.json
    python3 tessera_a1_edition18_reference.py md    > vectors.md

Only the Python standard library is used.
"""
import hashlib
import hmac
import json
import sys

# The profile version this edition is published with. It is the profile field of
# the channel context (R9.4), so the TS-CHCTX-01 vector is the live context.
EDITION = 18
PROFILE = "P0-default-24"

# Values of that profile's sizing part which the transition charge of R5.5 uses.
DEPENDENCY_CHARGE = 32
EFFECT_CHARGE = 128

# The opening bound of that profile's sizing part: the longest opening message of
# a secure channel (R9.4), in bytes, not counting its four-byte length.
OPENING_BOUND = 128 * 1024

# R1. No array or map stands deeper than NEST_BOUND, counting the outermost as 1, and a bignum's byte
# string holds at most BIGNUM_BYTES, which is every integer of R2. Python recurses once for each level, in Python and not in C.
NEST_BOUND = 4096
BIGNUM_BYTES = 512
sys.setrecursionlimit(max(sys.getrecursionlimit(), 4 * NEST_BOUND + 1000))

# --------------------------------------------------------------------------
# R1. TCE-1: a deterministic subset of CBOR (RFC 8949)
# --------------------------------------------------------------------------


def _head(major, n):
    if n < 24:
        return bytes([major << 5 | n])
    for ai, size in ((24, 1), (25, 2), (26, 4), (27, 8)):
        if n < 1 << (8 * size):
            return bytes([major << 5 | ai]) + n.to_bytes(size, "big")
    raise ValueError("length or integer too large for a CBOR head")


def enc(x, _depth=0):
    """Canonical TCE-1 bytes of x. Refuses a value that R1 bounds out."""
    if x is None:
        return b"\xf6"
    if x is False:
        return b"\xf4"
    if x is True:
        return b"\xf5"
    if isinstance(x, int):
        if 0 <= x < 1 << 64:
            return _head(0, x)
        if -(1 << 64) <= x < 0:
            return _head(1, -1 - x)
        tag, m = (2, x) if x > 0 else (3, -1 - x)
        b = m.to_bytes((m.bit_length() + 7) // 8, "big")
        if len(b) > BIGNUM_BYTES:
            raise ValueError("bignum longer than R1 allows")
        return _head(6, tag) + _head(2, len(b)) + b
    if isinstance(x, (bytes, bytearray)):
        return _head(2, len(x)) + bytes(x)
    if isinstance(x, (list, tuple, dict)) and _depth + 1 > NEST_BOUND:
        raise ValueError("nested deeper than R1 allows")
    if isinstance(x, (list, tuple)):
        return _head(4, len(x)) + b"".join([enc(e, _depth + 1) for e in x])
    if isinstance(x, dict):
        keys = sorted(x)
        if not all(isinstance(k, int) and not isinstance(k, bool) and k >= 0 for k in keys):
            raise TypeError("map keys must be unsigned integers")
        return _head(5, len(keys)) + b"".join([enc(k, _depth + 1) + enc(x[k], _depth + 1) for k in keys])
    raise TypeError(f"not a TCE-1 value: {type(x).__name__}")


def _dec(b, i, depth=0):
    if i >= len(b):
        raise ValueError("truncated")
    major, ai = b[i] >> 5, b[i] & 31
    i += 1
    if major == 7:
        if ai in (20, 21, 22):
            return (False, True, None)[ai - 20], i
        raise ValueError("simple value or float not allowed")
    if ai < 24:
        n = ai
    elif ai <= 27:
        size = 1 << (ai - 24)
        if i + size > len(b):
            raise ValueError("truncated")
        n = int.from_bytes(b[i:i + size], "big")
        i += size
    else:
        raise ValueError("indefinite length or reserved head")
    if major == 0:
        return n, i
    if major == 1:
        return -1 - n, i
    if major == 2:
        if i + n > len(b):
            raise ValueError("truncated")
        return bytes(b[i:i + n]), i + n
    if major == 3:
        raise ValueError("text string not allowed")
    if major in (4, 5) and depth + 1 > NEST_BOUND:
        raise ValueError("nested deeper than R1 allows")
    if major == 4:
        out = []
        for _ in range(n):
            v, i = _dec(b, i, depth + 1)
            out.append(v)
        return out, i
    if major == 5:
        d = {}
        for _ in range(n):
            k, i = _dec(b, i, depth + 1)
            v, i = _dec(b, i, depth + 1)
            if isinstance(k, bool) or not isinstance(k, int) or k < 0 or k in d:
                raise ValueError("bad or repeated map key")
            d[k] = v
        return d, i
    if n not in (2, 3):
        raise ValueError("tag not allowed")
    v, i = _dec(b, i)
    if not isinstance(v, bytes):
        raise ValueError("bignum content must be a byte string")
    if len(v) > BIGNUM_BYTES:
        raise ValueError("bignum longer than R1 allows")
    m = int.from_bytes(v, "big")
    return (m if n == 2 else -1 - m), i


def dec(b):
    """Decode canonical TCE-1 bytes; reject anything that is not canonical."""
    v, i = _dec(bytes(b), 0)
    if i != len(b):
        raise ValueError("trailing bytes")
    if enc(v) != bytes(b):
        raise ValueError("not canonical")
    return v


def H(b):
    """Suite digest: SHA-384, 48 bytes."""
    return hashlib.sha384(b).digest()


def C(b):
    """Checksum: the first 16 bytes of SHA-384."""
    return H(b)[:16]


# --------------------------------------------------------------------------
# R2. Values
# --------------------------------------------------------------------------
INT_LIMIT = 1 << 4096


# R9.5. The enrollment secret and the code of an enrollment request.
ESEC_SALT = b"TESSERA-TS1:enroll-secret"


def hkdf(hashname, salt, ikm, info, length):
    """HKDF of RFC 5869: extract, then expand to `length` bytes."""
    size = hashlib.new(hashname).digest_size
    prk = hmac.new(salt if salt else bytes(size), ikm, hashname).digest()
    okm, block, i = b"", b"", 1
    while len(okm) < length:
        block = hmac.new(prk, block + info + bytes([i]), hashname).digest()
        okm += block
        i += 1
    return okm[:length]


def enrollment_secret(master, esec):
    """The enrollment secret of the machine and provisioning number that the record ESEC names."""
    return hkdf("sha384", ESEC_SALT, master, enc(esec), 48)


def enrollment_code(secret, tbs):
    """HMAC-SHA-384 (RFC 2104) of the canonical bytes of an ENROLL or a ROTATE record, 48 bytes."""
    return hmac.new(secret, tbs, "sha384").digest()


def Char(cp): return [1, cp]
def Str(s): return [2, s.encode() if isinstance(s, str) else bytes(s)]
def Sym(s): return [3, s.encode() if isinstance(s, str) else bytes(s)]
def Bytes(b): return [4, bytes(b)]
def Tup(*vs): return [5, list(vs)]
def SRef(oid): return [6, oid]
def QRef(t, oid): return [7, t, oid]
def VRef(t, oid, rev): return [8, t, oid, rev]
def Block(code_id, captured=()): return [9, code_id, list(captured)]


def oid(n):
    return n.to_bytes(16, "big")


# --------------------------------------------------------------------------
# R3, R4. Objects, code, classes, manifests
# --------------------------------------------------------------------------
T_OBJ, T_CODE, T_MANIFEST, T_CLASS = 1, 2, 3, 4
T_KEY, T_BIND, T_QUERY, T_SKEY = 10, 11, 12, 13
T_RES, T_REJ, T_RCPT = 20, 21, 22
T_CMP, T_OBS, T_OBX, T_JREG = 30, 31, 32, 33
T_ISSUER, T_MCRED, T_FLOOR, T_STMT, T_CHCTX, T_CHPROOF = 41, 42, 43, 44, 45, 46
T_ENROLL, T_ESEC, T_ROTATE = 47, 48, 49


def obj(oid_, class_oid, shape, immutable, fmt, named, indexed):
    return [T_OBJ, oid_, class_oid, shape, 1 if immutable else 0, fmt, dict(named), indexed]


OPS = {
    "pushSelf": (0x01, ""), "pushNil": (0x02, ""), "pushTrue": (0x03, ""), "pushFalse": (0x04, ""),
    "pushInt8": (0x05, "b"), "pushLiteral": (0x06, "H"), "pushTemp": (0x07, "B"),
    "storeTemp": (0x08, "B"), "popIntoTemp": (0x09, "B"), "pushField": (0x0A, "H"),
    "storeField": (0x0B, "H"), "popIntoField": (0x0C, "H"), "pushOuterTemp": (0x0D, "BB"),
    "storeOuterTemp": (0x0E, "BB"), "popIntoOuterTemp": (0x0F, "BB"), "pop": (0x10, ""),
    "dup": (0x11, ""), "pushGlobal": (0x12, "H"), "pushNewArray": (0x13, "B"),
    "pushClosure": (0x14, "H"), "send": (0x20, "HB"), "superSend": (0x21, "HB"),
    "returnTop": (0x28, ""), "blockReturnTop": (0x29, ""), "returnSelf": (0x2A, ""),
    "jump": (0x30, "h"), "jumpIfTrue": (0x31, "h"), "jumpIfFalse": (0x32, "h"),
}
BY_OPCODE = {v[0]: (k, v[1]) for k, v in OPS.items()}
WIDTH = {"b": 1, "B": 1, "h": 2, "H": 2}


def asm(lines):
    """Assemble [(op, operand...)] with ('label', name) pseudo-instructions."""
    pos, labels, size = 0, {}, []
    for ln in lines:
        if ln[0] == "label":
            labels[ln[1]] = pos
            size.append(0)
        else:
            n = 1 + sum(WIDTH[c] for c in OPS[ln[0]][1])
            size.append(n)
            pos += n
    out, pos = bytearray(), 0
    for ln, n in zip(lines, size):
        if ln[0] == "label":
            continue
        code, fmt = OPS[ln[0]]
        out.append(code)
        pos += n
        for c, arg in zip(fmt, ln[1:]):
            if c == "h":
                arg = labels[arg] - pos if isinstance(arg, str) else arg
            out += arg.to_bytes(WIDTH[c], "big", signed=c in "bh")
    return bytes(out)


def disasm(code):
    i, out = 0, []
    while i < len(code):
        name, fmt = BY_OPCODE[code[i]]
        at, i = i, i + 1
        args = []
        for c in fmt:
            args.append(int.from_bytes(code[i:i + WIDTH[c]], "big", signed=c in "bh"))
            i += WIDTH[c]
        out.append((at, name, args))
    return out


def code_record(kind, nargs, ntemps, prim, selector, literals, bytecodes):
    return [T_CODE, 1, kind, nargs, ntemps, prim, selector, list(literals), bytecodes]


def code_identity(rec):
    return H(enc(rec))


# --------------------------------------------------------------------------
# R5. TIS-1 reference interpreter (the part the vectors exercise)
# --------------------------------------------------------------------------


class Abort(Exception):
    def __init__(self, reason, detail):
        self.reason, self.detail = reason, detail


class LimitExceeded(Exception):
    pass


class _NonLocal(Exception):
    def __init__(self, home, value):
        self.home, self.value = home, value


class Symbol:
    def __init__(self, b): self.b = b
    def __eq__(self, o): return isinstance(o, Symbol) and o.b == self.b
    def __hash__(self): return hash(self.b)


class Obj:
    def __init__(self, cls, fields=None, indexed=None):
        self.cls, self.fields, self.indexed = cls, dict(fields or {}), indexed


class ClassObj:
    def __init__(self, name, sup=None):
        self.name, self.sup, self.methods, self.class_methods = name, sup, {}, {}


class Closure:
    def __init__(self, code, outer): self.code, self.outer = code, outer


class Act:
    def __init__(self, code, receiver, args, outer=None, home=None, cls=None):
        self.code, self.receiver, self.outer, self.cls = code, receiver, outer, cls
        self.home = home or self
        self.temps = list(args) + [None] * (code[4] - len(args))
        self.stack, self.alive = [], True


def limbs(n):
    return max(1, (abs(n).bit_length() + 63) // 64)


class VM:
    WORK_BOUND, DEPTH_BOUND = 1_000_000, 4096

    def __init__(self):
        self.work, self.depth, self.classes, self.codes = 0, 0, {}, {}

    def define(self, name, sup=None):
        self.classes[name] = ClassObj(name, self.classes.get(sup))
        return self.classes[name]

    def add_code(self, rec):
        self.codes[code_identity(rec)] = rec
        return rec

    def tick(self, n=1):
        self.work += n
        if self.work > self.WORK_BOUND:
            raise LimitExceeded("turnWork")

    def class_of(self, v):
        if isinstance(v, bool) or v is None:
            return self.classes[{None: "UndefinedObject", True: "True", False: "False"}[v]]
        if isinstance(v, int): return self.classes["Integer"]
        if isinstance(v, Symbol): return self.classes["Symbol"]
        if isinstance(v, Closure): return self.classes["BlockClosure"]
        return v.cls

    def lookup(self, receiver, selector, start=None):
        if isinstance(receiver, ClassObj) and start is None:
            c = receiver
            while c is not None:
                if selector in c.class_methods: return c.class_methods[selector], c
                c = c.sup
            return None, None
        c = start or self.class_of(receiver)
        while c is not None:
            if selector in c.methods: return c.methods[selector], c
            c = c.sup
        return None, None

    def literal(self, v):
        if isinstance(v, list) and v[0] == 3: return Symbol(v[1])
        return v

    def primitive(self, n, rcv, args):
        """Return (True, result) on success, (False, None) on failure."""
        a = args[0] if args else None
        both = isinstance(rcv, int) and not isinstance(rcv, bool) and isinstance(a, int) and not isinstance(a, bool)
        if 1 <= n <= 15:
            if not both: return False, None
            la, lb = limbs(rcv), limbs(a)
            self.tick(la * lb - 1 if n in (3, 4, 5, 6, 7) else max(la, lb) - 1)
            if n in (4, 5, 6, 7) and a == 0: return False, None
            if n == 6: r = abs(rcv) // abs(a) * (1 if (rcv < 0) == (a < 0) else -1)
            elif n == 7: r = rcv - a * (abs(rcv) // abs(a) * (1 if (rcv < 0) == (a < 0) else -1))
            else:
                r = {1: lambda: rcv + a, 2: lambda: rcv - a, 3: lambda: rcv * a, 4: lambda: rcv // a,
                     5: lambda: rcv % a, 8: lambda: rcv & a, 9: lambda: rcv | a, 10: lambda: rcv ^ a,
                     12: lambda: rcv < a, 13: lambda: rcv > a, 14: lambda: rcv <= a, 15: lambda: rcv >= a}.get(n)
                if r is None: return False, None
                r = r()
            if not isinstance(r, bool) and abs(r) >= INT_LIMIT: return False, None
            return True, r
        if n in (16, 17):
            if both: self.tick(max(limbs(rcv), limbs(a)) - 1)
            return True, (both and rcv == a) == (n == 16)
        if n == 20: return True, (rcv == a) if isinstance(rcv, (int, Symbol, type(None))) else rcv is a
        if 60 <= n <= 63:
            if not isinstance(rcv, Closure) or rcv.code[3] != n - 60: return False, None
            act = Act(rcv.code, rcv.outer.receiver, args, outer=rcv.outer, home=rcv.outer.home)
            return True, self.run(act)
        if n == 84:
            raise Abort("ApplicationFailure", a)
        return False, None

    def send(self, rcv, selector, args, start=None):
        code, cls = self.lookup(rcv, selector, start)
        if code is None:
            raise Abort("ApplicationFailure", ("doesNotUnderstand", selector.b))
        if code[5]:
            ok, r = self.primitive(code[5], rcv, args)
            if ok: return r
            if not code[8]:
                raise Abort("ApplicationFailure", ("primitiveFailed", code[5]))
        return self.run(Act(code, rcv, args, cls=cls))

    def run(self, act):
        self.depth += 1
        if self.depth > self.DEPTH_BOUND:
            raise LimitExceeded("turnWork")
        try:
            return self._run(act)
        except _NonLocal as nl:
            if nl.home is act: return nl.value
            raise
        finally:
            act.alive = False
            self.depth -= 1

    def _run(self, act):
        code, lits, st, pc = act.code[8], act.code[7], act.stack, 0
        while True:
            name, fmt = BY_OPCODE[code[pc]]
            pc += 1
            args = []
            for c in fmt:
                args.append(int.from_bytes(code[pc:pc + WIDTH[c]], "big", signed=c in "bh"))
                pc += WIDTH[c]
            self.tick()
            if name == "pushSelf": st.append(act.receiver)
            elif name == "pushNil": st.append(None)
            elif name == "pushTrue": st.append(True)
            elif name == "pushFalse": st.append(False)
            elif name == "pushInt8": st.append(args[0])
            elif name == "pushLiteral": st.append(self.literal(lits[args[0]]))
            elif name == "pushTemp": st.append(act.temps[args[0]])
            elif name == "storeTemp": act.temps[args[0]] = st[-1]
            elif name == "popIntoTemp": act.temps[args[0]] = st.pop()
            elif name == "pushField": st.append(act.receiver.fields[args[0]])
            elif name == "storeField": act.receiver.fields[args[0]] = st[-1]
            elif name == "popIntoField": act.receiver.fields[args[0]] = st.pop()
            elif name in ("pushOuterTemp", "storeOuterTemp", "popIntoOuterTemp"):
                o = act
                for _ in range(args[0]): o = o.outer
                if name == "pushOuterTemp": st.append(o.temps[args[1]])
                elif name == "storeOuterTemp": o.temps[args[1]] = st[-1]
                else: o.temps[args[1]] = st.pop()
            elif name == "pop": st.pop()
            elif name == "dup": st.append(st[-1])
            elif name == "pushGlobal": st.append(self.classes[lits[args[0]][1].decode()])
            elif name == "pushNewArray":
                items = [st.pop() for _ in range(args[0])][::-1]
                st.append(Obj(self.classes["Array"], indexed=items))
            elif name == "pushClosure": st.append(Closure(self.codes[lits[args[0]][1]], act))
            elif name in ("send", "superSend"):
                sargs = [st.pop() for _ in range(args[1])][::-1]
                rcv = st.pop()
                start = act.home.cls.sup if name == "superSend" else None
                st.append(self.send(rcv, Symbol(lits[args[0]][1]), sargs, start))
            elif name == "returnTop":
                if act.home is act: return st.pop()
                if not act.home.alive: raise Abort("ApplicationFailure", ("cannotReturn",))
                raise _NonLocal(act.home, st.pop())
            elif name == "blockReturnTop": return st.pop()
            elif name == "returnSelf":
                if act.home is act: return act.receiver
                if not act.home.alive: raise Abort("ApplicationFailure", ("cannotReturn",))
                raise _NonLocal(act.home, act.home.receiver)
            elif name == "jump": pc += args[0]
            else:
                v = st.pop()
                if not isinstance(v, bool): raise Abort("ApplicationFailure", ("mustBeBoolean",))
                if v == (name == "jumpIfTrue"): pc += args[0]


def kernel():
    vm = VM()
    for n in ("Object", "UndefinedObject", "True", "False", "Integer", "Symbol", "BlockClosure", "Array"):
        vm.define(n, None if n == "Object" else "Object")
    sels = {1: "+", 2: "-", 3: "*", 4: "//", 5: "\\\\", 6: "quo:", 7: "rem:", 8: "bitAnd:", 9: "bitOr:",
            10: "bitXor:", 12: "<", 13: ">", 14: "<=", 15: ">=", 16: "=", 17: "~="}
    for p, s in sels.items():
        vm.classes["Integer"].methods[Symbol(s.encode())] = code_record(0, 1, 1, p, Sym(s), [], b"")
    vm.classes["Object"].methods[Symbol(b"==")] = code_record(0, 1, 1, 20, Sym("=="), [], b"")
    for i, s in enumerate(("value", "value:", "value:value:", "value:value:value:")):
        vm.classes["BlockClosure"].methods[Symbol(s.encode())] = code_record(0, i, i, 60 + i, Sym(s), [], b"")
    t = vm.define("Tessera", "Object")
    t.class_methods[Symbol(b"fail:")] = code_record(0, 1, 1, 84, Sym("fail:"), [], b"")
    return vm


# --------------------------------------------------------------------------
# Vectors
# --------------------------------------------------------------------------
VECTORS = []


def vec(vid, title, value=None, raw=None, **extra):
    b = enc(value) if raw is None else raw
    v = {"id": vid, "title": title, "hex": b.hex(), "sha384": H(b).hex()}
    v.update({k: (x.hex() if isinstance(x, bytes) else x) for k, x in extra.items()})
    VECTORS.append(v)
    return b


def build():
    VECTORS.clear()
    # ---- TCE-1 primitives
    for i, (x, t) in enumerate([
            (0, "integer 0"), (23, "integer 23"), (24, "integer 24"), (-1, "integer -1"),
            ((1 << 64) - 1, "largest head integer"), (1 << 64, "smallest positive bignum"),
            (-(1 << 64), "most negative head integer"), (-(1 << 64) - 1, "first negative bignum"),
            (None, "nil"), (False, "false"), (True, "true"), (b"", "empty byte string"),
            ([1, [2, 3]], "nested array"), ({3: 4, 1: 2}, "map, keys given out of order"),
            ((1 << 4096) - 1, "largest bignum: 2^4096 - 1, 512 bytes")], 1):
        vec(f"TCE-{i:02d}", t, x)
    deep = b"\x81" * (NEST_BOUND - 1) + b"\x80"
    VECTORS.append({"id": "TCE-16", "title": "arrays nested 4,096 deep, the deepest that a decoder accepts",
                    "unit": "81", "count": NEST_BOUND - 1, "last": "80", "length": len(deep), "sha384": H(deep).hex()})
    for i, (h, why) in enumerate([
            ("1817", "integer 23 in a one-byte head"), ("a203040102", "map keys out of order"),
            ("6161", "text string"), ("f93c00", "float"), ("9f01ff", "indefinite-length array"),
            ("c24101", "bignum that fits a head"), ("c2420001", "bignum with a leading zero"),
            ("a201020103", "repeated map key"), ("c101", "tag other than 2 or 3"), ("0000", "trailing bytes"),
            ("c2590201" + "01" + "00" * BIGNUM_BYTES, "bignum of 513 bytes: 2^4096, one past the largest integer")], 1):
        try:
            dec(bytes.fromhex(h))
            raise SystemExit(f"decoder accepted non-canonical input {h}")
        except ValueError:
            VECTORS.append({"id": f"TCE-BAD-{i:02d}", "title": why, "hex": h, "must": "reject"})
    too_deep = b"\x81" * NEST_BOUND + b"\x80"
    try:
        dec(too_deep)
        raise SystemExit("decoder accepted input nested past the bound")
    except ValueError:
        VECTORS.append({"id": "TCE-BAD-12", "title": "arrays nested 4,097 deep, one past the bound",
                        "unit": "81", "count": NEST_BOUND, "last": "80", "length": len(too_deep), "must": "reject"})

    # ---- values
    o1, o2, ocls = oid(0x0A0000000000000000000000000001), oid(0x0A0000000000000000000000000002), oid(0x0C01)
    for i, (x, t) in enumerate([
            (Char(0x41), "Character A"), (Str("hi"), "String"), (Sym("count"), "Symbol"),
            (Bytes(b"\x00\xff"), "ByteArray"), (Tup(1, Sym("a"), None), "Tuple"), (SRef(o1), "stored reference"),
            (QRef(1, o1), "qualified reference"), (VRef(1, o1, 42), "version reference")], 1):
        vec(f"VAL-{i:02d}", t, x)

    # ---- objects
    stock = obj(o1, ocls, 1, False, 0, {1: 1, 2: SRef(o2)}, None)
    b = vec("OBJ-01", "mutable object, two named fields, one a stored reference", stock)
    obj1_bytes = b
    VECTORS[-1]["checksum"] = C(b).hex()
    b = vec("OBJ-02", "deeply immutable byte object", obj(o2, oid(0x0C02), 1, True, 2, {}, b"EUR"))
    VECTORS[-1]["checksum"] = C(b).hex()
    b = vec("OBJ-03", "indexable object with three slots", obj(oid(0x0A03), oid(0x0C03), 1, False, 1, {}, [1, None, Sym("x")]))
    VECTORS[-1]["checksum"] = C(b).hex()

    # ---- code
    reserve = code_record(0, 0, 0, 0, Sym("reserveOneOrFail"),
                          [Sym(">"), Sym("Tessera"), Sym("outOfStock"), Sym("fail:"), Sym("-")],
                          asm([("pushField", 1), ("pushInt8", 0), ("send", 0, 1), ("jumpIfTrue", "ok"),
                               ("pushGlobal", 1), ("pushLiteral", 2), ("send", 3, 1), ("returnTop",),
                               ("label", "ok"), ("pushField", 1), ("pushInt8", 1), ("send", 4, 1),
                               ("storeField", 1), ("returnTop",)]))
    vec("CODE-01", "method reserveOneOrFail", reserve, identity=code_identity(reserve),
        listing=[f"{a:3d} {n} {' '.join(map(str, g))}".rstrip() for a, n, g in disasm(reserve[8])])
    sum_to = code_record(0, 1, 3, 0, Sym("sumTo:"), [Sym("<="), Sym("+")],
                         asm([("pushInt8", 0), ("popIntoTemp", 1), ("pushInt8", 1), ("popIntoTemp", 2),
                              ("label", "top"), ("pushTemp", 2), ("pushTemp", 0), ("send", 0, 1),
                              ("jumpIfFalse", "end"), ("pushTemp", 1), ("pushTemp", 2), ("send", 1, 1),
                              ("popIntoTemp", 1), ("pushTemp", 2), ("pushInt8", 1), ("send", 1, 1),
                              ("popIntoTemp", 2), ("jump", "top"), ("label", "end"), ("pushTemp", 1), ("returnTop",)]))
    vec("CODE-02", "method sumTo: with a backward jump", sum_to, identity=code_identity(sum_to))
    blk = code_record(1, 1, 1, 0, None, [Sym("+")],
                      asm([("pushTemp", 0), ("pushOuterTemp", 1, 0), ("send", 0, 1), ("blockReturnTop",)]))
    add_with = code_record(0, 1, 1, 0, Sym("addWith:"), [Block(code_identity(blk)), Sym("value:")],
                           asm([("pushClosure", 0), ("pushInt8", 5), ("send", 1, 1), ("returnTop",)]))
    vec("CODE-03", "block [:x | x + n]", blk, identity=code_identity(blk))
    vec("CODE-04", "method addWith: that creates and calls the block", add_with, identity=code_identity(add_with))
    big = code_record(0, 0, 0, 0, Sym("big"), [1 << 64, Sym("*")],
                      asm([("pushLiteral", 0), ("pushLiteral", 0), ("send", 1, 1), ("returnTop",)]))
    vec("CODE-05", "method with a bignum literal", big, identity=code_identity(big))
    vec("CLASS-01", "class Stock: two fields, one method", [T_CLASS, b"Stock", None, 1, 0, [1, 2],
        [[b"reserveOneOrFail", code_identity(reserve)]], []])
    man = [T_MANIFEST, sorted([[oid(0x0C10 + i), C(enc(c))] for i, c in enumerate((reserve, sum_to, blk, add_with, big))])]
    mb = vec("MAN-01", "manifest of the five code records above", man)
    manifest_id = H(mb)
    VECTORS[-1]["identity"] = manifest_id.hex()

    # ---- execution
    def run(title, vid, code, receiver_fields, args, extra_codes=()):
        vm = kernel()
        cls = vm.define("Stock", "Object")
        for c in (code,) + tuple(extra_codes):
            vm.add_code(c)
        cls.methods[Symbol(code[6][1])] = code
        rcv = Obj(cls, receiver_fields)
        try:
            r = vm.send(rcv, Symbol(code[6][1]), list(args))
            outcome = {"result": r if not isinstance(r, int) or abs(r) < 1 << 53 else str(r)}
        except Abort as a:
            d = a.detail
            outcome = {"rejected": a.reason, "detail": d.b.decode() if isinstance(d, Symbol) else d}
        VECTORS.append({"id": vid, "title": title, "code": code_identity(code).hex(), "fields_before": receiver_fields,
                        "args": list(args), **outcome, "fields_after": rcv.fields, "work": vm.work})
    run("reserveOneOrFail with count = 1", "EXE-01", reserve, {1: 1}, [])
    run("reserveOneOrFail with count = 0", "EXE-02", reserve, {1: 0}, [])
    run("sumTo: 10", "EXE-03", sum_to, {}, [10])
    run("addWith: 37", "EXE-04", add_with, {}, [37], (blk,))
    run("2^64 * 2^64", "EXE-05", big, {}, [])

    # ---- key, binding, query
    key = [T_KEY, 1, 7, b"caller-A", 1001, b"\x00\x01"]
    kb = vec("KEY-01", "request key", key)
    op_blk = code_record(1, 0, 1, 0, None, [Sym("reserveOneOrFail")],
                         asm([("pushTemp", 0), ("send", 0, 0), ("blockReturnTop",)]))
    op_blk2 = code_record(1, 0, 1, 0, None, [Sym("reserveOneOrFail")],
                          asm([("pushTemp", 0), ("send", 0, 0), ("dup",), ("pop",), ("blockReturnTop",)]))

    def declared(*entries):
        """Declared dependencies (R6): [kind, reference], kind 1 read, 2 test, in order of the reference's bytes."""
        assert len({enc(r) for _, r in entries}) == len(entries)
        return [[k, r] for k, r in sorted(entries, key=lambda e: enc(e[1]))]

    def bind(receiver, op, args, pre=(), deps=()):
        return [T_BIND, receiver, op, list(args), list(pre), list(deps)]
    base = bind(QRef(1, o1), [2, Block(code_identity(op_blk), [QRef(1, o1)])], [])
    bb = vec("BIND-01", "binding: a block with one captured input", base)
    variants = [
        ("BIND-02", "the same binding built again: equal to BIND-01", base, True),
        ("BIND-03", "captured input differs", bind(QRef(1, o1), [2, Block(code_identity(op_blk), [QRef(1, o2)])], []), False),
        ("BIND-04", "code identity of the block differs", bind(QRef(1, o1), [2, Block(code_identity(op_blk2), [QRef(1, o1)])], []), False),
        ("BIND-05", "timeline of the receiver differs", bind(QRef(2, o1), [2, Block(code_identity(op_blk), [QRef(1, o1)])], []), False),
    ]
    for vid, t, v, same in variants:
        x = vec(vid, t, v)
        assert (x == bb) == same
        VECTORS[-1]["equals_BIND-01"] = same
    s1 = bind(QRef(1, o1), [1, b"transfer:to:"], [5, QRef(1, o2)])
    s2 = bind(QRef(1, o1), [1, b"transfer:to:"], [QRef(1, o2), 5])
    x1 = vec("BIND-06", "binding: a selector with two arguments", s1)
    x2 = vec("BIND-07", "the same with the arguments in the other order", s2)
    assert x1 != x2
    VECTORS[-1]["equals_BIND-06"] = False
    # declared dependencies: two objects of another home, one read and one test
    d1, d2 = QRef(1, oid(0x0B0000000000000000000000000001)), QRef(1, oid(0x0B0000000000000000000000000002))
    assert enc(d1) < enc(d2)
    s3 = bind(QRef(1, o1), [1, b"transfer:to:"], [5, QRef(1, o2)], deps=declared((1, d1), (2, d2)))
    s4 = bind(QRef(1, o1), [1, b"transfer:to:"], [5, QRef(1, o2)], deps=declared((2, d1), (1, d2)))
    s5 = bind(QRef(1, o1), [1, b"transfer:to:"], [5, QRef(1, o2)], deps=[[2, d2], [1, d1]])
    x3 = vec("BIND-08", "BIND-06 with two declared dependencies: a read and a test", s3)
    assert x3 != x1
    VECTORS[-1]["equals_BIND-06"] = False
    x4 = vec("BIND-09", "the same with the two kinds exchanged", s4)
    assert x4 != x3
    VECTORS[-1]["equals_BIND-08"] = False
    vec("BIND-10", "BIND-08 with its declarations out of order", s5)
    VECTORS[-1]["must"] = "refuse as malformed: declared dependencies are not in ascending order"
    query = [T_QUERY, QRef(1, o1), [1, b"count"], [], []]
    qb = vec("QRY-01", "strict query that declares nothing", query)
    vec("SKEY-01", "query-key preimage of QRY-01; the query key is its SHA-384", [T_SKEY, 1, 7, b"caller-A", H(qb)])
    vec("QRY-02", "strict query that declares one read", [T_QUERY, QRef(1, o1), [1, b"count"], [], declared((1, d1))])

    # ---- results
    res = [T_RES, 1, 1, 0]
    vec("RES-01", "result: the integer 0", res)
    vec("RES-02", "result: a tuple with a live and a version reference", [T_RES, 1, 1, Tup(Str("ok"), QRef(1, o2), VRef(1, o1, 42))])
    rejs = [("application failure #outOfStock", [T_REJ, 1, Sym("outOfStock")]),
            ("failed declared precondition, index 0", [T_REJ, 2, 0]),
            ("CrossHomeTransaction naming the mutable object", [T_REJ, 3, QRef(1, o2)]),
            ("ImmutabilityViolation", [T_REJ, 4, QRef(1, o2)]),
            ("UnpublishedForkObject naming the object and its home", [T_REJ, 5, [QRef(1, o2), 9]]),
            ("UndeclaredRead naming the object that was not declared", [T_REJ, 9, QRef(1, o2)]),
            ("NotYetPublished: nothing published under the OID at home revision 314 of home 9", [T_REJ, 10, [QRef(1, o2), 9, 314]]),
            ("ObjectGone: the OID is spent and nothing is published under it at home revision 314", [T_REJ, 11, [QRef(1, o2), 9, 314]])]
    for i, (t, r) in enumerate(rejs, 1):
        vec(f"REJ-{i:02d}", t, r)
    rcpt = [T_RCPT, key, H(bb), 314, manifest_id, res, []]
    rb = vec("RCPT-01", "receipt of BIND-01 under KEY-01", rcpt)

    # ---- records
    eid = oid(0x0E01)
    instr = Tup(Sym("ShipOrder"), 1001)
    trans = [b"group-3", 5, 9001, 7, 314]
    rcpt_e = [T_RCPT, key, H(bb), 314, manifest_id, res, [[1, eid]]]
    reb = vec("RCPT-02", "receipt with one effect", rcpt_e)
    vec("CMP-01", "completion, compared part", [T_CMP, key, base, res, 314, manifest_id, [[1, eid, H(enc(instr))]]])
    vec("OBS-01", "observation of a key's status: Committed", [T_OBS, 1, key, 315, 1])
    vec("OBS-02", "observation of a strict read", [T_OBS, 2, H(qb), 315, [T_RES, 1, 1, 0]])
    vec("OBS-03", "observation of a key's status: SessionRetired, no key of its session admitted at the home", [T_OBS, 1, key, 315, 6])
    vec("OBS-04", "observation of a key's status: SessionRetired, a key of its session admitted at the home", [T_OBS, 1, key, 315, 7])
    vec("OBX-01", "outbox item, self-contained", [T_OBX, key, base, H(reb), trans, [1, 1, eid], instr])
    vec("JREG-01", "journal registration", [T_JREG, key, base, trans, H(reb), [[1, eid, instr]]])

    # ---- transition charge (R5.5): BIND-01, one dependency, OBJ-01 stored into, RES-01
    def charge(title, vid, effects, outcome=None, objects=None):
        parts = {"binding": len(bb), "dependencies": 1, "dependency_charge": DEPENDENCY_CHARGE,
                 "objects": [len(obj1_bytes)] if objects is None else objects,
                 "outcome": len(enc(res if outcome is None else outcome)),
                 "effects": [{"key": len(kb), "binding": len(bb), "instruction": len(enc(i)),
                              "effect_charge": EFFECT_CHARGE} for i in effects]}
        total = (parts["binding"] + parts["dependencies"] * DEPENDENCY_CHARGE + sum(parts["objects"])
                 + parts["outcome"] + sum(sum(e.values()) for e in parts["effects"]))
        VECTORS.append({"id": vid, "title": title, "parts": parts, "charge": total})
    charge("transition charge: BIND-01, one dependency, OBJ-01 stored into, RES-01", "CHG-01", [])
    charge("the same transition with the one effect of OBX-01", "CHG-02", [instr])
    # a turn that is recorded as rejected writes no object and has no effect, whatever it froze or
    # enqueued before it signalled the failure: it is charged its binding, its dependencies, and its reason
    charge("the same binding and dependency, recorded as rejected with the reason of REJ-01", "CHG-03", [],
           outcome=rejs[0][1], objects=[])

    # ---- trust suite TS-1
    dep, pk_i, pk_m = b"deployment-1", b"\xA5" * 32, b"\x5A" * 32
    issuer = [T_ISSUER, 1, dep, 1, pk_i]
    ib = vec("TS-ISSUER-01", "issuer credential, to be signed by the trust root", issuer, ctx="TESSERA-TS1:issuer")
    mcred = [T_MCRED, 1, dep, 1, 4, b"node-1", [[1, 3]], pk_m]
    m1 = vec("TS-MCRED-01", "machine credential, replica of group 3, to be signed by the issuer", mcred, ctx="TESSERA-TS1:machine")
    m2 = vec("TS-MCRED-02", "machine credential of the peer", [T_MCRED, 1, dep, 1, 4, b"node-2", [[1, 3]], pk_m], ctx="TESSERA-TS1:machine")
    VECTORS[-2]["credential_id"] = H(m1).hex()
    VECTORS[-1]["credential_id"] = H(m2).hex()
    m3 = vec("TS-MCRED-03", "machine credential of the identity authority", [T_MCRED, 1, dep, 1, 4, b"authority-1", [[2, None]], pk_m], ctx="TESSERA-TS1:machine")
    VECTORS[-1]["credential_id"] = H(m3).hex()
    m4 = vec("TS-MCRED-04", "machine credential of a code publisher", [T_MCRED, 1, dep, 1, 4, b"publisher-1", [[6, None]], pk_m], ctx="TESSERA-TS1:machine")
    VECTORS[-1]["credential_id"] = H(m4).hex()
    vec("TS-FLOOR-01", "floor: epoch 3, one credential revoked, no suite retired",
        [T_FLOOR, 1, dep, 1, 12, 3, sorted([H(m2)]), []], ctx="TESSERA-TS1:floor")
    vec("TS-STMT-01", "signed statement: range certification [1001, 2000]",
        [T_STMT, 1, dep, 1, 3, H(m3), [None, None, None], [2, 2000], [1001, 2000]], ctx="TESSERA-TS1:statement")
    vec("TS-STMT-02", "signed statement: code manifest publication",
        [T_STMT, 1, dep, 1, 10, H(m4), [1, 7, None], [5, 314], manifest_id], ctx="TESSERA-TS1:statement")
    # staged objects and facts (type 14): OBJ-01 is mutable, OBJ-02 is deeply immutable
    obj2 = enc(obj(o2, oid(0x0C02), 1, True, 2, {}, b"EUR"))
    items = enc([[2, o1, 250], [1, o2, 300, H(obj2)]])
    vec("TS-STMT-03", "signed statement: staged objects and facts, one mutable fact and one object",
        [T_STMT, 1, dep, 1, 14, H(m1), [1, 7, 3], [5, 320], [2, H(items)]], ctx="TESSERA-TS1:statement", items=items)
    # a lease of mechanism 3 (type 13): node-1 as a voter of group 3, serving epoch 1, one hour
    lease_request = bytes(range(0x10, 0x20))
    vec("TS-STMT-04", "signed statement: lease of mechanism 3 for node-1 in group 3, 3,600,000 ms",
        [T_STMT, 1, dep, 1, 13, H(m3), [None, None, 3], [7, 1], [b"node-1", lease_request, 3600000]], ctx="TESSERA-TS1:statement")
    chctx = [T_CHCTX, 1, PROFILE.encode("ascii"), dep, 1, [b"node-1", [1, 3]], [b"node-2", [1, 3]]]
    cb = vec("TS-CHCTX-01", "channel context; its SHA-384 is the exporter context", chctx,
             exporter_label="EXPORTER-TESSERA-TS1-channel", exporter_length=48)
    ekm = bytes(range(48))
    # the initiator sends its proof first, before it has seen the responder's credential (R9.4): it names its own alone
    vec("TS-CHPROOF-01", "channel proof of the initiator, which has not yet seen the responder's credential, for an example exporter value 00..2f",
        [T_CHPROOF, 0, ekm, H(m1), None], ctx="TESSERA-TS1:channel")
    vec("TS-CHPROOF-02", "channel proof of the responder", [T_CHPROOF, 1, ekm, H(m2), H(m1)], ctx="TESSERA-TS1:channel")
    # enrollment (R9.5): the context of an enrollment connection, the secret, the request and its code,
    # the issuer's proof to a machine that presents no credential, and the credential that is issued
    pk_e, ekm_e = b"\x3C" * 32, bytes(range(48, 96))
    ectx = [T_CHCTX, 1, PROFILE.encode("ascii"), dep, 1, [b"node-3", [8, None]], [b"authority-1", [2, None]]]
    vec("TS-CHCTX-02", "context of an enrollment connection: the initiator is an enrollee, role 8", ectx,
        exporter_label="EXPORTER-TESSERA-TS1-channel", exporter_length=48)
    master = bytes(range(0x40, 0x70))
    secrets = []
    for i, prov in enumerate((1, 2), 1):
        esec = [T_ESEC, 1, dep, 1, b"node-3", prov]
        secrets.append(enrollment_secret(master, esec))
        vec(f"TS-ESEC-{i:02d}", f"the HKDF info of an enrollment secret: node-3, provisioning number {prov}", esec,
            salt=ESEC_SALT.decode("ascii"), master=master, secret=secrets[-1])
    enroll = [T_ENROLL, 1, dep, 1, b"node-3", 1, pk_e, ekm_e]
    eb = vec("TS-ENROLL-01", "enrollment request of node-3, for an example exporter value 30..5f", enroll,
             ctx="TESSERA-TS1:enroll")
    VECTORS[-1]["mac"] = enrollment_code(secrets[0], eb).hex()
    vec("TS-CHPROOF-03", "proof of the issuer's machine to an enrollee, which presents no credential",
        [T_CHPROOF, 1, ekm_e, H(m3), None], ctx="TESSERA-TS1:channel")
    m5 = vec("TS-MCRED-05", "machine credential issued on TS-ENROLL-01, over the key that the request names",
             [T_MCRED, 1, dep, 1, 4, b"node-3", [[1, 3]], pk_e], ctx="TESSERA-TS1:machine")
    VECTORS[-1]["credential_id"] = H(m5).hex()
    # key rotation (R9.6): node-3 rotates from its certified key, that of TS-MCRED-05, to a new one, on an
    # order, over a connection of its own whose context is that of TS-CHCTX-02; the answer is that of an
    # enrollment, here with the credential over the new key and the floor statement that adds TS-MCRED-05
    # to the revocations of TS-FLOOR-01
    pk_r, order, ekm_r = b"\xC3" * 32, bytes(range(0x20, 0x30)), bytes(range(96, 144))
    rotate = [T_ROTATE, 1, dep, 1, b"node-3", 1, pk_e, pk_r, order, ekm_r]
    rb = vec("TS-ROTATE-01", "rotation request of node-3 from the key of TS-MCRED-05 to a new key, for an example exporter value 60..8f", rotate,
             ctx="TESSERA-TS1:rotate")
    VECTORS[-1]["mac"] = enrollment_code(secrets[0], rb).hex()
    m6 = vec("TS-MCRED-06", "machine credential issued on TS-ROTATE-01, over the new key that the request names",
             [T_MCRED, 1, dep, 1, 4, b"node-3", [[1, 3]], pk_r], ctx="TESSERA-TS1:machine")
    VECTORS[-1]["credential_id"] = H(m6).hex()
    vec("TS-FLOOR-02", "floor of the rotation: sequence 13, epoch 3, TS-MCRED-05 added to the revocations of TS-FLOOR-01",
        [T_FLOOR, 1, dep, 1, 13, 3, sorted([H(m2), H(m5)]), []], ctx="TESSERA-TS1:floor")
    # the length that precedes an opening message (R9.4): at the opening bound, and one byte over it
    for i, (n, title, must) in enumerate(((OPENING_BOUND, "opening length at the opening bound", "read"),
                                          (OPENING_BOUND + 1, "opening length one byte over the opening bound", "close")), 1):
        VECTORS.append({"id": f"TS-OPENLEN-{i:02d}", "title": title, "prefix": n.to_bytes(4, "big").hex(),
                        "length": n, "must": must})
    return VECTORS


def selftest():
    rfc = {0: "00", 1: "01", 10: "0a", 23: "17", 24: "1818", 25: "1819", 100: "1864", 1000: "1903e8",
           1000000: "1a000f4240", 1000000000000: "1b000000e8d4a51000",
           18446744073709551615: "1bffffffffffffffff", 18446744073709551616: "c249010000000000000000",
           -18446744073709551616: "3bffffffffffffffff", -18446744073709551617: "c349010000000000000000",
           -1: "20", -10: "29", -100: "3863", -1000: "3903e7"}
    for v, h in rfc.items():
        assert enc(v).hex() == h and dec(bytes.fromhex(h)) == v, v
    for v, h in ((False, "f4"), (True, "f5"), (None, "f6"), (b"", "40"), (b"\x01\x02\x03\x04", "4401020304"),
                 ([], "80"), ([1, 2, 3], "83010203"), ([1, [2, 3], [4, 5]], "8301820203820405"),
                 ({}, "a0"), ({1: 2, 3: 4}, "a201020304")):
        assert enc(v).hex() == h and dec(bytes.fromhex(h)) == v, h
    assert asm([("jump", "a"), ("label", "a"), ("returnTop",)]) == bytes([0x30, 0, 0, 0x28])
    vs = build()
    for v in vs:
        if "hex" in v and v.get("must") != "reject":
            b = bytes.fromhex(v["hex"])
            assert enc(dec(b)) == b and H(b).hex() == v["sha384"], v["id"]
    ex = {v["id"]: v for v in vs if v["id"].startswith("EXE")}
    assert ex["EXE-01"]["result"] == 0 and ex["EXE-01"]["fields_after"] == {1: 0}
    assert ex["EXE-02"]["rejected"] == "ApplicationFailure" and ex["EXE-02"]["fields_after"] == {1: 0}
    assert ex["EXE-03"]["result"] == 55 and ex["EXE-04"]["result"] == 42 and ex["EXE-05"]["result"] == str(1 << 128)
    chg = {v["id"]: v for v in vs if v["id"].startswith("CHG")}
    by = {v["id"]: v for v in vs}
    n = lambda vid: len(by[vid]["hex"]) // 2
    assert chg["CHG-01"]["charge"] == n("BIND-01") + DEPENDENCY_CHARGE + n("OBJ-01") + n("RES-01")
    instr_len = chg["CHG-02"]["parts"]["effects"][0]["instruction"]
    assert chg["CHG-02"]["charge"] == chg["CHG-01"]["charge"] + n("KEY-01") + n("BIND-01") + instr_len + EFFECT_CHARGE
    # R5.5: a rejected transition is charged the first, second, and fourth terms alone
    assert chg["CHG-03"]["charge"] == n("BIND-01") + DEPENDENCY_CHARGE + n("REJ-01")
    assert chg["CHG-03"]["parts"]["objects"] == [] and chg["CHG-03"]["parts"]["effects"] == []
    for vid, n, must in (("TS-OPENLEN-01", OPENING_BOUND, "read"), ("TS-OPENLEN-02", OPENING_BOUND + 1, "close")):
        assert int.from_bytes(bytes.fromhex(by[vid]["prefix"]), "big") == by[vid]["length"] == n
        assert by[vid]["must"] == must == ("read" if n <= OPENING_BOUND else "close")
    def declared_ok(d):
        refs = [enc(r) for _, r in d]
        return all(k in (1, 2) for k, _ in d) and refs == sorted(refs) and len(set(refs)) == len(refs)
    for vid, ok in (("BIND-01", True), ("BIND-08", True), ("BIND-09", True), ("BIND-10", False), ("QRY-01", True), ("QRY-02", True)):
        assert declared_ok(dec(bytes.fromhex(by[vid]["hex"]))[-1]) == ok, vid
    assert by["BIND-08"]["hex"] != by["BIND-09"]["hex"] and len(by["BIND-08"]["hex"]) == len(by["BIND-09"]["hex"])
    # R9.5: the primitives against the test cases of their standards, then the enrollment vectors
    assert hmac.new(b"\x0b" * 20, b"Hi There", "sha384").hexdigest() == (
        "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59c"
        "faea9ea9076ede7f4af152e8b2fa9cb6")                                  # RFC 4231, test case 1
    assert hkdf("sha256", bytes(range(13)), b"\x0b" * 22, bytes(range(0xf0, 0xfa)), 42).hex() == (
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
        "34007208d5b887185865")                                              # RFC 5869, test case 1
    e1, e2, er = by["TS-ESEC-01"], by["TS-ESEC-02"], by["TS-ENROLL-01"]
    master = bytes.fromhex(e1["master"])
    for e in (e1, e2):
        assert enrollment_secret(master, dec(bytes.fromhex(e["hex"]))).hex() == e["secret"] and len(e["secret"]) == 96
    assert e1["secret"] != e2["secret"] and e1["salt"] == ESEC_SALT.decode("ascii")
    req = dec(bytes.fromhex(er["hex"]))
    assert req[0] == T_ENROLL and [T_ESEC] + req[1:6] == dec(bytes.fromhex(e1["hex"]))
    assert er["mac"] == enrollment_code(bytes.fromhex(e1["secret"]), bytes.fromhex(er["hex"])).hex()
    assert er["mac"] != enrollment_code(bytes.fromhex(e2["secret"]), bytes.fromhex(er["hex"])).hex()
    ectx, proof, cred = (dec(bytes.fromhex(by[i]["hex"])) for i in ("TS-CHCTX-02", "TS-CHPROOF-03", "TS-MCRED-05"))
    assert ectx[5] == [req[4], [8, None]] and ectx[6][1] == [2, None] and ectx[1:5] == [req[1], PROFILE.encode("ascii"), req[2], req[3]]
    assert proof[1] == 1 and proof[2] == req[7] and proof[4] is None
    assert proof[3].hex() == by["TS-MCRED-03"]["credential_id"]
    assert cred[5] == req[4] and cred[7] == req[6] and cred[2:4] == req[2:4]
    assert all(8 not in [r for r, _ in dec(bytes.fromhex(v["hex"]))[6]] for v in vs if v["id"].startswith("TS-MCRED"))
    # R9.6: the rotation request names the certified key and the new one, is made on a connection whose
    # context is that of an enrollment, is coded under the same secret, and is answered as an enrollment is
    rr = by["TS-ROTATE-01"]
    rot = dec(bytes.fromhex(rr["hex"]))
    cred6, fl1, fl2 = (dec(bytes.fromhex(by[i]["hex"])) for i in ("TS-MCRED-06", "TS-FLOOR-01", "TS-FLOOR-02"))
    assert rot[0] == T_ROTATE and len(rot) == 10 and [T_ESEC] + rot[1:6] == dec(bytes.fromhex(e1["hex"]))
    assert rot[6] == cred[7] == req[6] and rot[7] != rot[6] and rot[4] == ectx[5][0]
    assert len(rot[8]) == 16 and len(rot[9]) == 48 and rot[9] != req[7]
    assert rr["mac"] == enrollment_code(bytes.fromhex(e1["secret"]), bytes.fromhex(rr["hex"])).hex()
    assert rr["mac"] != enrollment_code(bytes.fromhex(e2["secret"]), bytes.fromhex(rr["hex"])).hex() != er["mac"]
    assert cred6[2:7] == cred[2:7] and cred6[7] == rot[7] and by["TS-MCRED-06"]["credential_id"] != by["TS-MCRED-05"]["credential_id"]
    assert fl2[4] > fl1[4] and fl2[5] >= fl1[5] and set(fl1[6]) < set(fl2[6]) and fl2[6] == sorted(fl2[6])
    assert bytes.fromhex(by["TS-MCRED-05"]["credential_id"]) in fl2[6] and bytes.fromhex(by["TS-MCRED-06"]["credential_id"]) not in fl2[6]
    assert rr["ctx"] == "TESSERA-TS1:rotate" and len({v.get("ctx") for v in vs if v["id"] in ("TS-ROTATE-01", "TS-ENROLL-01")}) == 2
    # R1: the nesting bound and the bignum bound, in reading and in writing
    deep = bytes.fromhex(by["TCE-16"]["unit"]) * by["TCE-16"]["count"] + bytes.fromhex(by["TCE-16"]["last"])
    assert len(deep) == by["TCE-16"]["length"] == NEST_BOUND and H(deep).hex() == by["TCE-16"]["sha384"]
    assert enc(dec(deep)) == deep
    bad = bytes.fromhex(by["TCE-BAD-12"]["unit"]) * by["TCE-BAD-12"]["count"] + bytes.fromhex(by["TCE-BAD-12"]["last"])
    for b in (bad, bytes.fromhex(by["TCE-BAD-11"]["hex"])):
        try:
            dec(b)
            raise AssertionError("accepted")
        except ValueError:
            pass
    nest = []
    for _ in range(NEST_BOUND):
        nest = [nest]
    for v in (nest, 1 << 4096, -(1 << 4096) - 1):
        try:
            enc(v)
            raise AssertionError("encoded")
        except ValueError:
            pass
    assert dec(bytes.fromhex(by["TCE-15"]["hex"])) == (1 << 4096) - 1 and len(by["TCE-15"]["hex"]) // 2 == 4 + BIGNUM_BYTES
    # R9.4: the initiator's proof names its own credential and no other; the responder's names both
    pi, pr = (dec(bytes.fromhex(by[i]["hex"])) for i in ("TS-CHPROOF-01", "TS-CHPROOF-02"))
    assert pi[1] == 0 and pi[4] is None and pi[3].hex() == by["TS-MCRED-01"]["credential_id"]
    assert pr[1] == 1 and pr[3].hex() == by["TS-MCRED-02"]["credential_id"] and pr[4] == pi[3] and pr[2] == pi[2]
    assert len({v["id"] for v in vs}) == len(vs)
    return len(vs)


def to_md(vs):
    out = []
    for v in vs:
        out.append(f"**{v['id']}** — {v['title']}")
        out.append("")
        out.append("```text")
        if "hex" in v:
            h = v["hex"]
            out += [h[i:i + 96] for i in range(0, len(h), 96)] or [""]
        for k, x in v.items():
            if k in ("id", "title", "hex"):
                continue
            if k == "listing":
                out += ["listing:"] + ["  " + ln for ln in x]
            else:
                out.append(f"{k}: {x}")
        out.append("```")
        out.append("")
    return "\n".join(out)


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "selftest"
    if cmd == "selftest":
        print(f"ok: {selftest()} vectors reproduce")
    elif cmd == "json":
        json.dump({"profile": PROFILE, "part": "A.1", "edition": EDITION, "vectors": build()}, sys.stdout, indent=1)
        sys.stdout.write("\n")
    elif cmd == "md":
        sys.stdout.write(to_md(build()))
    else:
        sys.exit(__doc__)
