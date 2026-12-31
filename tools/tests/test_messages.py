"""What a user can read names no internal document: no ADR, no administrator's decision (D119), no work
slice (WS-AP1), no milestone (M8), no question to TESSERA (T70). The texts are for whoever writes a program
or typed a command; the number stands in the comment beside the text. A section of the specification
(§16.6) may stand there.

Read are the string literals of the image's own packages (not the tests, the conformance suite and the
examples), of the page (``web/``), and of every crate. The texts of assertions, of panics and of the
interpreter's internal faults (``VmError::Layout``) are for whoever repairs ManyTalk, and stay as they are:
a literal counts as one where such a call encloses it."""

from __future__ import annotations

import re
import unittest
from collections.abc import Iterator
from pathlib import Path

from helpers import REPO

CITATION = re.compile(r"ADR-|\b[DT]\d{1,3}\b|\bWS-[A-Z]|\bslice WS|administrator's decision|ManyTalk policy|\bM\d{1,2}\b"
                      r"|\b[Ss]tage \d|\bquestion \d")
# The calls whose texts only whoever repairs ManyTalk reads.
INTERNAL = re.compile(r"(?:assert(?:_eq|_ne|_matches)?!|panic!|unreachable!|unimplemented!|todo!|\bexpect|VmError::Layout)$")
# The last words of a process that ends itself for a fault of the heap's or of the shared locations', and the
# reports of the builds that verify and compare (heap-verify, barrier-verify, the roots' records, the listing).
ABORTS = re.compile(r"mt-heap: |mt-authority: |barrier-verify: |the roots' records differ |the third visit differs |"
                    r"# The x86-64 templates' golden listing ")
RUST_TESTS = re.compile(r"\n#\[cfg\((?:test|all\(test[^\n]*)\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\(crate\))? )?mod \w+ \{")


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


RAW_STRING = re.compile(r'(?<![A-Za-z0-9_])b?r(#*)"')
RUST_CHARACTER = re.compile(r"'(?:\\[^']*|[^'\\])'")
CALLEE = re.compile(r"[\w:!]+$")


def rust_literals(source: str) -> Iterator[tuple[int, str, bool]]:
    """The place and the text of every string literal, and whether a call of ``INTERNAL`` encloses it;
    comments and character literals are left out."""
    calls: list[str] = []
    at = 0
    while at < len(source):
        char = source[at]
        if source.startswith("//", at):
            end = source.find("\n", at)
            at = len(source) if end < 0 else end
        elif source.startswith("/*", at):
            end = source.find("*/", at)
            at = len(source) if end < 0 else end + 2
        elif raw := RAW_STRING.match(source, at):
            end = source.find('"' + raw.group(1), raw.end())
            yield at, source[raw.end():end], any(map(INTERNAL.search, calls))
            at = end + 1 + len(raw.group(1))
        elif char == '"':
            end = at + 1
            while source[end] != '"':
                end += 2 if source[end] == "\\" else 1
            yield at, source[at + 1:end], any(map(INTERNAL.search, calls))
            at = end + 1
        elif char == "'":
            character = RUST_CHARACTER.match(source, at)
            at = character.end() if character else at + 1
        else:
            if char in "([{":
                callee = CALLEE.search(source, max(0, at - 80), at) if char != "{" else None
                calls.append(callee.group(0) if callee else "")
            elif char in ")]}" and calls:
                calls.pop()
            at += 1


def script_literals(source: str) -> Iterator[tuple[int, str]]:
    """The place and the text of every string and template of a script, comments and patterns left out; what
    ``${...}`` holds in a template is code again."""
    nested: list[int] = []  # the braces open in each ${...}
    template = False
    at = 0
    while at < len(source):
        char = source[at]
        if template:
            start = at
            while source[at] != "`" and not source.startswith("${", at):
                at += 2 if source[at] == "\\" else 1
            yield start, source[start:at]
            template = False
            if source[at] == "`":
                at += 1
            else:
                nested.append(0)
                at += 2
        elif source.startswith("//", at):
            end = source.find("\n", at)
            at = len(source) if end < 0 else end
        elif source.startswith("/*", at):
            at = source.index("*/", at) + 2
        elif char in "'\"":
            end = at + 1
            while source[end] != char:
                end += 2 if source[end] == "\\" else 1
            yield at, source[at + 1:end]
            at = end + 1
        elif char == "`":
            template = True
            at += 1
        elif char == "/" and re.search(r"(?:^|[(,=:\[!&|?{};+]|\breturn|=>)\s*$", source[max(0, at - 40):at]):
            # A pattern, up to its slash outside a class.
            inside = False
            at += 1
            while source[at] != "/" or inside:
                inside = source[at] == "[" or inside and source[at] != "]"
                at += 2 if source[at] == "\\" else 1
            at += 1
        else:
            if nested and char == "{":
                nested[-1] += 1
            elif nested and char == "}":
                if nested[-1] == 0:
                    nested.pop()
                    template = True
                else:
                    nested[-1] -= 1
            at += 1


