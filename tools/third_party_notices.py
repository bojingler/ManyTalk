#!/usr/bin/env python3
"""The release archive's third-party notice (ADR-021 G.1 as the administrator's decision D154
amends it; slice WS-K48). Standard library only, on every platform.

The ``manytalk`` executable links no crates.io crate of its own: ``cargo tree -p manytalk -e normal``
lists ManyTalk's crates alone, and the third-party crates of ``Cargo.lock`` come in through
``mt-conformance``'s tests and benches, which are never packaged. It does carry the Rust standard
library, the crates the standard library is built from and core's Unicode data, and those ask for
their notices to travel with copies. This tool writes that notice, ``THIRD-PARTY-NOTICES.txt``,
which ``scripts/package.sh`` stages beside ``LICENSE``:

- the crates come from a curated list per toolchain and target, ``tools/third_party_notices.toml``
  — the standard library's runtime crates for the target as ``library/Cargo.lock`` at the
  toolchain's commit gives them —, never from the binary's strings alone, which miss every crate
  that leaves no panic location (``object``, ``adler2``, ``memchr``, ``cfg-if``, ``libc``…);
- each crate's licence text and copyright lines come from the toolchain's own records beside
  ``rustc --print sysroot``: ``share/doc/rust/COPYRIGHT-library.html`` first, then
  ``COPYRIGHT.html``, then the list's supplement, the texts those records lack, verbatim from the
  crates' packages; the standard texts (MIT, Unicode-3.0, the LLVM exception) come from
  ``share/doc/rust/licenses/``;
- where a crate offers a choice of licences the notice elects MIT, as it does for the standard
  library's ``Apache-2.0 OR MIT``.

``write`` refuses — exit status 1, no notice written — when the notice would not cover what the
binary links:

- a crate of the list has no entry in the records or the supplement, offers no MIT, or carries no
  MIT text; an in-tree entry of the library's record is neither carried nor left out by the list;
- the binary names a crate the list lacks, at another version, or another toolchain's commit
  (its ``rust/deps/<crate>-<version>`` and cargo registry paths, its ``/rustc/<commit>/`` paths),
  or is no executable of the target's format;
- the toolchain's sysroot for the target holds a runtime crate the list lacks, lacks one it names,
  or its rlibs name another version or commit;
- ``cargo tree -p manytalk -e normal --target <target>`` names a crate outside ManyTalk's own
  (``manytalk``, ``mt-*``) that the list lacks.

The notice is plain UTF-8 text with LF line ends, the same bytes for the same toolchain, list,
target and version, and it holds no path of the machine. ``check`` runs the list's checks against
the toolchain without a binary, for a toolchain update.

Usage:
    tools/third_party_notices.py write --binary BIN --out FILE [--version V] [--target TRIPLE]
        [--sysroot DIR] [--list FILE] [--cargo-tree FILE] [--workspace DIR]
    tools/third_party_notices.py check [--target TRIPLE]... [--sysroot DIR] [--list FILE]

    --target defaults to rustc's host, --sysroot to ``rustc --print sysroot`` and --workspace to
    the repository, where both run; --cargo-tree reads cargo tree's output (``--prefix none
    --format {p}``) from FILE instead of running it.

Exit codes: 0 written (or every check holds); 1 a check failed; 2 a bad argument.
"""

from __future__ import annotations

import argparse
import html
import os
import re
import subprocess
import sys
import textwrap
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
REPO = TOOLS.parent
LIST = TOOLS / "third_party_notices.toml"
NOTICE_NAME = "THIRD-PARTY-NOTICES.txt"
DOC = Path("share") / "doc" / "rust"
LIBRARY_RECORD = "COPYRIGHT-library.html"
TOOLCHAIN_RECORD = "COPYRIGHT.html"
SUPPLEMENT = "the supplement"
RULE = "-" * 78
DUAL = {"Apache-2.0 OR MIT", "MIT OR Apache-2.0"}

