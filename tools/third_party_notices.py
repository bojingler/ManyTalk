#!/usr/bin/env python3
"""The release archive's third-party notice (ADR-021 G.1 as the administrator's decision D154
amends it; slice WS-K48) and, since slice WS-K52 (D161), the repository's. Standard library only,
on every platform.

The ``manytalk`` executable carries the Rust standard library, the crates the standard library is
built from and core's Unicode data, and since TESSERA's slice 7a (ADR-007's amendment of 2026-12-24;
TESSERA's decisions T67 and T68) the crates.io crates of ``crates/mt-trust``, the trust suite. All of them
ask for their notices to travel with copies. (``Cargo.lock`` names more: those of
``mt-conformance``'s tests and benches, which are never packaged.) This tool writes that notice,
``THIRD-PARTY-NOTICES.txt``, which ``scripts/package.sh`` stages beside ``LICENSE``:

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
  library's ``Apache-2.0 OR MIT``;
- the crates ManyTalk itself links come from a second list, ``tools/third_party_crates.toml``, which
  ``crates`` writes and nobody edits: per target those ``cargo tree`` links and those that only the
  build runs (procedural macros, build scripts and what these use), and for each linked one its
  licence text verbatim from its crates.io package, whose SHA-256 ``Cargo.lock`` pins. The licence is
  MIT where the crate offers it, else ISC, else BSD-3-Clause, and a crate that offers none of them is
  refused.

``write`` refuses — exit status 1, no notice written — when the notice would not cover what the
binary links:

- a crate of the list has no entry in the records or the supplement, offers no MIT, or carries no
  MIT text; an in-tree entry of the library's record is neither carried nor left out by the list;
- the binary names a crate the list lacks, at another version, or another toolchain's commit
  (its ``rust/deps/<crate>-<version>`` and cargo registry paths, its ``/rustc/<commit>/`` paths),
  or is no executable of the target's format;
- the toolchain's sysroot for the target holds a runtime crate the list lacks, lacks one it names,
  or its rlibs name another version or commit;
- ``cargo tree -p manytalk -e normal,build --target <target>`` names a crate that is no member of
  the workspace (the root Cargo.toml's ``members``) and that the lists lack, or lacks one the second
  list names for the target.

A binary or a toolchain of another rustc commit than the list's is refused with one message that
names the refresh (the list's header): ``refresh`` takes the new toolchain's ``rustc -vV`` and
every crate's version from ``library/Cargo.lock`` at its commit, then ``check --all`` compares
every target's list with the toolchain. ``scripts/check.sh`` runs ``check --warn``, one warning
line and never a failure, and the release gate's step 0 runs ``check`` before its builds.

``combined`` writes the repository's ``THIRD-PARTY-NOTICES.txt`` beside ``LICENSE`` (the
administrator's decision D161; slice WS-K52): one notice for every target of the list, the texts
they share once, each crate naming the targets that link it and an overview naming what each
target links. ``combined --check`` is ``scripts/check.sh``'s: the tracked file must be what the
generator writes, a failure otherwise, and a toolchain the list is not for is a warning that names
the refresh (D154's rule). It also compares the second list with ``cargo tree`` for every target, so
a dependency added, removed or updated fails there until ``crates`` and ``combined`` have run.
``refresh`` regenerates the notice as well. The archives keep their own
target's notice, written by ``write`` at packaging.

The notice is plain UTF-8 text with LF line ends, its own lines within 78 columns, the same bytes
for the same toolchain, list, target and version, and it holds no path of the machine.

Usage:
    tools/third_party_notices.py write --binary BIN --out FILE [--version V] [--target TRIPLE]
        [--sysroot DIR] [--list FILE] [--cargo-tree FILE] [--workspace DIR]
    tools/third_party_notices.py check [--target TRIPLE]... [--all] [--warn] [--sysroot DIR]
        [--list FILE]
    tools/third_party_notices.py combined [--out FILE] [--check] [--sysroot DIR] [--list FILE]
        [--workspace DIR]
    tools/third_party_notices.py crates [--list FILE] [--workspace DIR]
    tools/third_party_notices.py refresh --cargo-lock FILE [--rustc-version LINE --commit HASH]
        [--sysroot DIR] [--list FILE] [--workspace DIR]

    --target defaults to rustc's host (``check --all``: every target of the list), --sysroot to
    ``rustc --print sysroot`` and --workspace to the repository, where rustc and cargo run;
    --cargo-tree reads cargo tree's output (``--prefix none --format {p}``) from FILE instead of
    running it; ``check --warn`` prints one warning line for any problem and exits 0;
    ``refresh``'s --rustc-version and --commit stand in for ``rustc --version`` and ``rustc -vV``;
    ``combined`` writes --out, by default THIRD-PARTY-NOTICES.txt in the workspace, as ``refresh``
    does; ``crates`` writes third_party_crates.toml beside the list, for the list's targets, from
    ``Cargo.lock`` and the packages cargo holds (it asks cargo with --locked).

Exit codes: 0 written (or every check holds, or the list refreshed); 1 a check failed; 2 a bad
argument.
"""

from __future__ import annotations

import argparse
import html
import json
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
CRATES_NAME = "third_party_crates.toml"  # beside the list, written by `crates`
NOTICE_NAME = "THIRD-PARTY-NOTICES.txt"
DOC = Path("share") / "doc" / "rust"
LIBRARY_RECORD = "COPYRIGHT-library.html"
TOOLCHAIN_RECORD = "COPYRIGHT.html"
SUPPLEMENT = "the supplement"
PACKAGE = "its crates.io package"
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
# The licences a crate ManyTalk links may be carried under, in the order of election, with the names
# of the file that holds each one's text.
ELECTED = {
    "MIT": MIT_FILE,
    "ISC": re.compile(r"^licen[cs]e([-_]isc)?(\.(md|txt))?$", re.IGNORECASE),
    "BSD-3-Clause": re.compile(r"^licen[cs]e([-_]bsd(-3-clause)?)?(\.(md|txt))?$", re.IGNORECASE),
}
MIT_TEMPLATE = re.compile(r"^Copyright \(c\) <year> <copyright holders>\s*$", re.MULTILINE)

