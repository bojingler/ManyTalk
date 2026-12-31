"""Tests for tools/conformance_results.py: results ingestion and the stage gate."""

from __future__ import annotations

import contextlib
import io
import json
import unittest
from pathlib import Path

from helpers import REPO, ToolCase, req

import conformance_results as results
import matrixlib

PKG = "Conformance-Values"
T_UNEQUAL = f"{PKG}.ValueEqualityTest>>testIdenticalFieldsUnequal"
T_HASH = f"{PKG}.ValueEqualityTest>>testEqualValuesEqualHashes"
T_MUTABLE = f"{PKG}.ValueEqualityTest>>testMutableIdentityContentsUnchanged"
T_MUTATION = "Conformance-Mutation.OrdinaryMutationTest>>testMutationThenException"
SAMPLE = REPO / "conformance" / "samples" / "results-sample.json"


def result(test: str, status: str, message: str | None = None) -> dict:
    entry = {"test": test, "status": status}
    if message is not None:
        entry["message"] = message
    return entry


class ResultsCase(ToolCase):
    def setUp(self):
        super().setUp()
        self.reqs = [req("F-34.3-047", stage=1, tests=[T_UNEQUAL], status="planned"),
                     req("F-34.3-048", stage=1, tests=[T_HASH, T_MUTABLE], status="planned"),
                     req("F-34.3-001", stage=1, tests=[T_MUTATION], status="planned"),
                     req("F-34.3-002", stage=5),
                     req("F-34.3-003", stage=2, status="withdrawn", tests=[T_UNEQUAL])]
        self.write_matrix(self.reqs)

    def write_results(self, entries: list[dict], name: str = "results.json", run: dict | None = None,
                      **extra) -> Path:
        data = {"version": 1, "run": run if run is not None else {"tool": "unit test", "mode": "reference", "seed": 7},
                "results": entries, **extra}
        path = self.root / name
        path.write_text(json.dumps(data), encoding="utf-8", newline="\n")
        return path

    def run_results(self, *files: Path, extra: list[str] = ()):
        return self.run_main(results.main, [*map(str, files), *extra, "--matrix", str(self.matrix_path),
                                            "--coverage", str(self.coverage_path)])


