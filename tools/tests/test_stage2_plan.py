"""Tests for tools/stage2_plan.py: the stage-2 plan against the matrix."""

from __future__ import annotations

import unittest

from helpers import REPO, ToolCase, req

import stage2_plan


def entry(id_: str, form: str = "sunit", package: str = "Conformance-Concurrency", **overrides) -> dict:
    row = {"id": id_, "facility": "futures-tasks", "form": form, "package": package,
           "blocked_by": ["futures"], "streams": ["WS-F"], "assertion": f"asserts {id_}"}
    if form == "interleaving":
        row["orders"] = ["first", "second"]
    if form == "fault-injection":
        row["injection"] = {"point": "beforeCompoundAcceptance", "class": "admission"}
    row.update(overrides)
    return row


def toml_value(value) -> str:
    if isinstance(value, str):
        return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{k} = {toml_value(v)}" for k, v in value.items()) + " }"
    raise TypeError(type(value))


def render_plan(rows: list[dict]) -> str:
    out = []
    for row in rows:
        out.append("[[row]]")
        out += [f"{k} = {toml_value(v)}" for k, v in row.items()]
        out.append("")
    return "\n".join(out)


class CommittedPlanTests(unittest.TestCase):
    def test_committed_plan_matches_the_committed_matrix(self):
        rows = stage2_plan.load_plan(REPO / "conformance" / "stage2-plan.toml")
        reqs = stage2_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage_ids = [r.id for r in reqs if r.stage == 2]
        self.assertEqual(stage2_plan.check_plan(rows, stage_ids), [])
        self.assertEqual(len(rows), 61)
        report = stage2_plan.render_report(rows)
        self.assertIn("61 stage-2 rows planned", report)
        self.assertIn("By form:", report)
        self.assertIn("mt-conformance", report)

    def test_committed_plan_passes_check_through_main(self):
        code, out, err = ToolCase.run_main(stage2_plan.main, ["--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("61 plan entries match the 61 stage-2 rows", out)


class PlanCase(ToolCase):
    def setUp(self):
        super().setUp()
        self.reqs = [req("F-34.3-006", stage=2), req("F-34.3-028", stage=2), req("X-27.6.10-01", stage=2),
                     req("F-34.3-001", stage=1), req("F-34.3-002", stage=5)]
        self.write_matrix(self.reqs)
        self.plan_path = self.root / "conformance" / "stage2-plan.toml"
        self.good = [entry("F-34.3-006"),
                     entry("F-34.3-028", form="interleaving", package="Conformance-Transfer"),
                     entry("X-27.6.10-01", form="fault-injection", package="Conformance-Exhaustion",
                           ambiguity="the nth count")]

    def write_plan(self, rows: list[dict]) -> None:
        self.plan_path.parent.mkdir(parents=True, exist_ok=True)
        self.plan_path.write_text(render_plan(rows), encoding="utf-8", newline="\n")

    def run_plan(self, *extra: str):
        return self.run_main(stage2_plan.main, [*extra, "--matrix", str(self.matrix_path), "--plan", str(self.plan_path)])

    def problems(self, rows: list[dict]) -> list[str]:
        return stage2_plan.check_plan(rows, ["F-34.3-006", "F-34.3-028", "X-27.6.10-01"])


class CheckTests(PlanCase):
    def test_well_formed_plan_passes_and_reports(self):
        self.write_plan(self.good)
        code, out, err = self.run_plan("--check")
        self.assertEqual(code, 0, err)
        self.assertIn("3 plan entries match the 3 stage-2 rows", out)
        code, out, _ = self.run_plan()
        self.assertEqual(code, 0)
        self.assertIn("3 stage-2 rows planned", out)
        self.assertIn("  sunit                          1", out)
        self.assertIn("  Conformance-Transfer           1", out)
        self.assertIn("  WS-F                           3 (3)", out)
        self.assertIn("Ambiguous or partly testable as written: 1", out)
        self.assertIn("  X-27.6.10-01", out)

    def test_missing_and_extra_rows_and_duplicates(self):
        rows = [self.good[0], self.good[0], entry("F-34.3-001"), entry("R-9-99")]
        problems = self.problems(rows)
        self.assertIn("F-34.3-006: planned 2 times", problems)
        self.assertIn("F-34.3-001: planned but not a stage-2 row of the matrix", problems)
        self.assertIn("R-9-99: planned but not a stage-2 row of the matrix", problems)
        self.assertIn("F-34.3-028: stage-2 row without a plan entry", problems)
        self.assertIn("X-27.6.10-01: stage-2 row without a plan entry", problems)
        self.write_plan(rows)
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 1)
        self.assertIn("5 problem(s)", err)

    def test_enumerations_and_required_fields(self):
        bad = entry("F-34.3-006", facility="magic", form="manual", package="Kernel-Objects",
                    blocked_by=[], streams=["WS-Z"], assertion="  ")
        problems = stage2_plan.check_row(bad)
        self.assertTrue(any("facility 'magic'" in p for p in problems))
        self.assertTrue(any("form 'manual'" in p for p in problems))
        self.assertTrue(any("package 'Kernel-Objects'" in p for p in problems))
        self.assertTrue(any("blocked_by must be a non-empty array" in p for p in problems))
        self.assertTrue(any("streams must be a non-empty array" in p for p in problems))
        self.assertTrue(any("assertion must be a non-empty string" in p for p in problems))
        missing = stage2_plan.check_row({"id": "F-34.3-006", "form": "sunit"})
        self.assertEqual(len(missing), 5)
        self.assertIn("F-34.3-006: missing field 'facility'", missing)
        unknown = stage2_plan.check_row(entry("F-34.3-006", note="x"))
        self.assertEqual(unknown, ["F-34.3-006: unknown field 'note'"])

    def test_form_specific_rules(self):
        self.assertEqual(stage2_plan.check_row(entry("F-34.3-030", form="rust-harness", package="mt-conformance")), [])
        self.assertIn("F-34.3-030: a rust-harness row lives in mt-conformance, not 'Conformance-Transfer'",
                      stage2_plan.check_row(entry("F-34.3-030", form="rust-harness", package="Conformance-Transfer")))
        self.assertIn("F-34.3-006: only rust-harness rows live in mt-conformance",
                      stage2_plan.check_row(entry("F-34.3-006", package="mt-conformance")))
        self.assertIn("F-34.3-028: an interleaving row needs a non-empty array of distinct orders",
                      stage2_plan.check_row(entry("F-34.3-028", form="interleaving", orders=["a", "a"])))
        self.assertIn("F-34.3-028: an interleaving row needs a non-empty array of distinct orders",
                      stage2_plan.check_row(entry("F-34.3-028", form="interleaving", orders=[])))
        self.assertIn("F-34.3-006: only interleaving rows declare orders",
                      stage2_plan.check_row(entry("F-34.3-006", orders=["a"])))
        self.assertIn("X-27.6.10-01: a fault-injection row needs injection = { point = ..., class = ... }",
                      stage2_plan.check_row(entry("X-27.6.10-01", form="fault-injection", injection={"point": "x"})))
        bad_point = entry("X-27.6.10-01", form="fault-injection",
                          injection={"point": "beforeLunch", "class": "settlement"})
        self.assertIn("X-27.6.10-01: injection point 'beforeLunch' is not one of the seven §27.6.10 points",
                      stage2_plan.check_row(bad_point))
        bad_class = entry("X-27.6.10-01", form="fault-injection",
                          injection={"point": "afterChildAcceptance", "class": "gc"})
        self.assertTrue(any("allocation class 'gc'" in p for p in stage2_plan.check_row(bad_class)))
        self.assertIn("F-34.3-006: only fault-injection rows declare an injection",
                      stage2_plan.check_row(entry("F-34.3-006", injection={"point": "afterChildAcceptance", "class": "admission"})))
        self.assertIn("F-34.3-006: ambiguity, when present, is a non-empty string",
                      stage2_plan.check_row(entry("F-34.3-006", ambiguity="")))

    def test_rust_harness_rows_are_linked_to_mt_conformance_tests(self):
        rust = "mt-conformance::ledger_rows::claim_racing_abandonment_accepts_exactly_one"
        rows = [entry("F-34.3-006"), entry("F-34.3-028", form="rust-harness", package="mt-conformance"),
                entry("X-27.6.10-01", form="fault-injection", package="Conformance-Exhaustion")]
        ids = ["F-34.3-006", "F-34.3-028", "X-27.6.10-01"]
        # Without the matrix tests the link check is skipped; with them a rust-harness row needs a Rust name
        # and another row may carry one only as a companion its plan entry declares (test_stage_plan).
        self.assertEqual(stage2_plan.check_plan(rows, ids), [])
        self.assertEqual(stage2_plan.check_plan(rows, ids, {"F-34.3-028": [rust, "P.C>>testCompanion"]}), [])
        self.assertEqual(stage2_plan.check_plan(rows, ids, {"F-34.3-028": []}), [])
        self.assertEqual(stage2_plan.check_plan(rows, ids, {"F-34.3-028": ["P.C>>testCompanion"]}),
                         ["F-34.3-028: a rust-harness row with tests must list an mt-conformance::module::test"])
        self.assertEqual(stage2_plan.check_plan(rows, ids, {"F-34.3-006": [rust]}),
                         [f"F-34.3-006: only rust-harness rows list mt-conformance:: tests, other rows "
                          f"their declared companions ({rust})"])
        # Through main, against a matrix whose rust-harness row lists only a corpus test.
        self.reqs[1].tests = ["P.C>>testCompanion"]
        self.reqs[1].status = "planned"
        self.write_matrix(self.reqs)
        self.write_plan(rows)
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 1)
        self.assertIn("F-34.3-028: a rust-harness row with tests must list an mt-conformance::module::test", err)
        self.reqs[1].tests = [rust, "P.C>>testCompanion"]
        self.write_matrix(self.reqs)
        code, out, err = self.run_plan("--check")
        self.assertEqual(code, 0, err)

    def test_unreadable_inputs(self):
        self.write_plan(self.good)
        code, _, err = self.run_main(stage2_plan.main, ["--check", "--matrix", str(self.root / "nope.toml"),
                                                       "--plan", str(self.plan_path)])
        self.assertEqual(code, 2)
        self.assertIn("cannot read matrix", err)
        self.plan_path.write_text("row = 3\n", encoding="utf-8", newline="\n")
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 2)
        self.assertIn("'row' must be an array of tables", err)
        self.plan_path.write_text("[[row]\n", encoding="utf-8", newline="\n")
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 2)
        self.assertIn("cannot read plan", err)


if __name__ == "__main__":
    unittest.main()