def corpus_files() -> Iterator[Path]:
    for path in sorted((REPO / "corpus").rglob("*.st")):
        package = path.relative_to(REPO / "corpus").parts[0]
        if (package.startswith(("Conformance", "Examples")) or package.endswith("-Tests") or package == "Web-Assets"
                or path.name == "package.st" or "Test." in path.name or "Fixture" in path.name):
            continue
        yield path


def places(source: str, literals) -> Iterator[tuple[int, str, str]]:
    """The line, the citation and the text of each of ``literals`` that has a citation."""
    for at, text, *_ in literals:
        if found := CITATION.search(text):
            yield source.count("\n", 0, at) + 1, found.group(0), text


class MessagesTests(unittest.TestCase):
    def check(self, files, literals, least: int) -> None:
        """Fails with every citation in the texts that ``literals`` finds in ``files``."""
        count, found = 0, []
        for path in files:
            source = path.read_text(encoding="utf-8")
            texts = list(literals(source))
            count += len(texts)
            found += [f"{path.relative_to(REPO)}:{line}: {citation!r} in {text[:160]!r}"
                      for line, citation, text in places(source, texts)]
        self.assertEqual(found, [], "a text for users names no internal document: put the number into the comment beside it")
        self.assertGreater(count, least)

    def test_the_images_texts(self):
        self.check(corpus_files(), smalltalk_literals, 5000)

    def test_the_crates_texts(self):
        def texts(source: str):
            tests = RUST_TESTS.search(source)
            for at, text, internal in rust_literals(source[:tests.start()] if tests else source):
                if not internal and not ABORTS.match(text):
                    yield at, text

        files = [path for path in sorted((REPO / "crates").glob("*/src/**/*.rs"))
                 if path.name != "tests.rs" and not path.name.endswith("_tests.rs")]
        self.check(files, texts, 8000)

    def test_the_pages_texts(self):
        self.check(sorted((REPO / "web").glob("*.js")), script_literals, 5000)
        self.check([REPO / "web" / "index.html"], lambda source: [(0, re.sub(r"<!--.*?-->", "", source, flags=re.DOTALL))], 0)

    def test_the_scanners_read_texts_and_nothing_else(self):
        smalltalk = "\"it''s ADR-1\" foo: 'it''s' bar: $' baz: 'b'"
        self.assertEqual([text for _, text in smalltalk_literals(smalltalk)], ["it''s", "b"])
        rust = """// "no"
            let a = 'x'; f("a\\"b", r#"c"d"#); /* "no" */ let b: &'static str = "e";
            assert!(f(1), "in it {}", g("too")); let c = d.expect("why").say("after it");"""
        self.assertEqual([(text, internal) for _, text, internal in rust_literals(rust)],
                         [('a\\"b', False), ('c"d', False), ("e", False), ("in it {}", True), ("too", True), ("why", True),
                          ("after it", False)])
        script = "a = 'x // y'; b = `one ${c ? 'two' : {d: `three`}} four`; // 'no'\ne = /['`]/.test(f / 2) ? \"five\" : 6 /* 'no' */;"
        self.assertEqual([text for _, text in script_literals(script)], ["x // y", "one ", "two", "three", " four", "five"])

    def test_what_is_a_citation(self):
        for text in ("(ADR-019 H.1)", "(D190)", "takes no subclass in M8", "(T70)", "slice WS-AP1", "arrives with stage 6"):
            self.assertRegex(text, CITATION)
        for text in ("(§16.6)", "an L3 slice", "1.0D", "MD5", "a serving slice failed: "):
            self.assertNotRegex(text, CITATION)


if __name__ == "__main__":
    unittest.main()
