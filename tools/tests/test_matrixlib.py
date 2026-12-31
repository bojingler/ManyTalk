"""Tests for tools/matrixlib.py and its use by spec_matrix.py."""

from __future__ import annotations

import unittest

from helpers import REPO, ToolCase, req

import matrixlib
import spec_matrix


class RenderTests(ToolCase):
    def test_round_trip_of_the_committed_matrix_is_byte_identical(self):
        path = REPO / "conformance" / "matrix.toml"
        text = path.read_text(encoding="utf-8")
        reqs = matrixlib.load_matrix(path)
        self.assertGreaterEqual(len(reqs), 249)
        self.assertEqual(matrixlib.render_matrix(reqs), text)
        self.assertEqual(matrixlib.render_coverage(reqs), (REPO / "docs" / "maintain" / "coverage.md").read_text(encoding="utf-8"))

    def test_load_preserves_order_notes_and_tests(self):
        reqs = [req("F-34.3-002", stage=2, tests=["P.C>>testB", "P.C>>testA"], status="planned", notes='say "hi"'),
                req("F-34.3-001"), req("R-1-01", group="manual", text="hand added | with pipe")]
        self.write_matrix(reqs)
        loaded = matrixlib.load_matrix(self.matrix_path)
        self.assertEqual([r.id for r in loaded], ["F-34.3-002", "F-34.3-001", "R-1-01"])
        self.assertEqual(loaded[0].tests, ["P.C>>testB", "P.C>>testA"])
        self.assertEqual(loaded[0].notes, 'say "hi"')
        self.assertEqual(loaded[2].group, "manual")
        self.assertEqual(loaded, reqs)
        self.assertIn("| hand added \\| with pipe |", matrixlib.render_coverage(loaded))

    def test_toml_str_escapes(self):
        self.assertEqual(matrixlib.toml_str('a "b" \\ c'), '"a \\"b\\" \\\\ c"')

    def test_requirement_from_entry_defaults_and_validation(self):
        r = matrixlib.requirement_from_entry({"id": "R-9-01", "text": "t"})
        self.assertEqual((r.group, r.source, r.stage, r.tests, r.status, r.notes), ("manual", "", 0, [], "missing", ""))
        with self.assertRaises(ValueError):
            matrixlib.requirement_from_entry({"id": "R-9-01", "text": "t", "tests": "P.C>>testA"})
        with self.assertRaises(KeyError):
            matrixlib.requirement_from_entry({"id": "R-9-01"})

    def test_prefix_and_coverage_sections(self):
        reqs = [req("F-34.3-001", status="passing", tests=["P.C>>testA"]), req("C-6-001"), req("X-27.6.10-01"),
                req("E-33.6-01"), req("R-17.2-01"), req("Z-1-01")]
        self.assertEqual([r.prefix() for r in reqs], ["F-34.3", "C-6", "X-27.6.10", "E-33.6", "R", "R"])
        coverage = matrixlib.render_coverage(reqs)
        self.assertIn("| Foundation §34.3 required interaction tests | 1 | 0 | 0 | 1 | 0 | 0 |", coverage)
        self.assertIn("| Normative examples and hand-selected requirements | 2 | 2 | 0 | 0 | 0 | 0 |", coverage)
        self.assertIn("**1 of 6 requirements passing.**", coverage)
        self.assertIn("| `F-34.3-001` | — | 1 | passing | general | requirement F-34.3-001 | `P.C>>testA` |", coverage)

    def test_the_class_of_a_test_and_what_a_row_awaits(self):
        reqs = [req("F-34.3-001", status="passing", tests=["P.C>>testA"]), req("F-34.3-002", stage=9),
                req("F-34.3-003", stage=10), req("F-34.3-004", status="withdrawn")]
        for r, class_, applies_to, awaits in zip(reqs, "BFIB", ("", "condition waits", "internal retry", ""),
                                                 ("", "condition waits", "finalizers", "")):
            r.class_, r.applies_to, r.awaits = class_, applies_to, awaits
        self.write_matrix(reqs)
        text = self.matrix_path.read_text(encoding="utf-8")
        # A B test names no path or feature, and a row that awaits nothing says nothing.
        self.assertEqual((text.count("\nclass = "), text.count("\napplies_to = "), text.count("\nawaits = ")), (4, 2, 2))
        self.assertEqual(matrixlib.load_matrix(self.matrix_path), reqs)
        coverage = matrixlib.render_coverage(reqs)
        self.assertIn("| B | 2 | 0 | 0 | 1 | 0 | 1 |", coverage)
        self.assertIn("| 9 (condition waits) |", coverage)
        self.assertIn("| 10 (finalizers) |", coverage)

    def test_load_entries_of_missing_file_is_empty(self):
        self.assertEqual(matrixlib.load_entries(self.root / "nope.toml"), {})
        with self.assertRaises(FileNotFoundError):
            matrixlib.load_matrix(self.root / "nope.toml")


