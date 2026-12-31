#!/usr/bin/env python3
"""Check that the architecture's parts follow the modules (the administrator's decision D194; slice
WS-D4).

The rule (``docs/maintain/development.md``, "Conventions"): a change to a module — a crate, a source file of
one, a corpus package, a tool a part describes — updates, in the same change, the part of
``docs/understand/architecture/`` that describes it, or says in its commit message that the architecture it
describes is unchanged, with a line ``Architecture: unchanged (reason)`` (one line, never wrapped);
a bug fix changes the CHANGELOG and no other document. Tests, benchmarks and fixtures alone need
neither.

**The map.** Each part, ``docs/understand/architecture/<part>.md``, names under its title, before its first
section, the modules it covers: a paragraph that begins with ``**Modules:**`` and holds one code
span per entry — a directory (``crates/mt-heap``), a file (``crates/mt-interp/src/jit.rs``) or a
pattern whose components may hold ``*``, ``?`` and ``[…]``, and a component ``**`` for any number of
directories (``crates/mt-interp/src/level0*.rs``). ``docs/understand/architecture.md``'s section "What no part
describes" lists, in tables, the entries no part covers, each with its reason: under its heading
"Tests" the tests, benchmarks and fixtures, under "Other paths" the rest (generated files, the
documents, the development's tools). A file belongs to:

1. the parts that name the file itself, without a pattern, where any does;
2. else the "Tests" rows that match it or a directory above it, where any does (a test is never a
   module, whatever a part's pattern says);
3. else the entries that match it most specifically: an entry that matches the file itself before
   one that matches a directory above it, a deeper directory before a shallower one, then the
   entry with more literal characters; entries equal by that share the file, and a part's entry
   wins over an exemption's.

**The checks.**

1. *The map* (the checked tree's): every part has its paragraph; every file git tracks is in a part
   or an exemption (so that a new crate or package is mapped when it is added); every part's entry
   matches a tracked file (so that a moved or removed module leaves no stale entry; an exemption
   may name a path not in the tree yet, such as an application project a merge brings); every
   exemption has a reason.
2. *The commits*: in a range — by default from the merge-base of ``origin/main`` and ``HEAD`` to
   ``HEAD`` —, each judged commit that changes a file a part maps changes that part, or carries
   the line ``Architecture: unchanged (reason)`` with a reason. A commit is judged against its own
   tree's map and its first parent's (a deleted, moved or newly mapped path counts for any part
   that maps it in either; a tree without a map, or whose parts name no module, takes the checked
   tree's), and one of the parts that map a file suffices. Changes inside a Rust file's
   ``#[cfg(test)]`` modules are tests: a file whose text outside them is the same before and after
   needs neither.

   *Which commits are judged.* The rule holds from D194's commit (``RULE_BASE``): a commit is
   judged when it descends from it or was committed after it. Older history — a branch's public
   commits among it, which cannot be reworded — is neither judged nor annotated. A merge is judged
   as a whole, by its diff against its first parent, only when it brings in a commit that is not
   judged (a branch with older history merged into main); otherwise the commits it brings in were
   judged one by one. A merge whose other parents are all in ``origin/main`` takes main's history
   into a branch and is not judged. Where no range exists — no git work tree, no ``origin/main`` (a
   fresh tree without the remote's branch, a shallow checkout), no merge-base, D194's commit not
   in the tree — the commits are skipped with the reason printed, and the map is still checked.

Usage:
    python3 -I tools/architecture_check.py                 the map; the commits since origin/main
    python3 -I tools/architecture_check.py --range A..B    the commits of a range instead
    python3 -I tools/architecture_check.py --all-commits   commits before the rule too (a dry run)
    python3 -I tools/architecture_check.py --rule-base C   the rule from commit C on (the tests)
    python3 -I tools/architecture_check.py --map-only      the map alone
    python3 -I tools/architecture_check.py --root DIR      check another tree
    python3 -I tools/architecture_check.py --self-test     tools/tests/test_architecture_check.py

Exit codes: 0 the map is complete and every commit keeps the rule (or the commits were skipped,
with the reason printed), 1 a failure, 2 a bad argument, a bad range or a missing file. Standard
library only.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from fnmatch import fnmatchcase
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INDEX = Path("docs") / "understand" / "architecture.md"
PARTS = Path("docs") / "understand" / "architecture"
DEFAULT_BASE = "origin/main"
# D194's commit (the administrator's decision of 2026-12-15, "Make sure that the new architecture
# document files are updated whenever the respective modules commit a change"): the rule holds for
# the commits that descend from it or were committed after it. Older commits — among them a
# branch's public history, which cannot be reworded — are not judged.
RULE_BASE = "e21ceebb00be5088504c4fc3239f013e080d9570"

MODULES_MARK = "**Modules:**"
EXEMPTIONS_HEADING = "## What no part describes"
TESTS_HEADING = "### Tests"
CODE_SPAN_RE = re.compile(r"(`+)((?:(?!\1).)+?)\1", re.DOTALL)
UNCHANGED_RE = re.compile(r"^Architecture: unchanged \((.*)\)\s*$")
WILDCARDS = set("*?[]")


# --- the map ----------------------------------------------------------------------------------


@dataclass(frozen=True)
class Entry:
    """One entry of the map: a pattern and the part that names it (``None``: an exemption, a test
    row where ``tests``)."""

    pattern: str
    part: str | None
    reason: str = ""
    tests: bool = False

    @property
    def components(self) -> tuple[str, ...]:
        return tuple(self.pattern.split("/"))

    @property
    def literal(self) -> int:
        return sum(1 for c in self.pattern if c not in WILDCARDS and c != "/")

    @property
    def exact(self) -> bool:
        return not any(c in WILDCARDS for c in self.pattern)


@dataclass
class Map:
    parts: list[str] = field(default_factory=list)  # the parts' paths, docs/architecture/x.md
    entries: list[Entry] = field(default_factory=list)  # the parts' and the exemptions'
    errors: list[str] = field(default_factory=list)  # what is wrong with the map's text

    @property
    def part_entries(self) -> list[Entry]:
        return [e for e in self.entries if e.part is not None]

    @property
    def exemptions(self) -> list[Entry]:
        return [e for e in self.entries if e.part is None]


def full_match(pattern: tuple[str, ...], parts: tuple[str, ...]) -> bool:
    """Whether the pattern's components match the path's components exactly; ``**`` matches any
    number of components, none included."""
    if not pattern:
        return not parts
    if pattern[0] == "**":
        return any(full_match(pattern[1:], parts[i:]) for i in range(len(parts) + 1))
    return bool(parts) and fnmatchcase(parts[0], pattern[0]) and full_match(pattern[1:], parts[1:])


def match_depth(entry: Entry, path: str) -> int:
    """How many leading components of ``path`` the entry matches — all of them for the file itself,
    fewer for a directory above it —, the most it can; 0 where it matches none."""
    parts = tuple(path.split("/"))
    for depth in range(len(parts), 0, -1):
        if full_match(entry.components, parts[:depth]):
            return depth
    return 0


@dataclass(frozen=True)
class Placement:
    """Where a file belongs: the entries that match it most specifically and their parts."""

    entries: tuple[Entry, ...]

    @property
    def parts(self) -> frozenset[str]:
        return frozenset(e.part for e in self.entries if e.part is not None)

    @property
    def exempt(self) -> bool:
        return bool(self.entries) and not self.parts

    @property
    def mapped(self) -> bool:
        return bool(self.entries)


def place(entries: list[Entry], path: str) -> Placement:
    """The entries ``path`` belongs to, in the order of the module's docstring."""
    depth_of = len(path.split("/"))
    matched = [(entry, depth) for entry in entries if (depth := match_depth(entry, path))]
    exact = [e for e, depth in matched if e.part is not None and e.exact and depth == depth_of]
    if exact:
        return Placement(tuple(exact))
    tests = [e for e, _ in matched if e.tests]
    if tests:
        return Placement(tuple(tests))
    best: tuple[int, int, int] | None = None
    chosen: list[Entry] = []
    for entry, depth in matched:
        key = (1 if depth == depth_of else 0, depth, entry.literal)
        if best is None or key > best:
            best, chosen = key, [entry]
        elif key == best:
            chosen.append(entry)
    if any(e.part is not None for e in chosen):
        chosen = [e for e in chosen if e.part is not None]
    return Placement(tuple(chosen))


