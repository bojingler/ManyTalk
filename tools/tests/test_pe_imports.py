"""Tests for tools/pe_imports.py, the reader of a Windows executable's imports (ADR-024 E.1; slice
WS-N1.2): over PE images built here — PE32+ and PE32, an import directory and a delay-load
directory —, the DLLs, the machine and the stack reserve read; ``--check`` failing on a C runtime DLL
or a stack under 8 MiB and passing a statically linked one; ``--machine``; a file that is no PE;
and on Windows this interpreter's own executable, which links the C runtime dynamically."""

from __future__ import annotations

import contextlib
import io
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import pe_imports

SECTION_RVA, SECTION_RAW = 0x1000, 0x200


def pe_image(imports: list[str], delay: list[str] = (), *, machine: int = 0x8664, stack: int = 8 << 20,
             plus: bool = True) -> bytes:
    """A minimal PE image: one section holding the import and delay-load descriptors and the names."""
    descriptors = 20 * (len(imports) + 1)
    delays = 32 * (len(delay) + 1) if delay else 0
    names, offsets = b"", []
    for name in list(imports) + list(delay):
        offsets.append(SECTION_RVA + descriptors + delays + len(names))
        names += name.encode("ascii") + b"\0"
    section = bytearray()
    for i, _ in enumerate(imports):
        section += struct.pack("<IIIII", 0, 0, 0, offsets[i], 0)
    section += b"\0" * 20
    for j, _ in enumerate(delay):
        section += struct.pack("<IIIIIIII", 1, offsets[len(imports) + j], 0, 0, 0, 0, 0, 0)
    if delay:
        section += b"\0" * 32
    section += names
    section += b"\0" * (-len(section) % 0x200)
    directories = [(0, 0)] * 16
    directories[1] = (SECTION_RVA, descriptors)
    if delay:
        directories[13] = (SECTION_RVA + descriptors, delays)
    if plus:
        optional = bytearray(112)
        struct.pack_into("<H", optional, 0, 0x20B)
        struct.pack_into("<Q", optional, 24, 0x140000000)
        struct.pack_into("<Q", optional, 72, stack)
        struct.pack_into("<I", optional, 108, 16)
    else:
        optional = bytearray(96)
        struct.pack_into("<H", optional, 0, 0x10B)
        struct.pack_into("<I", optional, 28, 0x400000)
        struct.pack_into("<I", optional, 72, stack)
        struct.pack_into("<I", optional, 92, 16)
    optional += b"".join(struct.pack("<II", rva, size) for rva, size in directories)
    coff = struct.pack("<HHIIIHH", machine, 1, 0, 0, 0, len(optional), 0x22)
    header = struct.pack("<8sIIIIIIHHI", b".rdata", len(section), SECTION_RVA, len(section), SECTION_RAW, 0, 0, 0, 0,
                         0x40000040)
    dos = bytearray(0x40)
    dos[0:2] = b"MZ"
    struct.pack_into("<I", dos, 0x3C, 0x40)
    image = bytes(dos) + b"PE\0\0" + coff + bytes(optional) + header
    return image + b"\0" * (SECTION_RAW - len(image)) + bytes(section)


