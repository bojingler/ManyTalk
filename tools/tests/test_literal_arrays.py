"""Tests of tools/literal_arrays.py (ADR-042 G): what it finds, what it converts by a run's report,
and what it leaves alone."""

from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import literal_arrays  # noqa: E402

CLASS = """"A fixture: #(1 2) = #(1 2) in a comment is no site."
Class {{
	#name : #Fixture,
	#superclass : #TestCase,
	#instVars : [ 'one' ],
	#category : 'Fixtures'
}}

{{ #category : #tests }}
Fixture >> testIt [
{body}
]
"""


def source(body: str) -> str:
    return CLASS.format(body=textwrap.indent(textwrap.dedent(body).strip(), "\t"))


def found(body: str) -> list[tuple[str, str]]:
    text = source(body)
    return [(site.kind, text[site.start: site.end]) for site in literal_arrays.sites_of(text)]


class Finding(unittest.TestCase):
    def test_assertions_and_comparisons(self):
        self.assertEqual(found("""
            self assert: #(1 2) equals: answer.
            self assert: answer equals: #(#a $) 'b)' #[1 2] (3 4)).
            self assert: answer = #(1 2).
            self deny: #() = answer
        """), [("expect", "#(1 2)"), ("expect", "#(#a $) 'b)' #[1 2] (3 4))"),
               ("compare", "#(1 2)"), ("compare", "#()")])

    def test_what_a_literal_receives_is_no_site(self):
        self.assertEqual(found("""
            self assert: #(1 2) asArray equals: answer.
            self assert: 2 equals: (#(1 2) at: 2).
            #(1 2) do: [ :each | log add: each ].
            self assert: 'x' , #(1) equals: answer
        """), [])

    def test_elements_of_a_brace_expression(self):
        self.assertEqual(found("""
            self assert: { name. #(1 2). { #(a). 3 + 4 } } equals: answer.
            answer = { #(b). [ #(c) ] value } asReadOnlyCopy.
            log addAll: { #(1). #(2) }.
            self assert: { #(3) } size equals: 1.
            [ #(x). 3 ] value.
            #(y)
        """), [("inner", "#(1 2)"), ("inner", "#(a)"), ("inner", "#(b)")])

    def test_keys_and_classes(self):
        self.assertEqual(found("""
            seen includes: #(1 2).
            seen at: #(a) put: #(b).
            answer class == Array.
            (answer isKindOf: Array) ifTrue: [ #(1) -> 2 ].
            (answer isKindOf: Collection) | (answer class == Collection)
        """), [("key", "#(1 2)"), ("key", "#(a)"), ("class", "class == Array"),
               ("class", "isKindOf: Array"), ("key", "#(1)"), ("class", "isKindOf: Collection")])

    def test_a_literal_of_literals_that_is_asked(self):
        self.assertEqual(found("#((a b) (c)) includes: pair. #(a b) includes: name"),
                         [("nested", "#((a b) (c))")])


