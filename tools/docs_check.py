#!/usr/bin/env python3
"""Check the repository's Markdown files: every relative link resolves (ADR-021 H, J.2), and no
line outside a fenced code block begins with ``>>``.

Walks every ``*.md`` under the repository root — skipping ``.git``, ``target``, ``build``,
``.claude``, ``plans`` and the like — and resolves every relative link destination against the
file's directory: inline links and images (``[text](path)``, ``![alt](path "title")``,
``[text](<path with spaces>)``) and reference definitions (``[id]: path``). Absolute URLs (any
``scheme:`` destination), bare fragments (``#heading``) and anything inside a fenced code block
or an inline code span are not links. A fragment or query after the path is dropped: the check
is that the file exists, not that the heading does.

An **allow-list** names the links the owner owns and whose targets are not in the repository
yet — none today: the first, the README's link to ``docs/understand/history.md`` (ADR-021 H; D37, question
11), went when the owner released the document on 2026-10-29. Its form: one line per link,
``<markdown file> <destination as written>`` (both relative to the root; ``#`` starts a comment).
An allowed link that does not resolve is reported
as a known failure and does not fail the check; one that resolves is reported so that the entry
can be removed. A third word ``archive`` marks a link whose target is in the repository and not in
the release archive (the README's link to ``tessera/README.md``: the archive holds no ``tessera/``,
the decision T82): it has to resolve in the repository, a tree with a ``Cargo.toml``, and is a known
failure elsewhere, in the staged archive that ``scripts/package.sh`` checks. The text beside such a
link says where its target is. Any other unresolved link fails the check, which ``scripts/check.sh``
runs.

The check also fails on a **line beginning with** ``>>`` outside a fenced code block (slice
WS-H1.2): a selector split from its class at a line break (``Behavior`` / ``>> addSelector:``)
starts a block quote — a nested one — in every Markdown renderer, even inside a code span that
began on the line before. The fix moves the line break (``Behavior >>`` / ``addSelector:``, or the
whole ``Behavior >> addSelector:`` on one line); no word changes. Fences opened by three or more
backticks or tildes are recognised at any indentation, as list items indent them.

**The pages that describe the present** (D264, D268): ``docs/learn/``, ``docs/use/language.md``,
``docs/use/language/``, ``docs/use/library.md`` and ``docs/use/library/``, the web tools' and Claude Code's pages under ``docs/use/``, the four pages on why in ``docs/understand/`` and the two architecture parts on
their server and protocol hold no date, no decision number, no record, work slice or milestone, and no
"since" (``PRESENT``, ``HISTORY``); a date or a "since" written as code is a name of the protocol (``NAMES_IN_CODE``).
The other pages of the first three layers follow as they are divided. A step of ``docs/learn/`` (``NN-name.md``) has at most 500 words, its examples counted, its
first paragraph names the layer and links to the step before and the step after, and the steps are
numbered without a gap. In all of these pages a link's fragment names a heading of the page it leads to,
or an ``<a id>`` there (the glossary's terms).

Usage:
    tools/docs_check.py                      check the repository (allow-list tools/docs_check_allow.txt)
    tools/docs_check.py --root DIR           check another tree (the tests use a temporary one)
    tools/docs_check.py --allow FILE         another allow-list; --allow '' for none

Exit codes: 0 every link resolves (allowed failures reported), no line begins with ``>>`` and the pages
of the present keep their rules, 1 one of these fails, 2 a bad argument. Standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass, field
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
# A fence line at any indentation (list items indent theirs): its character run and the rest.
FENCE_LINE_RE = re.compile(r"^\s*(`{3,}|~{3,})(.*)$")
# The pages that describe the present, and what belongs to the record under docs/maintain/ alone.
PRESENT = ("docs/learn/*.md", "docs/use/language.md", "docs/use/language/*.md", "docs/use/library.md",
           "docs/use/library/*.md",
           "docs/use/web-tools.md", "docs/use/web-tools/*.md", "docs/use/claude-code.md", "docs/use/claude-code/*.md",
           "docs/understand/ownership.md", "docs/understand/processes.md", "docs/understand/transactions.md",
           "docs/understand/errors-and-restarts.md", "docs/understand/architecture/web-protocol.md",
           "docs/understand/architecture/web-server-and-sessions.md")
HISTORY = (
    ("a date", re.compile(r"\b(?:19|20)\d\d-\d\d(?:-\d\d)?\b")),
    ("a decision number", re.compile(r"\bD\d{1,3}\b")),
    ("a design record", re.compile(r"\bADR-[T\d]\d+")),
    ("a work slice", re.compile(r"\bWS-[A-Z]|\bslices?\b", re.IGNORECASE)),
    ("a milestone", re.compile(r"\bM\d{1,2}(?:\.\d+)?\b|\bmilestones?\b")),
    ("\"since\"", re.compile(r"\bsince\b", re.IGNORECASE)),
)
# Names of a protocol, which its reference writes as code: an argument `since`, a revision `2026-07-28`.
NAMES_IN_CODE = frozenset({"a date", "\"since\""})
# What tools/plugin_check.py writes into the reference of Claude Code's tools, in the image's words.
GENERATED_RE = re.compile(r"<!-- tool: [a-z_]+ -->.*?<!-- /tool -->", re.DOTALL)
STEP_RE = re.compile(r"^(\d\d)-[a-z0-9-]+\.md$")
STEP_WORDS = 500
HEADING_RE = re.compile(r"^#{1,6}\s+(.*?)\s*#*$", re.MULTILINE)
ANCHOR_RE = re.compile(r"<a (?:id|name)=\"([^\"]+)\"")


@dataclass(frozen=True)
class Link:
    """One relative link: the Markdown file (relative to the root) and the destination as written."""

    source: str
    destination: str
    archive: bool = field(default=False, compare=False)  # an allow-list entry's third word

    def __str__(self) -> str:
        return f"{self.source} -> {self.destination}"


@dataclass(frozen=True)
class QuoteLine:
    """A line beginning with ``>>`` outside a fence: the Markdown file (relative to the root), the
    1-based line number and the line as written."""

    source: str
    line: int
    text: str

    def __str__(self) -> str:
        return f"{self.source}:{self.line}: {self.text.strip()}"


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


def selector_quote_lines(text: str) -> list[tuple[int, str]]:
    """The 1-based numbers and texts of the lines of ``text`` outside fenced code blocks whose first
    non-blank characters are ``>>``: each would begin a nested block quote where a selector was
    meant (``Behavior`` at the end of one line, ``>> addSelector:`` at the start of the next).

    A fence opens at a line of three or more backticks or tildes, at any indentation, and closes at
    a line of at least as many of the same character with nothing after them; an unclosed fence runs
    to the end of the file, as Markdown has it."""
    found = []
    fence: tuple[str, int] | None = None
    for number, line in enumerate(text.splitlines(), 1):
        match = FENCE_LINE_RE.match(line)
        if fence is None:
            if match and not (match.group(1)[0] == "`" and "`" in match.group(2)):
                fence = (match.group(1)[0], len(match.group(1)))
            elif line.lstrip().startswith(">>"):
                found.append((number, line))
        elif match and match.group(1)[0] == fence[0] and len(match.group(1)) >= fence[1] \
                and not match.group(2).strip():
            fence = None
    return found


def quote_lines(root: Path) -> list[QuoteLine]:
    """Every line beginning with ``>>`` outside a fence, in every Markdown file of ``root``."""
    found = []
    for source in markdown_files(root):
        text = source.read_text(encoding="utf-8", errors="replace")
        rel = source.relative_to(root).as_posix()
        found.extend(QuoteLine(rel, number, line) for number, line in selector_quote_lines(text))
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


def anchors(text: str) -> set[str]:
    """The fragments a page answers to: its ``<a id>``s, and its headings as GitHub names them."""
    found = set(ANCHOR_RE.findall(text))
    for heading in HEADING_RE.findall(FENCE_RE.sub("", text)):
        plain = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", re.sub(r"<[^>]+>", "", heading)).lower()
        name = re.sub(r"[^\w\- ]", "", plain).replace(" ", "-")
        number, unique = 0, name
        while unique in found:
            number += 1
            unique = f"{name}-{number}"
        found.add(unique)
    return found


def present_problems(root: Path) -> list[str]:
    """What breaks the rules of the pages that describe the present, each with its place."""
    problems = []
    for path in sorted(page for pattern in PRESENT for page in root.glob(pattern)):
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8", errors="replace")
        judged = GENERATED_RE.sub(lambda region: "\n" * region.group(0).count("\n"), text)
        for number, (line, without_code) in enumerate(zip(judged.splitlines(), prose(judged).splitlines()), 1):
            for what, pattern in HISTORY:
                match = pattern.search(without_code if what in NAMES_IN_CODE else line)
                if match:
                    problems.append(f"{rel}:{number}: {what} ({match.group(0)!r}): this page describes the "
                                    "present; the record belongs under docs/maintain/")
        for destination in destinations(text):
            target, _, fragment = destination.partition("#")
            page = target_of(root, path, target) if target else path
            if fragment and is_relative(destination if target else "x") and page.suffix == ".md" and page.is_file() \
                    and unquote(fragment) not in anchors(page.read_text(encoding="utf-8", errors="replace")):
                problems.append(f"{rel}: {destination}: that page has no heading or anchor #{fragment}")
    steps = sorted(path for path in root.glob("docs/learn/*.md") if STEP_RE.match(path.name))
    for number, path in enumerate(steps, 1):
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8", errors="replace")
        if int(path.name[:2]) != number:
            problems.append(f"{rel}: step {number} is missing: the steps are numbered without a gap")
            break
        words = len(text.split())
        if words > STEP_WORDS:
            problems.append(f"{rel}: {words} words; a step has at most {STEP_WORDS}")
        first = next((part for part in text.split("\n\n") if not part.startswith("#")), "")
        if not first.startswith("*Learn, "):
            problems.append(f"{rel}: the first line names the layer and the reader: \"*Learn, for whoever …\"")
        for near in steps[max(0, number - 2):number - 1] + steps[number:number + 1]:
            if f"]({near.name})" not in first:
                problems.append(f"{rel}: the first paragraph does not link to {near.name}")
    return problems


def load_allow_list(path: Path | None) -> list[Link]:
    """The allowed links of ``path``: ``<file> <destination>`` and perhaps ``archive`` per line,
    ``#`` comments, but for a destination's own ``#``, which has no blank before it."""
    if path is None or not path.exists():
        return []
    allowed = []
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = re.split(r"(?:^|\s)#", raw, maxsplit=1)[0].strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) != 2 and parts[2:] != ["archive"]:
            raise ValueError(f"{path}:{number}: expected '<markdown file> <destination>' and perhaps 'archive', found {raw!r}")
        allowed.append(Link(parts[0], parts[1], archive=len(parts) == 3))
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
    quote_lines: list[QuoteLine]
    present: list[str] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not self.unresolved and not self.quote_lines and not self.present