# The Windows executable's C runtime (.cargo/config.toml's +crt-static; ADR-024 A.4).
C_RUNTIME = {
    "msvc-static": (
        "The Windows executable links Microsoft's C runtime statically (the static runtime "
        "libraries of the Visual Studio C++ build tools, linked by .cargo/config.toml's "
        "+crt-static), so it needs no Visual C++ Redistributable. That code is distributable code "
        "under the Visual Studio licence terms, which ask for no notice file. The Windows system "
        "libraries it calls are Windows' own, and no archive of ManyTalk carries them."),
}


# How a toolchain update is taken in: tools/third_party_notices.toml's header says it at length.
REFRESH = ("refresh the list as tools/third_party_notices.toml's header says "
           "(refresh --cargo-lock <its library/Cargo.lock>, then check --all)")


class Failure(Exception):
    """Something the notice must cover is not covered; the message names every problem."""


class ToolchainUnknown(Failure):
    """No target of the list is installed, so the toolchain's commit cannot be told."""


class ToolchainChanged(Failure):
    """The binary or the toolchain is of another rustc commit than the list's: one message."""

    def __init__(self, what: str, commits: set[str], listing: "Listing") -> None:
        found = ", ".join(sorted(commit[:9] for commit in commits - {listing.commit}))
        super().__init__(f"{what} rustc commit {found}, the list for {listing.commit[:9]} ({listing.rustc}): "
                         f"{REFRESH}")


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
    linked: list[tuple[str, str]] = field(default_factory=list)  # the crates ManyTalk links
    built_with: list[tuple[str, str]] = field(default_factory=list)  # those its build alone runs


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
    packages: dict[str, Crate] = field(default_factory=dict)  # the linked crates' entries
    elected: dict[str, str] = field(default_factory=dict)  # and the licence each is carried under


def pairs(items: list[str]) -> list[tuple[str, str]]:
    """``"name version"`` items as (name, version)."""
    return [(name, version) for name, _, version in (item.partition(" ") for item in items)]


def load_list(path: Path, linked: bool = True) -> Listing:
    """The list, with the second one beside it unless ``linked`` is false (`crates`, which writes it)."""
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
    listing = Listing(toolchain["rustc"], toolchain["commit"], list(data.get("not_linked", [])),
                      list(in_tree.get("carried", [])), dict(in_tree.get("left_out", {})), targets, supplement,
                      dict(data.get("compiler_builtins", {})))
    if linked:
        load_crates(listing, path.with_name(CRATES_NAME))
    return listing


def load_crates(listing: Listing, path: Path) -> None:
    """The second list, the crates ManyTalk itself links; none when the file is not there."""
    if not path.is_file():
        return
    with path.open("rb") as handle:
        data = tomllib.load(handle)
    for triple, spec in data.get("targets", {}).items():
        if triple in listing.targets:
            listing.targets[triple].linked = pairs(spec.get("linked", []))
            listing.targets[triple].built_with = pairs(spec.get("built_with", []))
    for key, spec in data.get("crates", {}).items():
        name, _, version = key.partition(" ")
        listing.packages[key] = Crate(name, version, f"https://crates.io/crates/{name}/{version}", spec["license"],
                                      spec.get("authors", ""), [(spec["file"], _pre_text(spec["text"]))], PACKAGE)
        listing.elected[key] = spec["elected"]


# --- the toolchain's records -------------------------------------------------------------------

def _text(fragment: str) -> str:
    return html.unescape(re.sub(r"<[^>]+>", "", fragment)).strip()


def _pre(fragment: str) -> str:
    """A licence text as the record shows it: its lines verbatim, the record's indentation of the
    closing tag and the surrounding blank lines dropped."""
    return _pre_text(html.unescape(fragment))


def _pre_text(text: str) -> str:
    """A plain licence text without the blanks at its lines' ends and the blank lines around it."""
    text = text.replace("\r\n", "\n")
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


def offered(expression: str) -> list[str]:
    """The licences of ELECTED, in its order, that an expression offers: itself, or one alternative
    of a plain choice; of a compound expression none."""
    if re.search(r"\b(AND|WITH)\b|[()]", expression):
        return []
    choices = [part.strip() for part in re.split(r"\s+OR\s+|/", expression)]
    return [license for license in ELECTED if license in choices]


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
    scanned = {name: scan(path.read_bytes()) for name, path in sorted(runtime.items())}
    commits = set().union(*(found for _, found in scanned.values()))
    if commits - {listing.commit}:
        raise ToolchainChanged(f"the toolchain's {target.triple} standard library is of", commits, listing)
    for name in sorted(set(runtime) - named):
        problems.append(f"the toolchain's {target.triple} standard library has the crate {name}, which the list "
                        f"neither names for {target.triple} nor counts as not linked")
    for name in sorted(named - set(runtime)):
        problems.append(f"the list names {name} for {target.triple}, which the toolchain's standard library lacks")
    for name, (crates, _) in scanned.items():
        for crate, version in sorted(crates):
            if crate not in versions:
                problems.append(f"the toolchain's {name} rlib for {target.triple} names the crate {crate} "
                                f"{version}, which the list lacks")
            elif versions[crate] != version:
                problems.append(f"the toolchain's {name} rlib for {target.triple} names {crate} {version}, "
                                f"the list {crate} {versions[crate]}")
    return len(runtime)


