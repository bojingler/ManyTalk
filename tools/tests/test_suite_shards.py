"""Tests for tools/suite_shards.py (slice WS-K85): the shards are a partition of the suite's classes,
each a ``--filter Package.Class>>`` per class, planned longest first; a filter that would select
another class's test is refused; and check.sh runs the exit stress in the two shards it plans from
the reference run, pairing them as one flagged side."""

from __future__ import annotations

import contextlib
import io
import json
import re
import tempfile
import unittest
from pathlib import Path

from helpers import REPO

import suite_shards


def results(path: Path, tests: dict[str, int]) -> Path:
    path.write_text(json.dumps({"version": 1, "run": {"mode": "reference", "seed": 1}, "results": [
        {"test": t, "status": "passed", "duration_ms": ms} for t, ms in tests.items()]}), encoding="utf-8")
    return path


def plan(tests: Path, out: Path, shards: int = 2) -> tuple[int, str]:
    text = io.StringIO()
    with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
        code = suite_shards.main(["plan", "--tests", str(tests), "--shards", str(shards), "--out", str(out)])
    return code, text.getvalue()


def filters(path: Path) -> list[str]:
    lines = path.read_text(encoding="utf-8").split("\n")[:-1]
    assert lines[0::2] == ["--filter"] * (len(lines) // 2), lines
    return lines[1::2]


class PlanTests(unittest.TestCase):
    def test_the_shards_partition_the_classes_longest_first(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tests = {"P.Big>>testA": 50, "P.Big>>testB": 40, "P.Mid>>testA": 60, "Q.Small>>testA": 20,
                     "Q.Small>>isAbstract": 0, "Q.Tiny>>testA": 5}
            code, out = plan(results(root / "reference.json", tests), root / "plan")
            self.assertEqual(code, 0, out)
            one, two = filters(root / "plan" / "shard-1.args"), filters(root / "plan" / "shard-2.args")
            # Big (90) to shard 1, Mid (60) to 2, Small (20) to 2, Tiny (5) to 2.
            self.assertEqual(one, ["P.Big>>"])
            self.assertEqual(two, ["P.Mid>>", "Q.Small>>", "Q.Tiny>>"])
            self.assertIn("shard 1: 1 classes, 2 tests, 90 ms planned", out)
            self.assertIn("shard 2: 3 classes, 4 tests, 85 ms planned", out)
            for test in tests:
                with self.subTest(test=test):
                    self.assertEqual(sum(1 for f in one + two if f in test), 1, "each test in exactly one shard")
            # A plan writes only its own shards.
            code, _ = plan(root / "reference.json", root / "plan", shards=1)
            self.assertEqual(sorted(p.name for p in (root / "plan").iterdir()), ["shard-1.args"])

    def test_durations_all_zero_deal_the_classes_round_and_too_few_classes_are_refused(self):
        # The review of WS-K85: with every duration 0 the least loaded shard was always the first, and
        # the second, empty, ran without a filter (under bash 3.2, `"${filters[@]}"` of none fails).
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tests = {"P.A>>testA": 0, "P.B>>testA": 0, "P.C>>testA": 0, "P.D>>testA": 0, "P.E>>testA": 0}
            code, out = plan(results(root / "zero.json", tests), root / "plan")
            self.assertEqual(code, 0, out)
            one, two = filters(root / "plan" / "shard-1.args"), filters(root / "plan" / "shard-2.args")
            self.assertEqual(one, ["P.A>>", "P.C>>", "P.E>>"])
            self.assertEqual(two, ["P.B>>", "P.D>>"])
            code, out = plan(results(root / "one.json", {"P.A>>testA": 5, "P.A>>testB": 7}), root / "plan")
            self.assertEqual(code, 2)
            self.assertIn("1 class(es) for 2 shards: a shard would have no filter", out)
            self.assertEqual(plan(root / "one.json", root / "plan", shards=1)[0], 0)

    def test_an_overlapping_filter_and_bad_input_are_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            code, out = plan(results(root / "a.json", {"P.C>>testA": 1, "XP.C>>testB": 1}), root / "plan")
            self.assertEqual(code, 2)
            self.assertIn("would also select XP.C>>testB", out)
            self.assertEqual(plan(results(root / "b.json", {}), root / "plan")[0], 2)
            (root / "c.json").write_text("{}", encoding="utf-8")
            self.assertEqual(plan(root / "c.json", root / "plan")[0], 2)
            self.assertEqual(plan(root / "missing.json", root / "plan")[0], 2)
            self.assertEqual(plan(results(root / "d.json", {"P.C>>testA": 1}), root / "plan", shards=0)[0], 2)


class CheckScriptTests(unittest.TestCase):
    def test_check_sh_runs_the_exit_stress_in_two_shards_paired_as_one_run(self):
        text = re.sub(r"\\\n\s*", " ", (REPO / "scripts" / "check.sh").read_text(encoding="utf-8"))
        self.assertIn('python3 -B tools/suite_shards.py plan --tests "$check_dir/reference.json" --shards 2', text)
        self.assertIn('--complete-pair "$check_dir/reference.json" "$jit_dir/stress-1.json,$jit_dir/stress-2.json"',
                      text)
        # Each shard is a process: the counts calibrated for one run's process are asked of each.
        for shard in ("stress-1", "stress-2"):
            with self.subTest(shard=shard):
                for ask in (f'--jit-count "$jit_dir/{shard}.stats" flushes 1000',
                            f'--jit-count "$jit_dir/{shard}.stats" exit_stress 1',
                            f'--jit-ratio "$jit_dir/{shard}.stats" exit_stress entries 0.9',
                            f'--jit-count "$jit_dir/{shard}.stats" gc_stress 1'):
                    self.assertIn(ask, text)
                self.assertIn(f"$jit_dir/{shard}.stats", text[text.index("--jit-stats"):])


if __name__ == "__main__":
    unittest.main()
