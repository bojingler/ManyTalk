#!/usr/bin/env python3
"""Link the corpus conformance tests to the conformance matrix.

Scans ``corpus/**/*.st`` (Tonel format, one class per file, one package per directory with a
``package.st`` manifest) for methods carrying one or more ``<conforms: 'F-34.3-047'>`` pragmas
and maps every requirement ID to the test selectors that claim it. Selectors are written as
``Package.Class>>selector`` (class side: ``Package.Class class>>selector``); the package name is
the ``#name`` of the directory's ``package.st``, or the directory name when there is none.

Rust-harness rows (``docs/maintain/conformance.md``, "VM-internal tests") list their ``mt-conformance``
tests by hand as ``mt-conformance::<module>::<test>``: a selector of that shape is a Rust test
name, which ``--sync`` keeps beside the corpus selectors and ``--check`` does not look for in
the corpus (the ``cargo test`` adapter reports it through the same results schema).

Rust-harness rows (``docs/maintain/conformance.md``, "VM-internal tests") list their ``mt-conformance``
tests by hand as ``mt-conformance::<module>::<test>``: a selector of that shape is a Rust test
name, which ``--sync`` keeps beside the corpus selectors and ``--check`` does not look for in
the corpus (the ``cargo test`` adapter reports it through the same results schema).

Usage:
    tools/conformance_sync.py             print the mapping requirement ID -> test selectors
    tools/conformance_sync.py --sync      write the selectors into the ``tests`` fields of
                                          conformance/matrix.toml (rows gaining tests go from
                                          missing to planned, rows losing all tests go back to
                                          missing unless a run set passing/failing) and regenerate
                                          docs/maintain/coverage.md; exit 1 if the corpus had problems
    tools/conformance_sync.py --check     verify that every selector in the matrix exists in the
                                          corpus, every pragma names a known ID and the matrix is
                                          in sync; exit 1 otherwise
    tools/conformance_sync.py --report    per-stage counts of rows with and without tests

``--corpus``, ``--matrix`` and ``--coverage`` override the repository paths (used by the tests
under tools/tests). Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

from matrixlib import (
    CORPUS,
    COVERAGE,
    MATRIX,
    ROOT,
    STATUSES,
    Requirement,
    display_path,
    load_matrix,
    write_coverage,
    write_matrix,
)

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
BINARY = r"[-+*/\\<>=~@%&?!,|·×÷±]+"
HEADER_RE = re.compile(r"(?:Class|Extension|Trait|Package|RuntimeLayout)\s*\{")
METHOD_RE = re.compile(rf"({IDENT})(\s+class)?\s*>>\s*([^\[\]\n]*?)\s*\[")
UNARY_RE = re.compile(IDENT)
BINARY_RE = re.compile(rf"({BINARY})\s*{IDENT}")
KEYWORD_RE = re.compile(rf"(?:{IDENT}:\s*{IDENT}\s*)+")
KEYWORD_PART_RE = re.compile(rf"{IDENT}:")
CONFORMS_RE = re.compile(r"<\s*conforms:\s*'((?:[^']|'')*)'\s*>")
CONFORMS_START_RE = re.compile(r"<\s*conforms:")
RUST_TEST_RE = re.compile(r"^[a-z][a-z0-9-]*::[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)+$")
RUST_TEST_RE = re.compile(r"^[a-z][a-z0-9-]*::[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)+$")
PACKAGE_NAME_RE = re.compile(r"#name\s*:\s*#(?:'((?:[^']|\\')*)'|([A-Za-z_][\w-]*))")


@dataclass
class Method:
    """One Tonel method definition with the requirement IDs its pragmas claim."""

    package: str
    class_name: str
    class_side: bool
    selector: str
    path: Path
    line: int
    conforms: list[str] = field(default_factory=list)

    @property
    def test_id(self) -> str:
        side = " class" if self.class_side else ""
        return f"{self.package}.{self.class_name}{side}>>{self.selector}"


@dataclass
class CorpusScan:
    """Every method of the corpus plus the problems found while scanning."""

    methods: list[Method] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)

    def test_ids(self) -> set[str]:
        return {m.test_id for m in self.methods}

    def claims(self) -> list[tuple[str, Method]]:
        """``(requirement id, method)`` for every pragma, in corpus order."""
        return [(id_, m) for m in self.methods for id_ in m.conforms]

    def mapping(self) -> dict[str, list[str]]:
        """Requirement ID -> sorted, de-duplicated test selectors."""
        out: dict[str, set[str]] = {}
        for id_, m in self.claims():
            out.setdefault(id_, set()).add(m.test_id)
        return {id_: sorted(tests) for id_, tests in sorted(out.items())}


# --- Tonel scanning -------------------------------------------------------------------------


def iter_code(text: str, start: int, stop: int | None = None):
    """Yield ``(index, char)`` for every character of ``text[start:stop]`` outside string
    literals (``'...'`` with ``''`` escapes), comments (``"..."``) and character literals
    (``$x``), following Smalltalk lexical rules."""
    n = len(text) if stop is None else stop
    i = start
    while i < n:
        c = text[i]
        if c == "'":
            i += 1
            while i < n:
                if text[i] == "'":
                    if i + 1 < n and text[i + 1] == "'":
                        i += 2
                        continue
                    break
                i += 1
            i += 1
            continue
        if c == '"':
            end = text.find('"', i + 1, n)
            i = n if end < 0 else end + 1
            continue
        if c == "$":
            i += 2
            continue
        yield i, c
        i += 1


def ston_block_end(text: str, open_pos: int) -> int | None:
    """Index just past the ``}`` matching the ``{`` at ``open_pos`` (STON rules: single-quoted
    strings with backslash escapes); ``None`` when unterminated."""
    depth, i, n = 0, open_pos, len(text)
    while i < n:
        c = text[i]
        if c == "'":
            i += 1
            while i < n and text[i] != "'":
                i += 2 if text[i] == "\\" else 1
            i += 1
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


def method_body_end(text: str, body_start: int) -> int | None:
    """Index of the ``]`` closing the method body that starts at ``body_start``."""
    depth = 1
    for i, c in iter_code(text, body_start):
        if c == "[":
            depth += 1
        elif c == "]":
            depth -= 1
            if depth == 0:
                return i
    return None


def parse_selector(pattern: str) -> str | None:
    """Selector of a Tonel method pattern (``foo``, ``+ other``, ``at: i put: v``)."""
    pattern = pattern.strip()
    if UNARY_RE.fullmatch(pattern):
        return pattern
    binary = BINARY_RE.fullmatch(pattern)
    if binary:
        return binary.group(1)
    if KEYWORD_RE.fullmatch(pattern):
        return "".join(KEYWORD_PART_RE.findall(pattern))
    return None


def pragma_ids(text: str, start: int, stop: int) -> tuple[list[str], list[int]]:
    """Requirement IDs of the ``<conforms: '...'>`` pragmas in ``text[start:stop]`` and the
    positions of malformed ``<conforms:`` pragmas (non-string argument, missing ``>``)."""
    ids, malformed = [], []
    for i, c in iter_code(text, start, stop):
        if c != "<":
            continue
        m = CONFORMS_RE.match(text, i, stop)
        if m:
            ids.append(m.group(1).replace("''", "'"))
        elif CONFORMS_START_RE.match(text, i, stop):
            malformed.append(i)
    return ids, malformed


def line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def package_name(directory: Path) -> str:
    """``#name`` of ``directory/package.st``, or the directory name."""
    manifest = directory / "package.st"
    if manifest.is_file():
        m = PACKAGE_NAME_RE.search(manifest.read_text(encoding="utf-8", errors="replace"))
        if m:
            return (m.group(1) or m.group(2)).replace("\\'", "'")
    return directory.name


