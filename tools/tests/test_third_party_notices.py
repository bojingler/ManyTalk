"""Tests for tools/third_party_notices.py, the release archive's third-party notice (ADR-021 G.1 as
the administrator's decision D154 amends it; slice WS-K48): over a stand-in toolchain built here —
the two copyright records, ``licenses/`` and a target's rlibs — and stand-in binaries, the notice's
sections (the standard library under MIT elected from ``Apache-2.0 OR MIT``, each crate's entry from
``COPYRIGHT-library.html``, then ``COPYRIGHT.html``, then the supplement, core's Unicode data,
compiler_builtins with the LLVM exception, the Windows C runtime), its determinism and the absence
of any path of the machine; and every refusal: a crate without an entry, without MIT or without its
MIT text, an in-tree entry the list does not place, a binary naming a crate, a version or a commit
the list does not cover or of another format, a sysroot whose runtime rlibs disagree with the list,
a crate of ``cargo tree`` outside ManyTalk's own. Last, the committed list itself, and against the
installed toolchain when it is the list's."""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import re
import sys
import tempfile
import textwrap
import tomllib
import unittest
from pathlib import Path

from helpers import TOOLS

import third_party_notices as tpn

COMMIT = "58cf8f9c35b355199727627d07ae34a4e2846d67"
OTHER_COMMIT = "0123456789abcdef0123456789abcdef01234567"
MACHO = b"\xcf\xfa\xed\xfe" + b"\0" * 60
PE = b"MZ" + b"\0" * 62

MIT = ("MIT License\n\nCopyright (c) <year> <copyright holders>\n\nPermission is hereby granted, free of "
       "charge, to any person obtaining a copy of this software, to deal in the Software without "
       "restriction.\n\nThe above copyright notice and this permission notice shall be included in all "
       "copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\".\n")
UNICODE = "UNICODE LICENSE V3\n\nCOPYRIGHT AND PERMISSION NOTICE\n\nCopyright \u00a9 1991-2024 Unicode, Inc.\n"
LLVM = "---- LLVM Exceptions to the Apache 2.0 License ----\n\n   As an exception, if, as a result of ...\n"


def crate_entry(name: str, version: str, license: str, files: dict[str, str], authors: str = "") -> str:
    notices = "".join(f"""
            <details>
                <summary><code>{file}</code></summary>
                <pre>
{text}
                </pre>
            </details>
""" for file, text in files.items())
    return f"""
    <h3>\N{PACKAGE} {name}-{version}</h3>
    <p><b>URL:</b> <a href="https://crates.io/crates/{name}/{version}">https://crates.io/crates/{name}/{version}</a></p>
    <p><b>Authors:</b> {authors}</p>
    <p><b>License:</b> {license}</p>
        <p><b>Notices:</b>
        {notices}
        </p>
"""


def in_tree_div(path: str, license: str, copyrights: list[str], inner: str = "") -> str:
    lines = "".join(f"    <p><b>Copyright:</b> {line}</p>\n" for line in copyrights)
    exceptions = f"    <p><b>Exceptions:</b></p>\n{inner}" if inner else ""
    return (f'<div style="border:1px solid black; padding: 5px;">\n    <p>\n    <b>File/Directory:</b> '
            f"<code>{path}</code>\n    </p>\n    <p><b>License:</b> {license}</p>\n{lines}{exceptions}</div>\n")


ROOT_COPYRIGHT = "The Rust Project Developers (see https://thanks.rust-lang.org)"
IN_TREE = in_tree_div(".", "Apache-2.0 OR MIT", [ROOT_COPYRIGHT],
                      in_tree_div("library/core/src/unicode", "Unicode-3.0", ["1991-2024 Unicode, Inc"],
                                  in_tree_div("mod.rs", "Apache-2.0 OR MIT", [ROOT_COPYRIGHT]))
                      + in_tree_div("library/backtrace", "Apache-2.0 OR MIT", ["2014 Alex Crichton", ROOT_COPYRIGHT])
                      + in_tree_div("library/std/src/sys/sync/mutex/fuchsia.rs", "BSD-2-Clause AND (Apache-2.0 OR MIT)",
                                    ["2016 The Fuchsia Authors", ROOT_COPYRIGHT]))


