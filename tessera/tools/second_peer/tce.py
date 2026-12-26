"""`TCE-1`, the canonical encoding of edition 18 (R1): an encoder and a strict decoder.

A value is an int, a bytes, a list, a dict with unsigned integers as keys, True, False or None.
"""

import sys


class Malformed(Exception):
    """Bytes that are not the one encoding of a value, or a value that `TCE-1` does not hold."""


# R1's two bounds: how deep arrays and maps stand in each other, the outermost at 1, and how many
# bytes a bignum's byte string holds. Both directions of this file recurse once a level, in Python.
DEEPEST = 4096
WIDEST = 512
sys.setrecursionlimit(max(sys.getrecursionlimit(), 4 * DEEPEST + 1000))

_FALSE, _TRUE, _NULL = 0xF4, 0xF5, 0xF6


def _head(major: int, number: int) -> bytes:
    if number < 24:
        return bytes([major << 5 | number])
    for code, size in ((24, 1), (25, 2), (26, 4), (27, 8)):
        if number < 1 << (8 * size):
            return bytes([major << 5 | code]) + number.to_bytes(size, "big")
    raise Malformed("a length or a count beyond 64 bits")


def _integer(value: int) -> bytes:
    major, number = (0, value) if value >= 0 else (1, -1 - value)
    if number < 1 << 64:
        return _head(major, number)
    digits = number.to_bytes((number.bit_length() + 7) // 8, "big")
    if len(digits) > WIDEST:
        raise Malformed("a bignum longer than R1 allows")
    return bytes([0xC2 + major]) + _head(2, len(digits)) + digits


def encode(value, depth: int = 1) -> bytes:
    """The canonical encoding of `value`, which stands at `depth` if it is an array or a map."""
    if value is None:
        return bytes([_NULL])
    if value is True:
        return bytes([_TRUE])
    if value is False:
        return bytes([_FALSE])
    if isinstance(value, int):
        return _integer(value)
    if isinstance(value, (bytes, bytearray)):
        return _head(2, len(value)) + bytes(value)
    if isinstance(value, (list, tuple, dict)) and depth > DEEPEST:
        raise Malformed("nested too deep")
    if isinstance(value, (list, tuple)):
        return _head(4, len(value)) + b"".join([encode(item, depth + 1) for item in value])
    if isinstance(value, dict):
        if not all(type(key) is int and key >= 0 for key in value):
            raise Malformed("a map's keys are unsigned integers")
        pairs = [encode(key) + encode(value[key], depth + 1) for key in sorted(value)]
        return _head(5, len(value)) + b"".join(pairs)
    raise Malformed(f"TCE-1 has no {type(value).__name__}")


class _Reader:
    def __init__(self, data: bytes):
        self.data = data
        self.at = 0

    def take(self, count: int) -> bytes:
        if count > len(self.data) - self.at:
            raise Malformed("the bytes end inside a value")
        self.at += count
        return self.data[self.at - count : self.at]

    def head(self) -> tuple[int, int, int]:
        """A head's major type, its additional information, and the number that it states."""
        first = self.take(1)[0]
        major, info = first >> 5, first & 31
        if info < 24:
            return major, info, info
        if info > 27:
            raise Malformed("an indefinite length or a reserved head")
        size = 1 << (info - 24)
        number = int.from_bytes(self.take(size), "big")
        if major != 7 and number < (24 if size == 1 else 1 << (4 * size)):
            raise Malformed("a head longer than its number needs")
        return major, info, number

    def value(self, depth: int):
        """The next value, which stands at `depth` if it is an array or a map."""
        major, info, number = self.head()
        if major in (4, 5) and depth > DEEPEST:
            raise Malformed("nested too deep")
        if major == 0:
            return number
        if major == 1:
            return -1 - number
        if major == 2:
            return self.take(number)
        if major == 4:
            if number > len(self.data) - self.at:
                raise Malformed("an array of more items than there are bytes")
            return [self.value(depth + 1) for _ in range(number)]
        if major == 5:
            return self.map(number, depth)
        if major == 6:
            return self.bignum(number)
        if major == 7 and info in (20, 21, 22):
            return {20: False, 21: True, 22: None}[info]
        raise Malformed("an item that TCE-1 does not permit")

    def map(self, count: int, depth: int) -> dict:
        result = {}
        last = -1
        for _ in range(count):
            key = self.value(depth + 1)
            if type(key) is not int or key <= last:
                raise Malformed("a map's keys are unsigned integers in ascending order")
            result[key] = self.value(depth + 1)
            last = key
        return result

    def bignum(self, tag: int) -> int:
        if tag not in (2, 3):
            raise Malformed("a tag other than 2 and 3")
        major, _, length = self.head()
        if major != 2:
            raise Malformed("a bignum that is no byte string")
        if length > WIDEST:
            raise Malformed("a bignum longer than R1 allows")
        digits = self.take(length)
        if len(digits) <= 8 or digits[0] == 0:
            raise Malformed("a bignum that a head holds, or with a leading zero")
        number = int.from_bytes(digits, "big")
        return number if tag == 2 else -1 - number


def decode(data: bytes):
    """The value that `data` encodes. Raises `Malformed` for anything but its one encoding."""
    reader = _Reader(bytes(data))
    value = reader.value(1)
    if reader.at != len(reader.data):
        raise Malformed("bytes after the value")
    return value