def bad_pattern(pattern: str) -> str | None:
    """Why a pattern is not a relative path pattern of the tree, or ``None``."""
    if not pattern or pattern != pattern.strip():
        return "is empty or has surrounding blanks"
    if pattern.startswith("/") or pattern.endswith("/") or "\\" in pattern:
        return "is not a relative path with / between its components"
    if any(c in ("", ".", "..") for c in pattern.split("/")):
        return "has an empty, . or .. component"
    return None


def modules_paragraph(text: str) -> str | None:
    """The part's ``**Modules:**`` paragraph before its first section, or ``None``."""
    lines = text.splitlines()
    for i, line in enumerate(lines):
        if line.startswith("## "):
            return None
        if line.startswith(MODULES_MARK):
            paragraph = [line]
            for more in lines[i + 1:]:
                if not more.strip():
                    break
                paragraph.append(more)
            return "\n".join(paragraph)
    return None


def exemption_rows(text: str) -> list[tuple[str, str, bool]] | None:
    """The rows of the tables in the index's section "What no part describes": (the first column,
    the second column, whether the row stands under the heading "Tests"); ``None`` where the
    section is missing. The first row of each table is its header."""
    match = re.search(rf"^{re.escape(EXEMPTIONS_HEADING)}\s*$.*?(?=^## |\Z)", text,
                      re.MULTILINE | re.DOTALL)
    if not match:
        return None
    rows: list[tuple[str, str, bool]] = []
    tests = False
    in_table = False
    for line in match.group(0).splitlines()[1:]:
        if line.startswith("### "):
            tests = line.startswith(TESTS_HEADING)
        if not line.startswith("|"):
            in_table = False
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if not in_table:
            in_table = True  # the header row
            continue
        if set("".join(cells)) <= set("-: "):
            continue  # the separator row
        rows.append((cells[0], cells[1] if len(cells) > 1 else "", tests))
    return rows