def record(title: str, in_tree: str, crates: str) -> str:
    return (f"<!DOCTYPE html>\n<html>\n<body>\n<h1>{title}</h1>\n<h2 id=\"in-tree-files\">In-tree files</h2>\n"
            f"{in_tree}\n<h2 id=\"out-of-tree-dependencies\">Out-of-tree dependencies</h2>\n{crates}\n</body>\n</html>\n")


LIBRARY_CRATES = (crate_entry("cfg-if", "1.0.4", "MIT OR Apache-2.0",
                              {"LICENSE-APACHE": "Apache License", "LICENSE-MIT": "Copyright (c) 2014 Alex Crichton\n\n"
                               "Permission is hereby granted &#34;for cfg-if&#34;"}, "Alex Crichton &#60;alex@example.org&#62;")
                  + crate_entry("hashbrown", "0.17.1", "MIT OR Apache-2.0",
                                {"LICENSE-APACHE": "Apache License", "LICENSE-MIT": "Copyright (c) 2016 Amanieu d'Antras\n\n"
                                 "Permission is hereby granted for hashbrown"})
                  + crate_entry("clap", "4.6.0", "MIT OR Apache-2.0", {"LICENSE-MIT": "tooling, never linked"}))
TOOLCHAIN_CRATES = (crate_entry("object", "0.39.1", "Apache-2.0 OR MIT",
                                {"LICENSE-APACHE": "Apache License", "LICENSE-MIT": "Copyright (c) 2015 The Gimli Developers\n\n"
                                 "Permission is hereby granted for object"})
                    + crate_entry("cfg-if", "1.0.4", "MIT OR Apache-2.0", {"LICENSE-MIT": "the library record's copy wins"}))

LIST = textwrap.dedent(f'''
    not_linked = ["test"]

    [toolchain]
    rustc = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    commit = "{COMMIT}"

    [in_tree]
    carried = [".", "library/backtrace", "library/core/src/unicode", "library/core/src/unicode/mod.rs"]

    [in_tree.left_out]
    "library/std/src/sys/sync/mutex/fuchsia.rs" = "compiled only for Fuchsia targets"

    [targets.aarch64-apple-darwin]
    name = "macOS arm64"
    in_tree = ["compiler_builtins", "core", "std"]
    crates = ["addr2line 0.27.1", "cfg-if 1.0.4", "hashbrown 0.17.1", "object 0.39.1"]

    [targets.x86_64-pc-windows-msvc]
    name = "Windows x86_64"
    in_tree = ["compiler_builtins", "core", "std"]
    crates = ["cfg-if 1.0.4", "hashbrown 0.17.1"]
    c_runtime = "msvc-static"

    [compiler_builtins]
    license = "MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)"
    source = "the Rust source at the toolchain's commit"
    statement = \'\'\'
    Copyright (c) 2009-2016 by the contributors listed in CREDITS.TXT\'\'\'

    [supplement."addr2line 0.27.1"]
    license = "Apache-2.0 OR MIT"
    source = "the crates.io package addr2line-0.27.1"
    file = "LICENSE-MIT"
    text = \'\'\'
    Copyright (c) 2016-2018 The gimli Developers

    Permission is hereby granted for addr2line
    \'\'\'
''').lstrip("\n")

TREE = textwrap.dedent('''
    manytalk v0.6.0 (/work/crates/manytalk)
    mt-core v0.6.0 (/work/crates/mt-core)
    mt-heap v0.6.0 (/work/crates/mt-heap) (*)
''').lstrip("\n")


def binary(*paths: str, magic: bytes = MACHO, commit: str = COMMIT) -> bytes:
    """A stand-in executable: the format's magic, then its panic locations' strings."""
    strings = [f"/rustc/{commit}/library/core/src/panicking.rs"] if commit else []
    return magic + b"\0".join(s.encode() for s in strings + list(paths)) + b"\0"


