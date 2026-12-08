"""Tests for tools/size_sweep.py, the size sweep of the size-sensitivity audit (slice WS-K70): the
points and their ranges, the padding package each point writes, the build log's numbers, the
results' worst outcome per test, and the baselines the comparison takes."""

from __future__ import annotations

import json
import re
import tempfile
import unittest
from pathlib import Path

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import size_sweep


class PointsTest(unittest.TestCase):
    def test_points_and_ranges(self) -> None:
        self.assertEqual(size_sweep.parse_point("base"), ("base", 0, 0))
        self.assertEqual(size_sweep.parse_point("c12"), ("c", 12, -1))
        self.assertEqual(size_sweep.parse_point("c3m4"), ("c", 3, 4))
        self.assertEqual(size_sweep.parse_point("s500"), ("s", 500, 0))
        with self.assertRaises(ValueError):
            size_sweep.parse_point("x3")
        self.assertEqual(
            size_sweep.expand_points("base,c0..3,c2,c10m2"),
            ["base", "c0", "c1", "c2", "c3", "c10m2"],
        )
        with self.assertRaises(ValueError):
            size_sweep.expand_points("c5..2")


class PaddingTest(unittest.TestCase):
    def test_classes_methods_and_selectors(self) -> None:
        self.assertEqual(size_sweep.padding_files("base", 0), {})
        files = size_sweep.padding_files("c3m2", 0)
        self.assertEqual(
            sorted(files),
            ["SweepPad00001.class.st", "SweepPad00002.class.st", "SweepPad00003.class.st",
             "package.st"],
        )
        self.assertIn("#requires : [ #'Kernel-Objects' ]", files["package.st"])
        second = files["SweepPad00002.class.st"]
        self.assertIn("#superclass : #IdentityObject", second)
        self.assertEqual(re.findall(r">> (\w+) \[", second), ["sweepPad00002m1", "sweepPad00002m2"])
        # --methods applies where the point names no count; c<N>m<K> overrides it.
        self.assertEqual(
            len(re.findall(r">> ", size_sweep.padding_files("c1", 5)["SweepPad00001.class.st"])), 5
        )
        # The selector-heavy point: one class, S methods of distinct selectors.
        heavy = size_sweep.padding_files("s4", 0)
        self.assertEqual(sorted(heavy), ["SweepPad00001.class.st", "package.st"])
        self.assertEqual(len(set(re.findall(r">> (\w+) \[", heavy["SweepPad00001.class.st"]))), 4)
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(size_sweep.write_padding(Path(tmp) / "p", "c2", 1), 3)
            self.assertTrue((Path(tmp) / "p" / "SweepPad00002.class.st").is_file())


class LogsAndResultsTest(unittest.TestCase):
    def test_build_log_numbers(self) -> None:
        text = (
            "46 packages, 659 classes (90 value classes), 9890 methods (1865 class-side, 65 "
            "extensions), 11098 blocks, 134763 literals, 10267 symbols, 662 globals, 0 errors\n"
            "x.mtimage: 18771792 bytes (2424832 heap words, 223060 objects allocated), 659 "
            "classes (75 value classes declared), 9890 methods, 11098 blocks, 13306 symbols, "
            "662 globals\ncorpus hash 00; built in 0.507 s\n"
        )
        self.assertEqual(
            size_sweep.parse_build_log(text),
            {"packages": 46, "classes": 659, "methods": 9890, "bytes": 18771792,
             "words": 2424832, "symbols": 13306, "built_seconds": 0.507},
        )

    def test_worst_outcome_per_test(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "r.json"
            path.write_text(json.dumps({"results": [
                {"test": "A>>t", "status": "passed"},
                {"test": "A>>t", "status": "failed"},
                {"test": "B>>t", "status": "skipped"},
            ]}))
            outcomes = size_sweep.read_outcomes(path)
            self.assertEqual(outcomes, {"A>>t": "failed", "B>>t": "skipped"})
            self.assertEqual(size_sweep.counts(outcomes), {"failed": 1, "skipped": 1})
            self.assertEqual(size_sweep.read_outcomes(Path(tmp) / "absent.json"), {})


class BaselinesTest(unittest.TestCase):
    def test_size_sweep_and_salt_sweep(self) -> None:
        r = lambda salt, point: {"salt": salt, "point": point}
        sizes = [r("default", "c0"), r("default", "c1"), r("7", "c0"), r("7", "c1")]
        chosen = size_sweep.baselines(sizes)
        self.assertEqual(chosen, [None, sizes[0], None, sizes[2]])
        salts = [r("default", "c0"), r("1", "c0"), r("2", "c0")]
        self.assertEqual(size_sweep.baselines(salts), [None, salts[0], salts[0]])

    def test_differences_name_each_moved_outcome(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            records = []
            for salt, outcome in [("default", "passed"), ("1", "error")]:
                d = out / salt / "c0"
                d.mkdir(parents=True)
                (d / "lz.outcomes.json").write_text(json.dumps({"T>>a": outcome, "T>>b": "passed"}))
                records.append({"salt": salt, "point": "c0", "legs": {"lz": {"status": 0}}})
            found = size_sweep.differences(out, records)
            self.assertEqual(
                found,
                [{"salt": "1", "point": "c0", "leg": "lz", "test": "T>>a", "baseline": "passed",
                  "here": "error"}],
            )


class RunPointTest(unittest.TestCase):
    def test_a_failed_point_leaves_no_corpus_or_image(self) -> None:
        """The corpus copy and the image go even when a run of the point raises (a large point's
        are a hundred MB); only the logs stay."""
        import argparse
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "src").mkdir()
            (root / "src" / "README").write_text("corpus", encoding="utf-8")
            args = argparse.Namespace(
                out=root / "out", corpus=root / "src", manytalk=root / "manytalk", methods=0,
                leg_limit=1, probes=False, legs=[], keep=False,
            )
            work = root / "out" / "default" / "c1"

            def failing(argv, log, limit):
                (work / "image.mtimage").write_bytes(b"image")
                raise RuntimeError("a leg failed")

            with mock.patch.object(size_sweep, "run_timed", failing):
                with self.assertRaises(RuntimeError):
                    size_sweep.run_point(args, "default", "c1")
            self.assertFalse((work / "corpus").exists())
            self.assertFalse((work / "image.mtimage").exists())


if __name__ == "__main__":
    unittest.main()
