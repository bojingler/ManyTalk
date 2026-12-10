"""Tests for tools/size_sweep.py, the size sweep of the size-sensitivity audit (slice WS-K70): the
points and their ranges, the padding package each point writes, the build log's numbers, the
results' worst outcome per test, and the baselines the comparison takes; since slice WS-K83 the
salts' ranges, a test's command alone and the reruns alone that tell a lucky order from load."""

from __future__ import annotations

import contextlib
import io
import json
import os
import re
import stat
import sys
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

    def test_salts_and_their_ranges(self) -> None:
        self.assertEqual(
            size_sweep.expand_salts("default,1..3,2,348"), ["default", "1", "2", "3", "348"]
        )
        self.assertEqual(len(size_sweep.expand_salts("default,1..32")), 33)
        for bad in ["5..2", "x", "-1", "1..x"]:
            with self.assertRaises(ValueError):
                size_sweep.expand_salts(bad)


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
                legs = {"lz": {"status": 0, "counts": {"passed": 2}}}
                records.append({"salt": salt, "point": "c0", "legs": legs})
            found = size_sweep.differences(out, records)
            self.assertEqual(
                found,
                [{"salt": "1", "point": "c0", "leg": "lz", "test": "T>>a", "baseline": "passed",
                  "here": "error", "baseline_salt": "default", "baseline_point": "c0"}],
            )


class LegCommandTest(unittest.TestCase):
    def test_a_test_alone_replaces_the_legs_selection(self) -> None:
        import argparse

        args = argparse.Namespace(manytalk="mt", workers=4, timeout=0, filter=["Kernel"])
        image, out = Path("i.mtimage"), Path("r.json")
        self.assertEqual(
            size_sweep.leg_argv(args, "suite-par-jit-on", image, out),
            ["mt", "test", "--image", "i.mtimage", "--filter", "Kernel", "--workers", "4",
             "--jit", "on", "--coverage", "-o", "r.json"],
        )
        self.assertEqual(
            size_sweep.leg_argv(args, "suite-ref", image, out, only="P.C>>testA"),
            ["mt", "test", "--image", "i.mtimage", "--filter", "P.C>>testA", "--coverage", "-o",
             "r.json"],
        )
        # A Level 0 leg's own selection goes too: filters add up (a test runs when one matches).
        self.assertEqual(
            size_sweep.leg_argv(args, "lz-par-broad", image, out, only="P.C>>testA"),
            ["mt", "test", "--image", "i.mtimage", "--workers", "4", "--level0=broad",
             "--filter", "P.C>>testA", "--coverage", "-o", "r.json"],
        )


