#!/usr/bin/env python3
"""What a Windows executable imports, read from its PE headers (ADR-024 E.1, C.2 item 2; slice
WS-N1.2). Standard library only, on every platform.

The Windows archive's smoke test checks that ``manytalk.exe`` runs on a Windows 11 without the
Visual C++ Redistributable: its import table — the import directory and the delay-load directory —
names no C runtime DLL, ``VCRUNTIME*``, ``MSVCP*`` or ``api-ms-win-crt-*`` (A.4's ``+crt-static``).
The reader also gives the executable's machine (``x86_64``, ``arm64``: D.1 item 6, the ARM64 link's
header) and its main thread's stack reserve (A.4's ``/STACK:8388608``: the 8 MiB macOS gives the
main thread), which ``--check`` holds to at least 8 MiB, since a build that bypassed
``.cargo/config.toml`` (``RUSTFLAGS`` set) would have neither the static runtime nor the stack.

Usage:
    tools/pe_imports.py FILE [--check] [--machine NAME]

    prints the machine, the format, the stack reserve and the imported DLLs; --check fails on a C
    runtime DLL or a stack reserve under 8 MiB; --machine fails unless the header names NAME
    (x86_64, arm64, i386, arm64ec).

Exit codes: 0 read (and every check holds); 1 a check failed; 2 a bad argument or a file that is no
PE executable.
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

MACHINES = {0x8664: "x86_64", 0xAA64: "arm64", 0x014C: "i386", 0xA641: "arm64ec", 0xA64E: "arm64x"}
# E.1: the C runtime's DLLs, which a clean Windows 11 need not have.
C_RUNTIME = re.compile(r"^(vcruntime|msvcp|api-ms-win-crt-)", re.IGNORECASE)
MIN_STACK = 8 * 1024 * 1024  # A.4: /STACK:8388608
IMPORT_DIRECTORY, DELAY_IMPORT_DIRECTORY = 1, 13


class NotPE(ValueError):
    """The file is not a PE executable, or its headers are cut short."""


@dataclass
class Image:
    machine: int
    pe32_plus: bool
    stack_reserve: int
    imports: list[str] = field(default_factory=list)
    delay_imports: list[str] = field(default_factory=list)

    @property
    def machine_name(self) -> str:
        return MACHINES.get(self.machine, f"unknown ({self.machine:#06x})")

    def runtime_dlls(self) -> list[str]:
        return [dll for dll in self.imports + self.delay_imports if C_RUNTIME.match(dll)]


def read(data: bytes) -> Image:
    """The headers and import tables of a PE file's bytes."""
    def u16(offset: int) -> int:
        return unpack("<H", offset)

    def u32(offset: int) -> int:
        return unpack("<I", offset)

    def unpack(fmt: str, offset: int) -> int:
        size = struct.calcsize(fmt)
        if offset < 0 or offset + size > len(data):
            raise NotPE("the headers are cut short")
        return struct.unpack_from(fmt, data, offset)[0]

    if data[:2] != b"MZ":
        raise NotPE("no MZ header")
    pe = u32(0x3C)
    if data[pe:pe + 4] != b"PE\0\0":
        raise NotPE("no PE signature")
    coff = pe + 4
    machine, sections, optional_size = u16(coff), u16(coff + 2), u16(coff + 16)
    optional = coff + 20
    magic = u16(optional)
    if magic == 0x20B:
        pe32_plus, image_base, stack = True, unpack("<Q", optional + 24), unpack("<Q", optional + 72)
        count_at, directories = optional + 108, optional + 112
    elif magic == 0x10B:
        pe32_plus, image_base, stack = False, u32(optional + 28), u32(optional + 72)
        count_at, directories = optional + 92, optional + 96
    else:
        raise NotPE(f"an optional header of magic {magic:#x}")
    count = u32(count_at)
    table = optional + optional_size
    spans = []
    for i in range(sections):
        at = table + 40 * i
        virtual_size, virtual_address, raw_size, raw_pointer = (u32(at + 8), u32(at + 12), u32(at + 16),
                                                                u32(at + 20))
        spans.append((virtual_address, max(virtual_size, raw_size), raw_pointer))

    def offset_of(rva: int) -> int:
        for address, size, pointer in spans:
            if address <= rva < address + size:
                return rva - address + pointer
        raise NotPE(f"an address {rva:#x} outside every section")

    def name_at(rva: int) -> str:
        start = offset_of(rva)
        end = data.find(b"\0", start)
        if end < 0:
            raise NotPE("a name without its end")
        return data[start:end].decode("ascii", "replace")

    def directory(index: int) -> tuple[int, int]:
        if index >= count:
            return 0, 0
        return u32(directories + 8 * index), u32(directories + 8 * index + 4)

    image = Image(machine, pe32_plus, stack)
    rva, size = directory(IMPORT_DIRECTORY)
    if rva and size:
        at = offset_of(rva)
        while True:
            descriptor = data[at:at + 20]
            if len(descriptor) < 20:
                raise NotPE("the import directory is cut short")
            if descriptor == b"\0" * 20:
                break
            image.imports.append(name_at(struct.unpack_from("<I", descriptor, 12)[0]))
            at += 20
    rva, size = directory(DELAY_IMPORT_DIRECTORY)
    if rva and size:
        at = offset_of(rva)
        while True:
            descriptor = data[at:at + 32]
            if len(descriptor) < 32:
                raise NotPE("the delay-load directory is cut short")
            if descriptor == b"\0" * 32:
                break
            attributes, name = struct.unpack_from("<II", descriptor, 0)
            # Version 1 descriptors hold RVAs (attribute bit 0); the old ones virtual addresses.
            image.delay_imports.append(name_at(name if attributes & 1 else name - image_base))
            at += 32
    return image


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="What a Windows executable imports (ADR-024 E.1): its machine, "
                                                 "its stack reserve and its DLLs.")
    parser.add_argument("file")
    parser.add_argument("--check", action="store_true",
                        help="fail on a C runtime DLL (VCRUNTIME*, MSVCP*, api-ms-win-crt-*) or a stack reserve "
                             "under 8 MiB (ADR-024 A.4)")
    parser.add_argument("--machine", choices=sorted(set(MACHINES.values())),
                        help="fail unless the header names this machine")
    args = parser.parse_args(argv)
    path = Path(args.file)
    try:
        image = read(path.read_bytes())
    except OSError as error:
        print(f"pe_imports: cannot read {path}: {error.strerror}", file=sys.stderr)
        return 2
    except NotPE as error:
        print(f"pe_imports: {path} is no PE executable: {error}", file=sys.stderr)
        return 2
    print(f"pe_imports: {path.name}: machine {image.machine_name} ({image.machine:#06x}), "
          f"{'PE32+' if image.pe32_plus else 'PE32'}, stack reserve {image.stack_reserve} bytes "
          f"({image.stack_reserve / 1048576:g} MiB)")
    print(f"pe_imports: imports: {', '.join(image.imports) or 'none'}")
    if image.delay_imports:
        print(f"pe_imports: delay-load imports: {', '.join(image.delay_imports)}")
    failures = []
    if args.check:
        runtime = image.runtime_dlls()
        if runtime:
            failures.append(f"imports the C runtime's {', '.join(runtime)}: the archive links it in (ADR-024 A.4's "
                            "+crt-static; built with RUSTFLAGS set?), since VCRUNTIME*.dll and MSVCP*.dll come "
                            "with the Visual C++ Redistributable, which a clean Windows need not have")
        else:
            print("pe_imports: no C runtime DLL imported (VCRUNTIME*, MSVCP*, api-ms-win-crt-*; ADR-024 E.1)")
        if image.stack_reserve < MIN_STACK:
            failures.append(f"the main thread's stack reserve is {image.stack_reserve} bytes, under the 8 MiB "
                            "of ADR-024 A.4's /STACK:8388608")
        else:
            print("pe_imports: the main thread's stack reserve is at least 8 MiB (ADR-024 A.4)")
    if args.machine and image.machine_name != args.machine:
        failures.append(f"the header names {image.machine_name}, not {args.machine}")
    for failure in failures:
        print(f"pe_imports: FAILED: {path.name} {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