class ApplyTests(ResultsCase):
    def test_all_tests_passed_marks_passing(self):
        path = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "passed"), result(T_MUTABLE, "passed", "")])
        code, out, err = self.run_results(path)
        self.assertEqual(code, 0, err)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "passing")
        self.assertEqual(rows["F-34.3-048"].status, "passing")
        self.assertEqual(rows["F-34.3-001"].status, "planned")
        self.assertIn("F-34.3-047: planned -> passing", out)
        self.assertIn("run tool=unit test mode=reference seed=7", out)
        self.assertIn("3 of 3 distinct test(s) belong to matrix rows; 2 row(s) changed; 2 passing, 0 failing of 5", out)
        coverage = self.coverage_path.read_text(encoding="utf-8")
        self.assertEqual(coverage, matrixlib.render_coverage(matrixlib.load_matrix(self.matrix_path)))
        self.assertIn("**2 of 5 requirements passing.**", coverage)

    def test_failed_or_error_marks_failing_with_messages(self):
        path = self.write_results([result(T_UNEQUAL, "failed", "hash 17 ~= 23"), result(T_HASH, "passed"),
                                   result(T_MUTABLE, "error", "MessageNotUnderstood: nil>>hash")])
        code, out, _ = self.run_results(path)
        self.assertEqual(code, 0)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "failing")
        self.assertEqual(rows["F-34.3-048"].status, "failing")
        self.assertIn(f"F-34.3-047 failing: {T_UNEQUAL} failed: hash 17 ~= 23", out)
        self.assertIn(f"F-34.3-048 failing: {T_MUTABLE} error: MessageNotUnderstood: nil>>hash", out)
        self.assertNotIn(f"{T_HASH} passed", out)

    def test_partial_or_skipped_keeps_status(self):
        self.reqs[0].status = "failing"
        self.write_matrix(self.reqs)
        path = self.write_results([result(T_HASH, "passed"), result(T_MUTATION, "skipped", "needs --reference")])
        code, out, err = self.run_results(path)
        self.assertEqual(code, 0)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "failing")  # not reported at all
        self.assertEqual(rows["F-34.3-048"].status, "planned")  # one of two tests reported
        self.assertEqual(rows["F-34.3-001"].status, "planned")  # skipped
        self.assertIn("warning: F-34.3-048: 1 of 2 test(s) reported, none failed; status kept", err)
        self.assertIn("0 row(s) changed", out)

    def test_a_row_whose_only_tests_are_skipped_stays_planned_and_is_listed(self):
        # A fault-injection test in a build without the feature: skipped with its reason.
        path = self.write_results([result(T_MUTATION, "skipped", "needs feature fault-injection"),
                                   result(T_UNEQUAL, "passed")])
        code, out, err = self.run_results(path, extra=["--stage", "1"])
        self.assertEqual(code, 1)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-001"].status, "planned")
        self.assertEqual(rows["F-34.3-047"].status, "passing")
        self.assertIn(f"F-34.3-001: {T_MUTATION} skipped: needs feature fault-injection; status kept (planned)", out)
        self.assertIn("1 skip(s) kept a row's status", out)
        self.assertNotIn("F-34.3-001: 1 of 1 test(s) reported", err)
        self.assertIn("stage 1 row F-34.3-001 is planned", err)
        # A skip without a reason is still listed.
        path = self.write_results([result(T_MUTATION, "skipped")])
        _, out, _ = self.run_results(path)
        self.assertIn(f"F-34.3-001: {T_MUTATION} skipped: no reason given; status kept (planned)", out)

    def test_a_pass_in_the_fault_injection_file_outranks_the_skip_in_the_plain_file(self):
        plain = self.write_results([result(T_MUTATION, "skipped", "needs feature fault-injection"),
                                    result(T_UNEQUAL, "passed")], name="results.json")
        fi = self.write_results([result(T_MUTATION, "passed")], name="results-fi.json")
        code, out, _ = self.run_results(plain, fi, extra=["--stage", "1", "--dry-run"])
        self.assertEqual(code, 1)  # F-34.3-048 has no results at all
        self.assertIn("F-34.3-001: planned -> passing", out)
        self.assertNotIn("skipped", out)
        # The plain file alone keeps the row planned.
        code, out, _ = self.run_results(plain, extra=["--dry-run"])
        self.assertEqual(code, 0)
        self.assertNotIn("F-34.3-001: planned -> passing", out)
        self.assertIn(f"F-34.3-001: {T_MUTATION} skipped: needs feature fault-injection; status kept (planned)", out)

    def test_failing_recovers_to_passing(self):
        self.reqs[0].status = "failing"
        self.write_matrix(self.reqs)
        path = self.write_results([result(T_UNEQUAL, "passed")])
        self.assertEqual(self.run_results(path)[0], 0)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "passing")

    def test_unlisted_tests_ignored_and_withdrawn_untouched(self):
        path = self.write_results([result("Kernel-Tests.IntervalTest>>testCollect", "failed", "x"),
                                   result(T_UNEQUAL, "passed")])
        code, out, _ = self.run_results(path)
        self.assertEqual(code, 0)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "passing")
        self.assertEqual(rows["F-34.3-003"].status, "withdrawn")
        self.assertIn("1 of 2 distinct test(s) belong to matrix rows", out)

    def test_worst_outcome_wins_across_duplicates_and_files(self):
        first = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "passed"), result(T_MUTABLE, "passed")],
                                   name="seed1.json")
        second = self.write_results([result(T_UNEQUAL, "skipped"), result(T_HASH, "failed", "seed 2 only")],
                                    name="seed2.json")
        code, out, _ = self.run_results(first, second)
        self.assertEqual(code, 0)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "passing")  # passed beats skipped
        self.assertEqual(rows["F-34.3-048"].status, "failing")  # failed beats passed
        self.assertIn(f"{T_HASH} failed: seed 2 only", out)
        outcomes = results.aggregate([results.TestResult("t", "passed"), results.TestResult("t", "error", "e"),
                                      results.TestResult("t", "failed", "f")])
        self.assertEqual((outcomes["t"].status, outcomes["t"].message), ("error", "e"))

    def test_dry_run_writes_nothing(self):
        before = self.matrix_path.read_text(encoding="utf-8")
        path = self.write_results([result(T_UNEQUAL, "passed")])
        code, out, _ = self.run_results(path, extra=["--dry-run"])
        self.assertEqual(code, 0)
        self.assertIn("F-34.3-047: planned -> passing", out)
        self.assertIn("dry run, nothing written", out)
        self.assertEqual(self.matrix_path.read_text(encoding="utf-8"), before)


