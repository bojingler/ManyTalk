"""Tests for tools/level0_bound.py, the Level 0 levers' census (ADR-029 A.2 to A.4; slice WS-P7.1):
A.3's table is computed from the report's numbers, the close rule reads f + π against 1.10 on both
verdict programs, and nothing else closes a lever."""

from __future__ import annotations

import contextlib
import io
import json
import math
import tempfile
import unittest
from pathlib import Path

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import level0_bound


def census(w: int, f_broad: float, f_heap_blocks: float) -> dict:
    """A census report with the given f for `broad` and `heap-blocks` (the rest zero)."""
    lever = lambda f: {
        "F": int(f * w),
        "count": 10,
        "buckets": [[1, 100], [2, 2000], [3, 30000]],
        "n": {name: 0 for name in level0_bound.N_CLASSES},
    }
    levers = {name: lever(0.0) for name in level0_bound.RULE_LEVERS}
    levers["broad"] = lever(f_broad)
    levers["heap-blocks"] = lever(f_heap_blocks)
    levers["pure"] = lever(0.3)
    levers["pure"]["n"]["seen"] = 30
    levers["pure"]["n"]["temp"] = 70
    levers["borrowed-any-n"] = lever(0.0)
    return {
        "mode": "census",
        "W": w,
        "activations": 1000,
        "dropped": 3,
        "processes": 12,
        "collections": 2,
        "kinds": {"method": 800, "block": 200},
        "levers": levers,
        "effects": {"": [600, 6000], "o": [300, 900], "wg": [100, 100]},
    }


class RuleTests(unittest.TestCase):
    def test_rule_value_is_one_over_one_minus_f_and_pi(self) -> None:
        self.assertAlmostEqual(level0_bound.rule_value(0.05, 0.03), 1 / 0.92)
        self.assertEqual(level0_bound.rule_value(0.6, 0.5), math.inf)

    def test_ceiling(self) -> None:
        self.assertAlmostEqual(level0_bound.ceiling(0.5), 2.0)
        self.assertEqual(level0_bound.ceiling(1.0), math.inf)

    def test_pi_of_reads_primitives_and_collections_over_the_run(self) -> None:
        timing = {"samples": 1000, "prim_samples": 200, "gc_samples": 100, "run_ns": 5}
        self.assertAlmostEqual(level0_bound.pi_of(timing), 0.3)
        self.assertIsNone(level0_bound.pi_of(None))

    def test_a_lever_closes_only_below_the_limit_on_both_programs(self) -> None:
        # heap-blocks: f = 0.02 on both, π 0.05: 1/(1 - 0.07) = 1.075 < 1.10: closed.
        reports = {"suite": census(1000, 0.4, 0.02), "soak": census(2000, 0.5, 0.02)}
        timings = {
            "suite": {"samples": 1000, "prim_samples": 40, "gc_samples": 10, "run_ns": 1000},
            "soak": {"samples": 1000, "prim_samples": 40, "gc_samples": 10, "run_ns": 1000},
        }
        results = level0_bound.verdicts(reports, timings)
        self.assertEqual(results["heap-blocks"][0], "closed")
        # With one program over the limit the lever stays open.
        reports["soak"] = census(2000, 0.5, 0.3)
        results = level0_bound.verdicts(reports, timings)
        self.assertEqual(results["heap-blocks"][0], "open")

    def test_no_verdict_without_a_timed_run_or_a_report(self) -> None:
        reports = {"suite": census(1000, 0.4, 0.02), "soak": census(2000, 0.5, 0.02)}
        timings = {"suite": {"samples": 1000, "prim_samples": 40, "gc_samples": 10, "run_ns": 1000}}
        results = level0_bound.verdicts(reports, timings)
        self.assertTrue(results["heap"][0].startswith("no verdict"))

    def test_the_rule_never_reads_broad(self) -> None:
        self.assertNotIn("broad", level0_bound.RULE_LEVERS)
        self.assertIn("broad", level0_bound.INFO_LEVERS)


class TableTests(unittest.TestCase):
    def test_the_table_carries_a3s_columns(self) -> None:
        reports = {"suite": census(1000, 0.4, 0.2)}
        timings = {"suite": {"samples": 1000, "prim_samples": 100, "gc_samples": 100, "run_ns": 1}}
        text = level0_bound.markdown_tables(reports, timings, {})
        self.assertIn("W = 1,000", text)
        self.assertIn("heap-blocks", text)
        self.assertIn("0.2000", text)
        self.assertIn("broad (information)", text)
        self.assertIn("N shares", text)
        self.assertIn("seen 30.0%", text)
        self.assertIn("Effect bits", text)
        self.assertIn("π = 0.200", text)

    def test_the_no_record_table_shares_the_two_cases_apart(self) -> None:
        no_records = {
            ("suite", "broad"): {
                "candidates": 90,
                "no_record_sends": 8,
                "no_record_consider": 2,
                "no_record_classified": 3,
            }
        }
        text = level0_bound.no_record_table(no_records)
        self.assertIn("| suite | broad | 98 | 8 | 8.16% | 2 | 2.04% |", text)
        self.assertIn("placed afresh", text)
        self.assertNotIn("(a) + (b)", text)


class DirectoryTests(unittest.TestCase):
    def test_load_dir_reads_each_programs_reports(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            (out / "census-suite.json").write_text(json.dumps(census(1000, 0.4, 0.2)) + "\n")
            (out / "timing-suite.json").write_text(
                json.dumps({"samples": 10, "prim_samples": 1, "gc_samples": 2, "run_ns": 10}) + "\n"
            )
            (out / "no-record-broad-suite.json").write_text(
                json.dumps(
                    {
                        "candidates": 90,
                        "no_record_sends": 8,
                        "no_record_consider": 2,
                        "no_record_classified": 3,
                    }
                )
                + "\n"
            )
            reports, timings, no_records = level0_bound.load_dir(out)
            self.assertEqual(set(reports), {"suite"})
            self.assertEqual(set(timings), {"suite"})
            self.assertEqual(set(no_records), {("suite", "broad")})


class ProgramTests(unittest.TestCase):
    def test_the_soak_filters_are_read_from_the_gate_script(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            (repo / "scripts").mkdir()
            (repo / "scripts" / "stage6-gate.sh").write_text(
                "#!/bin/bash\nsoak_filters=(\n"
                "    --filter Conformance- --filter 'ToolSessionTest>>testShows'\n"
                "    --filter SharedCacheTest\n)\nother=(\n)\n"
            )
            args = level0_bound.soak_filters(repo)
            self.assertEqual(
                args,
                [
                    "--filter",
                    "Conformance-",
                    "--filter",
                    "ToolSessionTest>>testShows",
                    "--filter",
                    "SharedCacheTest",
                ],
            )

    def test_the_kernels_doits_define_the_bench_class_and_their_body(self) -> None:
        for doit in (
            level0_bound.doit_c1(),
            level0_bound.doit_c2(),
            level0_bound.doit_c3(),
            level0_bound.doit_k1(),
            level0_bound.doit_k2(),
        ):
            self.assertIn("Level0Bench", doit)
            self.assertIn("bench body:", doit)


class CommandLineTests(unittest.TestCase):
    def test_report_prints_the_tables(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            (out / "census-suite.json").write_text(json.dumps(census(1000, 0.4, 0.2)) + "\n")
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                code = level0_bound.main(["report", "--dir", str(out)])
            self.assertEqual(code, 0)
            self.assertIn("suite", buffer.getvalue())


if __name__ == "__main__":
    unittest.main()
