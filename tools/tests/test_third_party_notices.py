"""Tests for tools/third_party_notices.py, the release archive's third-party notice (ADR-021 G.1 as
the administrator's decision D154 amends it; slice WS-K48): over a stand-in toolchain built here —
the two copyright records, ``licenses/`` and a target's rlibs — and stand-in binaries, the notice's
sections (the standard library under MIT elected from ``Apache-2.0 OR MIT``, each crate's entry from
``COPYRIGHT-library.html``, then ``COPYRIGHT.html``, then the supplement, core's Unicode data,
compiler_builtins with the LLVM exception, the Windows C runtime), its determinism and the absence
of any path of the machine; and every refusal: a crate without an entry, without MIT or without its
MIT text, an in-tree entry the list does not place, a binary naming a crate, a version or a commit
the list does not cover or of another format, a sysroot whose runtime rlibs disagree with the list,
a crate of ``cargo tree`` that is no path crate of the workspace; a toolchain of another commit
refused with one message, ``check --warn``'s one warning line, ``refresh`` from a
``library/Cargo.lock``; and, after the review, a holder's line where the MIT text names none and the
notice's own lines within 78 columns. Last, the committed list itself, and against the installed
toolchain when it is the list's, and the gates that run it. Since slice WS-K52 (D161) the
repository's notice, ``combined``: every target in one notice, the shared texts once, and
``combined --check``, which fails on a tracked file the generator would not write and warns for a
toolchain the list is not for. Since TESSERA's slice 7a (ADR-007's amendment of 2026-12-24) the
crates ManyTalk itself links: ``crates`` writes them with their licence texts from stand-in packages,
the notice gives them a section of their own, and a crate added, removed or updated is refused."""

from __future__ import annotations