class StageGateTests(ResultsCase):
    def test_gate_passes_when_every_row_of_the_stage_passes(self):
        path = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "passed"), result(T_MUTABLE, "passed"),
                                   result(T_MUTATION, "passed")])
        code, out, err = self.run_results(path, extra=["--stage", "1"])
        self.assertEqual(code, 0, err)
        self.assertIn("stage gate 1 passed: all 3 row(s) passing", out)

    def test_gate_fails_listing_offenders(self):
        path = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "failed", "boom")])
        code, _, err = self.run_results(path, extra=["--stage", "1"])
        self.assertEqual(code, 1)
        self.assertIn("stage 1 row F-34.3-048 is failing", err)
        self.assertIn("stage 1 row F-34.3-001 is planned", err)
        self.assertNotIn("F-34.3-047", err)
        self.assertNotIn("F-34.3-002", err)  # stage 5 is beyond the gate
        self.assertNotIn("F-34.3-003", err)  # withdrawn rows are exempt
        self.assertIn("stage gate 1 FAILED: 1 of 3 row(s) passing", err)
        self.assertEqual(self.read_matrix()["F-34.3-048"].status, "failing")  # the matrix is still written

    def test_gate_covers_lower_stages_and_missing_rows(self):
        path = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "passed"), result(T_MUTABLE, "passed"),
                                   result(T_MUTATION, "passed")])
        code, _, err = self.run_results(path, extra=["--stage", "5"])
        self.assertEqual(code, 1)
        self.assertIn("stage 5 row F-34.3-002 is missing", err)
        self.assertIn("stage gate 5 FAILED: 3 of 4 row(s) passing", err)
        self.assertEqual(results.stage_gate(matrixlib.load_matrix(self.matrix_path), 1), [])

    def test_no_gate_passes_with_a_row_that_has_no_stage(self):
        path = self.write_results([result(t, "passed") for t in (T_UNEQUAL, T_HASH, T_MUTABLE, T_MUTATION)])
        self.reqs.append(req("F-34.3-234", stage=0))
        self.reqs.append(req("F-34.3-095", stage=0, status="withdrawn"))
        self.write_matrix(self.reqs)
        code, _, err = self.run_results(path, extra=["--stage", "1"])
        self.assertEqual(code, 1)
        self.assertIn("row F-34.3-234 has no stage", err)
        self.assertNotIn("F-34.3-095", err)
        self.assertIn("stage gate 1 FAILED: 1 row(s) without a stage", err)

    def test_stage_argument_range(self):
        for bad in ("0", "10", "x"):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as ctx:
                results.parse_args(["r.json", "--stage", bad])
            self.assertEqual(ctx.exception.code, 2)


