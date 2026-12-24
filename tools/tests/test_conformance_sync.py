"""Tests for tools/conformance_sync.py: Tonel scanning, --sync, --check and --report."""

from __future__ import annotations

import contextlib
import io
import subprocess
import sys
import unittest

from helpers import REPO, TOOLS, ToolCase, req, test_method, tonel_class

import conformance_sync as sync
import matrixlib

PKG = "Conformance-Values"
CLS = "ValueEqualityTest"
T_UNEQUAL = f"{PKG}.{CLS}>>testIdenticalFieldsUnequal"
T_HASH = f"{PKG}.{CLS}>>testEqualValuesEqualHashes"


def value_tests(*extra: str) -> str:
    return tonel_class(CLS, PKG, "".join([
        test_method(CLS, "testIdenticalFieldsUnequal", ["F-34.3-047"]),
        test_method(CLS, "testEqualValuesEqualHashes", ["F-34.3-048"]),
        *extra,
    ]))


class ScanTests(ToolCase):
    def scan(self) -> sync.CorpusScan:
        return sync.scan_corpus(self.corpus_path, self.root)

    def test_selectors_sides_packages_and_extensions(self):
        self.write_corpus({
            f"{PKG}/package.st": "Package { #name : #'Conformance-Values', #requires : [ #'Kernel-Values' ] }",
            f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, f"""
                {{ #category : #tests }}
                {CLS} >> testUnary [
                \t<conforms: 'F-34.3-047'>
                \t^ self
                ]

                {{ #category : #accessing }}
                {CLS} >> at: index put: value [
                \t<conforms: 'F-34.3-048'>
                \t^ index + value
                ]

                {CLS} >> with:anObject and:another [
                \t^ anObject
                ]

                {{ #category : #comparing }}
                {CLS} >> = other [
                \t^ self == other
                ]

                {{ #category : #'instance creation' }}
                {CLS} class >> testSuite [
                \t<conforms: 'F-34.3-049'>
                \t^ self new
                ]
                """),
            "NoManifest/Helper.class.st": tonel_class("Helper", "NoManifest",
                                                       test_method("Helper", "testHelper", ["F-34.3-050"])),
            f"{PKG}/Integer.extension.st": """
                Extension { #name : #Integer }

                { #category : #'*Conformance-Values' }
                Integer >> testDoubled [
                \t<conforms: 'F-34.3-051'>
                \t^ self * 2
                ]
                """,
        })
        (self.corpus_path / "NoManifest" / "package.st").unlink()
        scan = self.scan()
        self.assertEqual(scan.problems, [])
        by_id = scan.mapping()
        self.assertEqual(by_id["F-34.3-047"], [f"{PKG}.{CLS}>>testUnary"])
        self.assertEqual(by_id["F-34.3-048"], [f"{PKG}.{CLS}>>at:put:"])
        self.assertEqual(by_id["F-34.3-049"], [f"{PKG}.{CLS} class>>testSuite"])
        self.assertEqual(by_id["F-34.3-050"], ["NoManifest.Helper>>testHelper"])
        self.assertEqual(by_id["F-34.3-051"], [f"{PKG}.Integer>>testDoubled"])
        selectors = {m.selector for m in scan.methods}
        self.assertEqual(selectors, {"testUnary", "at:put:", "with:and:", "=", "testSuite", "testHelper", "testDoubled"})

    def test_brackets_in_strings_comments_and_characters(self):
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, f"""
            {{ #category : #tests }}
            {CLS} >> testBrackets [
            \t<conforms: 'F-34.3-047'>
            \t"a comment with ] and [ and <conforms: 'F-34.3-999'> inside"
            \tself assert: 'string ] with '' quote [ and <conforms: ''F-34.3-998''>' size > 0.
            \tself assert: $] isCharacter; assert: $[ isCharacter; assert: $' isCharacter.
            \t[ :x | x ] value: #[1 2 3]
            ]

            {{ #category : #tests }}
            {CLS} >> testAfter [
            \t<conforms: 'F-34.3-048'>
            \t^ #(1 2 3)
            ]
            """)})
        scan = self.scan()
        self.assertEqual(scan.problems, [])
        self.assertEqual(scan.mapping(), {"F-34.3-047": [f"{PKG}.{CLS}>>testBrackets"],
                                          "F-34.3-048": [f"{PKG}.{CLS}>>testAfter"]})

    def test_several_pragmas_on_one_method(self):
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, f"""
            {CLS} >> testMany [
            \t<conforms: 'F-34.3-047'> <conforms: 'F-34.3-048'>
            \t| a |
            \t<conforms: 'C-6-001'>
            \t^ a
            ]
            """)})
        scan = self.scan()
        self.assertEqual(scan.problems, [])
        self.assertEqual(scan.methods[0].conforms, ["F-34.3-047", "F-34.3-048", "C-6-001"])
        self.assertEqual(set(scan.mapping()), {"F-34.3-047", "F-34.3-048", "C-6-001"})

    def test_malformed_pragma_is_a_problem(self):
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, f"""
            {CLS} >> testSymbolArray [
            \t<conforms: #(F-34.3-047)>
            \t^ self
            ]
            """)})
        scan = self.scan()
        self.assertEqual(len(scan.problems), 1)
        self.assertIn("malformed conforms pragma", scan.problems[0])
        self.assertIn(f"{CLS}.class.st:11", scan.problems[0])  # the pragma line, not the header
        self.assertEqual(scan.mapping(), {})

    def test_unterminated_body_and_unknown_construct(self):
        self.write_corpus({
            f"{PKG}/A.class.st": tonel_class("A", PKG, "A >> testOpen [\n\t<conforms: 'F-34.3-047'>\n\t^ 'never closed\n"),
            f"{PKG}/B.class.st": tonel_class("B", PKG, "garbage here\nB >> testOk [ <conforms: 'F-34.3-048'> ]\n"),
        })
        scan = self.scan()
        self.assertEqual(len(scan.problems), 2)
        self.assertTrue(any("unterminated method body" in p for p in scan.problems))
        self.assertTrue(any("unrecognised Tonel construct 'garbage here'" in p for p in scan.problems))
        self.assertEqual(scan.mapping(), {})

    def test_duplicate_definition_is_a_problem(self):
        self.write_corpus({
            f"{PKG}/{CLS}.class.st": value_tests(),
            f"{PKG}/{CLS}.extension.st": f"Extension {{ #name : #{CLS} }}\n\n"
                                          + test_method(CLS, "testIdenticalFieldsUnequal", ["F-34.3-047"]),
        })
        scan = self.scan()
        self.assertEqual(len(scan.problems), 1)
        self.assertIn(f"{T_UNEQUAL} is also defined at", scan.problems[0])
        self.assertEqual(scan.mapping()["F-34.3-047"], [T_UNEQUAL])

    def test_pragma_on_non_test_method_warns(self):
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, "".join([
            test_method(CLS, "helperWithPragma", ["F-34.3-047"], category="helpers"),
            test_method(CLS, "testOnClassSide", ["F-34.3-048"], class_side=True),
        ]))})
        scan = self.scan()
        self.assertEqual(scan.problems, [])
        self.assertEqual(len(scan.warnings), 2)
        self.assertIn("helperWithPragma claims F-34.3-047", scan.warnings[0])
        self.assertIn("class>>testOnClassSide claims F-34.3-048", scan.warnings[1])

    def test_missing_corpus_directory(self):
        scan = self.scan()
        self.assertEqual(len(scan.problems), 1)
        self.assertIn("corpus directory not found", scan.problems[0])

    def test_parse_selector(self):
        self.assertEqual(sync.parse_selector("foo"), "foo")
        self.assertEqual(sync.parse_selector("+ other"), "+")
        self.assertEqual(sync.parse_selector("->other"), "->")
        self.assertEqual(sync.parse_selector("at: i put: v"), "at:put:")
        self.assertEqual(sync.parse_selector("at:i put:v"), "at:put:")
        self.assertIsNone(sync.parse_selector("at: put:"))
        self.assertIsNone(sync.parse_selector(""))
        self.assertIsNone(sync.parse_selector("foo bar"))


