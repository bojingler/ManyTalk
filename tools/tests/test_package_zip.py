"""Tests for tools/package_zip.py, the Windows archive's zip and digest (ADR-024 E.1; slice WS-N1.2):
one top directory of the archive's name, the entries in sorted order, deflated, a directory's name
with its trailing slash, the executable's mode kept; the digest file in ``shasum -a 256``'s format;
the smoke test's unpacking with the modes restored on POSIX, refusing a name that would leave its
directory; the listing; the command line."""

from __future__ import annotations

import contextlib
import hashlib
import io
import os
import stat
import tempfile
import unittest
import zipfile
from pathlib import Path

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import package_zip

NAME = "manytalk-0.11.0-windows-x86_64"


def run(*argv: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = package_zip.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class PackageZipTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        top = self.root / "stage" / NAME
        for rel, text in {"manytalk.exe": "MZ stand-in\n", "kernel.mtimage": "image\n", "README.md": "# ManyTalk\n",
                          "corpus/Kernel-Objects/Object.class.st": "Class { #name : #Object }\n",
                          "corpus/Kernel-Objects/package.st": "Package { #name : #'Kernel-Objects' }\n",
                          "docs/maintain/adr/README.md": "# ADRs\n"}.items():
            path = top / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8", newline="\n")
        (top / "manytalk.exe").chmod(0o755)
        self.archive = self.root / f"{NAME}.zip"

    def test_the_archive_holds_one_top_directory_in_sorted_order_deflated(self):
        code, out, err = run("zip", "--root", str(self.root / "stage"), "--name", NAME, "--out", str(self.archive))
        self.assertEqual(code, 0, err)
        self.assertIn(f"6 files under {NAME}/", out)
        with zipfile.ZipFile(self.archive) as archive:
            infos = archive.infolist()
            names = [info.filename for info in infos]
            self.assertEqual(names, sorted(names))
            self.assertEqual(names[0], f"{NAME}/")
            self.assertTrue(all(n.startswith(f"{NAME}/") for n in names), names)
            self.assertIn(f"{NAME}/corpus/", names)
            self.assertIn(f"{NAME}/corpus/Kernel-Objects/Object.class.st", names)
            files = [info for info in infos if not info.is_dir()]
            self.assertEqual(len(files), 6)
            self.assertTrue(all(info.compress_type == zipfile.ZIP_DEFLATED for info in files))
            exe = archive.getinfo(f"{NAME}/manytalk.exe")
            if os.name != "nt":
                self.assertEqual((exe.external_attr >> 16) & 0o777, 0o755)
            self.assertEqual(archive.read(f"{NAME}/README.md"), b"# ManyTalk\n")
        code, out, _ = run("list", str(self.archive))
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines(), names)

    def test_the_digest_is_shasums_format(self):
        run("zip", "--root", str(self.root / "stage"), "--name", NAME, "--out", str(self.archive))
        code, _, err = run("sha256", str(self.archive))
        self.assertEqual(code, 0, err)
        digest = (self.root / f"{NAME}.zip.sha256").read_bytes()
        self.assertEqual(digest, f"{hashlib.sha256(self.archive.read_bytes()).hexdigest()}  {NAME}.zip\n".encode())

    def test_the_smoke_tests_unpacking_restores_the_files_and_their_modes(self):
        run("zip", "--root", str(self.root / "stage"), "--name", NAME, "--out", str(self.archive))
        dest = self.root / "smoke"
        code, out, err = run("unzip", str(self.archive), str(dest))
        self.assertEqual(code, 0, err)
        self.assertIn("6 files unpacked", out)
        exe = dest / NAME / "manytalk.exe"
        self.assertEqual(exe.read_text(encoding="utf-8"), "MZ stand-in\n")
        if os.name != "nt":
            self.assertTrue(exe.stat().st_mode & stat.S_IXUSR)
        self.assertTrue((dest / NAME / "corpus" / "Kernel-Objects" / "package.st").is_file())

    def test_a_name_that_would_leave_the_directory_is_refused(self):
        evil = self.root / "evil.zip"
        for name in ("../outside.txt", "/etc/outside.txt", "C:/outside.txt", "a/../../outside.txt"):
            with self.subTest(name=name):
                with zipfile.ZipFile(evil, "w") as archive:
                    archive.writestr("fine.txt", "fine")
                    archive.writestr(name, "evil")
                code, _, err = run("unzip", str(evil), str(self.root / "dest"))
                self.assertEqual(code, 1)
                self.assertIn("outside the directory", err)
                self.assertFalse((self.root / "dest" / "fine.txt").exists(), "nothing is written")

    def test_a_missing_directory_fails(self):
        code, _, err = run("zip", "--root", str(self.root / "stage"), "--name", "absent", "--out", str(self.archive))
        self.assertEqual(code, 1)
        self.assertIn("is not a directory", err)


if __name__ == "__main__":
    unittest.main()