# The binary's and the rlibs' strings: the standard library's dependencies as the toolchain's
# build remaps them (rust/deps/<crate>-<version>/…), a crates.io crate of a cargo build by its
# registry path (…/registry/src/<index>/<crate>-<version>/…), and the toolchain's commit
# (/rustc/<commit>/library/…). A version ends at a separator or a C string's end: in an rlib the
# names of a symbol table run together ("hashbrown-0.17.15f06…"), which no separator follows.
DEPS = re.compile(rb"(?:rust[/\\]deps|registry[/\\]src[/\\][^/\\\x00]{1,200})[/\\]"
                  rb"([A-Za-z0-9_.-]+?)-(\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?(?:\+[0-9A-Za-z.-]+)?)"
                  rb"(?=[/\\\x00])")
COMMIT = re.compile(rb"/rustc/([0-9a-f]{40})[/\\]")
RLIB = re.compile(r"^lib(.+)-[0-9a-f]{16}\.rlib$")
MIT_FILE = re.compile(r"^licen[cs]e[-_]mit(\.(md|txt))?$", re.IGNORECASE)
MIT_TEMPLATE = re.compile(r"^Copyright \(c\) <year> <copyright holders>\s*$", re.MULTILINE)

# The Windows executable's C runtime (.cargo/config.toml's +crt-static; ADR-024 A.4).
C_RUNTIME = {
    "msvc-static": (
        "The Windows executable links Microsoft's C runtime statically (the static runtime\n"
        "libraries of the Visual Studio C++ build tools, linked by .cargo/config.toml's\n"
        "+crt-static), so it needs no Visual C++ Redistributable. That code is distributable code\n"
        "under the Visual Studio licence terms, which ask for no notice file. The Windows system\n"
        "libraries it calls are Windows' own and are not part of this archive."),
}


class Failure(Exception):
    """Something the notice must cover is not covered; the message names every problem."""


@dataclass
class Crate:
    """A crate's entry: from one of the toolchain's records or from the supplement."""
    name: str
    version: str
    url: str
    license: str
    authors: str = ""
    notices: list[tuple[str, str]] = field(default_factory=list)  # (file, text)
    origin: str = ""

    @property
    def key(self) -> str:
        return f"{self.name} {self.version}"


@dataclass
class InTree:
    """An in-tree entry of the library's record: its path, licence and copyright lines."""
    path: str
    license: str
    copyrights: list[str]


@dataclass
class Target:
    triple: str
    name: str
    in_tree: list[str]
    crates: list[tuple[str, str]]  # (name, version)
    c_runtime: str = ""


@dataclass
class Listing:
    """tools/third_party_notices.toml: the toolchain, the targets' crates, the supplement."""
    rustc: str
    commit: str
    not_linked: list[str]
    carried: list[str]
    left_out: dict[str, str]
    targets: dict[str, Target]
    supplement: dict[str, Crate]
    compiler_builtins: dict[str, str]


def load_list(path: Path) -> Listing:
    with path.open("rb") as handle:
        data = tomllib.load(handle)
    targets = {}
    for triple, spec in data.get("targets", {}).items():
        crates = []
        for item in spec.get("crates", []):
            name, _, version = item.partition(" ")
            crates.append((name, version))
        targets[triple] = Target(triple, spec.get("name", triple), list(spec.get("in_tree", [])), crates,
                                 spec.get("c_runtime", ""))
    supplement = {}
    for key, spec in data.get("supplement", {}).items():
        name, _, version = key.partition(" ")
        supplement[key] = Crate(name, version, spec.get("url", f"https://crates.io/crates/{name}/{version}"),
                                spec["license"], spec.get("authors", ""), [(spec["file"], _pre(spec["text"]))],
                                SUPPLEMENT)
    toolchain = data["toolchain"]
    in_tree = data.get("in_tree", {})
    return Listing(toolchain["rustc"], toolchain["commit"], list(data.get("not_linked", [])),
                list(in_tree.get("carried", [])), dict(in_tree.get("left_out", {})), targets, supplement,
                dict(data.get("compiler_builtins", {})))


# --- the toolchain's records -------------------------------------------------------------------

def _text(fragment: str) -> str:
    return html.unescape(re.sub(r"<[^>]+>", "", fragment)).strip()