def run(*argv: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = pe_imports.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class ReaderTests(unittest.TestCase):
    def test_the_imports_the_machine_and_the_stack_are_read(self):
        image = pe_imports.read(pe_image(["KERNEL32.dll", "VCRUNTIME140.dll", "api-ms-win-crt-heap-l1-1-0.dll"],
                                         ["bcrypt.dll"]))
        self.assertEqual(image.imports, ["KERNEL32.dll", "VCRUNTIME140.dll", "api-ms-win-crt-heap-l1-1-0.dll"])
        self.assertEqual(image.delay_imports, ["bcrypt.dll"])
        self.assertEqual(image.machine_name, "x86_64")
        self.assertTrue(image.pe32_plus)
        self.assertEqual(image.stack_reserve, 8 << 20)
        self.assertEqual(image.runtime_dlls(), ["VCRUNTIME140.dll", "api-ms-win-crt-heap-l1-1-0.dll"])

    def test_pe32_and_arm64(self):
        image = pe_imports.read(pe_image(["KERNEL32.dll"], plus=False, machine=0x014C, stack=1 << 20))
        self.assertFalse(image.pe32_plus)
        self.assertEqual((image.machine_name, image.stack_reserve, image.imports), ("i386", 1 << 20, ["KERNEL32.dll"]))
        self.assertEqual(pe_imports.read(pe_image(["KERNEL32.dll"], machine=0xAA64)).machine_name, "arm64")

    def test_no_pe(self):
        for data in (b"", b"#!/bin/sh\necho stub\n", b"MZ" + b"\0" * 62, pe_image(["a.dll"])[:0x60]):
            with self.subTest(data=data[:12]), self.assertRaises(pe_imports.NotPE):
                pe_imports.read(data)


class CommandLineTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def exe(self, name: str, data: bytes) -> str:
        path = self.root / name
        path.write_bytes(data)
        return str(path)

    def test_a_statically_linked_executable_passes_the_check(self):
        code, out, err = run(self.exe("manytalk.exe", pe_image(["KERNEL32.dll", "ntdll.dll", "bcryptprimitives.dll"],
                                                               ["api-ms-win-core-synch-l1-2-0.dll"])), "--check",
                             "--machine", "x86_64")
        self.assertEqual(code, 0, out + err)
        self.assertIn("machine x86_64 (0x8664), PE32+, stack reserve 8388608 bytes (8 MiB)", out)
        self.assertIn("imports: KERNEL32.dll, ntdll.dll, bcryptprimitives.dll", out)
        self.assertIn("delay-load imports: api-ms-win-core-synch-l1-2-0.dll", out)
        self.assertIn("no C runtime DLL imported", out)

    def test_a_c_runtime_or_a_small_stack_fails_the_check(self):
        code, out, err = run(self.exe("dynamic.exe", pe_image(["KERNEL32.dll", "VCRUNTIME140.dll"])), "--check")
        self.assertEqual(code, 1, out + err)
        self.assertIn("imports the C runtime's VCRUNTIME140.dll", err)
        code, out, err = run(self.exe("msvcp.exe", pe_image(["MSVCP140.dll"], stack=1 << 20)), "--check")
        self.assertEqual(code, 1)
        self.assertIn("MSVCP140.dll", err)
        self.assertIn("stack reserve is 1048576 bytes, under the 8 MiB", err)
        # Without --check nothing fails: the reader only reports.
        self.assertEqual(run(self.exe("plain.exe", pe_image(["VCRUNTIME140.dll"])))[0], 0)

    def test_the_machine_check_and_a_file_that_is_no_pe(self):
        code, _, err = run(self.exe("arm.exe", pe_image(["KERNEL32.dll"], machine=0xAA64)), "--machine", "x86_64")
        self.assertEqual(code, 1)
        self.assertIn("the header names arm64, not x86_64", err)
        self.assertEqual(run(self.exe("arm2.exe", pe_image(["KERNEL32.dll"], machine=0xAA64)), "--machine", "arm64")[0], 0)
        code, _, err = run(self.exe("stub.exe", b"#!/bin/sh\necho stub\n"), "--check")
        self.assertEqual(code, 2)
        self.assertIn("is no PE executable", err)
        self.assertEqual(run(str(self.root / "missing.exe"))[0], 2)

    @unittest.skipUnless(os.name == "nt", "Windows: this interpreter's executable is a PE file")
    def test_this_interpreter_links_the_c_runtime_dynamically(self):
        image = pe_imports.read(Path(sys.executable).read_bytes())
        self.assertIn(image.machine_name, ("x86_64", "arm64"))
        self.assertTrue(image.runtime_dlls(), image.imports)
        self.assertEqual(run(sys.executable, "--check")[0], 1)


if __name__ == "__main__":
    unittest.main()