def parse_map(parts: dict[str, str], index: str | None) -> Map:
    """The map of the parts' texts (by their paths) and the index's text."""
    result = Map()
    for part in sorted(parts):
        result.parts.append(part)
        paragraph = modules_paragraph(parts[part])
        if paragraph is None:
            result.errors.append(f"{part} has no {MODULES_MARK} paragraph under its title")
            continue
        patterns = [" ".join(span.split()) for _, span in CODE_SPAN_RE.findall(paragraph)]
        if not patterns:
            result.errors.append(f"{part}'s {MODULES_MARK} paragraph names no module")
        for pattern in patterns:
            why = bad_pattern(pattern)
            if why:
                result.errors.append(f"{part} names `{pattern}`, which {why}")
            else:
                result.entries.append(Entry(pattern, part))
    rows = exemption_rows(index) if index is not None else None
    if rows is None:
        result.errors.append(f"{INDEX.as_posix()} has no section \"{EXEMPTIONS_HEADING[3:]}\"")
        rows = []
    for first, reason, tests in rows:
        patterns = [" ".join(span.split()) for _, span in CODE_SPAN_RE.findall(first)]
        if not patterns:
            result.errors.append(f"{INDEX.as_posix()}: the exemption row \"{first}\" names no path")
        for pattern in patterns:
            why = bad_pattern(pattern)
            if why:
                result.errors.append(f"{INDEX.as_posix()}: the exemption `{pattern}` {why}")
            elif not reason.strip():
                result.errors.append(
                    f"{INDEX.as_posix()}: the exemption `{pattern}` gives no reason")
            else:
                result.entries.append(Entry(pattern, None, reason.strip(), tests))
    return result


def read_map(root: Path) -> Map:
    """The checked tree's map, from its files."""
    parts = {path.relative_to(root).as_posix(): path.read_text(encoding="utf-8")
             for path in (root / PARTS).glob("*.md")}
    return parse_map(parts, (root / INDEX).read_text(encoding="utf-8"))


@dataclass
class MapReport:
    files: int = 0
    unmapped: list[str] = field(default_factory=list)
    stale: list[Entry] = field(default_factory=list)


def check_map(the_map: Map, files: list[str]) -> MapReport:
    """Every file in an entry; every part's entry matching a file (an exemption may name a path
    the tree does not hold yet)."""
    report = MapReport(files=len(files))
    for path in files:
        if not place(the_map.entries, path).mapped:
            report.unmapped.append(path)
    report.stale = [entry for entry in the_map.part_entries
                    if not any(match_depth(entry, path) for path in files)]
    return report


# --- git --------------------------------------------------------------------------------------


class GitError(Exception):
    pass