def scan_file(path: Path, package: str, scan: CorpusScan, root: Path = ROOT) -> None:
    """Append the methods of one Tonel file to ``scan``; problems stop the file's scan."""
    where = display_path(path, root)
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError as exc:
        scan.problems.append(f"{where}: not UTF-8 ({exc.reason})")
        return
    pos, n = 0, len(text)
    while True:
        while pos < n and text[pos].isspace():
            pos += 1
        if pos < n and text[pos] == '"':  # class comment or stray comment
            end = text.find('"', pos + 1)
            if end < 0:
                scan.problems.append(f"{where}:{line_of(text, pos)}: unterminated comment")
                return
            pos = end + 1
            continue
        if pos >= n:
            return
        if HEADER_RE.match(text, pos) or text[pos] == "{":  # class header or method metadata
            end = ston_block_end(text, text.index("{", pos))
            if end is None:
                scan.problems.append(f"{where}:{line_of(text, pos)}: unterminated {{ ... }} block")
                return
            pos = end
            continue
        header = METHOD_RE.match(text, pos)
        if header is None:
            snippet = text[pos:text.find("\n", pos) if text.find("\n", pos) >= 0 else n].strip()
            scan.problems.append(
                f"{where}:{line_of(text, pos)}: unrecognised Tonel construct {snippet[:40]!r}; "
                "rest of file skipped")
            return
        line = line_of(text, pos)
        body_start = header.end()
        body_end = method_body_end(text, body_start)
        if body_end is None:
            scan.problems.append(f"{where}:{line}: unterminated method body")
            return
        selector = parse_selector(header.group(3))
        if selector is None:
            scan.problems.append(f"{where}:{line}: cannot parse method pattern {header.group(3)!r}")
            pos = body_end + 1
            continue
        ids, malformed = pragma_ids(text, body_start, body_end)
        for bad in malformed:
            scan.problems.append(
                f"{where}:{line_of(text, bad)}: malformed conforms pragma; "
                "use <conforms: 'ID'> with a string literal")
        method = Method(package, header.group(1), header.group(2) is not None, selector, path, line, ids)
        if ids and not (selector.startswith("test") and not method.class_side):
            scan.warnings.append(
                f"{where}:{line}: {method.test_id} claims {', '.join(ids)} but is not an instance-side "
                "test* method; SUnit will not run it")
        scan.methods.append(method)
        pos = body_end + 1