class RerunTest(unittest.TestCase):
    def test_classes_of_a_difference(self) -> None:
        p, f = ("passed", ""), ("failed", "Assertion failed")
        self.assertEqual(size_sweep.classify([f], [p], "passed"), "reproduces alone")
        self.assertEqual(size_sweep.classify([p], [p], "passed"), "load")
        self.assertEqual(size_sweep.classify([f, p], [p, p], "passed"), "reproduces alone")
        self.assertEqual(size_sweep.classify([("absent", "")], [p], "passed"), "not run alone")
        # The review of WS-K83, finding 5: runs alone that fail alike under both salts, where the
        # sweep's baseline passed, are not load.
        self.assertEqual(size_sweep.classify([f, f], [f, f], "passed"), "context")
        self.assertEqual(size_sweep.classify([p, p], [p, p], "skipped"), "context")

    def test_each_difference_runs_alone_under_its_salt_and_its_baselines(self) -> None:
        """Salt 1 fails ``T>>a`` in the suite and alone: it reproduces; salt 2 fails ``T>>b`` in
        the suite only: load. Each image is built again, each test runs alone under it with its
        name as the only filter, and the corpus and the image go afterwards."""
        import argparse
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "src").mkdir()
            out = root / "out"
            records = []
            for salt, a, b in [("default", "passed", "passed"), ("1", "error", "passed"),
                               ("2", "passed", "error")]:
                d = out / salt / "base"
                d.mkdir(parents=True)
                (d / "suite-ref.outcomes.json").write_text(json.dumps({"T>>a": a, "T>>b": b}))
                legs = {"suite-ref": {"status": 1, "counts": {"error": 1, "passed": 1}}}
                records.append({"salt": salt, "point": "base", "legs": legs})
            args = argparse.Namespace(
                out=out, corpus=root / "src", manytalk="mt", methods=0, leg_limit=1, workers=4,
                timeout=0, filter=None, jobs=2, repeat=2,
            )
            commands = []

            def fake(argv, log, limit):
                commands.append(argv)
                log.write_text("")
                if argv[1] == "build":
                    Path(argv[argv.index("-o") + 1]).write_bytes(b"image")
                    salt = argv[argv.index("--salt") + 1] if "--salt" in argv else "default"
                    (log.parent / "salt").write_text(salt)
                    return {"status": 0, "seconds": 0.1}
                test = argv[argv.index("--filter") + 1]
                salt = (Path(argv[argv.index("--image") + 1]).parent / "salt").read_text()
                status = "error" if (salt, test) == ("1", "T>>a") else "passed"
                results = Path(argv[argv.index("-o") + 1])
                results.write_text(json.dumps({"results": [
                    {"test": test, "status": status, "message": "order" if status != "passed"
                     else ""}]}))
                return {"status": 0, "seconds": 0.1}

            with mock.patch.object(size_sweep, "run_timed", fake):
                found = size_sweep.reruns(args, records)
            self.assertEqual(
                [(d["salt"], d["test"], d["class"]) for d in found],
                [("1", "T>>a", "reproduces alone"), ("2", "T>>b", "load")],
            )
            self.assertEqual(found[0]["alone"], [("error", "order")] * 2)
            self.assertEqual(found[0]["baseline_alone"], [("passed", "")] * 2)
            # Three images (default, 1, 2), four tests alone twice each.
            self.assertEqual(sum(1 for c in commands if c[1] == "build"), 3)
            self.assertEqual(sum(1 for c in commands if c[1] == "test"), 8)
            for c in commands:
                if c[1] == "test":
                    self.assertEqual(c.count("--filter"), 1)
            for salt in ["default", "1", "2"]:
                self.assertFalse((out / salt / "base" / "rerun" / "corpus").exists())
                self.assertFalse((out / salt / "base" / "rerun" / "image.mtimage").exists())
            lines = size_sweep.rerun_lines(found)
            self.assertEqual(lines[0], "Reruns alone: 2")
            self.assertIn("reproduces alone", lines[1])
            self.assertIn("error: order", lines[2])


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

    def test_resume_keeps_a_finished_point(self) -> None:
        """--resume takes a point whose point.json holds every leg asked for as it is (a sweep a
        hold interrupted goes on); a point that lacks a leg runs again."""
        import argparse
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            work = root / "out" / "7" / "base"
            work.mkdir(parents=True)
            done = {"salt": "7", "point": "base", "legs": {
                "suite-ref": {"status": 0, "counts": {"passed": 3}},
                "suite-par-jit-on": {"status": 1, "counts": {"failed": 1, "passed": 2}}}}
            (work / "point.json").write_text(json.dumps(done))
            args = argparse.Namespace(
                out=root / "out", legs=["suite-ref"], resume=True, corpus=root / "none",
                manytalk="mt", methods=0, leg_limit=1, keep=False,
            )

            def never(argv, log, limit):
                raise AssertionError("a finished point ran again")

            with mock.patch.object(size_sweep, "run_timed", never):
                self.assertEqual(size_sweep.run_point(args, "7", "base"), done)
                args.legs = ["suite-ref", "suite-par-jit-on"]
                self.assertEqual(size_sweep.run_point(args, "7", "base"), done)
            # The review of WS-K83, finding 2: a leg that is there but did not run to its end
            # (killed by an interrupt or a hold: no status; a crash; no outcome) runs again.
            for leg in [{"status": None, "counts": {}}, {"status": -2, "counts": {}},
                        {"status": 134, "counts": {"passed": 1}}, {"status": 0, "counts": {}}]:
                done["legs"]["suite-par-jit-on"] = leg
                (work / "point.json").write_text(json.dumps(done))
                with mock.patch.object(size_sweep, "run_timed", never):
                    with self.assertRaises(Exception):
                        size_sweep.run_point(args, "7", "base")
                work.mkdir(parents=True, exist_ok=True)


