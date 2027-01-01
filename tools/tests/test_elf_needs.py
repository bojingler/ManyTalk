"""Tests for tools/elf_needs.py, what a Linux executable needs of its system: over ELF files built
here — a dynamic section with its libraries and the versions asked of each, strong and weak — and for
scripts/linux-build.sh, which links the program in an older system: the container or the directory
it enters, with what of this system in it."""

from __future__ import annotations

import contextlib
import io
import os
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

from helpers import BASH, REPO, TOOLS  # noqa: F401  (puts tools/ on sys.path)

import elf_needs
import proctree

BUILD = REPO / "scripts" / "linux-build.sh"
WEAK = elf_needs.VER_FLG_WEAK
BASE, TABLE = 0x10000, 64  # where the file is mapped, and its program headers


def elf(needs: dict[str, list[tuple[str, int]]], *, machine: int = 62, dynamic: bool = True) -> bytes:
    """A minimal ELF file whose dynamic section names the libraries of ``needs`` and, for each, the
    versions with their flags."""
    strings, offsets = b"\0", {}

    def text(value: str) -> int:
        nonlocal strings
        if value not in offsets:
            offsets[value] = len(strings)
            strings += value.encode() + b"\0"
        return offsets[value]

    versions = b""
    asked = [(library, some) for library, some in needs.items() if some]
    for i, (library, some) in enumerate(asked):
        last = i == len(asked) - 1
        versions += struct.pack("<HHIII", 1, len(some), text(library), 16, 0 if last else 16 + 16 * len(some))
        for j, (version, flags) in enumerate(some):
            versions += struct.pack("<IHHII", 0, flags, 2, text(version), 0 if j == len(some) - 1 else 16)
    libraries = [text(library) for library in needs]
    at = TABLE + 2 * 56
    tags = [(elf_needs.DT_NEEDED, offset) for offset in libraries]
    size = 16 * (len(tags) + 4)
    strings_at = at + size
    versions_at = strings_at + len(strings)
    tags += [(elf_needs.DT_STRTAB, BASE + strings_at), (elf_needs.DT_VERNEED, BASE + versions_at),
             (elf_needs.DT_VERNEEDNUM, len(asked)), (0, 0)]
    body = b"".join(struct.pack("<qQ", *tag) for tag in tags) + strings + versions
    total = at + len(body)
    header = b"\x7fELF\x02\x01\x01" + b"\0" * 9 + struct.pack(
        "<HHIQQQIHHHHHH", 3, machine, 1, 0, TABLE, 0, 0, 64, 56, 2, 0, 0, 0)
    load = struct.pack("<IIQQQQQQ", elf_needs.PT_LOAD, 5, 0, BASE, BASE, total, total, 4096)
    section = struct.pack("<IIQQQQQQ", elf_needs.PT_DYNAMIC if dynamic else 4, 6, at, BASE + at, BASE + at,
                          size, size, 8)
    return header + load + section + body


OLD = {"libgcc_s.so.1": [("GCC_4.2.0", 0)], "libm.so.6": [("GLIBC_2.2.5", 0)],
       "libc.so.6": [("GLIBC_2.9", 0), ("GLIBC_2.17", 0), ("GLIBC_2.28", WEAK)]}


class NeedsTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.file = Path(tmp.name) / "manytalk"

    def main(self, data: bytes, *arguments: str) -> tuple[int, str, str]:
        self.file.write_bytes(data)
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            status = elf_needs.main([str(self.file), *arguments])
        return status, out.getvalue(), err.getvalue()

    def test_the_libraries_and_the_highest_version_of_each(self):
        needs = elf_needs.read(elf(OLD))
        self.assertEqual(needs.libraries, list(OLD))
        self.assertEqual(needs.versions, [(library, version, bool(flags)) for library, some in OLD.items()
                                          for version, flags in some])
        status, out, err = self.main(elf(OLD), "--check")
        self.assertEqual((status, err), (0, ""))
        self.assertIn("x86_64, needs libgcc_s.so.1, libm.so.6, libc.so.6", out)
        self.assertIn("libc.so.6: up to GLIBC_2.28", out, "2.28 is above 2.9")
        self.assertIn("it runs on glibc 2.28 and later", out)

    def test_a_newer_version_fails_also_where_it_is_weak(self):
        # The loader starts a program whose weak version is missing, and says so at every start.
        for flags, word in ((0, ""), (WEAK, " (weakly)")):
            with self.subTest(flags=flags):
                newer = dict(OLD, **{"libc.so.6": [("GLIBC_2.17", 0), ("GLIBC_2.39", flags)]})
                status, _, err = self.main(elf(newer), "--check")
                self.assertEqual(status, 1)
                self.assertIn(f"it asks for GLIBC_2.39{word}, above glibc 2.28", err)
                self.assertEqual(self.main(elf(newer), "--check", "--glibc", "2.39")[0], 0)
                self.assertEqual(self.main(elf(newer))[0], 0, "without --check it only tells")

    def test_another_library_or_another_machine_fails(self):
        status, _, err = self.main(elf(dict(OLD, **{"libssl.so.3": []})), "--check")
        self.assertEqual(status, 1)
        self.assertIn("it needs libssl.so.3, which a system need not have", err)
        status, _, err = self.main(elf(OLD, machine=183), "--check")
        self.assertEqual(status, 1)
        self.assertIn("it is for aarch64, not x86_64", err)

    def test_a_static_program_needs_nothing(self):
        status, out, _ = self.main(elf({}, dynamic=False), "--check")
        self.assertEqual(status, 0)
        self.assertIn("linked statically", out)

    def test_what_is_no_elf_file(self):
        for data in (b"#!/bin/sh\n", b"", elf(OLD)[:100], b"\x7fELF\x01\x01" + b"\0" * 80):
            with self.subTest(data=data[:8]):
                status, _, err = self.main(data)
                self.assertEqual(status, 2)
                self.assertIn("elf_needs: ", err)