def git(root: Path, *args: str, ok_codes: tuple[int, ...] = (0,)) -> tuple[int, str]:
    """Runs git in ``root``; answers its status and its output decoded as UTF-8."""
    try:
        done = subprocess.run(["git", "-C", str(root), *args], capture_output=True,
                              stdin=subprocess.DEVNULL)
    except OSError as error:
        raise GitError(f"git could not be started: {error}") from error
    if done.returncode not in ok_codes:
        message = done.stderr.decode("utf-8", "replace").strip()
        raise GitError(f"git {' '.join(args)}: {message or f'exit {done.returncode}'}")
    return done.returncode, done.stdout.decode("utf-8", "replace")


def is_work_tree(root: Path) -> bool:
    try:
        status, out = git(root, "rev-parse", "--is-inside-work-tree", ok_codes=(0, 128))
    except GitError:
        return False
    return status == 0 and out.strip() == "true"


def tracked_files(root: Path) -> list[str]:
    _, out = git(root, "ls-files", "-z")
    return sorted(p for p in out.split("\0") if p)


def has_commit(root: Path, revision: str) -> bool:
    status, _ = git(root, "cat-file", "-e", f"{revision}^{{commit}}", ok_codes=(0, 1, 128))
    return status == 0


def is_ancestor(root: Path, ancestor: str, revision: str) -> bool:
    status, _ = git(root, "merge-base", "--is-ancestor", ancestor, revision, ok_codes=(0, 1))
    return status == 0


def show(root: Path, revision: str, path: str) -> str | None:
    """The text of ``path`` in ``revision``'s tree, or ``None`` where it has none."""
    status, text = git(root, "show", f"{revision}:{path}", ok_codes=(0, 128))
    return text if status == 0 else None


def default_range(root: Path) -> tuple[str | None, str]:
    """``(range, note)``: the range from the merge-base of origin/main and HEAD, or ``None`` and
    the reason no range exists."""
    if not has_commit(root, DEFAULT_BASE):
        return None, (f"no {DEFAULT_BASE} in this tree (a fresh tree without the remote's "
                      "branch, or a shallow checkout): no range of commits to check")
    status, out = git(root, "merge-base", DEFAULT_BASE, "HEAD", ok_codes=(0, 1, 128))
    if status != 0 or not out.strip():
        return None, (f"{DEFAULT_BASE} and HEAD have no merge-base here: no range of commits "
                      "to check")
    base = out.strip()
    return f"{base}..HEAD", f"since the merge-base of {DEFAULT_BASE} and HEAD, {base[:10]}"


class Maps:
    """The maps of commits' trees, read once per version of the architecture's documents; a tree
    without them, or whose parts name no module, takes the checked tree's map."""

    def __init__(self, root: Path, fallback: Map) -> None:
        self.root = root
        self.fallback = fallback
        self.cache: dict[tuple[str, ...], Map] = {}

    def at(self, revision: str | None) -> Map:
        if revision is None:
            return self.fallback
        _, listing = git(self.root, "ls-tree", "-z", revision, "--", INDEX.as_posix(),
                         PARTS.as_posix())
        ids = tuple(sorted(item.split("\t", 1)[0].split()[2] + item.split("\t", 1)[1]
                           for item in listing.split("\0") if item))
        if len(ids) < 2:
            return self.fallback
        if ids not in self.cache:
            _, names = git(self.root, "ls-tree", "-z", "--name-only", revision, "--",
                           f"{PARTS.as_posix()}/")
            parts = {}
            for name in (n for n in names.split("\0") if n.endswith(".md")):
                parts[name] = show(self.root, revision, name) or ""
            parsed = parse_map(parts, show(self.root, revision, INDEX.as_posix()))
            # The parts without their paragraphs (the trees between the split into parts and
            # the map) map nothing: such a tree takes the checked tree's map too.
            self.cache[ids] = parsed if parsed.part_entries else self.fallback
        return self.cache[ids]


@dataclass
class Commit:
    sha: str
    time: int  # the committer's
    parents: list[str]
    judged: bool = True  # descends from the rule's base or was committed after it
    whole: bool = False  # a merge judged by its diff against its first parent
    takes_in_main: bool = False  # a merge whose other parents are all in origin/main
    subject: str = ""
    message: str = ""
    files: list[str] = field(default_factory=list)  # against the first parent

    @property
    def parent(self) -> str | None:
        return self.parents[0] if self.parents else None

    @property
    def is_merge(self) -> bool:
        return len(self.parents) > 1

    @property
    def checked(self) -> bool:
        """Whether its changes are held to the rule: a judged commit, a merge only as a whole."""
        return self.judged and (not self.is_merge or self.whole)