class SyncTests(ToolCase):
    def setUp(self):
        super().setUp()
        self.reqs = [req("F-34.3-047", stage=1), req("F-34.3-048", stage=1), req("F-34.3-049", stage=2),
                     req("C-6-001", stage=4), req("X-27.6.10-01", stage=2)]

    def run_sync(self, extra: list[str] = ()):
        return self.run_main(sync.main, [*extra, *self.paths()])

    def test_missing_to_planned_and_coverage_regenerated(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        code, out, err = self.run_sync(["--sync"])
        self.assertEqual(code, 0, err)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].tests, [T_UNEQUAL])
        self.assertEqual(rows["F-34.3-047"].status, "planned")
        self.assertEqual(rows["F-34.3-048"].status, "planned")
        self.assertEqual(rows["F-34.3-049"].status, "missing")
        self.assertIn("F-34.3-047: 0 -> 1 test(s), missing -> planned", out)
        self.assertIn("2 row(s) changed", out)
        coverage = self.coverage_path.read_text(encoding="utf-8")
        self.assertEqual(coverage, matrixlib.render_coverage(matrixlib.load_matrix(self.matrix_path)))
        self.assertIn(f"| `F-34.3-047` | — | 1 | planned | general | requirement F-34.3-047 | `{T_UNEQUAL}` |", coverage)

    def test_layout_identical_to_generator_and_idempotent(self):
        self.reqs[2].notes = "kept note"
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        self.assertEqual(self.run_sync(["--sync"])[0], 0)
        first = self.matrix_path.read_text(encoding="utf-8")
        self.assertEqual(first, matrixlib.render_matrix(matrixlib.load_matrix(self.matrix_path)))
        self.assertIn('notes = "kept note"', first)
        code, out, _ = self.run_sync(["--sync"])
        self.assertEqual(code, 0)
        self.assertIn("0 row(s) changed", out)
        self.assertEqual(self.matrix_path.read_text(encoding="utf-8"), first)

    def test_tests_replaced_and_sorted_status_kept(self):
        self.reqs[0].tests, self.reqs[0].status = ["Old.Gone>>testGone", T_UNEQUAL], "planned"
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(
            test_method(CLS, "testAnotherUnequal", ["F-34.3-047"]))})
        self.assertEqual(self.run_sync(["--sync"])[0], 0)
        row = self.read_matrix()["F-34.3-047"]
        self.assertEqual(row.tests, [f"{PKG}.{CLS}>>testAnotherUnequal", T_UNEQUAL])
        self.assertEqual(row.status, "planned")

    def test_planned_back_to_missing_when_tests_vanish(self):
        self.reqs[0].tests, self.reqs[0].status = [T_UNEQUAL], "planned"
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, test_method(CLS, "testOther", []))})
        code, out, _ = self.run_sync(["--sync"])
        self.assertEqual(code, 0)
        row = self.read_matrix()["F-34.3-047"]
        self.assertEqual((row.tests, row.status), ([], "missing"))
        self.assertIn("F-34.3-047: 1 -> 0 test(s), planned -> missing", out)

    def test_passing_row_with_vanished_tests_is_kept_with_warning(self):
        for status, i in (("passing", 0), ("failing", 1)):
            self.reqs[i].tests, self.reqs[i].status = [f"{PKG}.{CLS}>>testVanished{i}"], status
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, test_method(CLS, "testOther", []))})
        code, out, err = self.run_sync(["--sync"])
        self.assertEqual(code, 0)
        rows = self.read_matrix()
        self.assertEqual((rows["F-34.3-047"].tests, rows["F-34.3-047"].status),
                         ([f"{PKG}.{CLS}>>testVanished0"], "passing"))
        self.assertEqual(rows["F-34.3-048"].status, "failing")
        self.assertIn("warning: F-34.3-047: the corpus no longer defines", err)
        self.assertIn("warning: F-34.3-048", err)
        self.assertIn("0 row(s) changed", out)
        code, _, err = self.run_sync(["--check"])  # the stale selectors are then --check's business
        self.assertEqual(code, 1)
        self.assertIn(f"F-34.3-047: test '{PKG}.{CLS}>>testVanished0' is not defined in the corpus", err)

    def test_rust_test_names_are_kept_across_sync_and_check(self):
        rust = "mt-conformance::ledger_rows::claim_racing_abandonment_accepts_exactly_one"
        self.reqs[2].tests = [rust]
        self.reqs[2].status = "planned"
        self.reqs[4].tests = [rust.replace("claim_racing", "stale")]  # a rust-only row left missing by hand
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        self.assertTrue(sync.is_rust_test(rust))
        self.assertTrue(sync.is_rust_test("mt-conformance::fault::tests::fires"))
        self.assertFalse(sync.is_rust_test(T_UNEQUAL))
        self.assertFalse(sync.is_rust_test("mt-conformance::"))
        self.assertFalse(sync.is_rust_test("Conformance-Values::Foo"))
        code, out, err = self.run_sync(["--sync"])
        self.assertEqual(code, 0, err)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-049"].tests, [rust])
        self.assertEqual(rows["F-34.3-049"].status, "planned")
        self.assertEqual(rows["X-27.6.10-01"].status, "planned")  # a hand-linked Rust test is a plan
        self.assertIn("X-27.6.10-01: 1 -> 1 test(s), missing -> planned", out)
        code, out, err = self.run_sync(["--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("matrix and corpus agree", out)
        # A corpus companion joins the Rust name, sorted, and both survive the next sync.
        self.write_corpus({f"{PKG}/{CLS}.class.st": tonel_class(CLS, PKG, "".join([
            test_method(CLS, "testIdenticalFieldsUnequal", ["F-34.3-047"]),
            test_method(CLS, "testRace", ["F-34.3-049"])]))})
        self.assertEqual(self.run_sync(["--sync"])[0], 0)
        self.assertEqual(self.read_matrix()["F-34.3-049"].tests, [f"{PKG}.{CLS}>>testRace", rust])
        self.assertEqual(self.run_sync(["--sync"])[0], 0)
        self.assertEqual(self.read_matrix()["F-34.3-049"].tests, [f"{PKG}.{CLS}>>testRace", rust])

    def test_withdrawn_keeps_status(self):
        self.reqs[0].status = "withdrawn"
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        code, _, err = self.run_sync(["--sync"])
        self.assertEqual(code, 0)
        row = self.read_matrix()["F-34.3-047"]
        self.assertEqual((row.tests, row.status), ([T_UNEQUAL], "withdrawn"))
        self.assertIn("warning: F-34.3-047: withdrawn requirement is claimed by", err)

    def test_unknown_id_is_reported_but_known_rows_sync(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(test_method(CLS, "testTypo", ["F-34.3-999"]))})
        code, out, err = self.run_sync(["--sync"])
        self.assertEqual(code, 1)
        self.assertIn("claims unknown requirement 'F-34.3-999'", err)
        self.assertIn("1 problem(s)", err)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "planned")
        self.assertNotIn("F-34.3-999", self.matrix_path.read_text(encoding="utf-8"))

    def test_default_mode_lists_mapping(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(test_method(CLS, "testTypo", ["F-34.3-999"]))})
        code, out, err = self.run_sync()
        self.assertEqual(code, 1)
        self.assertIn(f"F-34.3-047\t{T_UNEQUAL}\n", out)
        self.assertIn(f"F-34.3-999\t{PKG}.{CLS}>>testTypo\t(unknown requirement)\n", out)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "missing")  # nothing written

    def test_unreadable_matrix_exits_2(self):
        self.write("conformance/matrix.toml", "this is not = toml [[")
        code, _, err = self.run_sync(["--sync"])
        self.assertEqual(code, 2)
        self.assertIn("cannot read matrix", err)