def _pre(fragment: str) -> str:
    """A licence text as the record shows it: its lines verbatim, the record's indentation of the
    closing tag and the surrounding blank lines dropped."""
    text = html.unescape(fragment).replace("\r\n", "\n")
    lines = [line.rstrip() for line in text.split("\n")]
    while lines and not lines[0]:
        lines.pop(0)
    while lines and not lines[-1]:
        lines.pop()
    return "\n".join(lines)


def parse_crates(text: str, origin: str) -> dict[str, Crate]:
    """The out-of-tree crates of a record (``<h3>📦 name-version</h3>`` and its fields)."""
    start = text.find('id="out-of-tree-dependencies"')
    body = text[start:] if start >= 0 else ""
    parts = re.split(r"<h3>(?:\N{PACKAGE}\s*)?([^<]*)</h3>", body)
    crates = {}
    for heading, entry in zip(parts[1::2], parts[2::2]):
        url = re.search(r'<b>URL:</b>\s*<a href="([^"]*)"', entry)
        url = html.unescape(url.group(1)) if url else ""
        named = re.search(r"crates\.io/crates/([^/\"]+)/([^/\"]+)$", url)
        if named:
            name, version = named.group(1), named.group(2)
        else:
            split = re.match(r"^(.+?)-(\d.*)$", heading.strip())
            if not split:
                continue
            name, version = split.group(1), split.group(2)
        license = re.search(r"<b>License:</b>(.*?)</p>", entry, re.DOTALL)
        authors = re.search(r"<b>Authors:</b>(.*?)</p>", entry, re.DOTALL)
        notices = [(_text(file), _pre(pre)) for file, pre in
                   re.findall(r"<summary>(.*?)</summary>\s*<pre>(.*?)</pre>", entry, re.DOTALL)]
        crate = Crate(name, version, url, _text(license.group(1)) if license else "",
                      _text(authors.group(1)) if authors else "", notices, origin)
        crates[crate.key] = crate
    return crates


def parse_in_tree(text: str) -> list[InTree]:
    """The in-tree entries of a record, each nested entry's path joined to its parent's."""
    start = text.find('id="in-tree-files"')
    end = text.find('id="out-of-tree-dependencies"')
    if start < 0:
        return []
    body = text[start:end if end > start else len(text)]
    token = re.compile(r"<div\b[^>]*>|</div>|<b>File/Directory:</b>(.*?)</p>|<b>License:</b>(.*?)</p>"
                       r"|<b>Copyright:</b>(.*?)</p>", re.DOTALL)
    stack: list[dict] = []
    entries: list[dict] = []
    for match in token.finditer(body):
        tag = match.group(0)
        if tag.startswith("<div"):
            parent = stack[-1]["paths"] if stack else ["."]
            stack.append({"parent": parent, "paths": [], "license": "", "copyrights": []})
            entries.append(stack[-1])
        elif tag == "</div>":
            if stack:
                stack.pop()
        elif stack and match.group(1) is not None:
            names = [_text(code) for code in re.findall(r"<code>(.*?)</code>", match.group(1), re.DOTALL)]
            base = stack[-1]["parent"][0] if stack[-1]["parent"] else "."
            stack[-1]["paths"] = [name if base == "." else f"{base}/{name}" for name in names]
        elif stack and match.group(2) is not None:
            stack[-1]["license"] = _text(match.group(2))
        elif stack and match.group(3) is not None:
            stack[-1]["copyrights"].append(_text(match.group(3)))
    return [InTree(path, entry["license"], entry["copyrights"]) for entry in entries for path in entry["paths"]]