class Toolchain:
    """A stand-in toolchain under ``root``: the records beside the sysroot and a target's rlibs."""

    def __init__(self, root: Path) -> None:
        self.root = root
        doc = root / "share" / "doc" / "rust"
        (doc / "licenses").mkdir(parents=True)
        self.library = doc / "COPYRIGHT-library.html"
        self.library.write_text(record("Copyright notices for The Rust Standard Library", IN_TREE, LIBRARY_CRATES),
                                encoding="utf-8")
        (doc / "COPYRIGHT.html").write_text(record("Copyright notices for The Rust Project", "", TOOLCHAIN_CRATES),
                                            encoding="utf-8")
        (doc / "licenses" / "MIT.txt").write_text(MIT, encoding="utf-8")
        (doc / "licenses" / "Unicode-3.0.txt").write_text(UNICODE, encoding="utf-8")
        (doc / "licenses" / "LLVM-exception.txt").write_text(LLVM, encoding="utf-8")
        for name, strings in (("std", [f"/rustc/{COMMIT}/library/std/src/rt.rs", "/rust/deps/addr2line-0.27.1\0"]),
                              ("core", [f"/rustc/{COMMIT}/library/core/src/lib.rs"]),
                              ("compiler_builtins", []),
                              ("addr2line", ["/rust/deps/addr2line-0.27.1/src/lib.rs"]),
                              ("cfg_if", ["/rust/deps/cfg-if-1.0.4/src/lib.rs", "rust/deps/cfg-if-1.0.4clang"]),
                              ("hashbrown", ["/rust/deps/hashbrown-0.17.1/src/raw.rs",
                                             "/rust/deps/hashbrown-0.17.15f064d32fe496a8"]),
                              ("object", []),
                              ("test", ["/rust/deps/getopts-0.2.24/src/lib.rs"])):
            self.rlib("aarch64-apple-darwin", name, *strings)
        for name in ("std", "core", "compiler_builtins", "cfg_if", "hashbrown", "test"):
            self.rlib("x86_64-pc-windows-msvc", name, f"/rustc/{COMMIT}\\library\\std\\src\\lib.rs")

    def rlib(self, target: str, name: str, *strings: str) -> Path:
        libdir = self.root / "lib" / "rustlib" / target / "lib"
        libdir.mkdir(parents=True, exist_ok=True)
        path = libdir / f"lib{name}-0123456789abcdef.rlib"
        path.write_bytes(b"!<arch>\n" + b"\0".join(s.encode() for s in strings) + b"\0")
        return path


class NoticeTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.toolchain = Toolchain(self.tmp / "sysroot")
        self.list = self.tmp / "list.toml"
        self.list.write_text(LIST, encoding="utf-8")
        self.tree = self.tmp / "tree.txt"
        self.tree.write_text(TREE, encoding="utf-8")
        self.binary = self.tmp / "manytalk"
        self.binary.write_bytes(binary("/rust/deps/addr2line-0.27.1/src/lib.rs",
                                       "/rust/deps/hashbrown-0.17.1/src/raw/mod.rs"))
        self.out = self.tmp / "out" / tpn.NOTICE_NAME
        self.out.parent.mkdir()

    def write(self, *extra: str, target: str = "aarch64-apple-darwin", binary_path: Path | None = None):
        argv = ["write", "--binary", str(binary_path or self.binary), "--out", str(self.out), "--version", "0.7.0",
                "--target", target, "--sysroot", str(self.toolchain.root), "--list", str(self.list),
                "--cargo-tree", str(self.tree), *extra]
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(argv)
        return status, stdout.getvalue(), stderr.getvalue()

    def assert_refused(self, *needles: str, **kwargs) -> str:
        status, _, stderr = self.write(**kwargs)
        self.assertEqual(status, 1, stderr)
        self.assertIn("third_party_notices: FAILED: the notice would not cover what the binary links", stderr)
        for needle in needles:
            self.assertIn(needle, stderr)
        self.assertFalse(self.out.exists(), "no notice is written")
        self.assertEqual(list(self.out.parent.iterdir()), [], "nor a partial one")
        return stderr

    def test_the_notice_covers_the_standard_library_its_crates_unicode_and_compiler_builtins(self):
        status, stdout, stderr = self.write()
        self.assertEqual(status, 0, stderr)
        notice = self.out.read_text(encoding="utf-8")
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk 0.7.0, macOS arm64 "
                                          "(aarch64-apple-darwin)\n"))
        self.assertIn("ManyTalk is licensed under the MIT License: see LICENSE beside this file.", notice)
        self.assertIn("rustc 1.99.1 (58cf8f9c3 2026-10-13)", notice)
        # 1. The standard library: MIT elected, its copyright, the parts with copyrights of their own.
        self.assertIn("1. The Rust standard library", notice)
        self.assertIn("Crates: compiler_builtins, core, std", notice)
        self.assertIn("License: MIT (elected from Apache-2.0 OR MIT)", notice)
        self.assertIn(f"Copyright (c) {ROOT_COPYRIGHT}", notice)
        self.assertIn("library/backtrace: 2014 Alex Crichton;", notice)
        self.assertNotIn("library/core/src/unicode/mod.rs", notice, "the root's own copyright is not repeated")
        self.assertNotIn("<year>", notice)
        self.assertNotIn("Fuchsia", notice, "an entry the list leaves out is not carried")
        self.assertEqual(notice.count("MIT License\n"), 2, "std's and compiler_builtins' MIT texts, one title each")
        # 2. The crates in name order, each from the first source holding it.
        self.assertLess(notice.index("2.1 addr2line 0.27.1"), notice.index("2.2 cfg-if 1.0.4"))
        self.assertLess(notice.index("2.3 hashbrown 0.17.1"), notice.index("2.4 object 0.39.1"))
        self.assertIn("Text: LICENSE-MIT, from the crate's package (the toolchain's records lack it)", notice)
        self.assertIn("Text: LICENSE-MIT, from the toolchain's COPYRIGHT-library.html", notice)
        self.assertIn("Text: LICENSE-MIT, from the toolchain's COPYRIGHT.html", notice)
        self.assertIn('Permission is hereby granted "for cfg-if"', notice, "the record's entities unescaped")
        self.assertIn("Authors: Alex Crichton <alex@example.org>", notice)
        self.assertNotIn("the library record's copy wins", notice)
        self.assertNotIn("\nApache License\n", notice, "MIT elected: no Apache text")
        self.assertNotIn("clap", notice, "the record's tooling is not linked")
        # 3. compiler_builtins with the LLVM exception; 4. core's Unicode data.
        self.assertIn("3. compiler_builtins and LLVM's compiler-rt", notice)
        self.assertIn("Copyright (c) 2009-2016 by the contributors listed in CREDITS.TXT", notice)
        self.assertIn("---- LLVM Exceptions to the Apache 2.0 License ----", notice)
        self.assertIn("4. Core's Unicode data (Unicode-3.0)", notice)
        self.assertIn("library/core/src/unicode is under a licence of its own: section 4.", notice)
        self.assertIn("Copyright \u00a9 1991-2024 Unicode, Inc.", notice)
        self.assertNotIn("Microsoft C runtime", notice)
        self.assertIn("third_party_notices: aarch64-apple-darwin, rustc 1.99.1", stdout)
        self.assertIn("2 from COPYRIGHT-library.html, 1 from COPYRIGHT.html, 1 from the supplement", stdout)

    def test_the_notice_is_deterministic_plain_text_without_a_path_of_the_machine(self):
        self.assertEqual(self.write()[0], 0)
        first = self.out.read_bytes()
        self.assertEqual(self.write()[0], 0)
        self.assertEqual(self.out.read_bytes(), first)
        self.assertNotIn(b"\r", first)
        text = first.decode("utf-8")
        for path in (str(self.tmp), self.tmp.name, "/work/", "sysroot", os.path.expanduser("~"), "C:\\", "/Users/"):
            self.assertNotIn(path, text)
        self.assertTrue(text.endswith(".\n") and not text.endswith("\n\n"))

    def test_the_windows_notice_names_the_static_c_runtime(self):
        self.binary.write_bytes(binary("C:\\rust\\deps\\hashbrown-0.17.1\\src\\raw.rs", magic=PE))
        status, _, stderr = self.write(target="x86_64-pc-windows-msvc")
        self.assertEqual(status, 0, stderr)
        notice = self.out.read_text(encoding="utf-8")
        self.assertIn("Third-party notices for ManyTalk 0.7.0, Windows x86_64 (x86_64-pc-windows-msvc)", notice)
        self.assertIn("5. The Microsoft C runtime", notice)
        self.assertIn("links Microsoft's C runtime statically", notice)
        self.assertNotIn("addr2line", notice)
        self.assertNotIn("object 0.39.1", notice)

    def test_a_crate_without_an_entry_is_refused(self):
        self.list.write_text(LIST.replace('"object 0.39.1"', '"object 0.39.1", "miniz_oxide 0.9.1"'), encoding="utf-8")
        self.toolchain.rlib("aarch64-apple-darwin", "miniz_oxide")
        self.assert_refused("miniz_oxide 0.9.1 has no entry in the toolchain's COPYRIGHT-library.html or "
                            "COPYRIGHT.html, nor in the list's supplement")

    def test_a_crate_at_a_version_the_records_lack_is_refused(self):
        self.list.write_text(LIST.replace('"hashbrown 0.17.1"', '"hashbrown 0.17.2"'), encoding="utf-8")
        self.binary.write_bytes(binary("/rust/deps/hashbrown-0.17.2/src/raw.rs"))
        stderr = self.assert_refused("hashbrown 0.17.2 has no entry")
        self.assertIn("the toolchain's hashbrown rlib for aarch64-apple-darwin names hashbrown 0.17.1, the list "
                      "hashbrown 0.17.2", stderr)

    def test_a_crate_without_mit_or_its_text_is_refused(self):
        self.toolchain.library.write_text(self.toolchain.library.read_text(encoding="utf-8")
                                          .replace("<p><b>License:</b> MIT OR Apache-2.0</p>",
                                                   "<p><b>License:</b> Apache-2.0</p>", 1), encoding="utf-8")
        self.assert_refused("cfg-if 1.0.4 (COPYRIGHT-library.html) is licensed Apache-2.0, which offers no MIT")
        self.toolchain.library.write_text(record("x", IN_TREE, LIBRARY_CRATES.replace(
            "<summary><code>LICENSE-MIT</code></summary>", "<summary><code>COPYRIGHT</code></summary>", 2)),
            encoding="utf-8")
        self.assert_refused("cfg-if 1.0.4 (COPYRIGHT-library.html) carries no MIT licence text")

    def test_an_in_tree_entry_the_list_does_not_place_is_refused(self):
        extra = in_tree_div("library/std/src/sync/mpmc", "Apache-2.0 OR MIT", ["2019 The Crossbeam Project Developers"])
        self.toolchain.library.write_text(record("x", IN_TREE + extra, LIBRARY_CRATES), encoding="utf-8")
        self.assert_refused("has the in-tree entry library/std/src/sync/mpmc (Apache-2.0 OR MIT), which the list "
                            "neither carries nor leaves out")

    def test_a_crate_the_binary_links_beyond_the_list_is_refused(self):
        self.binary.write_bytes(binary("/rust/deps/hashbrown-0.17.1/src/raw.rs", "/rust/deps/foldhash-0.2.0/src/lib.rs"))
        self.assert_refused("the binary links the crate foldhash 0.2.0, which the list for aarch64-apple-darwin lacks")

    def test_a_crates_io_crate_of_a_cargo_build_is_refused(self):
        # A crate of ManyTalk's own graph shows by its registry path; the notice names none.
        self.binary.write_bytes(binary("/home/u/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde-1.0.228/src/de.rs"))
        self.assert_refused("the binary links the crate serde 1.0.228")

    def test_another_version_in_the_binary_is_refused(self):
        self.binary.write_bytes(binary("/rust/deps/hashbrown-0.17.2/src/raw.rs"))
        self.assert_refused("the binary links hashbrown 0.17.2, the list for aarch64-apple-darwin hashbrown 0.17.1")

    def test_a_binary_of_another_toolchain_or_none_is_refused(self):
        self.binary.write_bytes(binary(commit=OTHER_COMMIT))
        self.assert_refused("the binary was built by rustc commit 012345678, the list is for rustc 1.99.1")
        self.binary.write_bytes(binary(commit=""))
        self.assert_refused("the binary names no rustc commit")

    def test_a_binary_of_another_format_is_refused(self):
        self.binary.write_bytes(binary(magic=PE))
        self.assert_refused("the binary is a PE file, not aarch64-apple-darwin's Mach-O")
        self.binary.write_bytes(b"#!/bin/sh\necho stub\n")
        self.assert_refused("the binary is no executable")

    def test_the_sysroot_must_agree_with_the_list(self):
        foldhash = self.toolchain.rlib("aarch64-apple-darwin", "foldhash")
        self.assert_refused("standard library has the crate foldhash, which the list neither names for "
                            "aarch64-apple-darwin nor counts as not linked")
        foldhash.unlink()
        next((self.toolchain.root / "lib" / "rustlib" / "aarch64-apple-darwin" / "lib").glob("libobject-*")).unlink()
        self.assert_refused("the list names object for aarch64-apple-darwin, which the toolchain's standard library lacks")

    def test_an_rlib_of_another_commit_or_crate_is_refused(self):
        self.toolchain.rlib("aarch64-apple-darwin", "std", f"/rustc/{OTHER_COMMIT}/library/std/src/rt.rs",
                            "/rust/deps/memchr-2.8.3\0")
        stderr = self.assert_refused("the toolchain's std rlib for aarch64-apple-darwin was built from rustc commit "
                                     "012345678")
        self.assertIn("the toolchain's std rlib for aarch64-apple-darwin names the crate memchr 2.8.3, which the "
                      "list lacks", stderr)

    def test_the_not_linked_rlibs_are_not_read(self):
        # test's getopts is the test harness's, never linked: no refusal for it.
        status, _, stderr = self.write()
        self.assertEqual(status, 0, stderr)

    def test_a_missing_target_library_is_refused(self):
        self.list.write_text(LIST + '\n[targets.aarch64-pc-windows-msvc]\nname = "Windows arm64"\nin_tree = ["std"]\n',
                             encoding="utf-8")
        self.binary.write_bytes(binary(magic=PE))
        self.assert_refused("the toolchain has no standard library for aarch64-pc-windows-msvc "
                            "(rustup target add aarch64-pc-windows-msvc)", target="aarch64-pc-windows-msvc")

    def test_a_cargo_tree_crate_outside_manytalk_is_refused(self):
        self.tree.write_text(TREE + "serde v1.0.228\n", encoding="utf-8")
        self.assert_refused("cargo tree -p manytalk -e normal --target aarch64-apple-darwin names serde 1.0.228, "
                            "which the list lacks")
        self.tree.write_text("", encoding="utf-8")
        self.assert_refused("cargo tree's output names no manytalk package")

    def test_an_unknown_target_is_refused(self):
        status, _, stderr = self.write(target="x86_64-unknown-linux-gnu")
        self.assertEqual(status, 1)
        self.assertIn("the list has no target x86_64-unknown-linux-gnu", stderr)

    def test_a_missing_record_or_licence_text_is_refused(self):
        (self.toolchain.root / "share" / "doc" / "rust" / "licenses" / "LLVM-exception.txt").unlink()
        self.assert_refused("the toolchain has no share/doc/rust/licenses/LLVM-exception.txt")
        self.toolchain.library.unlink()
        self.assert_refused("the toolchain has no COPYRIGHT-library.html")

    def test_a_supplement_entry_the_records_now_hold_is_noted(self):
        self.toolchain.library.write_text(record("x", IN_TREE, LIBRARY_CRATES + crate_entry(
            "addr2line", "0.27.1", "Apache-2.0 OR MIT", {"LICENSE-MIT": "Permission is hereby granted for addr2line"})),
            encoding="utf-8")
        status, stdout, stderr = self.write()
        self.assertEqual(status, 0, stderr)
        self.assertIn("the supplement's addr2line 0.27.1 is in the toolchain's COPYRIGHT-library.html now", stdout)
        self.assertIn("Text: LICENSE-MIT, from the toolchain's COPYRIGHT-library.html",
                      self.out.read_text(encoding="utf-8").split("2.1 addr2line")[1])

    def test_check_runs_the_lists_checks_without_a_binary(self):
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["check", "--sysroot", str(self.toolchain.root), "--list", str(self.list)])
        self.assertEqual(status, 0, stderr.getvalue())
        self.assertIn("aarch64-apple-darwin: the list holds for rustc 1.99.1", stdout.getvalue())
        self.assertIn("x86_64-pc-windows-msvc: the list holds", stdout.getvalue())
        self.toolchain.rlib("x86_64-pc-windows-msvc", "windows_link")
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(stderr):
            self.assertEqual(tpn.main(["check", "--sysroot", str(self.toolchain.root), "--list", str(self.list)]), 1)
        self.assertIn("x86_64-pc-windows-msvc: FAILED", stderr.getvalue())
        self.assertIn("has the crate windows_link", stderr.getvalue())

    def test_the_command_line(self):
        command = [sys.executable, "-B", str(TOOLS / "third_party_notices.py"), "write", "--binary", str(self.binary),
                   "--out", str(self.out), "--target", "aarch64-apple-darwin", "--sysroot", str(self.toolchain.root),
                   "--list", str(self.list), "--cargo-tree", str(self.tree)]
        result = subprocess.run(command, capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.out.read_text(encoding="utf-8").startswith("Third-party notices for ManyTalk, macOS arm64"))
        result = subprocess.run(command[:3] + ["write"], capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 2, "a missing argument")


