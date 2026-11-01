"""Tests for tools/level0_diff.py, restricted Level 0's differential check across sessions (ADR-022
F.2-F.4, K.4; slice WS-D8.2): over the fixture tools/tests/fixtures/level0_diff — an oracle's
results file and a flagged run's with seeded disagreements, which the check must catch, and a
flagged soak that agrees — the outcome rules (the seed prefix dropped, the flag's and the build's
skips not binding, a test the oracle never ran reported), the pass traces of the listed scripted
tests flag on against off with the level0 names left out (and only between single-seed runs of one
seed), the required passes; the workloads and tests commands over stand-in manytalk binaries,
one of them answering a different digest under the flag for one seed; and the committed list,
conformance/level0-trace-tests.toml, naming tests the corpus defines."""

from __future__ import annotations

import functools
import json
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO, ToolCase

import conformance_sync
import level0_diff

FIXTURES = Path(__file__).resolve().parent / "fixtures" / "level0_diff"
ORACLE = FIXTURES / "oracle.json"
FLAGGED = FIXTURES / "flagged.json"
AGREEING = FIXTURES / "agreeing.json"
TRACES = FIXTURES / "trace-tests.toml"


def run(*argv: str) -> tuple[int, str, str]:
    return ToolCase.run_main(level0_diff.main, list(argv))


def disagreements(out: str) -> list[str]:
    return [line.removeprefix("level0_diff: DISAGREEMENT ") for line in out.splitlines()
            if line.startswith("level0_diff: DISAGREEMENT ")]


@functools.cache
def corpus_tests() -> frozenset[str]:
    """``Package.Class>>selector`` of every instance-side ``test*`` method of the corpus."""
    scan = conformance_sync.scan_corpus()
    return frozenset(m.test_id for m in scan.methods if not m.class_side and m.selector.startswith("test"))