import contextlib
import io
import json
import os
import shutil
import subprocess
import re
import sys
import tempfile
import textwrap
import tomllib
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO, TOOLS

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
TOOLCHAIN_CRATES = (crate_entry("adler2", "2.0.1", "0BSD OR MIT OR Apache-2.0",
                                {"LICENSE-0BSD": "Copyright (C) Jonas Schievink &#60;jonas@example.org&#62;\n\n"
                                 "Permission to use", "LICENSE-APACHE": "Copyright [yyyy] [name of copyright owner]",
                                 "LICENSE-MIT": "Permission is hereby granted for adler2"}, "Jonas Schievink")
                    + crate_entry("object", "0.39.1", "Apache-2.0 OR MIT",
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
    crates = ["addr2line 0.27.1", "adler2 2.0.1", "cfg-if 1.0.4", "hashbrown 0.17.1", "object 0.39.1"]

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

# cargo tree's output over the stand-in workspace WORKSPACE (``--prefix none --format {p}``).
TREE = textwrap.dedent('''
    manytalk v0.6.0 (WORKSPACE/crates/manytalk)
    mt-core v0.6.0 (WORKSPACE/crates/mt-core)
    mt-macros v0.6.0 (proc-macro) (WORKSPACE/crates/mt-macros)
    mt-heap v0.6.0 (WORKSPACE/crates/mt-heap) (*)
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
                              ("adler2", []),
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


class NoticeCase(unittest.TestCase):
    """The stand-in toolchain, workspace and binary, and the commands over them."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.toolchain = Toolchain(self.tmp / "sysroot")
        self.list = self.tmp / "list.toml"
        self.list.write_text(LIST, encoding="utf-8")
        # The stand-in workspace: its root manifest's members, crates/*, each with a manifest.
        self.workspace = self.tmp / "workspace"
        for member in ("manytalk", "mt-core", "mt-macros", "mt-heap"):
            (self.workspace / "crates" / member).mkdir(parents=True)
            (self.workspace / "crates" / member / "Cargo.toml").write_text(f'[package]\nname = "{member}"\n')
        (self.workspace / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\n')
        self.tree = self.tmp / "tree.txt"
        self.set_tree(TREE)
        self.binary = self.tmp / "manytalk"
        self.binary.write_bytes(binary("/rust/deps/addr2line-0.27.1/src/lib.rs",
                                       "/rust/deps/hashbrown-0.17.1/src/raw/mod.rs"))
        self.out = self.tmp / "out" / tpn.NOTICE_NAME
        self.out.parent.mkdir()

    def set_tree(self, text: str) -> None:
        self.tree.write_text(text.replace("WORKSPACE", str(self.workspace)), encoding="utf-8")

    def write(self, *extra: str, target: str = "aarch64-apple-darwin", binary_path: Path | None = None):
        argv = ["write", "--binary", str(binary_path or self.binary), "--out", str(self.out), "--version", "0.7.0",
                "--target", target, "--sysroot", str(self.toolchain.root), "--list", str(self.list),
                "--cargo-tree", str(self.tree), "--workspace", str(self.workspace), *extra]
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

    def combined(self, *extra: str) -> tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["combined", "--sysroot", str(self.toolchain.root), "--list", str(self.list),
                               "--workspace", str(self.workspace), *extra])
        return status, stdout.getvalue(), stderr.getvalue()


class NoticeTests(NoticeCase):
    def test_the_notice_covers_the_standard_library_its_crates_unicode_and_compiler_builtins(self):
        status, stdout, stderr = self.write()
        self.assertEqual(status, 0, stderr)
        notice = self.out.read_text(encoding="utf-8")
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk 0.7.0, macOS arm64\n"))
        self.assertIn("\nTarget aarch64-apple-darwin, built by rustc 1.99.1 (58cf8f9c3 2026-10-13).\n", notice)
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
        self.assertLess(notice.index("2.1 addr2line 0.27.1"), notice.index("2.2 adler2 2.0.1"))
        self.assertLess(notice.index("2.3 cfg-if 1.0.4"), notice.index("2.4 hashbrown 0.17.1"))
        self.assertLess(notice.index("2.4 hashbrown 0.17.1"), notice.index("2.5 object 0.39.1"))
        # After the review: adler2's LICENSE-MIT names no holder; its LICENSE-0BSD's line is printed.
        adler2 = notice.split("2.2 adler2 2.0.1")[1].split("2.3 cfg-if")[0]
        self.assertIn("  Copyright (C) Jonas Schievink <jonas@example.org> (the crate's LICENSE-0BSD;\n"
                      "      its LICENSE-MIT names no holder)", adler2)
        self.assertNotIn("Copyright: Copyright", notice)
        self.assertNotIn("Copyright:", notice.split("2.3 cfg-if")[1].split("3. compiler")[0],
                         "a text naming its holder gets no extra line")
        self.assertIn("Text: LICENSE-MIT, from its crates.io package (the records lack it)", notice)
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
        self.assertIn("compiler_builtins as a whole is under MIT AND Apache-2.0 WITH LLVM-exception", notice)
        self.assertNotIn("Microsoft C runtime", notice)
        # After the review: the notice's own lines, and here every line, within 78 columns.
        self.assertEqual([line for line in notice.splitlines() if len(line) > 78], [])
        self.assertIn("third_party_notices: aarch64-apple-darwin, rustc 1.99.1", stdout)
        self.assertIn("2 from COPYRIGHT-library.html, 2 from COPYRIGHT.html, 1 from the supplement", stdout)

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
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk 0.7.0, Windows x86_64\n"))
        self.assertIn("Target x86_64-pc-windows-msvc", notice)
        self.assertIn("5. The Microsoft C runtime", notice)
        self.assertIn("links Microsoft's C runtime statically", notice)
        self.assertEqual([line for line in notice.splitlines() if len(line) > 78], [])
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

    def test_a_crate_naming_no_holder_anywhere_is_refused(self):
        self.toolchain.library.write_text(record("x", IN_TREE, LIBRARY_CRATES.replace(
            "Copyright (c) 2016 Amanieu d'Antras", "")), encoding="utf-8")
        self.assert_refused("hashbrown 0.17.1 (COPYRIGHT-library.html): its MIT text, its other licence files and "
                            "its authors name no copyright holder")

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

    def test_a_binary_of_another_toolchain_is_refused_with_one_message(self):
        # After the review: one short line naming the refresh, not a line per crate and rlib.
        self.binary.write_bytes(binary("/rust/deps/hashbrown-0.18.0/src/raw.rs", commit=OTHER_COMMIT))
        status, _, stderr = self.write()
        self.assertEqual(status, 1)
        self.assertEqual(stderr, "third_party_notices: FAILED: the binary was built by rustc commit 012345678, the "
                                 "list for 58cf8f9c3 (rustc 1.99.1 (58cf8f9c3 2026-10-13)): refresh the list as "
                                 "tools/third_party_notices.toml's header says (refresh --cargo-lock <its "
                                 "library/Cargo.lock>, then check --all)\n")
        self.assertFalse(self.out.exists())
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
        self.toolchain.rlib("aarch64-apple-darwin", "std", f"/rustc/{COMMIT}/library/std/src/rt.rs",
                            "/rust/deps/memchr-2.8.3\0")
        self.assert_refused("the toolchain's std rlib for aarch64-apple-darwin names the crate memchr 2.8.3, which the "
                            "list lacks")
        self.toolchain.rlib("aarch64-apple-darwin", "std", f"/rustc/{OTHER_COMMIT}/library/std/src/rt.rs",
                            "/rust/deps/memchr-2.8.3\0")
        status, _, stderr = self.write()
        self.assertEqual(status, 1)
        self.assertEqual(stderr.count("\n"), 1, "one message")
        self.assertIn("the toolchain's aarch64-apple-darwin standard library is of rustc commit 012345678, the list "
                      "for 58cf8f9c3", stderr)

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

    def test_a_cargo_tree_crate_outside_the_workspace_is_refused(self):
        self.set_tree(TREE + "serde v1.0.228\n")
        self.assert_refused("cargo tree -p manytalk -e normal,build --target aarch64-apple-darwin names serde "
                            "1.0.228, no member of the workspace, which the list lacks")
        # After the review: a name is no proof; a crate is ManyTalk's when it is a member of the
        # workspace — not a path crate elsewhere, nor one vendored inside the repository.
        self.set_tree(TREE + "mt-lookalike v1.0.0\n")
        self.assert_refused("names mt-lookalike 1.0.0, no member of the workspace")
        self.set_tree(TREE + f"mt-elsewhere v0.1.0 ({self.tmp / 'other' / 'mt-elsewhere'})\n")
        self.assert_refused("names mt-elsewhere 0.1.0, no member of the workspace")
        vendored = self.workspace / "vendor" / "mt-vendored"
        vendored.mkdir(parents=True)
        (vendored / "Cargo.toml").write_text('[package]\nname = "mt-vendored"\n')
        self.set_tree(TREE + "mt-vendored v0.1.0 (WORKSPACE/vendor/mt-vendored)\n")
        self.assert_refused("names mt-vendored 0.1.0, no member of the workspace")
        (self.workspace / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\nexclude = ["crates/mt-heap"]\n')
        self.set_tree(TREE)
        self.assert_refused("names mt-heap 0.6.0, no member of the workspace")
        self.set_tree("")
        self.assert_refused("cargo tree's output names no manytalk package")

    def test_cargo_tree_runs_over_normal_and_build_dependencies(self):
        completed = subprocess.CompletedProcess([], 0, stdout="manytalk v0.6.0 (/w)\n", stderr="")
        with mock.patch.object(tpn.subprocess, "run", return_value=completed) as run:
            self.assertEqual(tpn.run_cargo_tree(self.workspace, "aarch64-apple-darwin"), "manytalk v0.6.0 (/w)\n")
        self.assertEqual(run.call_args.args[0], ["cargo", "tree", "-p", "manytalk", "-e", "normal,build", "--target",
                                                 "aarch64-apple-darwin", "--prefix", "none", "--format", "{p}"])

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
            "addr2line", "0.27.1", "Apache-2.0 OR MIT",
            {"LICENSE-MIT": "Copyright (c) 2016-2018 The gimli Developers\n\nPermission is hereby granted"})),
            encoding="utf-8")
        status, stdout, stderr = self.write()
        self.assertEqual(status, 0, stderr)
        self.assertIn("the supplement's addr2line 0.27.1 is in the toolchain's COPYRIGHT-library.html now", stdout)
        self.assertIn("Text: LICENSE-MIT, from the toolchain's COPYRIGHT-library.html",
                      self.out.read_text(encoding="utf-8").split("2.1 addr2line")[1])

    def check(self, *extra: str) -> tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["check", "--sysroot", str(self.toolchain.root), "--list", str(self.list), *extra])
        return status, stdout.getvalue(), stderr.getvalue()

    def test_check_runs_the_lists_checks_without_a_binary(self):
        status, stdout, stderr = self.check("--all")
        self.assertEqual(status, 0, stderr)
        self.assertIn("aarch64-apple-darwin: the list holds for rustc 1.99.1", stdout)
        self.assertIn("x86_64-pc-windows-msvc: the list holds", stdout)
        self.toolchain.rlib("x86_64-pc-windows-msvc", "windows_link")
        status, _, stderr = self.check("--all")
        self.assertEqual(status, 1)
        self.assertIn("x86_64-pc-windows-msvc: FAILED", stderr)
        self.assertIn("has the crate windows_link", stderr)
        status, stdout, _ = self.check("--target", "aarch64-apple-darwin")
        self.assertEqual(status, 0, "one target alone")
        self.assertNotIn("x86_64", stdout)

    def test_check_warn_prints_one_warning_line_and_never_fails(self):
        # After the review (scripts/check.sh): a toolchain the list is not for, one line, exit 0.
        status, stdout, stderr = self.check("--all", "--warn")
        self.assertEqual((status, stderr), (0, ""))
        self.assertNotIn("WARNING", stdout)
        self.toolchain.rlib("aarch64-apple-darwin", "std", f"/rustc/{OTHER_COMMIT}/library/std/src/rt.rs")
        self.toolchain.rlib("x86_64-pc-windows-msvc", "std", f"/rustc/{OTHER_COMMIT}/library/std/src/rt.rs")
        status, stdout, stderr = self.check("--all", "--warn")
        self.assertEqual((status, stderr), (0, ""))
        warnings = [line for line in stdout.splitlines() if "WARNING" in line]
        self.assertEqual(warnings, ["third_party_notices: WARNING: scripts/package.sh will refuse to package: "
                                    "aarch64-apple-darwin: the toolchain's aarch64-apple-darwin standard library is "
                                    "of rustc commit 012345678, the list for 58cf8f9c3 (rustc 1.99.1 (58cf8f9c3 "
                                    "2026-10-13)): refresh the list as tools/third_party_notices.toml's header says "
                                    "(refresh --cargo-lock <its library/Cargo.lock>, then check --all)"])
        self.assertEqual(self.check("--all")[0], 1, "without --warn it fails")
        status, stdout, _ = self.check("--target", "x86_64-unknown-linux-gnu", "--warn")
        self.assertEqual(status, 0)
        self.assertIn("WARNING: scripts/package.sh will refuse to package: x86_64-unknown-linux-gnu: the list has "
                      "no target x86_64-unknown-linux-gnu", stdout)

    def test_the_repositorys_notice_covers_every_target_with_the_shared_texts_once(self):
        # D161 (slice WS-K52): THIRD-PARTY-NOTICES.txt beside LICENSE in the repository.
        status, stdout, stderr = self.combined()
        self.assertEqual(status, 0, stderr)
        tracked = self.workspace / tpn.NOTICE_NAME
        notice = tracked.read_text(encoding="utf-8")
        self.assertIn(f"wrote {tpn.NOTICE_NAME} for aarch64-apple-darwin, x86_64-pc-windows-msvc", stdout)
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk, macOS arm64 and Windows x86_64\n"))
        self.assertNotIn("0.7.0", notice, "no release's version: the tracked file follows the toolchain alone")
        self.assertIn("What each target links:", notice)
        self.assertIn("  macOS arm64 (aarch64-apple-darwin): sections 1, 2, 3, 4; the crates", notice)
        self.assertIn("  Windows x86_64 (x86_64-pc-windows-msvc): sections 1, 2, 3, 4, 5; the crates\n"
                      "      cfg-if 1.0.4, hashbrown 0.17.1.", notice)
        self.assertIn("Crates (macOS arm64): compiler_builtins, core, std", notice)
        self.assertIn("Crates (Windows x86_64): compiler_builtins, core, std", notice)
        self.assertIn("2.4 hashbrown 0.17.1\n  https://crates.io/crates/hashbrown/0.17.1\n"
                      "  Linked on: macOS arm64 and Windows x86_64\n", notice)
        self.assertIn("2.1 addr2line 0.27.1\n  https://crates.io/crates/addr2line/0.27.1\n"
                      "  Linked on: macOS arm64\n", notice)
        for shared in ("Permission is hereby granted for hashbrown", "Copyright (c) 2009-2016 by the contributors",
                       "UNICODE LICENSE V3", "---- LLVM Exceptions", "links Microsoft's C runtime statically"):
            self.assertEqual(notice.count(shared), 1, shared)
        self.assertIn("5. The Microsoft C runtime", notice)
        self.assertIn("Linked on: Windows x86_64\n\nThe Windows executable links", notice)
        self.assertEqual([line for line in notice.splitlines() if len(line) > 78], [])
        for path in (str(self.tmp), "/Users/", "C:\\"):
            self.assertNotIn(path, notice)
        # The same bytes again; an archive's notice is the one-target form, unchanged by it.
        first = tracked.read_bytes()
        self.assertEqual(self.combined()[0], 0)
        self.assertEqual(tracked.read_bytes(), first)
        self.assertEqual(self.write()[0], 0)
        archive = self.out.read_text(encoding="utf-8")
        self.assertNotIn("Linked on", archive)
        self.assertNotIn("What each target links", archive)

    def test_combined_check_fails_on_a_stale_tracked_file_and_warns_for_another_toolchain(self):
        tracked = self.workspace / tpn.NOTICE_NAME
        status, _, stderr = self.combined("--check")
        self.assertEqual(status, 1)
        self.assertIn(f"{tpn.NOTICE_NAME} is not what the generator writes (it is missing): regenerate it with "
                      "python3 tools/third_party_notices.py combined and commit it", stderr)
        self.assertEqual(self.combined()[0], 0)
        status, stdout, _ = self.combined("--check")
        self.assertEqual(status, 0)
        self.assertIn(f"{tpn.NOTICE_NAME} is what the generator writes for rustc 1.99.1", stdout)
        tracked.write_text(tracked.read_text(encoding="utf-8").replace("2.4 hashbrown", "2.4 hashbrowm"),
                           encoding="utf-8")
        status, _, stderr = self.combined("--check")
        self.assertEqual(status, 1)
        self.assertRegex(stderr, r"is not what the generator writes \(line \d+ differs\)")
        # D154's rule: a toolchain the list is not for warns and names the refresh, never fails.
        self.toolchain.rlib("aarch64-apple-darwin", "std", f"/rustc/{OTHER_COMMIT}/library/std/src/rt.rs")
        status, stdout, stderr = self.combined("--check")
        self.assertEqual((status, stderr), (0, ""))
        self.assertIn(f"third_party_notices: WARNING: {tpn.NOTICE_NAME} is not checked: the toolchain's "
                      "aarch64-apple-darwin standard library is of rustc commit 012345678", stdout)
        self.assertIn("refresh --cargo-lock", stdout)
        self.assertEqual(self.combined()[0], 1, "nor written for it")
        for triple in ("aarch64-apple-darwin", "x86_64-pc-windows-msvc"):
            for rlib in (self.toolchain.root / "lib" / "rustlib" / triple / "lib").iterdir():
                rlib.unlink()
            (self.toolchain.root / "lib" / "rustlib" / triple / "lib").rmdir()
        status, stdout, _ = self.combined("--check")
        self.assertEqual(status, 0)
        self.assertIn("WARNING: THIRD-PARTY-NOTICES.txt is not checked: no target of the list is installed", stdout)

    @unittest.skipIf(os.name == "nt", "the stand-in rustc is a shell script")
    def test_combined_check_without_a_target_of_the_list_asks_rustc_for_the_commit(self):
        # Decision D269: a system that no release is made for has no target of the list installed;
        # the records are there, and the toolchain's own rustc says which toolchain it is.
        tracked = self.workspace / tpn.NOTICE_NAME
        self.assertEqual(self.combined()[0], 0)
        shutil.rmtree(self.toolchain.root / "lib" / "rustlib")
        compiler = self.toolchain.root / "bin" / "rustc"
        compiler.parent.mkdir()

        def says(commit: str) -> None:
            compiler.write_text(f"#!/bin/sh\necho 'rustc 1.0.0'\necho 'commit-hash: {commit}'\n", encoding="utf-8")
            compiler.chmod(0o755)

        says(COMMIT)
        status, stdout, stderr = self.combined("--check")
        self.assertEqual((status, stderr), (0, ""))
        self.assertIn(f"{tpn.NOTICE_NAME} is what the generator writes for rustc 1.99.1", stdout)
        tracked.write_text(tracked.read_text(encoding="utf-8").replace("2.4 hashbrown", "2.4 hashbrowm"),
                           encoding="utf-8")
        status, _, stderr = self.combined("--check")
        self.assertEqual(status, 1)
        self.assertRegex(stderr, r"is not what the generator writes \(line \d+ differs\)")
        says(OTHER_COMMIT)
        status, stdout, stderr = self.combined("--check")
        self.assertEqual((status, stderr), (0, ""))
        self.assertIn(f"WARNING: {tpn.NOTICE_NAME} is not checked: the toolchain is of rustc commit 012345678", stdout)

    def test_the_command_line(self):
        command = [sys.executable, "-B", str(TOOLS / "third_party_notices.py"), "write", "--binary", str(self.binary),
                   "--out", str(self.out), "--target", "aarch64-apple-darwin", "--sysroot", str(self.toolchain.root),
                   "--list", str(self.list), "--cargo-tree", str(self.tree), "--workspace", str(self.workspace)]
        result = subprocess.run(command, capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.out.read_text(encoding="utf-8").startswith("Third-party notices for ManyTalk, macOS arm64\n"))
        result = subprocess.run(command[:3] + ["write"], capture_output=True, text=True, timeout=60)
        self.assertEqual(result.returncode, 2, "a missing argument")


BSD = ("Copyright (c) 2016-2021 A. Curve. All rights reserved.\n\nRedistribution and use in source and "
       "binary forms are permitted.\n\nNeither the name of the copyright holder \u2026\n")
# name, version, licence, authors, the package's files; and what cargo tree says of it.
PACKAGES = (
    ("curve", "5.1.0", "BSD-3-Clause", ["A. Curve <a@example.org>"], {"LICENSE": BSD}),
    ("tls", "0.23.0", "Apache-2.0 OR ISC OR MIT", [],
     {"LICENSE-APACHE": "Apache License", "LICENSE-ISC": "ISC\n\nCopyright (c) 2016 T. Ls",
      "LICENSE-MIT": "Copyright (c) 2016 T. Ls\n\nPermission is hereby granted for tls  \n"}),
    ("web", "0.103.0", "ISC", ["B. S."], {"LICENSE": "// Copyright 2015-2016 B. S.\n//\n// Permission to use web"}),
    ("cell", "1.21.0", "MIT OR Apache-2.0", ["A. K."], {"LICENSE-MIT": "Permission is hereby granted for cell"}),
    ("cfg-if", "1.0.5", "MIT/Apache-2.0", [], {"LICENSE-MIT": "Copyright (c) 2014 Alex Crichton\n\nfor cfg-if 1.0.5"}),
    ("derive", "0.1.0", "MIT", [], {}),
    ("probe", "1.5.0", "GPL-3.0-only", [], {}),
)
LINKED_TREE = TREE + "curve v5.1.0\ntls v0.23.0\nweb v0.103.0\ncell v1.21.0\ncfg-if v1.0.5\n"
BUILD_TREE = LINKED_TREE + "derive v0.1.0 (proc-macro)\nprobe v1.5.0\ntls v0.23.0 (*)\n"


class LinkedCratesTests(NoticeCase):
    """The crates ManyTalk links (ADR-007's amendment of 2026-12-24), over stand-in packages, a
    stand-in ``Cargo.lock`` and stand-in answers of cargo."""

    def setUp(self) -> None:
        super().setUp()
        lock, self.metadata = ["version = 4\n"], {"packages": []}
        for name, version, license, authors, files in PACKAGES:
            directory = self.tmp / "registry" / f"{name}-{version}"
            directory.mkdir(parents=True)
            for file, text in files.items():
                (directory / file).write_text(text, encoding="utf-8")
            self.metadata["packages"].append({"name": name, "version": version, "license": license, "authors": authors,
                                              "manifest_path": str(directory / "Cargo.toml")})
            lock.append(f'[[package]]\nname = "{name}"\nversion = "{version}"\nchecksum = "{"ab" * 32}"\n')
        self.lock = self.workspace / "Cargo.lock"
        self.lock.write_text("\n".join(lock), encoding="utf-8")
        self.trees = {"normal,build": BUILD_TREE, "normal,no-proc-macro": LINKED_TREE}
        self.record = self.tmp / tpn.CRATES_NAME
        for name, stand_in in (("run_cargo_tree", self.cargo_tree), ("subprocess", mock.Mock(run=self.cargo_metadata))):
            patch = mock.patch.object(tpn, name, stand_in)
            patch.start()
            self.addCleanup(patch.stop)

    def cargo_tree(self, workspace: Path, triple: str, edges: str = "normal,build") -> str:
        self.assertIn(triple, ("aarch64-apple-darwin", "x86_64-pc-windows-msvc"))
        return self.trees[edges].replace("WORKSPACE", str(self.workspace))

    def cargo_metadata(self, command, **_):
        self.assertEqual(command, ["cargo", "metadata", "--format-version", "1", "--locked"])
        return subprocess.CompletedProcess(command, 0, stdout=json.dumps(self.metadata), stderr="")

    def crates(self) -> tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["crates", "--list", str(self.list), "--workspace", str(self.workspace)])
        return status, stdout.getvalue(), stderr.getvalue()

    def test_the_crates_are_recorded_with_the_elected_licences_text(self):
        status, stdout, stderr = self.crates()
        self.assertEqual(status, 0, stderr)
        self.assertIn("aarch64-apple-darwin 5 linked, 2 built with; x86_64-pc-windows-msvc 5 linked, 2 built with", stdout)
        with self.record.open("rb") as handle:
            data = tomllib.load(handle)
        self.assertEqual(data["targets"]["aarch64-apple-darwin"],
                         {"linked": ["cell 1.21.0", "cfg-if 1.0.5", "curve 5.1.0", "tls 0.23.0", "web 0.103.0"],
                          "built_with": ["derive 0.1.0", "probe 1.5.0"]})
        self.assertEqual({key: (spec["elected"], spec["file"]) for key, spec in data["crates"].items()},
                         {"cell 1.21.0": ("MIT", "LICENSE-MIT"), "cfg-if 1.0.5": ("MIT", "LICENSE-MIT"),
                          "curve 5.1.0": ("BSD-3-Clause", "LICENSE"), "tls 0.23.0": ("MIT", "LICENSE-MIT"),
                          "web 0.103.0": ("ISC", "LICENSE")})
        self.assertEqual(data["crates"]["tls 0.23.0"]["checksum"], "ab" * 32)
        self.assertEqual(data["crates"]["curve 5.1.0"]["text"].strip(), BSD.strip(), "verbatim")
        first = self.record.read_bytes()
        self.assertEqual(self.crates()[0], 0)
        self.assertEqual(self.record.read_bytes(), first, "the same bytes again")

    def test_the_notice_has_a_section_of_the_crates_manytalk_links(self):
        self.assertEqual(self.crates()[0], 0)
        self.set_tree(BUILD_TREE)
        self.binary.write_bytes(binary("/rust/deps/cfg-if-1.0.4/src/lib.rs",
                                       "/home/x/.cargo/registry/src/index.crates.io-1/cfg-if-1.0.5/src/lib.rs",
                                       "/home/x/.cargo/registry/src/index.crates.io-1/curve-5.1.0/src/lib.rs"))
        status, stdout, stderr = self.write()
        self.assertEqual(status, 0, stderr)
        self.assertIn("5 crate(s), 5 of ManyTalk's own", stdout)
        notice = self.out.read_text(encoding="utf-8")
        self.assertIn("  2. Crates built into the standard library\n  3. Crates ManyTalk links\n"
                      "  4. compiler_builtins and LLVM's compiler-rt\n", notice)
        self.assertIn("5 crate(s) from crates.io, the algorithms and the carrier of the trust suite", notice)
        self.assertIn("3.3 curve 5.1.0\n  https://crates.io/crates/curve/5.1.0\n  License: BSD-3-Clause\n"
                      "  Authors: A. Curve <a@example.org>\n  Text: LICENSE, from its crates.io package\n\n"
                      + BSD.strip(), notice)
        self.assertIn("  License: MIT (elected from Apache-2.0 OR ISC OR MIT)\n", notice)
        self.assertIn("  Copyright: its authors, A. K. (the package's authors; its LICENSE-MIT names\n"
                      "      no holder)\n", notice)
        self.assertIn("// Copyright 2015-2016 B. S.\n", notice)
        self.assertNotIn("(the package's authors; its LICENSE names", notice)
        # Two versions of one crate, the standard library's and ManyTalk's; what the build runs is not carried.
        self.assertIn("2.3 cfg-if 1.0.4\n", notice)
        self.assertIn("3.2 cfg-if 1.0.5\n", notice)
        for absent in ("derive", "probe 1", str(self.tmp)):
            self.assertNotIn(absent, notice)
        self.assertEqual([line for line in notice.splitlines() if len(line) > 78], [])
        # The repository's notice names the targets that link each.
        self.assertEqual(self.combined()[0], 0)
        tracked = (self.workspace / tpn.NOTICE_NAME).read_text(encoding="utf-8")
        self.assertIn("3.5 web 0.103.0\n  https://crates.io/crates/web/0.103.0\n"
                      "  Linked on: macOS arm64 and Windows x86_64\n  License: ISC\n", tracked)
        self.assertRegex(tracked, r"sections 1, 2, 3, 4, 5; the standard\s+library's crates addr2line 0\.27\.1,")
        self.assertRegex(tracked, r"ManyTalk's\s+cell\s+1\.21\.0,\s+cfg-if\s+1\.0\.5,")
        self.assertEqual(self.combined("--check")[0], 0)

    def test_a_dependency_added_removed_or_updated_is_refused(self):
        self.assertEqual(self.crates()[0], 0)
        self.assertEqual(self.combined()[0], 0)
        for tree, needle in ((BUILD_TREE + "serde v1.0.228\n", "names serde 1.0.228, no member of the workspace"),
                             (BUILD_TREE.replace("curve v5.1.0\n", ""),
                              f"{tpn.CRATES_NAME} names curve 5.1.0 for aarch64-apple-darwin, which cargo tree does not"),
                             (BUILD_TREE.replace("v5.1.0", "v5.1.1"), "names curve 5.1.1, no member")):
            self.set_tree(tree)
            self.assert_refused(needle)
            self.trees["normal,build"] = tree
            status, _, stderr = self.combined("--check")
            self.assertEqual(status, 1)
            self.assertIn("the crates ManyTalk links are not those recorded", stderr)
            self.assertIn(needle, stderr)
        self.set_tree(BUILD_TREE)
        self.binary.write_bytes(binary("/x/registry/src/index.crates.io-1/curve-5.1.1/src/lib.rs"))
        self.assert_refused("the binary links curve 5.1.1, the list for aarch64-apple-darwin curve 5.1.0")
        self.binary.write_bytes(binary("/x/registry/src/index.crates.io-1/derive-0.1.0/src/lib.rs"))
        self.assert_refused("the binary links the crate derive 0.1.0, which the list")

    def test_a_crate_of_no_licence_to_elect_or_without_its_text_is_refused(self):
        web = self.metadata["packages"][2]
        for license, needle in (("GPL-3.0-only", "which offers none of MIT, ISC, BSD-3-Clause"),
                                ("ISC AND OpenSSL", "which offers none of"), (None, "is licensed None")):
            web["license"] = license
            status, _, stderr = self.crates()
            self.assertEqual(status, 1)
            self.assertIn("web 0.103.0 is licensed", stderr)
            self.assertIn(needle, stderr)
        web["license"] = "ISC"
        (self.tmp / "registry" / "web-0.103.0" / "LICENSE").unlink()
        self.assertIn("web 0.103.0 carries no text of its licence ISC", self.crates()[2])
        self.assertFalse(self.record.exists(), "nothing is written")
        self.lock.write_text(self.lock.read_text(encoding="utf-8").replace("checksum", "note"), encoding="utf-8")
        self.assertIn("cell 1.21.0 has no checksum in Cargo.lock", self.crates()[2])


LOCK = textwrap.dedent('''
    version = 4

    [[package]]
    name = "std"
    version = "0.0.0"
    dependencies = ["addr2line", "cfg-if", "hashbrown 0.18.0", "core", "dlmalloc"]

    [[package]]
    name = "core"
    version = "0.0.0"

    [[package]]
    name = "addr2line"
    version = "0.28.0"
    source = "registry+https://github.com/rust-lang/crates.io-index"
    dependencies = ["gimli", "core"]

    [[package]]
    name = "gimli"
    version = "0.35.0"
    source = "registry+https://github.com/rust-lang/crates.io-index"

    [[package]]
    name = "cfg-if"
    version = "1.0.4"
    source = "registry+https://github.com/rust-lang/crates.io-index"

    [[package]]
    name = "hashbrown"
    version = "0.18.0"
    source = "registry+https://github.com/rust-lang/crates.io-index"
    dependencies = ["adler2"]

    [[package]]
    name = "hashbrown"
    version = "0.12.3"
    source = "registry+https://github.com/rust-lang/crates.io-index"

    [[package]]
    name = "adler2"
    version = "2.0.2"
    source = "registry+https://github.com/rust-lang/crates.io-index"

    [[package]]
    name = "object"
    version = "0.40.0"
    source = "registry+https://github.com/rust-lang/crates.io-index"

    [[package]]
    name = "dlmalloc"
    version = "0.2.14"
    source = "registry+https://github.com/rust-lang/crates.io-index"
''').lstrip("\n")


class RefreshTests(unittest.TestCase):
    """After the review: ``refresh`` takes the toolchain and every crate's version from
    library/Cargo.lock, adler2's among them, which no string shows."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.list = self.tmp / "list.toml"
        self.list.write_text(LIST, encoding="utf-8")
        self.lock = self.tmp / "Cargo.lock"
        self.toolchain = Toolchain(self.tmp / "sysroot")
        self.notice = self.tmp / tpn.NOTICE_NAME  # the workspace's, never the repository's

    def refresh(self, lock: str, rustc_version: str = "rustc 1.100.0 (abcdef012 2026-11-26)",
                commit: str = OTHER_COMMIT) -> tuple[int, str, str]:
        self.lock.write_text(lock, encoding="utf-8")
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            status = tpn.main(["refresh", "--list", str(self.list), "--cargo-lock", str(self.lock),
                               "--rustc-version", rustc_version, "--commit", commit,
                               "--workspace", str(self.tmp), "--sysroot", str(self.toolchain.root)])
        return status, stdout.getvalue(), stderr.getvalue()

    def test_the_refresh_regenerates_the_repositorys_notice(self):
        # D161: the tracked file follows the list; for a toolchain the list is not for yet, a note.
        lock = (LOCK.replace('version = "0.28.0"', 'version = "0.27.1"').replace('"2.0.2"', '"2.0.1"')
                .replace('hashbrown 0.18.0', 'hashbrown 0.17.1').replace('version = "0.18.0"', 'version = "0.17.1"')
                .replace('version = "0.40.0"', 'version = "0.39.1"')
                .replace('"core", "dlmalloc"]', '"core", "dlmalloc", "object"]'))
        status, stdout, stderr = self.refresh(lock, "rustc 1.99.1 (58cf8f9c3 2026-10-13)", COMMIT)
        self.assertEqual(status, 0, stderr)
        self.assertIn("every crate's version as it was", stdout)
        self.assertIn(f"regenerated {tpn.NOTICE_NAME}", stdout)
        self.assertTrue(self.notice.read_text(encoding="utf-8").startswith(
            "Third-party notices for ManyTalk, macOS arm64 and Windows x86_64\n"))
        self.notice.unlink()
        status, stdout, _ = self.refresh(lock)
        self.assertEqual(status, 0)
        self.assertIn(f"note: {tpn.NOTICE_NAME} is not regenerated yet: the toolchain's", stdout)
        self.assertFalse(self.notice.exists())

    def test_the_versions_come_from_stds_graph_in_the_lockfile(self):
        lock = LOCK.replace('dependencies = ["addr2line", "cfg-if", "hashbrown 0.18.0", "core", "dlmalloc"]',
                            'dependencies = ["addr2line", "cfg-if", "hashbrown 0.18.0", "core", "dlmalloc", "object"]')
        status, stdout, stderr = self.refresh(lock)
        self.assertEqual(status, 0, stderr)
        listing = tpn.load_list(self.list)
        self.assertEqual((listing.rustc, listing.commit), ("rustc 1.100.0 (abcdef012 2026-11-26)", OTHER_COMMIT))
        self.assertEqual(listing.targets["aarch64-apple-darwin"].crates,
                         [("addr2line", "0.28.0"), ("adler2", "2.0.2"), ("cfg-if", "1.0.4"), ("hashbrown", "0.18.0"),
                          ("object", "0.40.0")])
        self.assertEqual(listing.targets["x86_64-pc-windows-msvc"].crates, [("cfg-if", "1.0.4"), ("hashbrown", "0.18.0")])
        text = self.list.read_text(encoding="utf-8")
        self.assertIn('[supplement."addr2line 0.27.1"]', text, "the supplement's keys are left for review")
        self.assertIn("addr2line 0.27.1 -> 0.28.0", stdout)
        self.assertIn("adler2 2.0.1 -> 2.0.2", stdout)
        self.assertIn("std's graph also reaches dlmalloc, gimli", stdout)
        self.assertIn("the supplement's addr2line 0.27.1 is for the old version", stdout)
        self.assertIn("now run python3 tools/third_party_notices.py check --all", stdout)

    def test_a_crate_the_graph_does_not_reach_once_leaves_the_list_as_it_was(self):
        status, _, stderr = self.refresh(LOCK)  # object is not in std's dependencies here
        self.assertEqual(status, 1)
        self.assertIn("aarch64-apple-darwin's object: std's graph in the lockfile reaches no version of it", stderr)
        self.assertEqual(self.list.read_text(encoding="utf-8"), LIST)
        status, _, stderr = self.refresh(LOCK.replace('name = "std"', 'name = "tooling"'))
        self.assertEqual(status, 1)
        self.assertIn("the lockfile has no std package", stderr)
        self.assertEqual(self.list.read_text(encoding="utf-8"), LIST)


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
        self.assertEqual(set(self.listing.targets),
                         {"aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"})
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

    def test_the_recorded_crates_are_those_cargo_lock_pins(self):
        # ADR-007's amendment of 2026-12-24: the crates of the trust suite, without a toolchain or cargo.
        with (REPO / "Cargo.lock").open("rb") as handle:
            pinned = {f"{package['name']} {package['version']}": package.get("checksum")
                      for package in tomllib.load(handle)["package"]}
        with tpn.LIST.with_name(tpn.CRATES_NAME).open("rb") as handle:
            raw = tomllib.load(handle)
        self.assertEqual(set(raw["targets"]), set(self.listing.targets))
        linked = {f"{n} {v}" for target in self.listing.targets.values() for n, v in target.linked}
        self.assertEqual(linked, set(raw["crates"]))
        for key, spec in raw["crates"].items():
            self.assertEqual(spec["checksum"], pinned.get(key), key)
            self.assertIn(spec["elected"], tpn.offered(spec["license"]), key)
        for target in self.listing.targets.values():
            names = {name for name, _ in target.linked + target.built_with}
            self.assertLessEqual({"ml-dsa", "ml-kem", "slh-dsa", "ed25519-dalek", "x25519-dalek", "rustls"}, names)
            self.assertFalse(names & {"ring", "getrandom", "aws-lc-rs", "openssl-sys", "cc"}, target.triple)

    def test_cargo_denys_closed_list_is_the_recorded_one(self):
        # ADR-007's amendment of 2026-12-24: cargo-deny is no gate's, so its list is kept here.
        with (REPO / "deny.toml").open("rb") as handle:
            deny = tomllib.load(handle)
        names = deny["bans"]["allow"]
        self.assertEqual(len(names), len(set(names)))
        own = {path.parent.name for path in (REPO / "crates").glob("*/Cargo.toml")}
        recorded = {name for target in self.listing.targets.values() for name, _ in target.linked + target.built_with}
        self.assertEqual(set(names) - own, recorded)
        self.assertLessEqual({"manytalk", "mt-trust"}, set(names) & own)
        self.assertNotIn("mt-conformance", names, "its tests' crates are never shipped")
        self.assertLessEqual({license for license in self.listing.elected.values()}, set(deny["licenses"]["allow"]))
        self.assertLessEqual(set(self.listing.targets), set(deny["graph"]["targets"]))

    def test_the_gates_run_the_check(self):
        # After the review: scripts/check.sh warns (never fails), the release gate's step 0 checks
        # before its builds, so a toolchain update shows within minutes, not at step 9.
        check_sh = (REPO / "scripts" / "check.sh").read_text(encoding="utf-8")
        self.assertIn("python3 -B tools/third_party_notices.py check --warn\n", check_sh)
        # D161 (slice WS-K52): the tracked notice checked against the generator in lane P.
        lane_p = check_sh[check_sh.index("lane_p() {"):]
        self.assertIn("python3 -B tools/third_party_notices.py combined --check\n", lane_p[:lane_p.index("\n}\n")])
        gate = (REPO / "scripts" / "release-gate.sh").read_text(encoding="utf-8")
        body = gate[gate.index("set -uo pipefail"):]
        self.assertLess(body.index("run_step 0 notices 120 python3 -B tools/third_party_notices.py check"),
                        body.index("start_lane build_release"))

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