def scan_corpus(root: Path = CORPUS, repo_root: Path = ROOT) -> CorpusScan:
    """Scan every ``*.st`` file below ``root`` (``package.st`` manifests excepted)."""
    scan = CorpusScan()
    if not root.is_dir():
        scan.problems.append(f"corpus directory not found: {root}")
        return scan
    packages: dict[Path, str] = {}
    for path in sorted(root.rglob("*.st")):
        if path.name == "package.st" or not path.is_file():
            continue
        package = packages.get(path.parent)
        if package is None:
            package = packages[path.parent] = package_name(path.parent)
        scan_file(path, package, scan, repo_root)
    seen: dict[str, Method] = {}
    for m in scan.methods:
        first = seen.setdefault(m.test_id, m)
        if first is not m:
            scan.problems.append(
                f"{display_path(m.path, repo_root)}:{m.line}: {m.test_id} is also defined at "
                f"{display_path(first.path, repo_root)}:{first.line}")
    return scan


# --- matrix operations ----------------------------------------------------------------------


def is_rust_test(selector: str) -> bool:
    """Whether ``selector`` names a Rust test (``mt-conformance::<module>::<test>``) rather than
    a corpus method; such names are linked by hand and kept across ``--sync``."""
    return RUST_TEST_RE.match(selector) is not None


def sync_rows(reqs: list[Requirement], mapping: dict[str, list[str]]) -> tuple[list[str], list[str]]:
    """Write the corpus mapping into the rows. Returns ``(changes, warnings)``.

    Rows that gain tests move from ``missing`` to ``planned``; rows whose tests all disappeared
    move from ``planned`` back to ``missing``. A ``passing``/``failing`` row whose tests all
    disappeared is left untouched (a run established that status; ``--check`` reports the stale
    selectors until a human decides). ``withdrawn`` rows keep their status. Hand-linked Rust
    test names (``is_rust_test``) are kept beside the corpus selectors."""
    changes, warnings = [], []
    for r in reqs:
        rust_tests = [t for t in r.tests if is_rust_test(t)]
        new_tests = sorted(set(mapping.get(r.id, [])) | set(rust_tests))
        old_tests, old_status = list(r.tests), r.status
        if not new_tests and old_tests and old_status in ("passing", "failing"):
            warnings.append(f"{r.id}: the corpus no longer defines {', '.join(old_tests)} but the row is "
                            f"{old_status}; left unchanged")
            continue
        r.tests = new_tests
        if r.tests and r.status == "missing":
            r.status = "planned"
        elif not r.tests and r.status == "planned":
            r.status = "missing"
        if r.tests and r.status == "withdrawn":
            warnings.append(f"{r.id}: withdrawn requirement is claimed by {', '.join(r.tests)}")
        if r.tests != old_tests or r.status != old_status:
            detail = [f"{len(old_tests)} -> {len(r.tests)} test(s)"]
            if r.status != old_status:
                detail.append(f"{old_status} -> {r.status}")
            changes.append(f"{r.id}: {', '.join(detail)}")
    return changes, warnings


def check_rows(reqs: list[Requirement], scan: CorpusScan, repo_root: Path = ROOT) -> list[str]:
    """Problems that make ``--check`` fail: corpus parse problems, unknown IDs, selectors the
    corpus does not define, and rows ``--sync`` would change."""
    problems = list(scan.problems)
    known = {r.id for r in reqs}
    for id_, m in scan.claims():
        if id_ not in known:
            problems.append(f"{display_path(m.path, repo_root)}:{m.line}: {m.test_id} claims unknown "
                            f"requirement {id_!r}")
    mapping = scan.mapping()
    defined = scan.test_ids()
    for r in reqs:
        for t in r.tests:
            if t not in defined and not is_rust_test(t):
                problems.append(f"{r.id}: test {t!r} is not defined in the corpus")
        expected = mapping.get(r.id, [])
        unsynced = sorted(set(expected) - set(r.tests))
        if unsynced:
            problems.append(f"{r.id}: corpus test(s) not in the matrix: {', '.join(unsynced)}; "
                            "run tools/conformance_sync.py --sync")
        if r.tests and r.status == "missing":
            problems.append(f"{r.id}: has tests but status missing; run tools/conformance_sync.py --sync")
        if not r.tests and r.status == "planned":
            problems.append(f"{r.id}: status planned without tests; run tools/conformance_sync.py --sync")
    return problems