class CheckTests(ToolCase):
    def setUp(self):
        super().setUp()
        self.reqs = [req("F-34.3-047", tests=[T_UNEQUAL], status="planned"),
                     req("F-34.3-048", tests=[T_HASH], status="passing"),
                     req("F-34.3-049", stage=2)]

    def run_check(self):
        return self.run_main(sync.main, ["--check", *self.paths()])

    def test_check_passes_when_in_sync(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        code, out, err = self.run_check()
        self.assertEqual(code, 0, err)
        self.assertIn("2 methods scanned, 2 pragma(s), 2 of 3 requirements linked to tests; matrix and corpus agree", out)

    def test_orphan_selector(self):
        self.reqs[1].tests = [f"{PKG}.{CLS}>>testRenamed"]
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests()})
        code, _, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn(f"F-34.3-048: test '{PKG}.{CLS}>>testRenamed' is not defined in the corpus", err)
        self.assertIn(f"F-34.3-048: corpus test(s) not in the matrix: {T_HASH}; run tools/conformance_sync.py --sync", err)

    def test_unknown_id(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(test_method(CLS, "testTypo", ["F-34.3-999"]))})
        code, _, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn(f"{CLS}.class.st:", err)
        self.assertIn(f"{PKG}.{CLS}>>testTypo claims unknown requirement 'F-34.3-999'", err)
        self.assertIn("1 problem(s)", err)

    def test_stale_rows_need_sync(self):
        self.reqs[2].tests = ["Conformance-Values.ValueEqualityTest>>testThird"]  # tests but status missing
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(
            test_method(CLS, "testThird", ["F-34.3-049"]),
            test_method(CLS, "testNewUnsynced", ["F-34.3-047"]))})
        code, _, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn(f"F-34.3-047: corpus test(s) not in the matrix: {PKG}.{CLS}>>testNewUnsynced", err)
        self.assertIn("F-34.3-049: has tests but status missing; run tools/conformance_sync.py --sync", err)
        self.assertIn("2 problem(s)", err)

    def test_corpus_problems_fail_check(self):
        self.write_matrix(self.reqs)
        self.write_corpus({f"{PKG}/{CLS}.class.st": value_tests(
            "{ #category : #tests }\n" + f"{CLS} >> testBad [\n\t<conforms: F-34.3-047>\n]\n")})
        code, _, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("malformed conforms pragma", err)