class Records:
    """The toolchain's records beside its sysroot, read when first needed."""

    def __init__(self, sysroot: Path) -> None:
        self.doc = sysroot / DOC
        self._crates: dict[str, dict[str, Crate]] = {}
        self._in_tree: list[InTree] | None = None

    def _read(self, name: str) -> str | None:
        path = self.doc / name
        return path.read_text(encoding="utf-8") if path.is_file() else None

    def crates(self, name: str) -> dict[str, Crate]:
        if name not in self._crates:
            text = self._read(name)
            self._crates[name] = parse_crates(text, name) if text is not None else {}
        return self._crates[name]

    def has_library_record(self) -> bool:
        return (self.doc / LIBRARY_RECORD).is_file()

    def in_tree(self) -> list[InTree]:
        if self._in_tree is None:
            text = self._read(LIBRARY_RECORD)
            self._in_tree = parse_in_tree(text) if text is not None else []
        return self._in_tree

    def license_text(self, spdx: str) -> str | None:
        path = self.doc / "licenses" / f"{spdx}.txt"
        return _pre(path.read_text(encoding="utf-8")) if path.is_file() else None


def elect_mit(expression: str) -> bool:
    """Whether a licence expression offers MIT as one alternative of a plain choice
    (``A OR B``, the older ``A/B``); a compound one (AND, WITH, parentheses) is no choice."""
    if re.search(r"\b(AND|WITH)\b|[()]", expression):
        return expression.strip() == "MIT"
    return "MIT" in [part.strip() for part in re.split(r"\s+OR\s+|/", expression)]


def mit_text(crate: Crate) -> tuple[str, str] | None:
    for file, text in crate.notices:
        if MIT_FILE.match(file):
            return file, text
    return None


# --- what is linked ----------------------------------------------------------------------------

def scan(data: bytes) -> tuple[set[tuple[str, str]], set[str]]:
    """The crates (name, version) and the toolchain commits a binary's or an rlib's strings name."""
    crates = {(m.group(1).decode(), m.group(2).decode()) for m in DEPS.finditer(data)}
    commits = {m.group(1).decode() for m in COMMIT.finditer(data)}
    return crates, commits


def binary_format(data: bytes) -> str:
    if data[:4] in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xca\xfe\xba\xbe"):
        return "Mach-O"
    if data[:2] == b"MZ":
        return "PE"
    if data[:4] == b"\x7fELF":
        return "ELF"
    return "unknown"


def expected_format(triple: str) -> str:
    if "-apple-" in triple:
        return "Mach-O"
    if "-windows-" in triple:
        return "PE"
    return "ELF"


def rlib_name(crate: str) -> str:
    return crate.replace("-", "_")


def check_sysroot(listing: Listing, target: Target, sysroot: Path, problems: list[str]) -> int:
    """The target's standard library in the toolchain against the list; the number of rlibs."""
    libdir = sysroot / "lib" / "rustlib" / target.triple / "lib"
    if not libdir.is_dir():
        problems.append(f"the toolchain has no standard library for {target.triple} (rustup target add {target.triple})")
        return 0
    rlibs = {}
    for path in sorted(libdir.iterdir()):
        match = RLIB.match(path.name)
        if match:
            rlibs[match.group(1)] = path
    named = set(target.in_tree) | {rlib_name(name) for name, _ in target.crates}
    versions = {name: version for name, version in target.crates}
    runtime = {name: path for name, path in rlibs.items() if name not in listing.not_linked}
    for name in sorted(set(runtime) - named):
        problems.append(f"the toolchain's {target.triple} standard library has the crate {name}, which the list "
                        f"neither names for {target.triple} nor counts as not linked")
    for name in sorted(named - set(runtime)):
        problems.append(f"the list names {name} for {target.triple}, which the toolchain's standard library lacks")
    for name, path in sorted(runtime.items()):
        crates, commits = scan(path.read_bytes())
        for crate, version in sorted(crates):
            if crate not in versions:
                problems.append(f"the toolchain's {name} rlib for {target.triple} names the crate {crate} "
                                f"{version}, which the list lacks")
            elif versions[crate] != version:
                problems.append(f"the toolchain's {name} rlib for {target.triple} names {crate} {version}, "
                                f"the list {crate} {versions[crate]}")
        for commit in sorted(commits - {listing.commit}):
            problems.append(f"the toolchain's {name} rlib for {target.triple} was built from rustc commit "
                            f"{commit[:9]}, the list is for {listing.rustc}")
    return len(runtime)