class SpecMatrixCompatibilityTests(unittest.TestCase):
    def test_spec_matrix_uses_the_shared_renderers(self):
        self.assertIs(spec_matrix.render_matrix, matrixlib.render_matrix)
        self.assertIs(spec_matrix.render_coverage, matrixlib.render_coverage)
        self.assertIs(spec_matrix.Requirement, matrixlib.Requirement)
        self.assertEqual(spec_matrix.MATRIX, matrixlib.MATRIX)

    def test_merge_keeps_hand_fields_and_hand_added_rows(self):
        generated = [matrixlib.Requirement("F-34.3-001", "general", "new text", "spec:1")]
        existing = {"F-34.3-001": {"id": "F-34.3-001", "text": "old", "stage": 3, "tests": ["P.C>>testA"],
                                   "status": "planned", "notes": "n"},
                    "R-1-01": {"id": "R-1-01", "text": "hand added", "stage": 2}}
        merged = spec_matrix.merge(generated, existing)
        self.assertEqual([r.id for r in merged], ["F-34.3-001", "R-1-01"])
        self.assertEqual((merged[0].text, merged[0].stage, merged[0].tests, merged[0].status, merged[0].notes),
                         ("new text", 3, ["P.C>>testA"], "planned", "n"))
        self.assertEqual((merged[1].group, merged[1].stage, merged[1].status), ("manual", 2, "missing"))


class StableIdTests(unittest.TestCase):
    """Identifiers never change meaning: a revision that inserts a bullet gives it a new number."""

    @staticmethod
    def bullets(*texts: str, family: str = "F-34.3", width: int = 3) -> list[matrixlib.Requirement]:
        return [matrixlib.Requirement(f"{family}-{n:0{width}d}", "general", t, f"spec:{n}")
                for n, t in enumerate(texts, start=1)]

    def test_an_inserted_bullet_takes_the_next_free_number(self):
        existing = {r.id: {"id": r.id, "text": r.text} for r in self.bullets("a", "b", "c")}
        stable = spec_matrix.stabilize(self.bullets("a", "new", "b", "c"), existing)
        self.assertEqual([(r.id, r.text) for r in stable],
                         [("F-34.3-001", "a"), ("F-34.3-004", "new"), ("F-34.3-002", "b"), ("F-34.3-003", "c")])

    def test_repeated_texts_keep_their_numbers_in_order(self):
        existing = {r.id: {"id": r.id, "text": r.text} for r in self.bullets("x", "x", "y")}
        stable = spec_matrix.stabilize(self.bullets("x", "x", "y"), existing)
        self.assertEqual([r.id for r in stable], ["F-34.3-001", "F-34.3-002", "F-34.3-003"])

    def test_a_removed_bullet_leaves_its_number_unused(self):
        existing = {r.id: {"id": r.id, "text": r.text} for r in self.bullets("a", "gone", "c")}
        stable = spec_matrix.stabilize(self.bullets("a", "c", "added"), existing)
        self.assertEqual([r.id for r in stable], ["F-34.3-001", "F-34.3-003", "F-34.3-004"])

    def test_each_family_counts_apart_and_positional_families_only(self):
        existing = {"X-27.6.10-01": {"id": "X-27.6.10-01", "text": "row"},
                    "F-34.3-007": {"id": "F-34.3-007", "text": "other"}}
        generated = (self.bullets("new row", "row", family="X-27.6.10", width=2)
                     + [matrixlib.Requirement("E-33.6-05", "programming-model", "example", "spec:9")])
        stable = spec_matrix.stabilize(generated, existing)
        self.assertEqual([r.id for r in stable], ["X-27.6.10-02", "X-27.6.10-01", "E-33.6-05"])

    def test_without_a_matrix_the_numbers_follow_the_document(self):
        stable = spec_matrix.stabilize(self.bullets("a", "b"), {})
        self.assertEqual([r.id for r in stable], ["F-34.3-001", "F-34.3-002"])


if __name__ == "__main__":
    unittest.main()