def rev_list(root: Path, *args: str) -> list[tuple[str, int, list[str]]]:
    """``git rev-list --timestamp --parents``: (commit, committer time, parents), oldest first."""
    _, out = git(root, "rev-list", "--reverse", "--topo-order", "--timestamp", "--parents", *args)
    rows = []
    for line in out.splitlines():
        time, sha, *parents = line.split()
        rows.append((sha, int(time), parents))
    return rows


def commits_of(root: Path, revision_range: str, rule_base: str | None) -> list[Commit]:
    """The range's commits, oldest first, each marked as judged or not; the judged ones that are
    checked read with their messages and files (``rule_base`` ``None``: every commit judged)."""
    rows = rev_list(root, revision_range)
    tip = revision_range.split("..")[-1].lstrip(".") or "HEAD"
    if rule_base is None:
        descendants: set[str] = set()
        base_time = None
    else:
        _, out = git(root, "rev-list", "--ancestry-path", f"{rule_base}..{tip}")
        descendants = set(out.split())
        _, out = git(root, "rev-parse", f"{rule_base}^{{commit}}")
        descendants.add(out.strip())
        _, out = git(root, "log", "-1", "--format=%ct", rule_base)
        base_time = int(out.strip())

    def judged(sha: str, time: int) -> bool:
        return base_time is None or sha in descendants or time > base_time

    main = DEFAULT_BASE if has_commit(root, DEFAULT_BASE) else None
    commits = []
    for sha, time, parents in rows:
        commit = Commit(sha, time, parents, judged(sha, time))
        if commit.judged and commit.is_merge:
            commit.takes_in_main = main is not None and all(
                is_ancestor(root, p, main) for p in parents[1:])
            if not commit.takes_in_main and base_time is not None:
                brought = [r for r in rev_list(root, f"{parents[0]}..{sha}") if r[0] != sha]
                commit.whole = any(not judged(s, t) for s, t, _ in brought)
        if commit.checked:
            _, message = git(root, "log", "-1", "--format=%B", sha)
            commit.message = message
            commit.subject = message.split("\n", 1)[0]
            if commit.is_merge:
                _, names = git(root, "diff", "--name-only", "-z", "--no-renames", parents[0], sha)
            else:
                _, names = git(root, "diff-tree", "-r", "--no-commit-id", "--name-only", "-z",
                               "--root", sha)
            commit.files = sorted(n for n in names.split("\0") if n)
        commits.append(commit)
    return commits


# --- a Rust file's test modules ---------------------------------------------------------------

TEST_ATTRIBUTE_RE = re.compile(r"^\s*#\[cfg\(test\)\]\s*$")
MODULE_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")


def block_end(text: str, start: int) -> int | None:
    """The offset of the ``}`` that closes the first ``{`` at or after ``start``, braces in
    comments, strings, raw strings and character literals left out; ``None`` where none does."""
    depth = 0
    i, n = start, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            i = text.find("\n", i)
            if i < 0:
                return None
        elif text.startswith("/*", i):
            nesting, i = 1, i + 2
            while i < n and nesting:
                if text.startswith("/*", i):
                    nesting, i = nesting + 1, i + 2
                elif text.startswith("*/", i):
                    nesting, i = nesting - 1, i + 2
                else:
                    i += 1
            continue
        elif c in "rb" and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            raw = re.match(r"b?r(#*)\"", text[i:i + 300])
            if raw:
                close = text.find("\"" + raw.group(1), i + raw.end())
                if close < 0:
                    return None
                i = close + 1 + len(raw.group(1))
                continue
        elif c == '"':
            i += 1
            while i < n and text[i] != '"':
                i += 2 if text[i] == "\\" else 1
        elif c == "'":
            if text.startswith("\\", i + 1):
                close = text.find("'", i + 3)  # '\n', '\'', '\u{7f}'
                i = close if close > 0 else i
            elif i + 2 < n and text[i + 2] == "'":
                i += 2
        elif c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return None