class ModeGateTests(ResultsCase):
    def test_require_mode_passes_when_every_file_declares_it(self):
        first = self.write_results([result(T_UNEQUAL, "passed")], name="a.json")
        second = self.write_results([result(T_HASH, "passed")], name="b.json",
                                    run={"mode": "reference", "seeds": "1..3"})
        code, out, err = self.run_results(first, second, extra=["--require-mode", "reference"])
        self.assertEqual(code, 0, err)
        self.assertIn("mode gate passed: every file ran in reference mode", out)
        self.assertIn("run mode=reference seeds=1..3", out)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "passing")

    def test_require_mode_fails_on_another_or_missing_mode(self):
        wrong = self.write_results([result(T_UNEQUAL, "passed")], name="wrong.json",
                                   run={"mode": "parallel", "seeds": "1..1000"})
        missing = self.write_results([result(T_HASH, "passed")], name="missing.json", run={"tool": "x"})
        code, out, err = self.run_results(wrong, missing, extra=["--require-mode", "reference"])
        self.assertEqual(code, 1)
        self.assertIn("wrong.json: run.mode 'parallel', 'reference' required", err)
        self.assertIn("missing.json: no run.mode, 'reference' required", err)
        self.assertIn("mode gate FAILED: 2 problem(s) with reference mode", err)
        # The results are still applied; only the gate fails.
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "passing")
        self.assertEqual(results.mode_offenders([(Path("x.json"), {"mode": "reference"})], "reference"), [])
        self.assertEqual(len(results.mode_offenders([(Path("x.json"), {})], "parallel")), 1)
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as ctx:
            results.parse_args(["r.json", "--require-mode", "serial"])
        self.assertEqual(ctx.exception.code, 2)

    def test_several_modes_admit_either_and_require_each(self):
        reference = self.write_results([result(T_UNEQUAL, "passed")], name="reference.json")
        parallel = self.write_results([result(T_UNEQUAL, "passed")], name="parallel.json",
                                      run={"mode": "parallel", "seeds": "1..1000"})
        code, out, err = self.run_results(reference, parallel, extra=["--require-mode", "reference,parallel"])
        self.assertEqual(code, 0, err)
        self.assertIn("mode gate passed: every file ran in reference or parallel mode and each mode ran", out)
        # Only one of the two executors ran: the gate fails naming the missing mode.
        code, _, err = self.run_results(reference, extra=["--require-mode", "reference,parallel"])
        self.assertEqual(code, 1)
        self.assertIn("no file ran in parallel mode", err)
        # The executors disagree on a test: the worst outcome fails the row.
        failing = self.write_results([result(T_UNEQUAL, "failed", "[seed 7] boom")], name="failing.json",
                                     run={"mode": "parallel", "seeds": "1..1000"})
        code, _, err = self.run_results(reference, failing, extra=["--require-mode", "reference,parallel"])
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "failing")
        self.assertEqual(results.parse_modes("reference, parallel"), ["reference", "parallel"])
        for bad in ("serial", "reference,reference", "parallel,"):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as ctx:
                results.parse_args(["r.json", "--require-mode", bad])
            self.assertEqual(ctx.exception.code, 2)

    def test_require_mode_combines_with_the_stage_gate(self):
        path = self.write_results([result(T_UNEQUAL, "passed"), result(T_HASH, "passed"), result(T_MUTABLE, "passed"),
                                   result(T_MUTATION, "passed")])
        code, out, _ = self.run_results(path, extra=["--stage", "1", "--require-mode", "reference"])
        self.assertEqual(code, 0)
        self.assertIn("mode gate passed", out)
        self.assertIn("stage gate 1 passed", out)
        code, _, err = self.run_results(path, extra=["--stage", "1", "--require-mode", "parallel"])
        self.assertEqual(code, 1)
        self.assertIn("mode gate FAILED", err)