class SeededDisagreementTests(unittest.TestCase):
    """The fixture's flagged run disagrees with the oracle in four planted places and agrees
    everywhere else; the check must name exactly the four."""

    def test_the_seeded_disagreements_are_caught_and_nothing_else(self):
        code, out, err = run("results", "--traces", "--trace-tests", str(TRACES), "--require-passing",
                             "Level0WorkloadTest", "--pair", str(ORACLE), str(FLAGGED))
        self.assertEqual(code, 1, out + err)
        found = disagreements(out)
        named = sorted({line.split(":")[0].split(" ")[0] for line in found})
        self.assertEqual(named, [
            "Conformance-LevelZero.Level0WorkloadTest>>testDigest",
            "Fixture-Scripted.ScriptedTest>>testTraceDisagrees",
            "Fixture-Seeded.SeededTest>>testFailsOnlyUnderTheFlag",
            "Fixture-Seeded.SeededTest>>testMessageDisagrees",
            "Fixture-Seeded.SeededTest>>testOutcomeDisagrees",
            "Fixture-Unknown.UnknownTest>>testTheOracleNeverRan",
        ], "\n".join(found))
        self.assertEqual(len(found), 6, "\n".join(found))
        text = "\n".join(found)
        self.assertIn("the oracle passed", text)
        self.assertIn("under the flag failed: Assertion failed", text)
        self.assertIn("the oracle failed: Expected 3 but was 4", text)
        self.assertIn("under the flag failed: Expected 3 but was 5", text)
        self.assertIn("the oracle skips it (needs manytalk --level0", text)
        self.assertIn("under the flag it error: ZeroDivide", text)
        self.assertIn("in none of the oracle's files", text)
        self.assertIn("required to pass under the flag, skipped: needs WS-L1.1, WS-L1.2 (ADR-022 L)", text)
        self.assertIn("pass trace under the flag differs from the oracle's at position 2", text)
        self.assertIn("oracle noteB noteC, under the flag noteC noteB", text)
        self.assertIn("level0_diff: differential check FAILED: 6 disagreement(s)", out)
        self.assertIn("2 trace(s)", out)

    def test_an_agreeing_soak_passes(self):
        # The soak's failures name other seeds than the oracle's one; its skips are the oracle's.
        code, out, err = run("results", "--traces", "--trace-tests", str(TRACES), "--require-passing",
                             "Level0WorkloadTest", "--pair", str(ORACLE), str(AGREEING))
        self.assertEqual(code, 0, out + err)
        self.assertEqual(disagreements(out), [])
        self.assertIn("level0_diff: differential check passed: 9 test outcome(s), 0 trace(s)", out)
        # A soak is no single-seed run: no trace is compared, and the note says why.
        self.assertIn("no traces compared", out)

    def test_a_required_test_is_named_once_however_many_files_ran_it(self):
        code, out, _ = run("results", "--require-passing", "Level0WorkloadTest", "--pair", str(ORACLE),
                           str(FLAGGED), "--pair", str(ORACLE), str(FLAGGED))
        self.assertEqual(code, 1)
        required = [d for d in disagreements(out) if "required to pass" in d]
        self.assertEqual(len(required), 1, out)
        self.assertIn("and 1 more file(s)", required[0])
        self.assertIn("2 flagged result(s) of tests matching 'Level0WorkloadTest' checked to pass", out)

    def test_without_traces_the_trace_disagreement_is_not_looked_for(self):
        code, out, _ = run("results", "--pair", str(ORACLE), str(FLAGGED))
        self.assertEqual(code, 1)
        self.assertFalse([d for d in disagreements(out) if "pass trace" in d])
        self.assertFalse([d for d in disagreements(out) if "required to pass" in d])

    def test_several_files_on_a_side_count_with_their_worst_outcome(self):
        with tempfile.TemporaryDirectory() as tmp:
            fi = Path(tmp) / "oracle-fi.json"
            data = json.loads(ORACLE.read_text(encoding="utf-8"))
            data["results"] = [{"test": "Fixture-Seeded.SeededTest>>testOutcomeDisagrees", "status": "failed",
                                "message": "[seed 1] Assertion failed", "seed": 1, "orders": []}]
            fi.write_text(json.dumps(data), encoding="utf-8", newline="\n")
            # The second oracle file's failure is the worst outcome: the flagged failure agrees now.
            code, out, _ = run("results", "--pair", f"{ORACLE},{fi}", str(FLAGGED))
        self.assertEqual(code, 1)
        self.assertFalse([d for d in disagreements(out) if "testOutcomeDisagrees" in d])

    def test_a_listed_test_without_a_trace_is_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            stripped = Path(tmp) / "flagged.json"
            data = json.loads(FLAGGED.read_text(encoding="utf-8"))
            for entry in data["results"]:
                entry.pop("checkpoints", None)
            stripped.write_text(json.dumps(data), encoding="utf-8", newline="\n")
            code, out, _ = run("results", "--traces", "--trace-tests", str(TRACES), "--pair", str(ORACLE),
                               str(stripped))
        self.assertEqual(code, 1)
        missing = [d for d in disagreements(out) if "no pass trace to compare" in d]
        self.assertEqual(len(missing), 2, out)

    def test_invalid_input_is_exit_status_2(self):
        with tempfile.TemporaryDirectory() as tmp:
            broken = Path(tmp) / "broken.json"
            broken.write_text("{not json", encoding="utf-8", newline="\n")
            self.assertEqual(run("results", "--pair", str(ORACLE), str(broken))[0], 2)
            self.assertEqual(run("results", "--pair", str(ORACLE), str(Path(tmp) / "absent.json"))[0], 2)
            listing = Path(tmp) / "list.toml"
            listing.write_text('[[group]]\nreason = ""\ntests = ["A.B>>testC"]\n', encoding="utf-8", newline="\n")
            self.assertEqual(run("results", "--traces", "--trace-tests", str(listing), "--pair", str(ORACLE),
                                 str(FLAGGED))[0], 2)
            listing.write_text('[[group]]\nreason = "r"\ntests = ["A.B>>testC", "A.B>>testC"]\n', encoding="utf-8", newline="\n")
            self.assertEqual(run("results", "--traces", "--trace-tests", str(listing), "--pair", str(ORACLE),
                                 str(FLAGGED))[0], 2)
        self.assertEqual(run("results")[0], 2)
        self.assertEqual(run("bogus")[0], 2)

    def test_the_helpers(self):
        self.assertEqual(level0_diff.without_seed("[seed 17] boom [seed 2]"), "boom [seed 2]")
        self.assertEqual(level0_diff.program_trace(["a", "level0Issued", "b", "level0Rewound"]), ["a", "b"])
        self.assertEqual(level0_diff.parse_workload_line("noise\n'0 3 #(1 ''a'' 2)'\n"), (0, 3, "#(1 'a' 2)"))
        self.assertIsNone(level0_diff.parse_workload_line("#(1 2)\n"))
        self.assertIsNone(level0_diff.parse_workload_line(""))


class CommittedTraceListTests(unittest.TestCase):
    def test_the_committed_list_names_scripted_tests_the_corpus_defines(self):
        names = level0_diff.load_trace_tests(level0_diff.TRACE_TESTS)
        self.assertGreaterEqual(len(names), 20)
        self.assertEqual([n for n in names if n not in corpus_tests()], [])
        # No test of Conformance-LevelZero: they skip without the flag, so no trace there to compare.
        self.assertFalse([n for n in names if n.startswith("Conformance-LevelZero.")])