class ReportTests(ToolCase):
    def test_report_counts_per_stage(self):
        self.write_matrix([req("F-34.3-001", stage=1, tests=["P.C>>testA"], status="planned"),
                           req("F-34.3-002", stage=1), req("F-34.3-003", stage=2, tests=["P.C>>testB"], status="passing"),
                           req("F-34.3-004", stage=0), req("F-34.3-005", stage=2, status="withdrawn")])
        code, out, err = self.run_main(sync.main, ["--report", *self.paths()])
        self.assertEqual(code, 0, err)
        lines = out.splitlines()
        self.assertEqual(lines[0].split(), ["Stage", "Rows", "With", "tests", "Without", "tests", "Missing",
                                            "Planned", "Passing", "Failing", "Withdrawn"])
        self.assertEqual(lines[1].split(), ["0", "(unassigned)", "1", "0", "1", "1", "0", "0", "0", "0"])
        self.assertEqual(lines[2].split(), ["1", "2", "1", "1", "1", "1", "0", "0", "0"])
        self.assertEqual(lines[3].split(), ["2", "2", "1", "1", "0", "0", "1", "0", "1"])
        self.assertEqual(lines[4].split(), ["all", "5", "2", "3", "2", "1", "1", "0", "1"])


class CommandLineTests(unittest.TestCase):
    def test_help_of_every_tool(self):
        for tool in ("spec_matrix.py", "conformance_sync.py", "conformance_results.py"):
            proc = subprocess.run([sys.executable, "-B", str(TOOLS / tool), "--help"], cwd=REPO,
                                  capture_output=True, text=True, check=False)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertTrue(proc.stdout.strip(), tool)

    def test_modes_are_exclusive(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as ctx:
            sync.parse_args(["--sync", "--check"])
        self.assertEqual(ctx.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