class PartsTests(unittest.TestCase):
    def test_mit_is_elected_from_a_plain_choice_only(self):
        for expression in ("MIT", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT/Apache-2.0", "Unlicense OR MIT",
                           "0BSD OR MIT OR Apache-2.0", "MIT OR Zlib OR Apache-2.0"):
            self.assertTrue(tpn.elect_mit(expression), expression)
        for expression in ("Apache-2.0", "MIT AND Apache-2.0", "Apache-2.0 WITH LLVM-exception",
                           "(MIT OR Apache-2.0) AND Unicode-3.0", "MIT-0", "Zlib"):
            self.assertFalse(tpn.elect_mit(expression), expression)

    def test_a_version_ends_at_a_separator(self):
        crates, commits = tpn.scan(b"/rust/deps/hashbrown-0.17.15f064d32\0/rust/deps/gimli-0.34.042864d0883ae\0"
                                   b"/rust/deps/gimli-0.34.0/src/read.rs\0C:\\rust\\deps\\cfg-if-1.0.4\\src\0"
                                   b"/rust/deps/wasip2-1.0.4+wasi-0.2.12/src/lib.rs\0/rust/deps/object-0.39.1\0"
                                   b"/rustc/" + COMMIT.encode() + b"/library/core\0/rustc/abc/library\0")
        self.assertEqual(crates, {("gimli", "0.34.0"), ("cfg-if", "1.0.4"), ("wasip2", "1.0.4+wasi-0.2.12"),
                                  ("object", "0.39.1")})
        self.assertEqual(commits, {COMMIT})

    def test_nested_in_tree_entries_join_their_parents_paths(self):
        entries = tpn.parse_in_tree(record("x", IN_TREE, ""))
        self.assertEqual([(e.path, e.license) for e in entries],
                         [(".", "Apache-2.0 OR MIT"), ("library/core/src/unicode", "Unicode-3.0"),
                          ("library/core/src/unicode/mod.rs", "Apache-2.0 OR MIT"),
                          ("library/backtrace", "Apache-2.0 OR MIT"),
                          ("library/std/src/sys/sync/mutex/fuchsia.rs", "BSD-2-Clause AND (Apache-2.0 OR MIT)")])
        self.assertEqual(entries[3].copyrights, ["2014 Alex Crichton", ROOT_COPYRIGHT])

    def test_the_records_crates_are_named_by_their_urls(self):
        crates = tpn.parse_crates(record("x", "", crate_entry("wasip2", "1.0.4+wasi-0.2.12", "MIT", {"LICENSE": "t"})),
                                  "COPYRIGHT.html")
        self.assertEqual(list(crates), ["wasip2 1.0.4+wasi-0.2.12"])
        self.assertEqual(crates["wasip2 1.0.4+wasi-0.2.12"].notices, [("LICENSE", "t")])