def check_binary(listing: Listing, target: Target, data: bytes, problems: list[str]) -> set[tuple[str, str]]:
    found = binary_format(data)
    if found != expected_format(target.triple):
        problems.append(f"the binary is {'no executable' if found == 'unknown' else 'a ' + found + ' file'}, "
                        f"not {target.triple}'s {expected_format(target.triple)}")
    crates, commits = scan(data)
    if commits - {listing.commit}:
        raise ToolchainChanged("the binary was built by", commits, listing)
    if not commits:
        problems.append("the binary names no rustc commit (/rustc/<commit>/library/…): it is no build of the "
                        f"list's toolchain, {listing.rustc}")
    # The standard library and ManyTalk may each link a version of one crate (cfg-if, libc).
    versions: dict[str, list[str]] = {}
    for name, version in target.crates + target.linked:
        versions.setdefault(name, []).append(version)
    for crate, version in sorted(crates):
        if crate not in versions:
            problems.append(f"the binary links the crate {crate} {version}, which the list for {target.triple} lacks")
        elif version not in versions[crate]:
            problems.append(f"the binary links {crate} {version}, the list for {target.triple} {crate} "
                            f"{' and '.join(versions[crate])}")
    return crates


def _directory(path: str | Path) -> str:
    return os.path.normcase(os.path.realpath(path))


def workspace_members(workspace: Path) -> set[str]:
    """The workspace's member directories, as the root Cargo.toml's [workspace] members (globs
    such as ``crates/*``) and exclude name them, each holding a Cargo.toml: ManyTalk's own crates.
    A path crate elsewhere in the repository — code vendored there one day — is not among them."""
    manifest = workspace / "Cargo.toml"
    if not manifest.is_file():
        raise Failure("the workspace has no Cargo.toml: its members cannot be told from other path crates")
    with manifest.open("rb") as handle:
        spec = tomllib.load(handle).get("workspace", {})
    excluded = {_directory(workspace / pattern) for pattern in spec.get("exclude", [])}
    members = set()
    for pattern in spec.get("members", []):
        for path in sorted(workspace.glob(pattern)):
            if (path / "Cargo.toml").is_file() and _directory(path) not in excluded:
                members.add(_directory(path))
    return members


def tree_packages(output: str, workspace: Path) -> tuple[set[str], set[tuple[str, str]]]:
    """cargo tree's packages: every name, and (name, version) of those that are no member of the
    workspace. A line reads ``name vX.Y.Z``, with ``(proc-macro)``, its source — a path for a path
    crate, none for a registry crate — and ``(*)`` for a repeat in parentheses."""
    members = workspace_members(workspace)
    seen, others = set(), set()
    for line in output.splitlines():
        match = re.match(r"^(\S+) v(\S+)(.*)$", line.strip())
        if not match:
            continue
        name, version, rest = match.groups()
        seen.add(name)
        if not any(os.path.isabs(source) and _directory(source) in members
                   for source in re.findall(r"\(([^()]*)\)", rest)):
            others.add((name, version))
    return seen, others


def check_cargo_tree(target: Target, output: str, workspace: Path, problems: list[str]) -> int:
    """cargo tree's packages that are no member of the workspace must be in the lists, and with the
    second list every crate it names for the target in the tree; the number of packages."""
    recorded = set(target.linked) | set(target.built_with)
    listed = recorded or set(target.crates)
    seen, others = tree_packages(output, workspace)
    for name, version in sorted(others - listed):
        problems.append(f"cargo tree -p manytalk -e normal,build --target {target.triple} names {name} "
                        f"{version}, no member of the workspace, which the list lacks: give it a list entry "
                        "and its licence text (crates, then combined)")
    for name, version in sorted(recorded - others):
        problems.append(f"{CRATES_NAME} names {name} {version} for {target.triple}, which cargo tree does not: "
                        "write it again (crates, then combined)")
    if "manytalk" not in seen:
        problems.append("cargo tree's output names no manytalk package")
    return len(seen)


# --- the entries -------------------------------------------------------------------------------

# A copyright line: "Copyright (c) 2014 Alex Crichton", "Copyright 2013-2014 RAD Game Tools …",
# "Copyright (C) Jonas Schievink …", "// Copyright 2015-2016 Brian Smith." — not "Copyright notices
# are retained …", nor a template's.
COPYRIGHT_LINE = re.compile(r"^[ \t/]*Copyright[ \t]*(?:\(c\)|\(C\)|\u00a9|\d).*$", re.MULTILINE)
TEMPLATE = re.compile(r"<year>|\[yyyy\]|<copyright holders>|\[name of copyright owner\]")


def copyright_lines(text: str) -> list[str]:
    """A licence text's copyright lines, its templates' placeholders left out."""
    return [m.group(0).strip(" \t/") for m in COPYRIGHT_LINE.finditer(text) if not TEMPLATE.search(m.group(0))]


def holder(crate: Crate, file: str, text: str) -> tuple[str, str] | None:
    """Where the elected MIT text names no copyright holder (adler2's LICENSE-MIT), the line the
    crate's other licence files give, or its authors: (line, where from); None when it names one."""
    if copyright_lines(text):
        return None
    for other, other_text in crate.notices:
        if other != file and copyright_lines(other_text):
            return copyright_lines(other_text)[0], f"the crate's {other}; its {file} names no holder"
    if crate.authors:
        source = "the package's" if crate.origin == PACKAGE else "the record's"
        return f"its authors, {crate.authors}", f"{source} authors; its {file} names no holder"
    return "", ""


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
        if holder(crate, *text) == ("", ""):
            problems.append(f"{name} {version} ({crate.origin}): its MIT text, its other licence files and its "
                            "authors name no copyright holder")
            continue
        chosen.append((crate, text[0], text[1]))
    return chosen