@unittest.skipIf(proctree.WINDOWS, "the stand-in programs are shell scripts, which Windows does not start")
class BuildScriptTests(unittest.TestCase):
    """The script over stand-ins for the programs it calls, which write down their arguments."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        for name in ("linux-build.sh", "release-flags.sh"):
            self.write(f"checkout/scripts/{name}", (REPO / "scripts" / name).read_text(encoding="utf-8"))
        self.write("bin/uname", '#!/bin/sh\ncase $1 in -s) echo "${UNAME_S:-Linux}" ;; -m) echo x86_64 ;; esac\n')
        self.write("bin/rustc", "#!/bin/sh\ncase $1 in --print) echo /opt/toolchain ;; "
                                "*) echo 'host: x86_64-unknown-linux-gnu' ;; esac\n")
        for name in ("cargo", "docker", "bwrap", "python3"):
            self.write(f"bin/{name}", f'#!/bin/sh\necho "{name} $*" >> "$CALLS"\n')

    def write(self, name: str, text: str) -> Path:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        path.chmod(0o755)
        return path

    def build(self, *arguments: str, **variables: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        calls = self.root / "calls"
        calls.unlink(missing_ok=True)
        environment = {k: v for k, v in os.environ.items() if not k.startswith(("CARGO", "RUST", "MT_"))}
        environment.update(PATH=f"{self.root / 'bin'}{os.pathsep}{environment['PATH']}", CALLS=str(calls),
                           CARGO_HOME=str(self.root / "cargo"), **variables)
        done = subprocess.run([BASH, str(self.root / "checkout" / "scripts" / "linux-build.sh"), *arguments],
                              env=environment, capture_output=True, text=True, timeout=60)
        return done, calls.read_text(encoding="utf-8").split("\n") if calls.is_file() else []

    def test_in_a_container(self):
        done, calls = self.build()
        self.assertEqual(done.returncode, 0, done.stderr)
        text = "\n".join(calls)
        self.assertTrue(calls[0].startswith("cargo fetch --locked"), calls)
        self.assertRegex(text, r"docker run --rm .* quay\.io/almalinuxorg/almalinux@sha256:[0-9a-f]{64} ")
        checkout, cargo = self.root / "checkout", self.root / "cargo"
        for word in (f"--volume {checkout}:{checkout} ", f"--volume {cargo}:{cargo} ",
                     "--volume /opt/toolchain:/opt/toolchain:ro ", f"--remap-path-prefix={cargo}=/cargo",
                     "cargo build --release --locked -p manytalk", "CARGO_NET_OFFLINE=true"):
            self.assertIn(word, text)
        self.assertNotIn("bwrap", text)
        self.assertIn("python3 -I tools/elf_needs.py --check target/release/manytalk", calls)

    def test_in_the_files_of_an_older_system(self):
        for by_option in (True, False):
            with self.subTest(by_option=by_option):
                system = self.root / "system"
                arguments = ("--root", str(system)) if by_option else ()
                variables = {} if by_option else {"MT_LINUX_ROOT": str(system)}
                if not (system / "usr").exists():
                    self.assertIn("has no usr/bin/gcc", self.build(*arguments, **variables)[0].stderr)
                    self.write("system/usr/bin/gcc", "")
                    self.write("system/etc/os-release", 'PRETTY_NAME="AlmaLinux 8.10"\n')
                done, calls = self.build(*arguments, **variables)
                self.assertEqual(done.returncode, 0, done.stderr)
                self.assertIn("in AlmaLinux 8.10", done.stdout)
                text = "\n".join(calls)
                self.assertIn(f"--ro-bind {system}/usr /usr ", text)
                self.assertIn("--unshare-net", text)
                self.assertIn("cargo build --release --locked -p manytalk", text)
                self.assertNotIn("docker", text)

    def test_elsewhere_it_says_so(self):
        done, calls = self.build(UNAME_S="Darwin")
        self.assertEqual((done.returncode, calls), (1, []))
        self.assertIn("on Linux on x86-64 alone", done.stderr)
        self.assertEqual(self.build("--frobnicate")[0].returncode, 2)


if __name__ == "__main__":
    unittest.main()