# A stand-in for manytalk (the review of WS-K83): `build` writes the salt into the image (a build
# under the salt in FAIL_BUILD exits 1), `run` answers, `test` writes a results file of two tests,
# T>>a and T>>b. The plan file beside the stand-in says what each salt's runs do: "crash" exits
# 134 before the suite writes its results, "fail" lists tests that fail in the suite, "alone"
# tests that fail alone (a run with --filter), "partial" tests the suite leaves out of its results
# while it still exits 1.
STANDIN = r"""#!/usr/bin/env python3
import json, sys
from pathlib import Path
argv = sys.argv[1:]
plan = json.loads((Path(sys.argv[0]).parent / "plan.json").read_text())
def opt(name):
    return argv[argv.index(name) + 1] if name in argv else None
if argv[0] == "build":
    salt = opt("--salt") or "default"
    if salt in plan.get("fail_build", []):
        sys.exit(1)
    Path(opt("-o")).write_text(salt)
    print("x.mtimage: 100 bytes (10 heap words, 1 objects allocated), 1 classes, 1 methods, "
          "1 symbols, 1 globals; built in 0.1 s")
    sys.exit(0)
if argv[0] == "run":
    sys.exit(0)
salt = Path(opt("--image")).read_text()
mine = plan.get(salt, {})
alone = opt("--filter")
if mine.get("crash") and not alone:
    sys.exit(134)
failing = mine.get("alone" if alone else "fail", [])
tests = [t for t in ["T>>a", "T>>b"] if alone is None or alone in t]
results = [{"test": t, "status": "failed" if t in failing else "passed",
            "message": "differs" if t in failing else ""} for t in tests
           if alone or t not in mine.get("partial", [])]
Path(opt("-o")).write_text(json.dumps({"results": results}))
partial = not alone and mine.get("partial")
sys.exit(1 if partial or any(r["status"] == "failed" for r in results) else 0)
"""