class SoakGateTests(ResultsCase):
    def soak(self, test: str, status: str = "passed", seeds_run: int | None = 1000, message: str | None = None) -> dict:
        entry = result(test, status, message)
        if seeds_run is not None:
            entry["seeds_run"] = seeds_run
        return entry

    def test_soak_gate_passes_with_enough_seeds_and_listed_skips(self):
        path = self.write_results([self.soak(T_UNEQUAL), self.soak(T_HASH, seeds_run=1500), self.soak(T_MUTABLE),
                                   self.soak(T_MUTATION, "skipped", None, "needs feature fault-injection")],
                                  run={"mode": "parallel", "seeds": "1..1000"})
        code, out, err = self.run_results(path, extra=["--require-mode", "parallel", "--require-soak", "1000"])
        self.assertEqual(code, 0, err)
        self.assertIn(f"soak skip: F-34.3-001: {T_MUTATION} skipped: needs feature fault-injection", out)
        self.assertIn("soak gate passed: every test of every assigned stage ran 1000+ seeds (1 skipped with a message)", out)
        # With --stage the soak gate is scoped to stages 1..N and the stage gate runs as well: the
        # skipped test keeps its row planned, so the stage gate fails while the soak gate passes.
        code, out, err = self.run_results(path, extra=["--stage", "1", "--require-soak", "1000"])
        self.assertEqual(code, 1)
        self.assertIn("soak gate passed: every test of stages 1..1 ran 1000+ seeds (1 skipped with a message)", out)
        self.assertIn("stage 1 row F-34.3-001 is planned", err)

    def test_soak_gate_fails_on_few_seeds_missing_tests_failures_and_silent_skips(self):
        path = self.write_results([self.soak(T_UNEQUAL, seeds_run=999), self.soak(T_HASH, seeds_run=None),
                                   self.soak(T_MUTATION, "skipped", None), result(T_MUTABLE, "failed", "boom")],
                                  run={"mode": "parallel", "seeds": "1..999"})
        code, out, err = self.run_results(path, extra=["--require-soak", "1000"])
        self.assertEqual(code, 1)
        self.assertIn(f"soak: F-34.3-047: {T_UNEQUAL} passed over 999 seed(s), 1000 required", err)
        self.assertIn(f"soak: F-34.3-048: {T_HASH} passed but reports no seeds_run (1000 required)", err)
        self.assertIn(f"soak: F-34.3-048: {T_MUTABLE} failed: boom", err)
        self.assertIn(f"soak: F-34.3-001: {T_MUTATION} skipped without a message", err)
        self.assertIn("soak gate FAILED: 4 test(s) of every assigned stage without 1000 passing seed(s)", err)
        self.assertNotIn("F-34.3-003", err)  # withdrawn rows are exempt

    def test_soak_gate_reports_absent_tests_and_respects_the_stage_bound(self):
        path = self.write_results([self.soak(T_UNEQUAL)])
        code, _, err = self.run_results(path, extra=["--stage", "1", "--require-soak", "10"])
        self.assertEqual(code, 1)
        self.assertIn(f"soak: F-34.3-048: {T_HASH} is not in the results", err)
        self.assertIn(f"soak: F-34.3-001: {T_MUTATION} is not in the results", err)
        reqs = matrixlib.load_matrix(self.matrix_path)
        outcomes = {T_UNEQUAL: results.TestResult(T_UNEQUAL, "passed", "", 10)}
        offenders, skips = results.soak_gate(reqs, outcomes, 10, 1)
        self.assertEqual(len(offenders), 3)
        self.assertEqual(skips, [])
        # Stage 5 rows have no tests and are not offenders; the stage bound includes them silently.
        self.assertEqual(len(results.soak_gate(reqs, outcomes, 10, 5)[0]), 3)

    def test_seeds_run_is_validated_and_aggregated(self):
        bad = self.write_results([{"test": T_UNEQUAL, "status": "passed", "seeds_run": -1}])
        code, _, err = self.run_results(bad)
        self.assertEqual(code, 2)
        self.assertIn("seeds_run must be a non-negative integer", err)
        text = self.write_results([{"test": T_UNEQUAL, "status": "passed", "seeds_run": "many"}], name="text.json")
        self.assertEqual(self.run_results(text)[0], 2)
        # A soak entry beside a single-seed entry: the soak's seed count wins at equal severity.
        outcomes = results.aggregate([results.TestResult("t", "passed", "", None), results.TestResult("t", "passed", "", 500),
                                      results.TestResult("t", "passed", "", 20)])
        self.assertEqual(outcomes["t"].seeds_run, 500)
        failed = results.aggregate([results.TestResult("t", "passed", "", 500), results.TestResult("t", "failed", "seed 3", 500)])
        self.assertEqual((failed["t"].status, failed["t"].message), ("failed", "seed 3"))

    def test_require_soak_needs_a_positive_count(self):
        for bad in ("0", "-5", "x"):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as ctx:
                results.parse_args(["r.json", "--require-soak", bad])
            self.assertEqual(ctx.exception.code, 2)