def test_regions(text: str) -> list[tuple[int, int]]:
    """The lines (1-based, inclusive) of the file's ``#[cfg(test)]`` modules, from the attribute
    to the closing brace; a module whose end cannot be found is none."""
    lines = text.splitlines(keepends=True)
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line))
    regions = []
    i = 0
    while i < len(lines):
        if TEST_ATTRIBUTE_RE.match(lines[i]):
            j = i + 1
            while j < len(lines) and (not lines[j].strip() or lines[j].lstrip().startswith("#[")):
                j += 1
            if j < len(lines) and MODULE_RE.match(lines[j]):
                end = block_end(text, offsets[j])
                if end is not None:
                    last = next(k for k in range(j, len(lines)) if offsets[k + 1] > end)
                    regions.append((i + 1, last + 1))
                    i = last + 1
                    continue
        i += 1
    return regions


def outside_tests(text: str) -> list[str]:
    """The file's lines outside its test modules, blank lines left out and trailing blanks
    stripped."""
    regions = test_regions(text)
    return [line.rstrip() for number, line in enumerate(text.splitlines(), 1)
            if line.strip() and not any(s <= number <= e for s, e in regions)]


def changes_tests_only(old: str, new: str) -> bool:
    """Whether a Rust file's text outside its test modules is the same before and after (a test
    module added, changed or removed; nothing that turns code into tests or tests into code)."""
    return outside_tests(old) == outside_tests(new)


def tests_only_in(root: Path) -> Callable[[Commit, str], bool]:
    """``tests_only`` for ``check_commit`` over the tree's history: an added or deleted file
    counts as empty on its missing side."""

    def tests_only(commit: Commit, path: str) -> bool:
        old = show(root, commit.parent, path) if commit.parent else None
        new = show(root, commit.sha, path)
        return changes_tests_only(old or "", new or "")

    return tests_only


# --- the commits ------------------------------------------------------------------------------


@dataclass
class CommitFinding:
    commit: Commit
    parts: frozenset[str]
    files: list[tuple[str, Entry]]
    malformed: list[str]

    def describe(self) -> str:
        shown = [f"{path} (`{entry.pattern}`)" for path, entry in self.files[:3]]
        if len(self.files) > 3:
            shown.append(f"and {len(self.files) - 3} more")
        parts = " or ".join(sorted(self.parts))
        kind = "merge" if self.commit.is_merge else "commit"
        text = (f"{kind} {self.commit.sha[:10]} (\"{self.commit.subject[:60]}\") changes "
                f"{', '.join(shown)} but not {parts}")
        if self.malformed:
            return text + (f", and its line \"{self.malformed[0]}\" is not the form "
                           "`Architecture: unchanged (reason)` with a reason")
        return text + ", and carries no line `Architecture: unchanged (reason)`"


def unchanged_line(message: str) -> tuple[bool, list[str]]:
    """Whether the message carries ``Architecture: unchanged (reason)`` with a reason, on one
    line, and the lines that begin with ``Architecture:`` in another form."""
    found = False
    malformed = []
    for line in message.splitlines():
        if not line.startswith("Architecture:"):
            continue
        match = UNCHANGED_RE.match(line)
        if match and match.group(1).strip():
            found = True
        else:
            malformed.append(line.strip())
    return found, malformed


def check_commit(new_map: Map, commit: Commit,
                 tests_only: Callable[[Commit, str], bool] | None = None,
                 old_map: Map | None = None) -> list[CommitFinding]:
    """The commit's findings: per set of parts, the files of those parts it changes without
    changing one of them; none where it carries the line. A file's parts are those that map it
    in the commit's map (``new_map``) or its parent's (``old_map``); ``tests_only(commit, path)``
    answers whether the commit changed a Rust file only inside its test modules."""
    old_map = old_map or new_map
    part_files = set(new_map.parts) | set(old_map.parts)
    changed_parts = {path for path in commit.files if path in part_files}
    missing: dict[frozenset[str], list[tuple[str, Entry]]] = {}
    for path in commit.files:
        new, old = place(new_map.entries, path), place(old_map.entries, path)
        parts = new.parts | old.parts
        if not parts or parts & changed_parts:
            continue
        if tests_only is not None and path.endswith(".rs") and tests_only(commit, path):
            continue
        entry = next(e for e in new.entries + old.entries if e.part is not None)
        missing.setdefault(parts, []).append((path, entry))
    if not missing:
        return []
    found, malformed = unchanged_line(commit.message)
    if found:
        return []
    return [CommitFinding(commit, parts, files, malformed)
            for parts, files in sorted(missing.items(), key=lambda item: sorted(item[0]))]