def check_binary(listing: Listing, target: Target, data: bytes, problems: list[str]) -> set[tuple[str, str]]:
    found = binary_format(data)
    if found != expected_format(target.triple):
        problems.append(f"the binary is {'no executable' if found == 'unknown' else 'a ' + found + ' file'}, "
                        f"not {target.triple}'s {expected_format(target.triple)}")
    crates, commits = scan(data)
    versions = {name: version for name, version in target.crates}
    for crate, version in sorted(crates):
        if crate not in versions:
            problems.append(f"the binary links the crate {crate} {version}, which the list for {target.triple} lacks")
        elif versions[crate] != version:
            problems.append(f"the binary links {crate} {version}, the list for {target.triple} {crate} "
                            f"{versions[crate]}")
    if not commits:
        problems.append("the binary names no rustc commit (/rustc/<commit>/library/…): it is no build of the "
                        f"list's toolchain, {listing.rustc}")
    for commit in sorted(commits - {listing.commit}):
        problems.append(f"the binary was built by rustc commit {commit[:9]}, the list is for {listing.rustc}: "
                        "take the crates from library/Cargo.lock at the new commit")
    return crates


def check_cargo_tree(target: Target, output: str, problems: list[str]) -> int:
    """cargo tree's packages outside ManyTalk's own must be in the list; the number of packages."""
    versions = {name: version for name, version in target.crates}
    seen = set()
    for line in output.splitlines():
        match = re.match(r"^(\S+) v(\S+)", line.strip())
        if not match:
            continue
        name, version = match.groups()
        seen.add(name)
        if name == "manytalk" or name.startswith("mt-"):
            continue
        if versions.get(name) != version:
            problems.append(f"cargo tree -p manytalk -e normal --target {target.triple} names {name} {version}, "
                            "which the list lacks: give it a list entry and its licence text")
    if "manytalk" not in seen:
        problems.append("cargo tree's output names no manytalk package")
    return len(seen)


# --- the entries -------------------------------------------------------------------------------

def entries(listing: Listing, target: Target, records: Records, problems: list[str]) -> list[tuple[Crate, str, str]]:
    """Each crate of the target with its elected MIT text: (crate, file, text)."""
    if not records.has_library_record():
        problems.append(f"the toolchain has no {LIBRARY_RECORD} (share/doc/rust beside its sysroot)")
    chosen = []
    for name, version in sorted(target.crates):
        key = f"{name} {version}"
        crate = (records.crates(LIBRARY_RECORD).get(key) or records.crates(TOOLCHAIN_RECORD).get(key)
                 or listing.supplement.get(key))
        if crate is None:
            problems.append(f"{name} {version} has no entry in the toolchain's {LIBRARY_RECORD} or "
                            f"{TOOLCHAIN_RECORD}, nor in the list's supplement")
            continue
        if not elect_mit(crate.license):
            problems.append(f"{name} {version} ({crate.origin}) is licensed {crate.license}, which offers no "
                            "MIT to elect")
            continue
        text = mit_text(crate)
        if text is None:
            problems.append(f"{name} {version} ({crate.origin}) carries no MIT licence text")
            continue
        chosen.append((crate, text[0], text[1]))
    return chosen


def in_tree_parts(listing: Listing, records: Records, problems: list[str]) -> tuple[InTree | None, list[InTree], list[InTree]]:
    """The library record's in-tree entries the notice carries: the root, the parts under the
    standard library's licence with copyrights of their own, and those under a licence of their own."""
    recorded = {entry.path: entry for entry in records.in_tree()}
    for path in sorted(set(recorded) - set(listing.carried) - set(listing.left_out)):
        problems.append(f"the toolchain's {LIBRARY_RECORD} has the in-tree entry {path} "
                        f"({recorded[path].license}), which the list neither carries nor leaves out")
    for path in sorted((set(listing.carried) | set(listing.left_out)) - set(recorded)):
        if records.has_library_record():
            problems.append(f"the list places the in-tree entry {path}, which the toolchain's {LIBRARY_RECORD} lacks")
    root = recorded.get(".")
    if root is not None and root.license not in DUAL:
        problems.append(f"the standard library's in-tree licence is {root.license}, not Apache-2.0 OR MIT")
    same, own = [], []
    for path in listing.carried:
        entry = recorded.get(path)
        if entry is None or path == ".":
            continue
        if entry.license in DUAL:
            if entry.copyrights != (root.copyrights if root else []):
                same.append(entry)
        elif records.license_text(entry.license) is not None:
            own.append(entry)
        else:
            problems.append(f"the in-tree entry {path} is licensed {entry.license}, for which the toolchain has "
                            "no licence text in share/doc/rust/licenses")
    return root, same, own