def linked_entries(listing: Listing, target: Target, problems: list[str]) -> list[tuple[Crate, str, str]]:
    """Each crate ManyTalk links on the target with its text, as `crates` recorded them."""
    chosen = []
    for name, version in sorted(target.linked):
        crate = listing.packages.get(f"{name} {version}")
        if crate is None:
            problems.append(f"{name} {version} has no licence text in {CRATES_NAME}: write it again (crates)")
        elif listing.elected[crate.key] not in offered(crate.license):
            problems.append(f"{crate.key} is licensed {crate.license}, which offers no {listing.elected[crate.key]}")
        elif holder(crate, *crate.notices[0]) == ("", ""):
            problems.append(f"{crate.key}: its licence text and its authors name no copyright holder")
        else:
            chosen.append((crate, *crate.notices[0]))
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


WIDTH = 78


def wrapped(text: str, indent: str = "    ") -> list[str]:
    """The notice's own text in lines of at most 78 columns (a word longer than that stays whole)."""
    return textwrap.wrap(text, WIDTH, subsequent_indent=indent, break_on_hyphens=False, break_long_words=False)


def paragraph(text: str) -> list[str]:
    return wrapped(text, "")


def heading(lines: list[str], title: str) -> None:
    lines += ["", RULE, title, RULE, ""]


def render(listing: Listing, targets: Target | list[Target], records: Records, version: str,
           problems: list[str]) -> str:
    """The notice for one target (an archive's) or for several (the repository's, D161): with
    several, the texts the targets share stand once, each crate says which targets link it, and
    an overview names what each target links."""
    targets = [targets] if isinstance(targets, Target) else list(targets)
    combined = len(targets) > 1
    linked: dict[str, list] = {}  # crate key -> [crate, file, text, targets]
    for target in targets:
        for crate, file, text in entries(listing, target, records, problems):
            linked.setdefault(crate.key, [crate, file, text, []])[3].append(target)
    chosen = sorted(linked.values(), key=lambda entry: (entry[0].name, entry[0].version))
    own_linked: dict[str, list] = {}  # the same of the crates ManyTalk links
    for target in targets:
        for crate, file, text in linked_entries(listing, target, problems):
            own_linked.setdefault(crate.key, [crate, file, text, []])[3].append(target)
    trust = sorted(own_linked.values(), key=lambda entry: (entry[0].name, entry[0].version))
    root, same, own = in_tree_parts(listing, records, problems)
    mit = mit_body(records, problems)
    with_builtins = [target for target in targets if "compiler_builtins" in target.in_tree]
    builtins = bool(with_builtins)
    exception = records.license_text("LLVM-exception") if builtins else ""
    if builtins and exception is None:
        problems.append("the toolchain has no share/doc/rust/licenses/LLVM-exception.txt")
    if builtins and not listing.compiler_builtins.get("statement"):
        problems.append("the list's [compiler_builtins] statement is missing")
    runtimes: dict[str, list[Target]] = {}
    for target in targets:
        if target.c_runtime and target.c_runtime not in C_RUNTIME:
            problems.append(f"the list's c_runtime {target.c_runtime!r} for {target.triple} is unknown")
        elif target.c_runtime:
            runtimes.setdefault(target.c_runtime, []).append(target)
    if problems:
        return ""

    def names(some: list[Target]) -> str:
        *others, last = [target.name for target in some]
        return f"{', '.join(others)} and {last}" if others else last

    copyright_line = root.copyrights[0] if root and root.copyrights else "The Rust Project Developers"
    # The sections in order, numbered once: (key, title).
    sections = [("std", "The Rust standard library"), ("crates", "Crates built into the standard library")]
    if trust:
        sections.append(("linked", "Crates ManyTalk links"))
    if builtins:
        sections.append(("builtins", "compiler_builtins and LLVM's compiler-rt"))
    sections += [(entry.path, f"{own_title(entry)} ({entry.license})") for entry in own]
    if runtimes:
        sections.append(("crt", "The Microsoft C runtime"))
    number = {key: index for index, (key, _) in enumerate(sections, 1)}
    product = f"ManyTalk {version}" if version else "ManyTalk"
    title = f"Third-party notices for {product}, {names(targets)}"
    lines = [title, "=" * len(title), ""]
    if combined:
        lines += paragraph("Targets " + ", ".join(f"{target.triple} ({target.name})" for target in targets)
                           + f", built by {listing.rustc}.") + [""]
    else:
        lines += paragraph(f"Target {targets[0].triple}, built by {listing.rustc}.") + [""]
    lines += paragraph("ManyTalk is licensed under the MIT License: see LICENSE beside this file.") + [""]
    lines += paragraph("The manytalk executable also holds code that is not ManyTalk's own: the Rust standard "
                       "library and the crates it is built from, compiled in by the Rust toolchain that built "
                       "it" + (", and the crates.io crates of its trust suite" if trust else "") + ". Their "
                       "licences and copyright notices follow. Where a crate offers a choice of "
                       "licences, ManyTalk elects the MIT License"
                       + (" where it is one of them" if trust else "") + ". ManyTalk links no other crate.") + [""]
    if combined:
        lines += paragraph(f"This file covers the executables of the release archives, {names(targets)}; "
                           "each archive carries beside its LICENSE, under this file's name, the notice for its "
                           "own target alone. The texts the targets share stand here once. It is generated from "
                           "the toolchain's copyright records by tools/third_party_notices.py combined, and "
                           "scripts/check.sh keeps it equal to what the generator writes.") + ["", "Contents:"]
    else:
        lines += paragraph("This file was generated from the toolchain's copyright records when the archive "
                           "was packaged (tools/third_party_notices.py in ManyTalk's repository).") + ["", "Contents:"]
    lines += [f"  {number[key]}. {name}" for key, name in sections]
    if combined:
        lines += ["", "What each target links:"]
        for target in targets:
            keys = ["std"] + (["crates"] if target.crates else []) + (["linked"] if target.linked else [])
            keys += (["builtins"] if target in with_builtins else []) + [entry.path for entry in own]
            keys += ["crt"] if target.c_runtime else []
            crates = ", ".join(f"{name} {crate_version}" for name, crate_version in sorted(target.crates))
            also = ", ".join(f"{name} {crate_version}" for name, crate_version in sorted(target.linked))
            lines += wrapped(f"  {target.name} ({target.triple}): sections "
                             + ", ".join(str(number[key]) for key in keys)
                             + (f"; the standard library's crates {crates}" if crates and also
                                else f"; the crates {crates}" if crates else "")
                             + (f"; ManyTalk's {also}" if also else "") + ".", "      ")

    heading(lines, f"{number['std']}. The Rust standard library")
    for target in targets:
        label = f"Crates ({target.name})" if combined else "Crates"
        lines += wrapped(f"{label}: {', '.join(sorted(target.in_tree))}")
    lines += [f"License: MIT (elected from {root.license if root else 'Apache-2.0 OR MIT'})",
              f"Copyright: {copyright_line}"]
    if same:
        lines += ["", "Parts under the same licence with copyrights of their own:"]
        for entry in same:
            lines += wrapped(f"  {entry.path}: {'; '.join(entry.copyrights)}", "      ")
    for entry in own:
        lines += [""] + paragraph(f"{entry.path} is under a licence of its own: section {number[entry.path]}.")
    if builtins:
        lines += [""] + paragraph(f"compiler_builtins carries code under further terms: section "
                                  f"{number['builtins']}.")
    lines += ["", "MIT License", "", f"Copyright (c) {copyright_line}", "", mit]

    heading(lines, f"{number['crates']}. Crates built into the standard library")
    lines += paragraph(f"{len(chosen)} crate(s), each under its own copyright, with its own licence text.")
    lines += crate_entries(number["crates"], chosen, combined, dict.fromkeys((entry[0].key for entry in chosen), "MIT"))

    if trust:
        heading(lines, f"{number['linked']}. Crates ManyTalk links")
        lines += paragraph(f"{len(trust)} crate(s) from crates.io, the algorithms and the carrier of the trust "
                           "suite, each under its own copyright, with its own licence text.")
        lines += crate_entries(number["linked"], trust, combined, listing.elected)

    if builtins:
        heading(lines, f"{number['builtins']}. compiler_builtins and LLVM's compiler-rt")
        if combined and len(with_builtins) < len(targets):
            lines += wrapped(f"Linked on: {names(with_builtins)}")
        lines += [f"License: {listing.compiler_builtins.get('license', '')}"]
        lines += wrapped(f"Source: {listing.compiler_builtins.get('source', '')}")
        lines += ["", _pre(listing.compiler_builtins["statement"]), ""]
        lines += paragraph("compiler_builtins as a whole is under MIT AND Apache-2.0 WITH LLVM-exception: the "
                           "MIT License's terms, below, with the copyright lines above, and the Apache License "
                           "2.0 with the LLVM exception, which lets the portions that compiling embeds into an "
                           "executable be redistributed without the conditions of the License's sections "
                           "4(a), 4(b) and 4(d).")
        lines += ["", "MIT License", "", mit, "", exception]

    for entry in own:
        heading(lines, f"{number[entry.path]}. {own_title(entry)} ({entry.license})")
        lines += paragraph(f"{own_title(entry)} ({entry.path}) are under the {entry.license} licence.")
        lines += wrapped(f"Copyright: {'; '.join(entry.copyrights)}") + ["", records.license_text(entry.license)]

    if runtimes:
        heading(lines, f"{number['crt']}. The Microsoft C runtime")
        for runtime, users in runtimes.items():
            if combined:
                lines += wrapped(f"Linked on: {names(users)}") + [""]
            lines += paragraph(C_RUNTIME[runtime])
    return "\n".join(lines).rstrip() + "\n"


