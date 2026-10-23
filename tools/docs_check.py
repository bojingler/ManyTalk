#!/usr/bin/env python3
"""Check that every relative link in the repository's Markdown files resolves (ADR-021 H, J.2).

Walks every ``*.md`` under the repository root — skipping ``.git``, ``target``, ``build``,
``.claude``, ``plans`` and the like — and resolves every relative link destination against the
file's directory: inline links and images (``[text](path)``, ``![alt](path "title")``,
``[text](<path with spaces>)``) and reference definitions (``[id]: path``). Absolute URLs (any
``scheme:`` destination), bare fragments (``#heading``) and anything inside a fenced code block
or an inline code span are not links. A fragment or query after the path is dropped: the check
is that the file exists, not that the heading does.

An **allow-list** names the links the owner owns and whose targets are not in the repository
yet — today the README's link to ``docs/history.md``, which the owner adds before 0.1 (ADR-021
D37, question 11): one line per link, ``<markdown file> <destination as written>`` (both
relative to the root; ``#`` starts a comment). An allowed link that does not resolve is reported
as a known failure and does not fail the check; one that resolves is reported so that the entry
can be removed. Any other unresolved link fails the check, which ``scripts/check.sh`` runs.

Usage:
    tools/docs_check.py                      check the repository (allow-list tools/docs_check_allow.txt)
    tools/docs_check.py --root DIR           check another tree (the tests use a temporary one)
    tools/docs_check.py --allow FILE         another allow-list; --allow '' for none

Exit codes: 0 every link resolves (allowed failures reported), 1 an unresolved link, 2 a bad
argument. Standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
ALLOW = ROOT / "tools" / "docs_check_allow.txt"
SKIPPED_DIRS = frozenset({".git", "target", "build", "node_modules", ".claude", ".remember", "plans",
                          "__pycache__"})

SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
# `[text](dest)` and `![alt](dest)`; the destination is `<...>` or a run without spaces, optionally
# followed by a quoted title.
INLINE_RE = re.compile(r"!?\[(?:[^\]\\]|\\.)*\]\(\s*(?:<([^>]*)>|([^\s)]+))(?:\s+(?:\"[^\"]*\"|'[^']*'))?\s*\)")
# `[id]: dest` at the start of a line.
REFERENCE_RE = re.compile(r"^\s{0,3}\[[^\]]+\]:\s*(?:<([^>]*)>|(\S+))", re.MULTILINE)
FENCE_RE = re.compile(r"^(```|~~~).*?^\1[^\n]*$", re.MULTILINE | re.DOTALL)
CODE_SPAN_RE = re.compile(r"(`+)(?:(?!\1).)+\1", re.DOTALL)


@dataclass(frozen=True)
class Link:
    """One relative link: the Markdown file (relative to the root) and the destination as written."""

    source: str
    destination: str

    def __str__(self) -> str:
        return f"{self.source} -> {self.destination}"


def markdown_files(root: Path) -> list[Path]:
    """Every ``*.md`` below ``root`` outside the skipped directories, sorted."""
    files = []
    for path in root.rglob("*.md"):
        relative = path.relative_to(root)
        if any(part in SKIPPED_DIRS for part in relative.parts[:-1]):
            continue
        files.append(path)
    return sorted(files)


def prose(text: str) -> str:
    """``text`` with fenced code blocks and inline code spans blanked (a link there is not a link)."""
    text = FENCE_RE.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    return CODE_SPAN_RE.sub(lambda m: " " * len(m.group(0)), text)


def destinations(text: str) -> list[str]:
    """The link destinations of ``text`` in order of appearance, as written."""
    body = prose(text)
    found = []
    for match in INLINE_RE.finditer(body):
        found.append(match.group(1) if match.group(1) is not None else match.group(2))
    for match in REFERENCE_RE.finditer(body):
        found.append(match.group(1) if match.group(1) is not None else match.group(2))
    return found


def is_relative(destination: str) -> bool:
    """Whether ``destination`` names a file of the repository rather than a URL or a fragment."""
    destination = destination.strip()
    return bool(destination) and not destination.startswith("#") and not SCHEME_RE.match(destination)


def target_of(root: Path, source: Path, destination: str) -> Path:
    """The file ``destination`` names, from ``source``'s directory (from ``root`` when absolute)."""
    path = unquote(destination.strip().split("#", 1)[0].split("?", 1)[0])
    if path.startswith("/"):
        return root / path.lstrip("/")
    return source.parent / path