@unittest.skipIf(os.name == "nt", "a stand-in script runs by its #! line, which Windows ignores")
class StandInTest(unittest.TestCase):
    """``run``, ``rerun`` and ``report`` end to end over a stand-in binary (the review of WS-K83:
    a leg's own failure, a point without legs, a stale ``reruns.json``, tests failing alone)."""

    def sweep(self, root: Path, plan: dict, *extra: str) -> tuple[int, str]:
        (root / "plan.json").write_text(json.dumps(plan))
        standin = root / "manytalk"
        standin.write_text(STANDIN.replace("#!/usr/bin/env python3", f"#!{sys.executable}", 1))
        standin.chmod(standin.stat().st_mode | stat.S_IXUSR)
        (root / "corpus").mkdir(exist_ok=True)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = size_sweep.main([
                "run", "--manytalk", str(standin), "--corpus", str(root / "corpus"),
                "--out", str(root / "out"), "--points", "base", "--legs", "suite-ref",
                "--salts", "default,1,2", *extra,
            ])
        return code, out.getvalue()

    def report(self, root: Path) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = size_sweep.main(["report", str(root / "out")])
        return code, out.getvalue()

    def test_a_clean_sweep_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            code, out = self.sweep(Path(tmp), {}, "--rerun")
            self.assertEqual(code, 0, out)
            self.assertIn("Legs that failed as runs: 0", out)
            self.assertIn("Reruns alone: 0", out)

    def test_a_leg_that_crashes_fails_the_run_with_or_without_rerun(self) -> None:
        """Finding 1 (blocking): salt 1's leg exits 134 without results. Its tests are absent,
        not moved: one ``(the leg)`` difference, nothing rerun alone, exit 1 either way."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = {"1": {"crash": True}}
            code, out = self.sweep(root, plan)
            self.assertEqual(code, 1, out)
            self.assertIn("- 1 base suite-ref: exit 134", out)
            self.assertIn("1 base suite-ref: (the leg) exit 0 -> exit 134", out)
            self.assertNotIn("T>>a passed -> absent", out)
            code, out = self.sweep(root, plan, "--rerun")
            self.assertEqual(code, 1, out)
            self.assertIn("Reruns alone: 0", out)
            self.assertEqual(self.report(root)[0], 1)

    def test_a_point_without_legs_fails_the_run(self) -> None:
        """Finding 3: salt 2's build fails, so the point ran no leg: exit 1, named."""
        with tempfile.TemporaryDirectory() as tmp:
            code, out = self.sweep(Path(tmp), {"fail_build": ["2"]}, "--rerun")
            self.assertEqual(code, 1, out)
            self.assertIn("- 2 base (the point): its build: exit 1", out)

    def test_tests_failing_alone_alike_are_not_load(self) -> None:
        """Finding 5: under salt 1 ``T>>a`` fails in the suite; alone it fails under salt 1 and
        under the default alike, where the default passed it in the suite: ``context``, exit 1.
        Under salt 2 ``T>>b`` fails in the suite only: ``load``. Salt 1's ``T>>b``, failing
        alone under salt 1 only, ``reproduces alone``."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = {"default": {"alone": ["T>>a"]}, "1": {"fail": ["T>>a", "T>>b"],
                    "alone": ["T>>a", "T>>b"]}, "2": {"fail": ["T>>b"]}}
            code, out = self.sweep(root, plan, "--rerun")
            self.assertEqual(code, 1, out)
            self.assertIn("1 base suite-ref: T>>a passed -> failed; alone failed (baseline default "
                          "base: failed): context", out)
            self.assertIn("1 base suite-ref: T>>b passed -> failed; alone failed (baseline default "
                          "base: passed): reproduces alone", out)
            self.assertIn("2 base suite-ref: T>>b passed -> failed; alone passed (baseline default "
                          "base: passed): load", out)
            self.assertEqual(self.report(root)[0], 1)

    def test_load_alone_passes_and_a_new_run_drops_the_old_reruns(self) -> None:
        """Only load: exit 0, and ``report`` agrees. Finding 4: a later run drops the earlier
        run's ``reruns.json``, and ``report`` ignores one that does not hold the differences."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            code, out = self.sweep(root, {"2": {"fail": ["T>>b"]}}, "--rerun")
            self.assertEqual(code, 0, out)
            self.assertEqual(self.report(root)[0], 0)
            self.assertTrue((root / "out" / "reruns.json").is_file())
            code, out = self.sweep(root, {"1": {"fail": ["T>>a"]}})
            self.assertEqual(code, 1, out)
            self.assertFalse((root / "out" / "reruns.json").is_file())
            # A reruns.json of another sweep (it holds no difference of this one) is not used.
            (root / "out" / "reruns.json").write_text(json.dumps([]))
            code, out = self.report(root)
            self.assertEqual(code, 1, out)
            self.assertIn("reruns.json does not hold this sweep's differences: not used", out)

    def test_a_test_a_finished_leg_left_out_is_never_load(self) -> None:
        """The re-check's residual: salt 1's leg exits 1 but leaves ``T>>b`` out of its results.
        Alone ``T>>b`` passes under salt 1 and the default alike; it is ``missing``, not load,
        and the sweep exits 1."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            code, out = self.sweep(root, {"1": {"partial": ["T>>b"]}}, "--rerun")
            self.assertEqual(code, 1, out)
            self.assertIn("Legs that failed as runs: 0", out)
            self.assertIn("1 base suite-ref: T>>b passed -> absent; alone passed (baseline default "
                          "base: passed): missing", out)
            self.assertEqual(self.report(root)[0], 1)

    def test_leg_failures_name_every_kind(self) -> None:
        records = [
            {"salt": "1", "point": "base", "error": "RuntimeError('boom')"},
            {"salt": "2", "point": "base", "legs": {
                "a": {"status": None, "counts": {}}, "b": {"status": 2, "counts": {}},
                "c": {"status": 0, "counts": {}}, "d": {"status": 1, "counts": {"failed": 1}}}},
        ]
        found = size_sweep.leg_failures(records, ["a", "b", "c", "d", "e"])
        self.assertEqual(
            [(f["salt"], f["leg"], f["why"]) for f in found],
            [("1", "(the point)", "RuntimeError('boom')"), ("2", "a", "its limit reached"),
             ("2", "b", "exit 2"), ("2", "c", "no outcome in its results file"),
             ("2", "e", "not run")],
        )


if __name__ == "__main__":
    unittest.main()