def check(root: Path, allowed: list[Link]) -> Report:
    links = relative_links(root)
    entries = {link: link for link in allowed}
    in_repository = (root / "Cargo.toml").exists()
    seen_allowed: set[Link] = set()
    unresolved, allowed_unresolved, allowed_resolved = [], [], []
    for link, target in links:
        resolves = target.exists()
        entry = entries.get(link)
        if entry is not None:
            seen_allowed.add(link)
        if entry is not None and entry.archive:
            if not resolves:
                (unresolved if in_repository else allowed_unresolved).append(link)
        elif entry is not None:
            (allowed_resolved if resolves else allowed_unresolved).append(link)
        elif not resolves:
            unresolved.append(link)
    unused = [a for a in allowed if a not in seen_allowed]
    return Report(len(markdown_files(root)), len(links), unresolved, allowed_unresolved, allowed_resolved, unused,
                  quote_lines(root), present_problems(root))


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="docs_check.py",
        description="Check that every relative link in the repository's Markdown files resolves and that "
                    "no line outside a fenced code block begins with '>>'.")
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
    for quote in report.quote_lines:
        print(f"docs_check: {quote}: a line beginning with '>>' renders as a block quote; move the line "
              f"break so that the selector stays with its class ('Behavior >>' ending the line before, or "
              f"'Behavior >> addSelector:' on one line)", file=sys.stderr)
    for problem in report.present:
        print(f"docs_check: {problem}", file=sys.stderr)
    for link in report.allowed_unresolved:
        print(f"docs_check: known failure, allowed ({Path(args.allow).name}): {link} does not resolve here")
    for link in report.allowed_resolved:
        print(f"docs_check: {link} resolves now; remove its allow-list entry")
    for link in report.unused_allowed:
        print(f"docs_check: allow-list entry names no link of {link.source}: {link}")
    summary = (f"docs_check: {report.links} relative link(s) in {report.files} Markdown file(s), "
               f"{len(report.unresolved)} unresolved, {len(report.allowed_unresolved)} allowed failure(s), "
               f"{len(report.present)} problem(s) of the pages of the present, "
               f"{len(report.quote_lines)} line(s) beginning with '>>'")
    if report.ok:
        print(summary)
        return 0
    print(f"{summary}: FAILED", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
