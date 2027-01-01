#!/usr/bin/env python3
"""What a Linux executable needs of the system it runs on, read from its ELF headers. Standard
library only, on every platform.

The Linux archive's ``manytalk`` shall start on every distribution whose C library is glibc 2.28 or
later. The linker decides that: it writes into the executable the libraries it needs and the version
of each symbol it found in the libraries of the machine that links. An executable linked on a newer
system asks for that system's versions. Where such a version is missing, the loader refuses the
program; where only weak symbols ask for it, as Rust's standard library does for what it can do
without, the loader starts the program and writes "weak version `GLIBC_2.39' not found" to standard
error, at every start. So a weak version counts here like any other.

Usage:
    tools/elf_needs.py FILE [--check] [--glibc VERSION]

    prints the machine, the libraries and, for each, the highest version asked for; --check fails on
    a version of glibc above VERSION (2.28 by default), on a library that is not glibc's or GCC's
    runtime, and on another machine than x86-64.

Exit codes: 0 read (and every check holds); 1 a check failed; 2 a bad argument or a file that is no
64-bit little-endian ELF file.
"""

from __future__ import annotations

import argparse
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

GLIBC = "2.28"
MACHINES = {62: "x86_64", 183: "aarch64"}
# What every distribution with glibc has: glibc's own libraries, one file since 2.34, and the
# unwinder of GCC's runtime, which Rust's standard library uses.
LIBRARIES = {"libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1", "libgcc_s.so.1",
             "ld-linux-x86-64.so.2"}
PT_LOAD, PT_DYNAMIC = 1, 2
DT_NEEDED, DT_STRTAB, DT_VERNEED, DT_VERNEEDNUM = 1, 5, 0x6FFFFFFE, 0x6FFFFFFF
VER_FLG_WEAK = 2


class NotELF(ValueError):
    """The file is no 64-bit little-endian ELF file, or its headers are cut short."""


@dataclass
class Needs:
    machine: int
    libraries: list[str] = field(default_factory=list)
    versions: list[tuple[str, str, bool]] = field(default_factory=list)  # (library, version, weak)

    @property
    def machine_name(self) -> str:
        return MACHINES.get(self.machine, f"unknown ({self.machine})")


def number(version: str) -> tuple[int, ...]:
    """``GLIBC_2.28`` or ``2.28`` as numbers; empty for a version that is none, ``GLIBC_PRIVATE``."""
    parts = version.rpartition("_")[2].split(".")
    return tuple(int(part) for part in parts) if all(part.isdigit() for part in parts) else ()


def read(data: bytes) -> Needs:
    """The needs in an executable's dynamic section; none for one that is linked statically."""
    try:
        if data[:6] != b"\x7fELF\x02\x01":
            raise NotELF("no 64-bit little-endian ELF file")
        machine, = struct.unpack_from("<H", data, 18)
        table, = struct.unpack_from("<Q", data, 32)
        size, count = struct.unpack_from("<HH", data, 54)
        segments = [struct.unpack_from("<IIQQQQQQ", data, table + i * size) for i in range(count)]
        needs = Needs(machine)
        dynamic = next((s for s in segments if s[0] == PT_DYNAMIC), None)
        if dynamic is None:
            return needs

        def at(address: int) -> int:
            for kind, _, offset, start, _, length, _, _ in segments:
                if kind == PT_LOAD and start <= address < start + length:
                    return offset + address - start
            raise NotELF(f"no segment holds the address {address:#x}")

        entries = list(struct.iter_unpack("<qQ", data[dynamic[2]:dynamic[2] + dynamic[5] // 16 * 16]))
        tags = dict(reversed(entries))
        if DT_STRTAB not in tags:
            return needs
        strings = at(tags[DT_STRTAB])

        def text(offset: int) -> str:
            return data[strings + offset:data.index(b"\0", strings + offset)].decode("utf-8", "replace")

        needs.libraries = [text(value) for tag, value in entries if tag == DT_NEEDED]
        if DT_VERNEED in tags:
            need = at(tags[DT_VERNEED])
            for _ in range(tags.get(DT_VERNEEDNUM, 0)):
                _, versions, library, first, following = struct.unpack_from("<HHIII", data, need)
                entry = need + first
                for _ in range(versions):
                    _, flags, _, name, after = struct.unpack_from("<IHHII", data, entry)
                    needs.versions.append((text(library), text(name), bool(flags & VER_FLG_WEAK)))
                    entry += after
                need += following
        return needs
    except (struct.error, ValueError) as error:
        raise error if isinstance(error, NotELF) else NotELF(f"its headers are cut short ({error})") from None


def problems(needs: Needs, glibc: str) -> list[str]:
    found = []
    if needs.machine_name != "x86_64":
        found.append(f"it is for {needs.machine_name}, not x86_64")
    for library in needs.libraries:
        if library not in LIBRARIES:
            found.append(f"it needs {library}, which a system need not have")
    above = [(version, weak) for _, version, weak in needs.versions
             if version.startswith("GLIBC_") and number(version) > number(glibc)]
    for version, weak in sorted(set(above), key=lambda item: number(item[0])):
        found.append(f"it asks for {version}{' (weakly)' if weak else ''}, above glibc {glibc}")
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="What a Linux executable needs of its system.")
    parser.add_argument("file", type=Path)
    parser.add_argument("--check", action="store_true", help="fail on what an older system may lack")
    parser.add_argument("--glibc", default=GLIBC, metavar="VERSION",
                        help="the oldest glibc it shall run on (default %(default)s)")
    args = parser.parse_args(argv)
    if not number(args.glibc):
        parser.error(f"--glibc takes a version such as {GLIBC}, not {args.glibc!r}")
    try:
        needs = read(args.file.read_bytes())
    except (OSError, NotELF) as error:
        print(f"elf_needs: {args.file}: {error}", file=sys.stderr)
        return 2
    print(f"elf_needs: {args.file}: {needs.machine_name}, "
          + ("linked statically" if not needs.libraries else "needs " + ", ".join(needs.libraries)))
    for library in needs.libraries:
        versions = sorted({v for name, v, _ in needs.versions if name == library and number(v)}, key=number)
        if versions:
            print(f"elf_needs:   {library}: up to {versions[-1]}")
    if args.check:
        found = problems(needs, args.glibc)
        for problem in found:
            print(f"elf_needs: FAILED: {problem}", file=sys.stderr)
        if found:
            return 1
        print(f"elf_needs: it runs on glibc {args.glibc} and later")
    return 0


if __name__ == "__main__":
    sys.exit(main())
