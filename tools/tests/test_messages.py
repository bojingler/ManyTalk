"""What a user can read names no internal document: no ADR, no administrator's decision (D119), no work
slice (WS-AP1), no milestone's slice. The texts are for whoever writes a program or typed a command; the
number stands in the comment beside the text. A section of the specification (§16.6) may stand there.

Read are the string literals of the image's own packages (not the tests, the conformance suite and the
examples), of the page (``web/``), and of the crates whose texts reach a user: the command line, the
compiler, the reader of class files, the build's plan and the runtime's errors. The texts of assertions, of
panics and of the interpreter's internal faults (``VmError::Layout``) are for whoever repairs ManyTalk, and
stay as they are."""

from __future__ import annotations

import re
import unittest
from collections.abc import Iterator
from pathlib import Path

from helpers import REPO

CITATION = re.compile(r"ADR-|\bD\d{1,3}\b|\bWS-[A-Z]|\bslice WS|administrator's decision|ManyTalk policy|\bM\d+ slice")
# The Rust sources whose literals a user can read.
CRATES = ("manytalk", "mt-compiler", "mt-syntax", "mt-boot", "mt-bytecode", "mt-facilities", "mt-interp", "mt-net", "mt-values")
INTERNAL = re.compile(r"VmError::Layout\(|debug_assert|\bassert(?:_eq|_ne)?!|panic!|\.expect\(|unreachable!")
RUST_TESTS = re.compile(r"\n#\[cfg\((?:test|all\(test[^\n]*)\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\(crate\))? )?mod \w+ \{")
# Texts of measuring and verifying builds, which no release has, and words that only look like a citation.
ALLOWED = ("# level0-trace",)


def smalltalk_literals(source: str) -> Iterator[tuple[int, str]]:
    """The place and the text of every string literal, comments left out."""
    at = 0
    while at < len(source):
        char = source[at]
        if char == '"':
            end = source.find('"', at + 1)
            at = len(source) if end < 0 else end + 1
        elif char == "$":
            at += 2
        elif char == "'":
            end = at + 1
            while end < len(source) and (source[end] != "'" or source[end + 1:end + 2] == "'"):
                end += 2 if source[end] == "'" else 1
            yield at, source[at + 1:end]
            at = end + 1
        else:
            at += 1


def rust_literals(source: str) -> Iterator[tuple[int, str]]:
    """The place and the text of every string literal, comments and character literals left out."""
    at = 0
    while at < len(source):
        if source.startswith("//", at):
            end = source.find("\n", at)
            at = len(source) if end < 0 else end
        elif source.startswith("/*", at):
            end = source.find("*/", at)
            at = len(source) if end < 0 else end + 2
        elif (raw := re.compile(r'(?<![A-Za-z0-9_])r(#*)"').match(source, at)):
            end = source.find('"' + raw.group(1), raw.end())
            yield at, source[raw.end():end]
            at = end + 1 + len(raw.group(1))
        elif source[at] == '"':
            end = at + 1
            while source[end] != '"':
                end += 2 if source[end] == "\\" else 1
            yield at, source[at + 1:end]
            at = end + 1
        elif source[at] == "'":
            char = re.compile(r"'(?:\\[^']*|[^'\\])'").match(source, at)
            at = char.end() if char else at + 1
        else:
            at += 1


def corpus_files() -> Iterator[Path]:
    for path in sorted((REPO / "corpus").rglob("*.st")):
        package = path.relative_to(REPO / "corpus").parts[0]
        if (package.startswith(("Conformance", "Examples")) or package.endswith("-Tests") or package == "Web-Assets"
                or path.name == "package.st" or "Test." in path.name or "Fixture" in path.name):
            continue
        yield path


class MessagesTests(unittest.TestCase):
    def refuse(self, path: Path, source: str, at: int, text: str) -> None:
        if (found := CITATION.search(text)) and not text.startswith(ALLOWED):
            line = source.count("\n", 0, at) + 1
            self.fail(f"{path.relative_to(REPO)}:{line}: a text for users names {found.group(0)!r}: put it into the "
                      f"comment beside the text: {text[:160]!r}")

    def test_the_images_texts(self):
        count = 0
        for path in corpus_files():
            source = path.read_text(encoding="utf-8")
            for at, text in smalltalk_literals(source):
                count += 1
                self.refuse(path, source, at, text)
        self.assertGreater(count, 5000)

    def test_the_crates_texts(self):
        count = 0
        for crate in CRATES:
            for path in sorted((REPO / "crates" / crate / "src").rglob("*.rs")):
                if path.name == "tests.rs" or path.name.endswith("_tests.rs"):
                    continue
                source = path.read_text(encoding="utf-8")
                if tests := RUST_TESTS.search(source):
                    source = source[:tests.start()]
                for at, text in rust_literals(source):
                    count += 1
                    if CITATION.search(text) and not INTERNAL.search(source[max(0, at - 260):at]):
                        self.refuse(path, source, at, text)
        self.assertGreater(count, 5000)

    def test_the_pages_texts(self):
        lines = 0
        for path in [*sorted((REPO / "web").glob("*.js")), REPO / "web" / "index.html"]:
            inside = False
            for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
                stripped = line.strip()
                comment = inside or stripped.startswith(("//", "/*", "* ", "<!--"))
                if stripped.startswith("/*"):
                    inside = True
                if "*/" in stripped:
                    inside = False
                if comment:
                    continue
                lines += 1
                text = re.split(r"(?<!:)\s//\s", line)[0]
                found = CITATION.search(text)
                self.assertIsNone(found, f"{path.relative_to(REPO)}:{number}: the page shows {found and found.group(0)!r}")
        self.assertGreater(lines, 5000)

    def test_the_scanners_read_strings_and_nothing_else(self):
        smalltalk = "\"it''s ADR-1\" foo: 'it''s' bar: $' baz: 'b'"
        self.assertEqual([text for _, text in smalltalk_literals(smalltalk)], ["it''s", "b"])
        rust = "// \"no\"\nlet a = 'x'; f(\"a\\\"b\", r#\"c\"d\"#); /* \"no\" */ let b: &'static str = \"e\";"
        self.assertEqual([text for _, text in rust_literals(rust)], ['a\\"b', 'c"d', "e"])


if __name__ == "__main__":
    unittest.main()