def render_report(reqs: list[Requirement]) -> str:
    """Per-stage counts of rows with and without tests, plus the status breakdown."""
    stages = sorted({r.stage for r in reqs})
    head = ["Stage", "Rows", "With tests", "Without tests", *[s.capitalize() for s in STATUSES]]
    rows = []
    for stage in stages + [None]:
        group = reqs if stage is None else [r for r in reqs if r.stage == stage]
        label = "all" if stage is None else ("0 (unassigned)" if stage == 0 else str(stage))
        with_tests = sum(1 for r in group if r.tests)
        rows.append([label, str(len(group)), str(with_tests), str(len(group) - with_tests),
                     *[str(sum(1 for r in group if r.status == s)) for s in STATUSES]])
    widths = [max(len(row[i]) for row in [head, *rows]) for i in range(len(head))]
    fmt = "  ".join(f"{{:<{widths[0]}}}" if i == 0 else f"{{:>{w}}}" for i, w in enumerate(widths))
    return "\n".join(fmt.format(*row) for row in [head, *rows])


# --- command line ---------------------------------------------------------------------------


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="conformance_sync.py",
        description="Link corpus <conforms: 'ID'> pragmas to conformance/matrix.toml.",
        epilog="Without a mode flag the mapping requirement ID -> test selectors is printed.")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--sync", action="store_true",
                      help="write the corpus selectors into the matrix and regenerate the coverage page")
    mode.add_argument("--check", action="store_true",
                      help="verify matrix and corpus agree; exit 1 otherwise")
    mode.add_argument("--report", action="store_true",
                      help="print per-stage counts of rows with and without tests")
    parser.add_argument("--corpus", type=Path, default=CORPUS, metavar="DIR",
                        help="corpus directory (default: corpus/)")
    parser.add_argument("--matrix", type=Path, default=MATRIX, metavar="FILE",
                        help="matrix file (default: conformance/matrix.toml)")
    parser.add_argument("--coverage", type=Path, default=COVERAGE, metavar="FILE",
                        help="coverage page regenerated by --sync (default: docs/maintain/coverage.md)")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    try:
        reqs = load_matrix(args.matrix)
    except (OSError, ValueError, KeyError) as exc:
        print(f"conformance_sync: cannot read matrix {args.matrix}: {exc}", file=sys.stderr)
        return 2
    if args.report:
        print(render_report(reqs))
        return 0
    scan = scan_corpus(args.corpus)
    for w in scan.warnings:
        print(f"conformance_sync: warning: {w}", file=sys.stderr)
    if args.check:
        problems = check_rows(reqs, scan)
        for p in problems:
            print(f"conformance_sync: {p}", file=sys.stderr)
        if problems:
            print(f"conformance_sync: {len(problems)} problem(s)", file=sys.stderr)
            return 1
        linked = sum(1 for r in reqs if r.tests)
        print(f"conformance_sync: {len(scan.methods)} methods scanned, {len(scan.claims())} pragma(s), "
              f"{linked} of {len(reqs)} requirements linked to tests; matrix and corpus agree")
        return 0
    mapping = scan.mapping()
    known = {r.id for r in reqs}
    problems = list(scan.problems)
    for id_, m in scan.claims():
        if id_ not in known:
            problems.append(f"{display_path(m.path)}:{m.line}: {m.test_id} claims unknown requirement {id_!r}")
    if args.sync:
        changes, warnings = sync_rows(reqs, {k: v for k, v in mapping.items() if k in known})
        for w in warnings:
            print(f"conformance_sync: warning: {w}", file=sys.stderr)
        for c in changes:
            print(f"conformance_sync: {c}")
        write_matrix(reqs, args.matrix)
        write_coverage(reqs, args.coverage)
        linked = sum(1 for r in reqs if r.tests)
        print(f"conformance_sync: {len(changes)} row(s) changed; {linked} of {len(reqs)} requirements linked "
              f"to tests; wrote {display_path(args.matrix)} and {display_path(args.coverage)}")
    else:
        for id_, tests in mapping.items():
            for t in tests:
                print(f"{id_}\t{t}" + ("" if id_ in known else "\t(unknown requirement)"))
        if not mapping:
            print(f"conformance_sync: no <conforms:> pragmas found under {display_path(args.corpus)}")
    for p in problems:
        print(f"conformance_sync: {p}", file=sys.stderr)
    if problems:
        print(f"conformance_sync: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