# --- the notice --------------------------------------------------------------------------------

def mit_body(records: Records, problems: list[str]) -> str:
    """The MIT License's permission notice and disclaimer from the toolchain's licenses/MIT.txt:
    its title and its template copyright line dropped (the notice gives each part's own), each
    paragraph wrapped at 78 columns."""
    text = records.license_text("MIT")
    if text is None:
        problems.append("the toolchain has no share/doc/rust/licenses/MIT.txt")
        return ""
    text = MIT_TEMPLATE.sub("", text)
    paragraphs = [paragraph.strip() for paragraph in re.split(r"\n\s*\n", text) if paragraph.strip()]
    if paragraphs and paragraphs[0] == "MIT License":
        paragraphs.pop(0)
    return "\n\n".join(paragraph if "\n" in paragraph else textwrap.fill(paragraph, 78)
                       for paragraph in paragraphs)


def wrapped(text: str, indent: str = "    ") -> list[str]:
    return textwrap.wrap(text, 78, subsequent_indent=indent, break_on_hyphens=False, break_long_words=False)


def heading(lines: list[str], title: str) -> None:
    lines += ["", RULE, title, RULE, ""]


def render(listing: Listing, target: Target, records: Records, version: str, problems: list[str]) -> str:
    chosen = entries(listing, target, records, problems)
    root, same, own = in_tree_parts(listing, records, problems)
    mit = mit_body(records, problems)
    builtins = "compiler_builtins" in target.in_tree
    exception = records.license_text("LLVM-exception") if builtins else ""
    if builtins and exception is None:
        problems.append("the toolchain has no share/doc/rust/licenses/LLVM-exception.txt")
    if builtins and not listing.compiler_builtins.get("statement"):
        problems.append("the list's [compiler_builtins] statement is missing")
    if target.c_runtime and target.c_runtime not in C_RUNTIME:
        problems.append(f"the list's c_runtime {target.c_runtime!r} for {target.triple} is unknown")
    if problems:
        return ""

    copyright_line = root.copyrights[0] if root and root.copyrights else "The Rust Project Developers"
    # The sections in order, numbered once: (key, title).
    sections = [("std", "The Rust standard library"), ("crates", "Crates built into the standard library")]
    if builtins:
        sections.append(("builtins", "compiler_builtins and LLVM's compiler-rt"))
    sections += [(entry.path, f"{own_title(entry)} ({entry.license})") for entry in own]
    if target.c_runtime:
        sections.append(("crt", "The Microsoft C runtime"))
    number = {key: index for index, (key, _) in enumerate(sections, 1)}
    product = f"ManyTalk {version}" if version else "ManyTalk"
    title = f"Third-party notices for {product}, {target.name} ({target.triple})"
    lines = [title, "=" * len(title), "",
             "ManyTalk is licensed under the MIT License: see LICENSE beside this file.", "",
             "The manytalk executable also holds code that is not ManyTalk's own: the Rust standard",
             "library and the crates it is built from, compiled in by the Rust toolchain that built",
             f"it, {listing.rustc}. Their licences and copyright notices follow.",
             "Where a crate offers a choice of licences, ManyTalk elects the MIT License. ManyTalk",
             "links no other crate.", "",
             "This file was generated from the toolchain's copyright records when the archive was",
             "packaged (tools/third_party_notices.py in ManyTalk's repository).", "", "Contents:"]
    lines += [f"  {number[key]}. {name}" for key, name in sections]

    heading(lines, f"{number['std']}. The Rust standard library")
    lines += wrapped(f"Crates: {', '.join(sorted(target.in_tree))}")
    lines += [f"License: MIT (elected from {root.license if root else 'Apache-2.0 OR MIT'})",
              f"Copyright: {copyright_line}"]
    if same:
        lines += ["", "Parts under the same licence with copyrights of their own:"]
        for entry in same:
            lines += wrapped(f"  {entry.path}: {'; '.join(entry.copyrights)}", "      ")
    for entry in own:
        lines += ["", f"{entry.path} is under a licence of its own: section {number[entry.path]}."]
    if builtins:
        lines += ["", f"compiler_builtins carries code under further terms: section {number['builtins']}."]
    lines += ["", "MIT License", "", f"Copyright (c) {copyright_line}", "", mit]

    heading(lines, f"{number['crates']}. Crates built into the standard library")
    lines.append(f"{len(chosen)} crate(s), each under its own copyright, with its own licence text.")
    for index, (crate, file, text) in enumerate(chosen, 1):
        origin = (f"the toolchain's {crate.origin}" if crate.origin != SUPPLEMENT
                  else "the crate's package (the toolchain's records lack it)")
        lines += ["", f"{number['crates']}.{index} {crate.name} {crate.version}", f"  {crate.url}",
                  f"  License: MIT (elected from {crate.license})"]
        if crate.authors:
            lines += wrapped(f"  Authors: {crate.authors}", "      ")
        lines += [f"  Text: {file}, from {origin}", "", text]

    if builtins:
        heading(lines, f"{number['builtins']}. compiler_builtins and LLVM's compiler-rt")
        lines += [f"License: {listing.compiler_builtins.get('license', '')}"]
        lines += wrapped(f"Source: {listing.compiler_builtins.get('source', '')}")
        lines += ["", _pre(listing.compiler_builtins["statement"]), "",
                  "The MIT License's terms for the parts under it, with the copyright lines above:", "",
                  "MIT License", "", mit, "",
                  "The code derived from compiler-rt after 2019-01-19 is under the Apache License 2.0",
                  "with the LLVM exception, which lets the portions that compiling embeds into an",
                  "executable be redistributed without the conditions of the License's sections 4(a),",
                  "4(b) and 4(d):", "", exception]

    for entry in own:
        heading(lines, f"{number[entry.path]}. {own_title(entry)} ({entry.license})")
        lines += [f"{own_title(entry)} ({entry.path}) are under the {entry.license} licence.",
                  f"Copyright: {'; '.join(entry.copyrights)}", "", records.license_text(entry.license)]

    if target.c_runtime:
        heading(lines, f"{number['crt']}. The Microsoft C runtime")
        lines.append(C_RUNTIME[target.c_runtime])
    return "\n".join(lines).rstrip() + "\n"