class RustAdapterTests(ResultsCase):
    """The results the `cargo test` adapter of mt-conformance writes (docs/maintain/conformance.md,
    "VM-internal tests") are ingested like corpus results."""

    RUST = "mt-conformance::ledger_rows::claim_racing_abandonment_accepts_exactly_one"

    def test_rust_entries_merge_with_corpus_results(self):
        self.reqs.append(req("F-34.3-030", stage=2, tests=[self.RUST, T_UNEQUAL], status="planned"))
        self.write_matrix(self.reqs)
        corpus = self.write_results([result(T_UNEQUAL, "passed")], name="corpus.json")
        rust = self.write_results([{"test": self.RUST, "status": "passed", "seeds_run": 64, "orders": []}], name="rust.json",
                                  run={"tool": "cargo test -p mt-conformance", "mode": "reference", "started": "2026-10-17T10:00:00Z"})
        code, out, err = self.run_results(corpus, rust, extra=["--require-mode", "reference"])
        self.assertEqual(code, 0, err)
        self.assertEqual(self.read_matrix()["F-34.3-030"].status, "passing")
        self.assertIn("run tool=cargo test -p mt-conformance mode=reference started=2026-10-17T10:00:00Z", out)
        code, _, err = self.run_results(corpus, rust, extra=["--require-soak", "64"])
        self.assertEqual(code, 1)
        self.assertIn(f"soak: F-34.3-047: {T_UNEQUAL} passed but reports no seeds_run (64 required)", err)
        self.assertNotIn(self.RUST, err)


class SchemaTests(ResultsCase):
    def expect_schema_error(self, path: Path, *fragments: str):
        code, _, err = self.run_results(path)
        self.assertEqual(code, 2)
        for fragment in fragments:
            self.assertIn(fragment, err)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "planned")

    def test_bad_status_and_missing_test(self):
        path = self.write_results([result(T_UNEQUAL, "ok"), {"status": "passed"}, result(T_HASH, "passed", 5)])
        self.expect_schema_error(path, "results[0]", "has status 'ok'", "results[1].test must be a non-empty string",
                                 "results[2]", ".message must be a string")

    def test_top_level_shape(self):
        path = self.root / "list.json"
        path.write_text("[]", encoding="utf-8", newline="\n")
        self.expect_schema_error(path, "top level must be an object")
        path.write_text('{"results": {}}', encoding="utf-8", newline="\n")
        self.expect_schema_error(path, "'run' must be an object", "'results' must be an array")
        path.write_text('{"version": 2, "run": {}, "results": []}', encoding="utf-8", newline="\n")
        self.expect_schema_error(path, "unsupported schema version 2")

    def test_invalid_json_and_missing_file(self):
        path = self.root / "broken.json"
        path.write_text("{not json", encoding="utf-8", newline="\n")
        self.expect_schema_error(path, "broken.json")
        self.expect_schema_error(self.root / "absent.json", "absent.json")

    def test_null_message_and_extra_keys_are_fine(self):
        path = self.write_results([{"test": T_UNEQUAL, "status": "passed", "message": None, "duration_ms": 3}],
                                  run={"started": "2026-10-17T09:30:00Z"}, extra_key="ignored")
        code, out, err = self.run_results(path)
        self.assertEqual(code, 0, err)
        self.assertIn("run started=2026-10-17T09:30:00Z", out)
        self.assertEqual(self.read_matrix()["F-34.3-047"].status, "passing")


class SampleFileTests(ResultsCase):
    def test_sample_follows_schema_and_applies(self):
        run, entries = results.load_results(SAMPLE)
        self.assertEqual(run["tool"], "manytalk test --coverage")
        self.assertEqual([e.status for e in entries], ["passed", "failed", "error", "skipped", "passed"])
        code, out, err = self.run_results(SAMPLE, extra=["--stage", "1"])
        self.assertEqual(code, 1)
        rows = self.read_matrix()
        self.assertEqual(rows["F-34.3-047"].status, "passing")
        self.assertEqual(rows["F-34.3-048"].status, "failing")
        self.assertEqual(rows["F-34.3-001"].status, "planned")
        self.assertIn("Assertion failed: hash 17 ~= 23", out)
        self.assertIn("stage 1 row F-34.3-001 is planned", err)


if __name__ == "__main__":
    unittest.main()