def check_commits(root: Path, the_map: Map, commits: list[Commit]) -> list[CommitFinding]:
    """The findings of the checked commits, each against its own map and its parent's."""
    maps = Maps(root, the_map)
    tests_only = tests_only_in(root)
    return [finding for commit in commits if commit.checked
            for finding in check_commit(maps.at(commit.sha), commit, tests_only,
                                        maps.at(commit.parent))]


# --- the entry --------------------------------------------------------------------------------


def self_test() -> int:
    import unittest

    tests = Path(__file__).resolve().parent / "tests"
    sys.path.insert(0, str(tests))
    suite = unittest.defaultTestLoader.loadTestsFromName("test_architecture_check")
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    return 0 if result.wasSuccessful() else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=ROOT, help="the tree to check")
    parser.add_argument("--range", dest="revision_range", metavar="A..B",
                        help="the commits to check (default: since the merge-base of origin/main)")
    parser.add_argument("--all-commits", action="store_true",
                        help="judge the commits before the rule's base too (a dry run)")
    parser.add_argument("--rule-base", default=RULE_BASE, metavar="COMMIT",
                        help="the commit the rule holds from (default: D194's, %(default).10s)")
    parser.add_argument("--map-only", action="store_true", help="check the map alone")
    parser.add_argument("--self-test", action="store_true",
                        help="run the tool's tests, tools/tests/test_architecture_check.py")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    root: Path = args.root
    for needed in (INDEX, PARTS):
        if not (root / needed).exists():
            print(f"architecture_check: {root / needed} is missing", file=sys.stderr)
            return 2
    the_map = read_map(root)
    failures = 0
    for error in the_map.errors:
        print(f"architecture_check: {error}")
        failures += 1
    if not is_work_tree(root):
        print(f"architecture_check: {root} is no git work tree: nothing to check against the map "
              "(skipped)")
        return 1 if failures else 0
    try:
        files = tracked_files(root)
    except GitError as error:
        print(f"architecture_check: {error}", file=sys.stderr)
        return 2
    report = check_map(the_map, files)
    for path in report.unmapped:
        print(f"architecture_check: {path} is in no part and no exemption (name it in a part's "
              f"{MODULES_MARK} paragraph or in {INDEX.as_posix()}'s \"{EXEMPTIONS_HEADING[3:]}\")")
    for entry in report.stale:
        print(f"architecture_check: {entry.part} names `{entry.pattern}`, which matches no file")
    failures += len(report.unmapped) + len(report.stale)
    summary = (f"{len(the_map.parts)} parts, {len(the_map.part_entries)} entries, "
               f"{len(the_map.exemptions)} exemptions, {report.files} files")
    if args.map_only:
        print(f"architecture_check: {summary}; commits not checked (--map-only); "
              f"{failures} failures")
        return 1 if failures else 0
    if args.revision_range:
        revision_range, note = args.revision_range, f"in {args.revision_range}"
        if ".." not in revision_range:
            print(f"architecture_check: --range wants A..B, not {revision_range}", file=sys.stderr)
            return 2
    else:
        try:
            revision_range, note = default_range(root)
        except GitError as error:
            print(f"architecture_check: {error}", file=sys.stderr)
            return 2
        if revision_range is None:
            print(f"architecture_check: commits skipped: {note}")
            print(f"architecture_check: {summary}; {failures} failures")
            return 1 if failures else 0
    rule_base = None if args.all_commits else args.rule_base
    try:
        if rule_base is not None and not has_commit(root, rule_base):
            print(f"architecture_check: commits skipped: the rule's base {rule_base[:10]} (D194) "
                  "is not in this tree (a shallow checkout): no commit can be judged")
            print(f"architecture_check: {summary}; {failures} failures")
            return 1 if failures else 0
        commits = commits_of(root, revision_range, rule_base)
        findings = check_commits(root, the_map, commits)
    except GitError as error:
        print(f"architecture_check: {error}", file=sys.stderr)
        return 2
    for finding in findings:
        print(f"architecture_check: {finding.describe()}")
    failures += len(findings)
    checked = [c for c in commits if c.checked]
    before = sum(1 for c in commits if not c.judged)
    whole = sum(1 for c in checked if c.is_merge)
    merges_out = sum(1 for c in commits if c.judged and c.is_merge and not c.whole)
    failing = len({f.commit.sha for f in findings})
    print(f"architecture_check: {summary}; {len(checked)} commits judged {note} "
          f"({before} before the rule; {whole} merges judged whole, {merges_out} left out), "
          f"{failing} failing; {failures} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