def own_title(entry: InTree) -> str:
    return "Core's Unicode data" if entry.path == "library/core/src/unicode" else f"The files of {entry.path}"


# --- the commands ------------------------------------------------------------------------------

def rustc(workspace: Path, *args: str) -> str:
    result = subprocess.run(["rustc", *args], capture_output=True, text=True, cwd=workspace)
    if result.returncode != 0:
        raise Failure(f"rustc {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout


def host_triple(workspace: Path) -> str:
    for line in rustc(workspace, "-vV").splitlines():
        if line.startswith("host: "):
            return line[len("host: "):].strip()
    raise Failure("rustc -vV names no host")


def run_cargo_tree(workspace: Path, triple: str) -> str:
    command = ["cargo", "tree", "-p", "manytalk", "-e", "normal", "--target", triple, "--prefix", "none",
               "--format", "{p}"]
    result = subprocess.run(command, capture_output=True, text=True, cwd=workspace)
    if result.returncode != 0:
        raise Failure(f"{' '.join(command)} failed: {result.stderr.strip()}")
    return result.stdout


def target_of(listing: Listing, triple: str) -> Target:
    if triple not in listing.targets:
        raise Failure(f"the list has no target {triple} (it has {', '.join(sorted(listing.targets))})")
    return listing.targets[triple]


def write(args: argparse.Namespace) -> int:
    listing = load_list(args.list)
    workspace = args.workspace
    triple = args.target or host_triple(workspace)
    target = target_of(listing, triple)
    sysroot = args.sysroot or Path(rustc(workspace, "--print", "sysroot").strip())
    problems: list[str] = []
    data = args.binary.read_bytes()
    linked = check_binary(listing, target, data, problems)
    rlibs = check_sysroot(listing, target, sysroot, problems)
    tree = args.cargo_tree.read_text(encoding="utf-8") if args.cargo_tree else run_cargo_tree(workspace, triple)
    packages = check_cargo_tree(target, tree, problems)
    records = Records(sysroot)
    notice = render(listing, target, records, args.version or "", problems)
    if problems:
        raise Failure("the notice would not cover what the binary links:\n  " + "\n  ".join(problems))
    out = args.out
    partial = out.with_name(out.name + ".partial")
    partial.write_text(notice, encoding="utf-8", newline="\n")
    os.replace(partial, out)
    origins = {}
    for name, version in target.crates:
        key = f"{name} {version}"
        origin = (LIBRARY_RECORD if key in records.crates(LIBRARY_RECORD) else
                  TOOLCHAIN_RECORD if key in records.crates(TOOLCHAIN_RECORD) else SUPPLEMENT)
        origins[origin] = origins.get(origin, 0) + 1
    unused = sorted(key for key in listing.supplement
                    if key not in {f"{n} {v}" for t in listing.targets.values() for n, v in t.crates})
    print(f"third_party_notices: {triple}, {listing.rustc}: {len(target.in_tree)} in-tree crate(s) and "
          f"{len(target.crates)} crate(s) — " + ", ".join(f"{origins[origin]} from {origin}" for origin in
                                                       (LIBRARY_RECORD, TOOLCHAIN_RECORD, SUPPLEMENT) if origin in origins)
          + f"; the binary's {len(linked)} crate string(s), the toolchain's {rlibs} runtime rlib(s) and cargo "
          f"tree's {packages} package(s) covered; wrote {out.name} ({len(notice.encode('utf-8'))} bytes)")
    for key in unused:
        print(f"third_party_notices: note: the supplement's {key} serves no target")
    for key in sorted(listing.supplement):
        for name in (LIBRARY_RECORD, TOOLCHAIN_RECORD):
            if key in records.crates(name):
                print(f"third_party_notices: note: the supplement's {key} is in the toolchain's {name} now: "
                      "remove it from the list")
                break
    return 0


def check(args: argparse.Namespace) -> int:
    listing = load_list(args.list)
    workspace = args.workspace
    sysroot = args.sysroot or Path(rustc(workspace, "--print", "sysroot").strip())
    records = Records(sysroot)
    failed = False
    for triple in args.target or sorted(listing.targets):
        target = target_of(listing, triple)
        problems: list[str] = []
        rlibs = check_sysroot(listing, target, sysroot, problems)
        render(listing, target, records, "", problems)
        if problems:
            failed = True
            print(f"third_party_notices: {triple}: FAILED:\n  " + "\n  ".join(problems), file=sys.stderr)
        else:
            print(f"third_party_notices: {triple}: the list holds for {listing.rustc} ({rlibs} runtime rlib(s), "
                  f"{len(target.crates)} crate(s) covered)")
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("write", "check"):
        sub = commands.add_parser(name)
        sub.add_argument("--list", type=Path, default=LIST)
        sub.add_argument("--sysroot", type=Path)
        sub.add_argument("--workspace", type=Path, default=REPO)
        if name == "write":
            sub.add_argument("--binary", type=Path, required=True)
            sub.add_argument("--out", type=Path, required=True)
            sub.add_argument("--target")
            sub.add_argument("--version")
            sub.add_argument("--cargo-tree", type=Path)
        else:
            sub.add_argument("--target", action="append")
    args = parser.parse_args(argv)
    try:
        return write(args) if args.command == "write" else check(args)
    except Failure as failure:
        print(f"third_party_notices: FAILED: {failure}", file=sys.stderr)
        return 1
    except (OSError, KeyError, tomllib.TOMLDecodeError) as error:
        print(f"third_party_notices: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