class Converting(unittest.TestCase):
    def convert(self, body: str, observed: str, write: bool = True) -> tuple[str, str, str]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "corpus"
            root.mkdir()
            path = root / "Fixture.class.st"
            path.write_text(source(body), encoding="utf-8")
            report = Path(directory) / "observed.txt"
            report.write_text(textwrap.dedent(observed), encoding="utf-8")
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                arguments = ["--convert", str(report), str(root)] + ["--write"] * write
                self.assertEqual(literal_arrays.main(arguments), 0)
            return path.read_text(encoding="utf-8"), out.getvalue(), err.getvalue()

    def converted(self, body: str, observed: str) -> str:
        return self.convert(body, observed)[0]

    def test_mutable_counterparts_become_arrays_and_literals_stay(self):
        self.assertEqual(
            self.converted("""
                self assert: #(1 2) equals: one.
                self assert: #(1 2) equals: two
            """, "noise\nLiteralSite 1 M\nLiteralSite 2 L\n"),
            source("""
                self assert: #(1 2) asArray equals: one.
                self assert: #(1 2) equals: two
            """))

    def test_nested_arrays_level_by_level(self):
        body = "self assert: #((1 a at:put: + true) (#b (2))) equals: pairs"
        self.assertEqual(
            self.converted(body, "LiteralSite 1 MLLL\n"),
            source("self assert: #((1 a at:put: + true) (#b (2))) asArray equals: pairs"))
        self.assertEqual(
            self.converted(body, "LiteralSite 1 MMLL\n"),
            source("self assert: { #(1 a at:put: + true) asArray. #(#b (2)) } equals: pairs"))
        self.assertEqual(
            self.converted(body, "LiteralSite 1 MLMM\n"),
            source("self assert: { #(1 a at:put: + true). { #b. #(2) asArray } } equals: pairs"))

    def test_bare_elements_of_a_brace_array_become_symbols(self):
        self.assertEqual(
            self.converted("self assert: #(a at:put: + nil -1 $c 'd' (1)) equals: x",
                           "LiteralSite 1 MM\n"),
            source("self assert: { #a. #at:put:. #+. nil. -1. $c. 'd'. #(1) asArray } equals: x"))

    def test_a_symbol_named_as_array_makes_no_brace_array(self):
        self.assertEqual(
            self.converted("self assert: #(#asArray) equals: x", "LiteralSite 1 M\n"),
            source("self assert: #(#asArray) asArray equals: x"))

    def test_both_neither_and_unreached_are_listed_and_left(self):
        body = """
            self assert: #(1) equals: one.
            self deny: #(2) = two.
            self assert: #(3) equals: three
        """
        text, listed, counts = self.convert(
            body, "LiteralSite 1 M\nLiteralSite 1 L\nLiteralSite 2 N\n")
        self.assertEqual(text, source(body))
        self.assertEqual([line.split(": ")[1] for line in listed.splitlines()],
                         ["both", "neither", "unreached"])
        self.assertIn("mutable: 0 sites", counts)

    def test_a_dry_run_changes_nothing_and_a_second_run_finds_nothing(self):
        body = "self assert: #(1 2) equals: one"
        text, _, counts = self.convert(body, "LiteralSite 1 M\n", write=False)
        self.assertEqual(text, source(body))
        self.assertIn("mutable: 1 sites", counts)
        self.assertEqual(found("self assert: #(1 2) asArray equals: one"), [])


class Observing(unittest.TestCase):
    def test_the_copy_reports_and_the_corpus_stays(self):
        with tempfile.TemporaryDirectory() as directory:
            root, out = Path(directory) / "corpus", Path(directory) / "copy"
            for package in ("Kernel-Collections", "Kernel-Objects", "SUnit", "Fixtures"):
                (root / package).mkdir(parents=True)
            fixture = root / "Fixtures" / "Fixture.class.st"
            fixture.write_text(source("""
                self assert: #(1 2) equals: one.
                self assert: one = #(3)
            """), encoding="utf-8")
            (root / "Kernel-Objects" / "Object.class.st").write_text("Class { }\n")
            (root / "SUnit" / "TestCase.class.st").write_text(
                "TestCase >> assert: expected equals: actual [\n"
                "\texpected = actual ifFalse: [ self fail ]\n]\n")
            before = fixture.read_text(encoding="utf-8")
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(literal_arrays.main(["--observe", str(out), str(root)]), 0)
                self.assertEqual(literal_arrays.main(["--observe", str(out), str(root)]), 2)
            self.assertEqual(fixture.read_text(encoding="utf-8"), before)
            copy = (out / "Fixtures" / "Fixture.class.st").read_text(encoding="utf-8")
            self.assertIn("assert: (LiteralSite number: 1 literal: #(1 2)) equals: one", copy)
            self.assertIn("one =%= (LiteralSite number: 2 literal: #(3))", copy)
            self.assertIn("(LiteralSite compare: expected with: actual) ifFalse: [",
                          (out / "SUnit" / "TestCase.class.st").read_text(encoding="utf-8"))
            self.assertTrue((out / "Kernel-Collections" / "LiteralSite.class.st").exists())


if __name__ == "__main__":
    unittest.main()