def relative_links(root: Path) -> list[tuple[Link, Path]]:
    """Every relative link of every Markdown file with the path it resolves to."""
    links = []
    for source in markdown_files(root):
        text = source.read_text(encoding="utf-8", errors="replace")
        rel = source.relative_to(root).as_posix()
        for destination in destinations(text):
            if is_relative(destination):
                links.append((Link(rel, destination), target_of(root, source, destination)))
    return links


def load_allow_list(path: Path | None) -> list[Link]:
    """The allowed links of ``path``: ``<file> <destination>`` per line, ``#`` comments."""
    if path is None or not path.exists():
        return []
    allowed = []
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) != 2:
            raise ValueError(f"{path}:{number}: expected '<markdown file> <destination>', found {raw!r}")
        allowed.append(Link(parts[0], parts[1]))
    return allowed


@dataclass
class Report:
    """What one check found."""

    files: int
    links: int
    unresolved: list[Link]
    allowed_unresolved: list[Link]
    allowed_resolved: list[Link]
    unused_allowed: list[Link]

    @property
    def ok(self) -> bool:
        return not self.unresolved


def check(root: Path, allowed: list[Link]) -> Report:
    links = relative_links(root)
    allowed_set = set(allowed)
    seen_allowed: set[Link] = set()
    unresolved, allowed_unresolved, allowed_resolved = [], [], []
    for link, target in links:
        resolves = target.exists()
        if link in allowed_set:
            seen_allowed.add(link)
            (allowed_resolved if resolves else allowed_unresolved).append(link)
        elif not resolves:
            unresolved.append(link)
    unused = [a for a in allowed if a not in seen_allowed]
    return Report(len(markdown_files(root)), len(links), unresolved, allowed_unresolved, allowed_resolved, unused)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="docs_check.py",
        description="Check that every relative link in the repository's Markdown files resolves.")
    parser.add_argument("--root", type=Path, default=ROOT, metavar="DIR",
                        help="the tree to check (default: the repository root)")
    parser.add_argument("--allow", type=str, default=str(ALLOW), metavar="FILE",
                        help="the allow-list of links the owner owns (default: tools/docs_check_allow.txt; "
                             "'' for none)")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    root = args.root.resolve()
    if not root.is_dir():
        print(f"docs_check: {args.root} is not a directory", file=sys.stderr)
        return 2
    try:
        allowed = load_allow_list(Path(args.allow) if args.allow else None)
    except ValueError as exc:
        print(f"docs_check: {exc}", file=sys.stderr)
        return 2
    report = check(root, allowed)
    for link in report.unresolved:
        print(f"docs_check: unresolved link {link}", file=sys.stderr)
    for link in report.allowed_unresolved:
        print(f"docs_check: known failure, allowed (the owner's, {Path(args.allow).name}): {link} does not resolve yet")
    for link in report.allowed_resolved:
        print(f"docs_check: {link} resolves now; remove its allow-list entry")
    for link in report.unused_allowed:
        print(f"docs_check: allow-list entry names no link of {link.source}: {link}")
    summary = (f"docs_check: {report.links} relative link(s) in {report.files} Markdown file(s), "
               f"{len(report.unresolved)} unresolved, {len(report.allowed_unresolved)} allowed failure(s)")
    if report.ok:
        print(summary)
        return 0
    print(f"{summary}: FAILED", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