# A stand-in manytalk for the workloads command: `run ... --eval PROGRAM` answers the printString
# of 'candidates attempted digest' — no candidate and no attempt without --level0 —, and under the
# flag at seed 3 (--reference) a digest one character off, the seeded disagreement.
WORKLOAD_STANDIN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import re, sys
    args = sys.argv[1:]
    program = args[args.index("--eval") + 1]
    seed = re.search(r"seed: (\\d+)", program).group(1)
    flagged = "--level0" in args
    mode = "VACUOUS" if "VACUOUS" in program else ""
    digest = f"#(#numeric {seed} 'x')"
    if flagged and seed == "3" and "--reference" in args and "AGREE" not in program:
        digest = f"#(#numeric {seed} 'y')"
    candidates = (5 if flagged else 0)
    attempted = (0 if mode else 2) if flagged else 0
    text = f"{candidates} {attempted} {digest}"
    print("'" + text.replace("'", "''") + "'")
''')

# A stand-in manytalk for the tests command: `test ... --coverage -o FILE` writes a results file
# whose one test passes, except under --parallel --level0, where it fails: the seeded disagreement.
TESTS_STANDIN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, sys
    args = sys.argv[1:]
    out = args[args.index("-o") + 1]
    parallel = "--parallel" in args or "--workers" in args
    flagged = "--level0" in args
    status = "failed" if parallel and flagged else "passed"
    entry = {"test": "Fixture.StandInTest>>testOne", "status": status, "seed": 1, "orders": []}
    if status == "failed":
        entry["message"] = "[seed 1] differs under the flag"
    run = {"mode": "parallel" if parallel else "reference", "seed": 1}
    json.dump({"version": 1, "run": run, "results": [entry]}, open(out, "w"))
    with open(out + ".args", "w") as f:
        f.write(" ".join(args))
    print("1 tests: 1 passed, 0 failed, 0 errors, 0 skipped (0.1 s, seed 1)")
''')


class StandInTests(unittest.TestCase):
    def standin(self, root: Path, text: str) -> Path:
        path = root / "manytalk"
        path.write_text(text.replace("#!/usr/bin/env python3", f"#!{sys.executable}", 1), encoding="utf-8", newline="\n")
        path.chmod(path.stat().st_mode | stat.S_IXUSR)
        return path

    def test_the_workloads_command_catches_the_seeded_digest(self):
        with tempfile.TemporaryDirectory() as tmp:
            manytalk = self.standin(Path(tmp), WORKLOAD_STANDIN)
            code, out, err = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..4")
            self.assertEqual(code, 1, out + err)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("workload seed 3: the digest under reference --level0 differs from the oracle's", found[0])
            # Seeds 1..4 under the oracle, --reference --level0, --workers 1 --level0, --parallel --level0.
            self.assertIn("16 run(s)", out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..4",
                               "--expression", "(Level0Workload seed: {seed}) digest \"AGREE\"")
            self.assertEqual(code, 0, out)
            self.assertIn("every digest the oracle's", out)

    def test_a_vacuous_flagged_run_and_a_bad_expression_are_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            manytalk = self.standin(Path(tmp), WORKLOAD_STANDIN)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..1", "--workers", "4",
                               "--expression", "(Level0Workload seed: {seed}) digest \"VACUOUS AGREE\"")
            self.assertEqual(code, 1)
            self.assertTrue(all("vacuous" in d for d in disagreements(out)), out)
            self.assertEqual(len(disagreements(out)), 2, out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..1", "--allow-vacuous",
                               "--expression", "(Level0Workload seed: {seed}) digest \"VACUOUS AGREE\"")
            self.assertEqual(code, 0, out)
            self.assertEqual(run("workloads", "--manytalk", str(manytalk), "--expression", "3 + 4")[0], 2)

    def test_the_tests_command_runs_three_sessions_and_compares(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manytalk = self.standin(root, TESTS_STANDIN)
            code, out, err = run("tests", "--manytalk", str(manytalk), "--image", "k.mtimage", "--filter",
                                 "StandIn", "--seed", "4", "--out", str(root / "out"))
            self.assertEqual(code, 1, out + err)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("Fixture.StandInTest>>testOne: the oracle passed", found[0])
            self.assertIn("parallel-level0.json", found[0])
            args = {name: (root / "out" / f"{name}.json.args").read_text(encoding="utf-8")
                    for name in ("oracle", "reference-level0", "parallel-level0")}
            self.assertIn("--reference --seed 4", args["oracle"])
            self.assertNotIn("--level0", args["oracle"])
            self.assertIn("--reference --level0 --seed 4", args["reference-level0"])
            self.assertIn("--parallel --level0 --seed 4", args["parallel-level0"])
            for text in args.values():
                self.assertIn("--image k.mtimage --filter StandIn", text)
            # --traces compares single-seed runs only.
            code, _, err = run("tests", "--manytalk", str(manytalk), "--seeds", "1..3", "--traces",
                               "--out", str(root / "out"))
            self.assertEqual(code, 2)
            self.assertIn("--traces compares the pass traces of single-seed runs", err)


if __name__ == "__main__":
    unittest.main()