def crate_entries(section: int, chosen: list, combined: bool, elected: dict[str, str]) -> list[str]:
    """The entries of a section's crates, each [crate, file, text, targets], under ``elected``."""
    lines: list[str] = []
    for index, (crate, file, text, users) in enumerate(chosen, 1):
        origin = (PACKAGE if crate.origin == PACKAGE else f"the toolchain's {crate.origin}"
                  if crate.origin != SUPPLEMENT else "its crates.io package (the records lack it)")
        lines += ["", f"{section}.{index} {crate.name} {crate.version}", f"  {crate.url}"]
        if combined:
            lines += wrapped(f"  Linked on: {' and '.join(target.name for target in users)}", "      ")
        license = elected[crate.key]
        lines += wrapped(f"  License: {license}" + (f" (elected from {crate.license})"
                                                    if license != crate.license or crate.origin != PACKAGE else ""),
                         "      ")
        if crate.authors:
            lines += wrapped(f"  Authors: {crate.authors}", "      ")
        named = holder(crate, file, text)
        if named:
            line = named[0] if named[0].startswith("Copyright") else f"Copyright: {named[0]}"
            lines += wrapped(f"  {line} ({named[1]})", "      ")
        lines += wrapped(f"  Text: {file}, from {origin}", "      ") + ["", text]
    return lines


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