class CommittedListTests(unittest.TestCase):
    """The committed list (tools/third_party_notices.toml) and, where the installed toolchain is the
    list's, the list against it."""

    def setUp(self) -> None:
        self.listing = tpn.load_list(tpn.LIST)

    def test_the_list_names_the_shipped_targets_and_uses_its_supplement(self):
        self.assertEqual(set(self.listing.targets), {"aarch64-apple-darwin", "x86_64-pc-windows-msvc"})
        self.assertRegex(self.listing.commit, r"^[0-9a-f]{40}$")
        self.assertTrue(self.listing.rustc.startswith("rustc ") and self.listing.commit[:9] in self.listing.rustc)
        used = {f"{n} {v}" for target in self.listing.targets.values() for n, v in target.crates}
        self.assertLessEqual(set(self.listing.supplement), used)
        for key, crate in self.listing.supplement.items():
            self.assertTrue(tpn.elect_mit(crate.license), key)
            self.assertIsNotNone(tpn.mit_text(crate), key)
            self.assertIn("Permission is hereby granted", crate.notices[0][1], key)
        # Each supplement text names its package and digest, the checksum library/Cargo.lock pins.
        with tpn.LIST.open("rb") as handle:
            raw = tomllib.load(handle)
        for key, spec in raw["supplement"].items():
            name, _, version = key.partition(" ")
            self.assertRegex(spec["source"], rf"crates\.io package {re.escape(name)}-{re.escape(version)}, "
                                             r"SHA-256 [0-9a-f]{64}$")
        self.assertIn("LLVM-exception", self.listing.compiler_builtins["license"])
        self.assertEqual(self.listing.targets["x86_64-pc-windows-msvc"].c_runtime, "msvc-static")
        self.assertIn("windows_link", self.listing.targets["x86_64-pc-windows-msvc"].in_tree)

    def test_the_list_holds_for_the_installed_toolchain(self):
        try:
            sysroot = Path(tpn.rustc(tpn.REPO, "--print", "sysroot").strip())
            verbose = tpn.rustc(tpn.REPO, "-vV")
        except (OSError, tpn.Failure) as error:
            self.skipTest(f"no rustc: {error}")
        if f"commit-hash: {self.listing.commit}" not in verbose:
            self.skipTest(f"the installed toolchain is not the list's ({self.listing.rustc})")
        targets = [t for t in sorted(self.listing.targets) if (sysroot / "lib" / "rustlib" / t / "lib").is_dir()]
        if not targets:
            self.skipTest("the toolchain has none of the list's targets")
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["check", "--sysroot", str(sysroot), *[a for t in targets for a in ("--target", t)]])
        self.assertEqual(status, 0, stderr.getvalue())
        for target in targets:
            self.assertIn(f"{target}: the list holds", stdout.getvalue())


if __name__ == "__main__":
    unittest.main()