def run_cargo_tree(workspace: Path, triple: str, edges: str = "normal,build") -> str:
    command = ["cargo", "tree", "-p", "manytalk", "-e", edges, "--target", triple, "--prefix", "none",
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
    packages = check_cargo_tree(target, tree, workspace, problems)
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
    print(f"third_party_notices: {triple}, {listing.rustc}: {len(target.in_tree)} in-tree crate(s) and "
          f"{len(target.crates)} crate(s), {len(target.linked)} of ManyTalk's own — " + ", ".join(f"{origins[origin]} from {origin}" for origin in
                                                       (LIBRARY_RECORD, TOOLCHAIN_RECORD, SUPPLEMENT) if origin in origins)
          + f"; the binary's {len(linked)} crate string(s), the toolchain's {rlibs} runtime rlib(s) and cargo "
          f"tree's {packages} package(s) covered; wrote {out.name} ({len(notice.encode('utf-8'))} bytes)")
    for note in supplement_notes(listing, records):
        print(f"third_party_notices: note: {note}")
    return 0


def supplement_notes(listing: Listing, records: Records) -> list[str]:
    """The supplement's entries no target uses, and those the records now hold."""
    used = {f"{n} {v}" for target in listing.targets.values() for n, v in target.crates}
    notes = [f"the supplement's {key} serves no target" for key in sorted(set(listing.supplement) - used)]
    for key in sorted(listing.supplement):
        for name in (LIBRARY_RECORD, TOOLCHAIN_RECORD):
            if key in records.crates(name):
                notes.append(f"the supplement's {key} is in the toolchain's {name} now: remove it from the list")
                break
    return notes


def check(args: argparse.Namespace) -> int:
    """Every check of the list against the toolchain for the targets, without a binary; with
    --warn one warning line for any problem and never a failure (scripts/check.sh)."""
    warning = None
    try:
        listing = load_list(args.list)
        workspace = args.workspace
        triples = sorted(listing.targets) if args.all else args.target or [host_triple(workspace)]
        sysroot = args.sysroot or Path(rustc(workspace, "--print", "sysroot").strip())
        records = Records(sysroot)
        failed = False
        for triple in triples:
            problems: list[str] = []
            try:
                target = target_of(listing, triple)
                rlibs = check_sysroot(listing, target, sysroot, problems)
                render(listing, target, records, "", problems)
            except Failure as failure:
                problems = [str(failure)]
            if problems:
                failed = True
                if args.warn:
                    more = f" (and {len(problems) - 1} more: run check)" if len(problems) > 1 else ""
                    warning = warning or f"{triple}: {problems[0]}{more}"
                else:
                    print(f"third_party_notices: {triple}: FAILED: " + "\n  ".join(problems), file=sys.stderr)
            else:
                print(f"third_party_notices: {triple}: the list holds for {listing.rustc} ({rlibs} runtime "
                      f"rlib(s), {len(target.crates)} crate(s) covered)")
        if not args.warn:
            for note in supplement_notes(listing, records):
                print(f"third_party_notices: note: {note}")
            return 1 if failed else 0
    except (Failure, OSError, KeyError, tomllib.TOMLDecodeError) as error:
        if not args.warn:
            raise
        warning = str(error)
    if warning:
        print(f"third_party_notices: WARNING: scripts/package.sh will refuse to package: {warning}")
    return 0


# --- the repository's notice (D161) -------------------------------------------------------------

def sysroot_commit(sysroot: Path) -> str | None:
    """The commit that the toolchain's own rustc names, or None where the sysroot has none that
    answers."""
    compiler = sysroot / "bin" / ("rustc.exe" if os.name == "nt" else "rustc")
    try:
        said = subprocess.run([str(compiler), "-vV"], capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return None
    found = re.search(r"^commit-hash: ([0-9a-f]{40})$", said.stdout, re.MULTILINE)
    return found.group(1) if said.returncode == 0 and found else None


def generate_combined(listing: Listing, sysroot: Path) -> str:
    """The repository's THIRD-PARTY-NOTICES.txt for every target of the list. The toolchain must
    be the list's: the rlibs of every target installed are checked first (ToolchainChanged); with
    none installed, as on a system that no release is made for, its rustc names its commit, and
    where that does not answer the commit cannot be told."""
    targets = [listing.targets[triple] for triple in sorted(listing.targets)]
    installed = [target for target in targets
                 if (sysroot / "lib" / "rustlib" / target.triple / "lib").is_dir()]
    if not installed:
        commit = sysroot_commit(sysroot)
        if commit is None:
            raise ToolchainUnknown("no target of the list is installed, so the toolchain's commit cannot be told: "
                                   f"rustup target add {targets[0].triple}")
        if commit != listing.commit:
            raise ToolchainChanged("the toolchain is of", {commit}, listing)
    problems: list[str] = []
    for target in installed:
        check_sysroot(listing, target, sysroot, problems)
    notice = render(listing, targets, Records(sysroot), "", problems)
    if problems:
        raise Failure("the repository's notice cannot be generated:\n  " + "\n  ".join(problems))
    return notice


def first_difference(old: str, new: str) -> int:
    for number, (a, b) in enumerate(zip(old.splitlines(), new.splitlines()), 1):
        if a != b:
            return number
    return min(len(old.splitlines()), len(new.splitlines())) + 1


def check_linked(listing: Listing, workspace: Path) -> None:
    """The second list against cargo tree, for every target of the list it speaks of."""
    problems: list[str] = []
    for triple, target in sorted(listing.targets.items()):
        if target.linked or target.built_with:
            check_cargo_tree(target, run_cargo_tree(workspace, triple), workspace, problems)
    if problems:
        raise Failure("the crates ManyTalk links are not those recorded:\n  " + "\n  ".join(problems))


def combined(args: argparse.Namespace) -> int:
    """Write the repository's notice, or with --check compare the tracked one with it: a
    difference fails (scripts/check.sh), a toolchain the list is not for warns (D154's rule)."""
    listing = load_list(args.list)
    check_linked(listing, args.workspace)
    sysroot = args.sysroot or Path(rustc(args.workspace, "--print", "sysroot").strip())
    out = args.out or args.workspace / NOTICE_NAME
    try:
        notice = generate_combined(listing, sysroot)
    except (ToolchainChanged, ToolchainUnknown) as changed:
        if not args.check:
            raise
        print(f"third_party_notices: WARNING: {out.name} is not checked: {changed}")
        return 0
    if args.check:
        current = out.read_text(encoding="utf-8") if out.is_file() else ""
        if current.replace("\r\n", "\n") == notice:
            print(f"third_party_notices: {out.name} is what the generator writes for {listing.rustc} "
                  f"({len(notice.encode('utf-8'))} bytes)")
            return 0
        where = f"line {first_difference(current, notice)} differs" if current else "it is missing"
        raise Failure(f"{out.name} is not what the generator writes ({where}): regenerate it with "
                      "python3 tools/third_party_notices.py combined and commit it")
    partial = out.with_name(out.name + ".partial")
    partial.write_text(notice, encoding="utf-8", newline="\n")
    os.replace(partial, out)
    print(f"third_party_notices: wrote {out.name} for {', '.join(sorted(listing.targets))}, {listing.rustc} "
          f"({len(notice.encode('utf-8'))} bytes)")
    return 0


# --- the crates ManyTalk links ------------------------------------------------------------------

CRATES_HEADER = """\
# The crates.io crates the manytalk executable links itself (ADR-007's amendment of 2026-12-24;
# TESSERA's decisions T67 and T68), for the targets of third_party_notices.toml: generated from
# Cargo.lock, cargo tree and the packages by `tools/third_party_notices.py crates`, and not edited.
# `combined --check` (scripts/check.sh) compares it with cargo tree, `write` with the binary too.
# After a change of a dependency: `crates`, then `combined`, and read both diffs.
#
# linked: what the executable holds code of. built_with: what only the build runs — procedural
# macros, build scripts and what these use —, so no copy of it travels.
"""


def choose_text(package: dict) -> tuple[str, str, str]:
    """The licence a package is carried under, its file's name and its text."""
    directory = Path(package["manifest_path"]).parent
    names = sorted(path.name for path in directory.iterdir() if path.is_file())
    key = f"{package['name']} {package['version']}"
    licenses = offered(package.get("license") or "")
    if not licenses:
        raise Failure(f"{key} is licensed {package.get('license')}, which offers none of {', '.join(ELECTED)}")
    for license in licenses:
        for name in names:
            if ELECTED[license].match(name):
                return license, name, _pre_text((directory / name).read_text(encoding="utf-8"))
    raise Failure(f"{key} carries no text of its licence {licenses[0]}")


def crates(args: argparse.Namespace) -> int:
    """Write the second list from cargo's own view of the workspace."""
    listing = load_list(args.list, linked=False)
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    result = subprocess.run(command, capture_output=True, text=True, cwd=args.workspace)
    if result.returncode != 0:
        raise Failure(f"{' '.join(command)} failed: {result.stderr.strip()}")
    packages = {(package["name"], package["version"]): package for package in json.loads(result.stdout)["packages"]}
    with (args.workspace / "Cargo.lock").open("rb") as handle:
        checksums = {(package["name"], package["version"]): package.get("checksum")
                     for package in tomllib.load(handle)["package"]}
    out = [CRATES_HEADER]
    every: set[tuple[str, str]] = set()
    for triple in sorted(listing.targets):
        _, reached = tree_packages(run_cargo_tree(args.workspace, triple), args.workspace)
        _, linked = tree_packages(run_cargo_tree(args.workspace, triple, "normal,no-proc-macro"), args.workspace)
        every |= linked
        out.append(f"[targets.{triple}]")
        for name, some in (("linked", linked), ("built_with", reached - linked)):
            # A crate and its version stay on one line: the blank between them is no place to wrap.
            items = ", ".join(json.dumps(f"{crate}\0{version}").replace("\\u0000", "\0")
                              for crate, version in sorted(some))
            out += [line.replace("\0", " ") for line in
                    textwrap.wrap(f"{name}\0=\0[{items}]", 98, subsequent_indent=" " * (len(name) + 4),
                                  break_on_hyphens=False, break_long_words=False)]
        out.append("")
    for name, version in sorted(every):
        package = packages[(name, version)]
        checksum = checksums.get((name, version))
        if not checksum:
            raise Failure(f"{name} {version} has no checksum in Cargo.lock: it is no package of crates.io")
        license, file, text = choose_text(package)
        if "'''" in text:
            raise Failure(f"{name} {version}'s {file} holds ''', which the list cannot quote")
        out.append(f'[crates."{name} {version}"]')
        out.append(f"license = {json.dumps(package['license'])}")
        out.append(f"elected = {json.dumps(license)}")
        if package.get("authors"):
            out.append(f"authors = {json.dumps(', '.join(package['authors']), ensure_ascii=False)}")
        out.append(f"checksum = {json.dumps(checksum)}")
        out.append(f"file = {json.dumps(file)}")
        out.append(f"text = '''\n{text}\n'''\n")
    path = args.list.with_name(CRATES_NAME)
    partial = path.with_name(path.name + ".partial")
    partial.write_text("\n".join(out).rstrip() + "\n", encoding="utf-8", newline="\n")
    os.replace(partial, path)
    problems: list[str] = []
    listing = load_list(args.list)
    for target in listing.targets.values():
        linked_entries(listing, target, problems)
    if problems:
        raise Failure(f"{path.name} is not complete:\n  " + "\n  ".join(dict.fromkeys(problems)))
    print(f"third_party_notices: wrote {path.name}: "
          + "; ".join(f"{target.triple} {len(target.linked)} linked, {len(target.built_with)} built with"
                      for _, target in sorted(listing.targets.items()))
          + ". Now run python3 tools/third_party_notices.py combined")
    return 0


# --- the refresh -------------------------------------------------------------------------------

def std_versions(lock: dict) -> dict[str, set[str]]:
    """The versions of each crate std's dependency graph reaches in library/Cargo.lock (every
    target's, and its build and test dependencies too: the lockfile does not tell them apart)."""
    by_name: dict[str, list[dict]] = {}
    for package in lock.get("package", []):
        by_name.setdefault(package["name"], []).append(package)
    if len(by_name.get("std", [])) != 1:
        raise Failure("the lockfile has no std package: it is not the standard library's library/Cargo.lock")

    def resolve(dependency: str) -> dict:
        name, _, rest = dependency.partition(" ")
        candidates = by_name.get(name, [])
        if rest:
            candidates = [package for package in candidates if package["version"] == rest.split(" ")[0]]
        if len(candidates) != 1:
            raise Failure(f"the lockfile's dependency {dependency!r} names {len(candidates)} packages")
        return candidates[0]

    reached: dict[str, set[str]] = {}
    seen: set[tuple[str, str]] = set()
    stack = list(by_name["std"])
    while stack:
        package = stack.pop()
        key = (package["name"], package["version"])
        if key in seen:
            continue
        seen.add(key)
        if "source" in package:  # a registry crate; the path crates are in-tree
            reached.setdefault(package["name"], set()).add(package["version"])
        stack += [resolve(dependency) for dependency in package.get("dependencies", [])]
    return reached


def refresh(args: argparse.Namespace) -> int:
    """The list taken in for a new toolchain: [toolchain] from rustc, every target's crate
    versions from library/Cargo.lock at its commit; the comments and the supplement kept."""
    text = args.list.read_text(encoding="utf-8")
    listing = load_list(args.list)
    with args.cargo_lock.open("rb") as handle:
        reached = std_versions(tomllib.load(handle))
    if args.rustc_version or args.commit:
        if not (args.rustc_version and args.commit):
            raise Failure("--rustc-version and --commit go together")
        version_line, commit = args.rustc_version.strip(), args.commit.strip()
    else:
        version_line = rustc(args.workspace, "--version").strip()
        commit = next((line.split(": ", 1)[1].strip() for line in rustc(args.workspace, "-vV").splitlines()
                       if line.startswith("commit-hash: ")), "")
    if not re.fullmatch(r"[0-9a-f]{40}", commit) or not version_line.startswith("rustc "):
        raise Failure(f"no toolchain to refresh to: {version_line!r}, commit {commit!r}")
    problems, changes, versions = [], [], {}
    for triple, target in sorted(listing.targets.items()):
        for name, old in target.crates:
            found = reached.get(name, set())
            if len(found) != 1:
                problems.append(f"{triple}'s {name}: std's graph in the lockfile reaches "
                                f"{', '.join(sorted(found)) or 'no version'} of it")
                continue
            new = next(iter(found))
            versions[(name, old)] = new
            if new != old:
                changes.append(f"{name} {old} -> {new}")
    if problems:
        raise Failure("the lockfile does not give every crate's version:\n  " + "\n  ".join(problems))

    def crates_array(match: re.Match) -> str:
        return re.sub(r'"([^" ]+) ([^"]+)"', lambda m: f'"{m.group(1)} {versions.get(m.groups(), m.group(2))}"',
                      match.group(0))

    text = re.sub(r"(?ms)^crates = \[.*?\]", crates_array, text)
    text = re.sub(r'(?m)^rustc = ".*"$', f'rustc = "{version_line}"', text, count=1)
    text = re.sub(r'(?m)^commit = ".*"$', f'commit = "{commit}"', text, count=1)
    partial = args.list.with_name(args.list.name + ".partial")
    partial.write_text(text, encoding="utf-8", newline="\n")
    os.replace(partial, args.list)
    listed = {name for target in listing.targets.values() for name, _ in target.crates}
    print(f"third_party_notices: refreshed {args.list.name} for {version_line}: "
          + (", ".join(sorted(set(changes))) if changes else "every crate's version as it was"))
    others = sorted(set(reached) - listed)
    if others:
        print("third_party_notices: note: std's graph also reaches " + ", ".join(others)
              + " (other targets', build and test dependencies): check --all says whether a target's rlibs add one")
    stale = sorted(key for key in listing.supplement
                   if tuple(key.split(" ", 1)) in versions and versions[tuple(key.split(" ", 1))] != key.split(" ", 1)[1])
    for key in stale:
        print(f"third_party_notices: note: the supplement's {key} is for the old version: replace it if the "
              "records lack the new one")
    # D161: the repository's notice follows the list.
    out = args.workspace / NOTICE_NAME
    try:
        sysroot = args.sysroot or Path(rustc(args.workspace, "--print", "sysroot").strip())
        notice = generate_combined(load_list(args.list), sysroot)
    except Failure as failure:
        print(f"third_party_notices: note: {out.name} is not regenerated yet: {failure}; complete the list, "
              "then run python3 tools/third_party_notices.py combined")
    else:
        partial = out.with_name(out.name + ".partial")
        partial.write_text(notice, encoding="utf-8", newline="\n")
        os.replace(partial, out)
        print(f"third_party_notices: regenerated {out.name} ({len(notice.encode('utf-8'))} bytes)")
    print("third_party_notices: now run python3 tools/third_party_notices.py check --all")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("write", "check", "combined", "crates", "refresh"):
        sub = commands.add_parser(name)
        sub.add_argument("--list", type=Path, default=LIST)
        sub.add_argument("--workspace", type=Path, default=REPO)
        sub.add_argument("--sysroot", type=Path)
        if name == "combined":
            sub.add_argument("--out", type=Path)
            sub.add_argument("--check", action="store_true")
        elif name == "write":
            sub.add_argument("--binary", type=Path, required=True)
            sub.add_argument("--out", type=Path, required=True)
            sub.add_argument("--target")
            sub.add_argument("--version")
            sub.add_argument("--cargo-tree", type=Path)
        elif name == "check":
            sub.add_argument("--target", action="append")
            sub.add_argument("--all", action="store_true")
            sub.add_argument("--warn", action="store_true")
        elif name == "refresh":
            sub.add_argument("--cargo-lock", type=Path, required=True)
            sub.add_argument("--rustc-version")
            sub.add_argument("--commit")
    args = parser.parse_args(argv)
    try:
        commands = {"write": write, "check": check, "combined": combined, "crates": crates, "refresh": refresh}
        return commands[args.command](args)
    except Failure as failure:
        print(f"third_party_notices: FAILED: {failure}", file=sys.stderr)
        return 1
    except (OSError, KeyError, tomllib.TOMLDecodeError) as error:
        print(f"third_party_notices: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
