"""Tests for tools/level0_diff.py, restricted Level 0's differential check across sessions (ADR-022
F.2-F.4, K.4; slice WS-D8.2): over the fixture tools/tests/fixtures/level0_diff — an oracle's
results file and a flagged run's with seeded disagreements, which the check must catch, and a
flagged soak that agrees — the outcome rules (the seed prefix dropped, the flag's and the build's
skips not binding, a test the oracle never ran reported), the pass traces of the listed scripted
tests flag on against off with the level0 names left out (and only between single-seed runs of one
seed), the required passes; the workloads and tests commands over stand-in manytalk binaries,
one of them answering a different digest under the flag for one seed, and since slice WS-D9.2 their
broad form (ADR-028 K.3); the trace check over hand-written logs (K.2); and the committed list,
conformance/level0-trace-tests.toml, naming tests the corpus defines. Since slice WS-J1c the JIT's
differential (ADR-036 B.8): --complete-pair's every test run and --jit-stats' counts, the workloads'
jit form and the rows command over stand-ins (no form under --reference, a run that compiled
nothing reported, each configuration's settings and no other), the rows' loops platform_costs'
verbatim, and scripts/check.sh's soak selection the stage-6 gate's. Since slice WS-J3b3 the
attempts' (ADR-036 D.3): the rows inside an attempt, their loops the rows', each run with the JIT on
entering code compiled for attempts, a seeded wrong answer of the aborted attempt's caught, and
check.sh asking each of its four suites' runs for `attempt_entries`."""

from __future__ import annotations

import functools
import json
import os
import re
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO, ToolCase

import conformance_sync
import level0_diff
from test_stage7_gate import filters_of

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

    def test_a_test_the_forms_skip_is_not_required_to_pass(self):
        # ADR-028 N.1 (slice WS-D9.2): a Level0WorkloadTest leg flagged broad skips under --level0
        # with "needs manytalk --level0=broad …"; --require-passing does not count it there.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            entries = [{"test": "Conformance-LevelZero.Level0WorkloadTest>>testRestricted", "status": "passed"},
                       {"test": "Conformance-LevelZero.Level0WorkloadTest>>testBroad", "status": "skipped",
                        "message": "needs manytalk --level0=broad (ADR-028 A.2, N.1)"}]
            for name in ("oracle", "flagged"):
                (root / f"{name}.json").write_text(json.dumps({"version": 1, "run": {"mode": "reference", "seed": 1},
                                                               "results": entries}), encoding="utf-8")
            code, out, _ = run("results", "--require-passing", "Level0WorkloadTest",
                               "--pair", str(root / "oracle.json"), str(root / "flagged.json"))
            self.assertEqual(code, 0, out)
            self.assertIn("1 flagged result(s) of tests matching 'Level0WorkloadTest' checked to pass", out)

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

    def test_the_end_of_a_turn_that_began_before_the_test_is_left_out(self):
        # A redefined global is told to the image's own actor, whose turn may outlive the test that did it.
        trace = level0_diff.program_trace
        self.assertEqual(trace(["childAccepted", "actorTurnEnded", "atomicEntered"]), ["childAccepted", "atomicEntered"])
        own = ["actorTurnStarted", "a", "actorTurnEnded", "b"]
        self.assertEqual(trace(own), own)
        self.assertEqual(trace(["actorTurnEnded", *own]), own)
        self.assertEqual(trace([*own, "actorTurnEnded"]), own)
        self.assertEqual(level0_diff.parse_workload_line("noise\n'0 3 2 #(1 ''a'' 2)'\n"), (0, 3, 2, "#(1 'a' 2)"))
        self.assertIsNone(level0_diff.parse_workload_line("'0 3 #(1 2)'\n"), "since WS-D9.2 four fields")
        self.assertIsNone(level0_diff.parse_workload_line("#(1 2)\n"))
        self.assertIsNone(level0_diff.parse_workload_line(""))


class JitPairingTests(unittest.TestCase):
    """Slice WS-J1c (ADR-036 B.8): the pairing's two additions for the JIT's differential."""

    def write(self, root: Path, name: str, tests: list[str]) -> Path:
        path = root / f"{name}.json"
        entries = [{"test": t, "status": "passed"} for t in tests]
        path.write_text(json.dumps({"version": 1, "run": {"mode": "parallel", "seed": 1}, "results": entries}),
                        encoding="utf-8", newline="\n")
        return path

    def test_a_complete_pair_names_the_tests_the_flagged_run_never_ran(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tests = [f"P.C>>test{k}" for k in range(8)]
            oracle, whole, part = (self.write(root, "oracle", tests), self.write(root, "whole", tests),
                                   self.write(root, "part", tests[:1]))
            code, out, _ = run("results", "--complete-pair", str(oracle), str(whole))
            self.assertEqual(code, 0, out)
            # As a plain pair a part agrees; as a complete pair its seven missing tests are one
            # disagreement naming five of them.
            self.assertEqual(run("results", "--pair", str(oracle), str(part))[0], 0)
            code, out, _ = run("results", "--complete-pair", str(oracle), str(part))
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("7 test(s) of the oracle", found[0])
            self.assertIn("P.C>>test1, P.C>>test2, P.C>>test3, P.C>>test4, P.C>>test5 and 2 more", found[0])
            # Several files on the flagged side count together.
            rest = self.write(root, "rest", tests[1:])
            self.assertEqual(run("results", "--complete-pair", str(oracle), f"{part},{rest}")[0], 0)

    def test_the_jit_stats_must_count_compiled_code_run(self):
        # The review of ee8c30a9, finding 1: compiled methods alone prove nothing; a run must enter
        # compiled code (entries), and a setting it claims must move its count (--jit-count).
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            oracle = self.write(root, "oracle", ["P.C>>testA"])
            stats = {name: root / f"{name}.stats" for name in ("good", "idle", "interp", "empty", "stress", "lost")}
            prefix = "jit-stats: test --image k --jit on --eval 3 + 4: "
            stats["good"].write_text(prefix + "compiled=18910 refused=0 entries=6467208 flushes=1\n", encoding="utf-8")
            stats["idle"].write_text(prefix + "compiled=0 refused=0 entries=0\n", encoding="utf-8")
            stats["interp"].write_text(prefix + "compiled=4108 refused=0 entries=0 entered=0\n", encoding="utf-8")
            stats["empty"].write_text("", encoding="utf-8")
            stats["stress"].write_text(prefix + "compiled=5249896 entries=3742154659 flushes=28033 exit_stress=3739287577\n",
                                       encoding="utf-8")
            stats["lost"].write_text(prefix + "compiled=18705 entries=6467208 flushes=2 exit_stress=0\n", encoding="utf-8")
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-stats", str(stats["good"]),
                               "--jit-stats", str(stats["stress"]), "--jit-count", str(stats["stress"]), "flushes", "1000",
                               "--jit-count", str(stats["stress"]), "exit_stress", "1")
            self.assertEqual(code, 0, out)
            self.assertIn("compiled=18 910 (at least 1)", out)
            self.assertIn("flushes=28 033 (at least 1000)", out)
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-stats",
                               f"{stats['good']},{stats['idle']}", "--jit-stats", str(stats["interp"]),
                               "--jit-stats", str(stats["empty"]), "--jit-stats", str(root / "absent.stats"),
                               "--jit-count", str(stats["lost"]), "flushes", "1000",
                               "--jit-count", str(stats["lost"]), "exit_stress", "1")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 7, out)
            self.assertIn("idle.stats: compiled=0, under the 1 the run claims: it ran no compiled code", found[0])
            self.assertIn("idle.stats: entries=0", found[1])
            self.assertIn("interp.stats: entries=0, under the 1 the run claims", found[2])
            self.assertIn("no jit-stats line", found[3])
            self.assertIn("no JIT counts to read", found[4])
            self.assertIn("lost.stats: flushes=2, under the 1000 the run claims: a setting it claims did not take effect",
                          found[5])
            self.assertIn("lost.stats: exit_stress=0", found[6])
            self.assertEqual(run("results", "--pair", str(oracle), str(oracle), "--jit-count", str(stats["good"]),
                                 "flushes", "0")[0], 2)
            # The re-review of ae6551b6: the exit stress's reach, its exits against the entries.
            code, out, _ = run("results", "--pair", str(oracle), str(oracle),
                               "--jit-ratio", str(stats["stress"]), "exit_stress", "entries", "0.9",
                               "--jit-ratio", str(stats["lost"]), "exit_stress", "entries", "0.9")
            self.assertEqual(code, 1, out)
            self.assertIn("exit_stress/entries = 0.99923 (at least 0.9)", out)
            self.assertEqual(len(disagreements(out)), 1, out)
            self.assertIn("lost.stats: exit_stress=0 under 0.9 x entries=6467208", disagreements(out)[0])
            self.assertEqual(run("results", "--pair", str(oracle), str(oracle), "--jit-ratio", str(stats["stress"]),
                                 "exit_stress", "entries", "2")[0], 2)
        self.assertEqual(level0_diff.jit_counts("noise\njit-stats: run a=9: compiled=3 entries=2\njit-stats: c\n"),
                         [{"compiled": 3, "entries": 2}, {}])
        self.assertEqual(level0_diff.ignored_settings("x\nmanytalk: MANYTALK_JIT_CODE_BUDGET ignored: `1MB`\n"),
                         ["MANYTALK_JIT_CODE_BUDGET"])
        # None of --pair, --complete-pair and --selected-pair: invalid input.
        self.assertEqual(run("results", "--jit-stats", "x")[0], 2)

    def test_the_gate_asks_every_suite_run_for_attempts_run_compiled(self):
        # Slice WS-J3b3 (ADR-036 D.3): a run whose attempts ran interpreted — its stats file's
        # attempt_entries 0, as a hand-edited copy of a real line here — fails the count check.sh
        # asks of each of its four suites' runs.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            oracle = self.write(root, "oracle", ["P.C>>testA"])
            line = ("jit-stats: test --image k --jit on --parallel: compiled=23576 refused=0 entries=6402514 "
                    "flushes=2 attempt_compiled=2444 attempt_entries={} helper_stores=2574\n")
            compiled, interpreted = root / "compiled.stats", root / "interpreted.stats"
            compiled.write_text(line.format(62483), encoding="utf-8")
            interpreted.write_text(line.format(62483) + line.format(0), encoding="utf-8")
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-stats", str(compiled),
                               "--jit-count", str(compiled), "attempt_entries", "1")
            self.assertEqual(code, 0, out)
            self.assertIn("attempt_entries=62 483 (at least 1)", out)
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-stats", str(interpreted),
                               "--jit-count", str(interpreted), "attempt_entries", "1")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("interpreted.stats: attempt_entries=62 483, 0, under the 1 the run claims: its attempts "
                          "ran no compiled code", found[0])
        # check.sh's pairing asks it of the parallel, verify and soak runs, each once, and since
        # slice WS-K85 of the stress run's two shards summed (a shard without a transaction suite
        # enters no attempt's code).
        text = re.sub(r"\\\n\s*", " ", (REPO / "scripts" / "check.sh").read_text(encoding="utf-8"))
        asked = re.findall(r'--jit-count "\$jit_dir/(\w+)\.stats" attempt_entries 1\b', text)
        self.assertEqual(sorted(asked), ["parallel", "soak", "verify"])
        self.assertEqual(re.findall(r'--jit-sum "([^"]+)" attempt_entries 1\b', text),
                         ["$jit_dir/stress-1.stats,$jit_dir/stress-2.stats"])

    def test_a_count_summed_over_a_suites_shards(self):
        # Slice WS-K85: --jit-sum asks the lines of several files together for a count.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            oracle = self.write(root, "oracle", ["P.C>>testA"])
            line = "jit-stats: test --jit on: compiled=9 entries=99 attempt_entries={}\n"
            one, other = root / "stress-1.stats", root / "stress-2.stats"
            one.write_text(line.format(0), encoding="utf-8")
            other.write_text(line.format(41), encoding="utf-8")
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-stats", f"{one},{other}",
                               "--jit-sum", f"{one},{other}", "attempt_entries", "1")
            self.assertEqual(code, 0, out)
            self.assertIn("attempt_entries=0, 41, summed 41 (at least 1)", out)
            other.write_text(line.format(0), encoding="utf-8")
            code, out, _ = run("results", "--pair", str(oracle), str(oracle), "--jit-sum", f"{one},{other}",
                               "attempt_entries", "1")
            self.assertEqual(code, 1, out)
            self.assertIn("summed 0, under the 1 the run claims: its attempts ran no compiled code", out)
            self.assertEqual(run("results", "--pair", str(oracle), str(oracle), "--jit-sum", str(one),
                                 "attempt_entries", "0")[0], 2)

    def test_a_selected_pair_names_the_selected_tests_the_flagged_run_never_ran(self):
        # The review of ee8c30a9: the soak's completeness, over the oracle's tests its selection
        # selects as manytalk test --filter does.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            oracle = self.write(root, "oracle", ["A.Soak>>testOne", "A.Soak>>testTwo", "B.Other>>testThree"])
            soak = self.write(root, "soak", ["A.Soak>>testOne"])
            code, out, _ = run("results", "--selected-pair", str(oracle), str(soak), "--selection", "Soak")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("1 test(s) of the oracle", found[0])
            self.assertIn("A.Soak>>testTwo", found[0])
            whole = self.write(root, "whole", ["A.Soak>>testOne", "A.Soak>>testTwo"])
            self.assertEqual(run("results", "--selected-pair", str(oracle), str(whole), "--selection", "Soak")[0], 0)
            code, out, _ = run("results", "--selected-pair", str(oracle), str(whole), "--selection", "Nothing")
            self.assertEqual(code, 1, out)
            self.assertIn("names no test of the oracle", out)
            self.assertEqual(run("results", "--selected-pair", str(oracle), str(whole))[0], 2)


class JitInputsTests(unittest.TestCase):
    """Slice WS-J1c: what the JIT's differential runs is what it says — the rows' loops
    platform_costs' (tx_costs' Plain verbatim), check.sh's soak selection the stage-6 gate's."""

    def test_the_rows_loops_are_platform_costs(self):
        bench = (REPO / "crates" / "mt-conformance" / "benches" / "platform_costs.rs").read_text(encoding="utf-8")
        # The Rust source's text as the string it compiles to: continuation lines joined, the
        # backslashes unescaped.
        flat = re.sub(r"\\\n\s*", "", bench).replace("\\\\", "\\")
        plain = re.search(r'const PLAIN: &str = "(.*?)";', flat, re.DOTALL).group(1)
        for name, doit in level0_diff.JIT_ROWS.items():
            if name.startswith("attempt-"):
                continue  # their loops are the rows' (the next test)
            body = re.search(r"do: \[ :i \| (.*?) \]\. \(", doit).group(1)
            check = re.search(r"\]\. \((.*)\) ifFalse:", doit).group(1)
            if name == "Plain":
                self.assertIn(f"do: [ :i | {body} ]", plain)
                continue
            if name == "block":
                # WS-J0A's row, in the bench's form but not among its rows.
                self.assertEqual(body, "x := b value: i")
                continue
            # A timed_loop row's body and check are string arguments; garbage's are in its format!.
            for text in (body, check):
                self.assertTrue(f'"{text}"' in flat or f"do: [ :i | {text} ]" in flat or f"({text})" in flat,
                                f"{name}: {text!r} is not platform_costs'")

    def test_the_attempt_rows_are_the_rows_loops_inside_an_attempt(self):
        # Slice WS-J3b3: three rows in WS-J0A's form — the row's temporaries, setup, loop, check and
        # state inside one `Transaction atomic:` —, and Plain's loop over objects made before an
        # attempt that commits and one that aborts, its state then the one before the attempt.
        rows = level0_diff.JIT_ROWS
        self.assertEqual(sorted(n for n in rows if n.startswith("attempt-")),
                         ["attempt-Plain", "attempt-SmallInteger", "attempt-abort", "attempt-loop", "attempt-older"])
        for name in ("Plain", "loop", "SmallInteger"):
            body = re.search(r"do: \[ :i \| (.*?) \]\. \(", rows[name]).group(1)
            check = re.search(r"\]\. \((.*)\) ifFalse:", rows[name]).group(1)
            temps = re.match(r"\| n (.*?) \|", rows[name]).group(1)
            inside = rows[f"attempt-{name}"]
            self.assertTrue(inside.startswith(f"| n | n := {{n}}. Transaction atomic: [ | {temps} | "), inside)
            self.assertIn(f"1 to: n do: [ :i | {body} ]. ({check}) ifFalse: [ Error signal: ", inside)
            self.assertTrue(inside.endswith(" ]"), inside)
        plain = re.search(r"do: \[ :i \| (.*?) \]\. \(", rows["Plain"]).group(1)
        for name in ("attempt-older", "attempt-abort"):
            made, attempt = rows[name].split("Transaction atomic: [ ", 1)
            self.assertIn("a := Array new: 100. oc := OrderedCollection new. m := 0.", made)
            self.assertTrue(attempt.startswith(f"1 to: n do: [ :i | {plain} ]. "), attempt)
        self.assertIn("on: ZeroDivide do: [ :e | e return: #aborted ]", rows["attempt-abort"])
        self.assertIn("r = #aborted and: [ m = 0 ]", rows["attempt-abort"])

    def test_check_sh_soaks_the_stage6_selection(self):
        self.assertEqual(filters_of("jit_soak_filters", REPO / "scripts" / "check.sh"),
                         filters_of("soak_filters", REPO / "scripts" / "stage6-gate.sh"))


class CommittedTraceListTests(unittest.TestCase):
    def test_the_committed_list_names_scripted_tests_the_corpus_defines(self):
        names = level0_diff.load_trace_tests(level0_diff.TRACE_TESTS)
        self.assertGreaterEqual(len(names), 20)
        self.assertEqual([n for n in names if n not in corpus_tests()], [])
        # No test of Conformance-LevelZero: they skip without the flag, so no trace there to compare.
        self.assertFalse([n for n in names if n.startswith("Conformance-LevelZero.")])


# A stand-in manytalk for the workloads command: `run ... --eval PROGRAM` answers the printString
# of 'candidates attempted segments digest' — no candidate and no attempt without the flag, segments
# under --level0=broad alone (unless NOSEGMENT) —, and under --level0 at seed 3 (--reference) a
# digest one character off, the seeded disagreement.
WORKLOAD_STANDIN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import os, re, sys
    args = sys.argv[1:]
    program = args[args.index("--eval") + 1]
    seed = re.search(r"seed: (\\d+)", program).group(1)
    flagged = any(a.startswith("--level0") for a in args)
    broad = "--level0=broad" in args
    mode = "VACUOUS" if "VACUOUS" in program else ""
    digest = f"#(#numeric {seed} 'x')"
    if "--level0" in args and seed == "3" and "--reference" in args and "AGREE" not in program:
        digest = f"#(#numeric {seed} 'y')"
    candidates = (5 if flagged else 0)
    attempted = (0 if mode else 2) if flagged else 0
    segments = 3 if broad and "NOSEGMENT" not in program else 0
    # Since slice WS-J1c: --jit on, refused under the reference executor (B.8), writes its counts
    # (nothing compiled when the program says INTERPRETED) and at seed 5 on one worker answers a
    # digest one character off, the JIT's seeded disagreement.
    if "--jit" in args:
        if "--reference" in args or ("--parallel" not in args and "--workers" not in args):
            sys.exit(2)
        compiled = 0 if "INTERPRETED" in program else 7
        entries = 0 if "INTERPRETED" in program or "NOENTRY" in program else 3
        if "IGNORED" in program:
            print("manytalk: MANYTALK_JIT_CODE_BUDGET ignored: `1MB` is no size", file=sys.stderr)
        with open(os.environ["MANYTALK_JIT_STATS"], "a") as f:
            f.write(f"jit-stats: run: compiled={compiled} refused=0 entries={entries}\\n")
        if seed == "5" and "--workers" in args and "AGREE" not in program:
            digest = f"#(#numeric {seed} 'z')"
    text = f"{candidates} {attempted} {segments} {digest}"
    print("'" + text.replace("'", "''") + "'")
''')

# A stand-in manytalk for the rows command (slice WS-J1c): `run ... --eval DOIT` answers a final
# state taken from the doit's text; with the JIT on it writes its counts (nothing entered under
# NOJIT_ROWS, no flush under NOFLUSH_ROWS) and, under the exit stress, answers Plain's state one element longer, the seeded
# disagreement; a run whose MANYTALK_ settings are not its configuration's alone exits 3, so that a
# run inheriting another's settings shows. Since slice WS-J3b3 a doit with an attempt counts its
# entries into code compiled for attempts (none under NOATTEMPT_ROWS: attempts run interpreted),
# and under SEED_ABORT_ROWS the aborted attempt's row answers, on the default worker count, the
# state its stores left — an inline store without its undo entry —, the seeded wrong answer.
ROWS_STANDIN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import os, sys
    args = sys.argv[1:]
    doit = args[args.index("--eval") + 1]
    jit = "--jit" in args
    names = ("MANYTALK_JIT", "MANYTALK_JIT_STRESS", "MANYTALK_JIT_CODE_BUDGET", "MANYTALK_GC_STRESS",
             "MANYTALK_GC_FROZEN_CODE")
    settings = {k: v for k, v in os.environ.items() if k in names}
    if not jit:
        allowed = {}
    elif "--gc-frozen-code" in args:
        allowed = {"MANYTALK_GC_STRESS": "1000"}
    elif set(settings) <= {"MANYTALK_JIT_STRESS", "MANYTALK_JIT_CODE_BUDGET"} and len(settings) <= 1:
        allowed = settings
    else:
        allowed = None
    if settings != allowed or (jit and "--reference" in args):
        sys.exit(3)
    if jit:
        # NOJIT_ROWS: methods compiled and never entered (the review's seed "interp"); the exit
        # stress counts its exits; under a budget the rows with sends flush, unless NOFLUSH_ROWS.
        entries = 0 if os.environ.get("NOJIT_ROWS") else 5
        stress = (1 if os.environ.get("LOWREACH_ROWS") else entries) if settings.get("MANYTALK_JIT_STRESS") == "exit" else 0
        sends = any(word in doit for word in ("yourself", "addLast:", "value:", "basicNew", "new:"))
        flushes = 2 if "MANYTALK_JIT_CODE_BUDGET" in settings and sends and not os.environ.get("NOFLUSH_ROWS") else 0
        allocates = any(word in doit for word in ("basicNew", "new:", "1.5", "addLast:"))
        forced = 3 if "MANYTALK_GC_STRESS" in settings and allocates and not os.environ.get("NOGC_ROWS") else 0
        attempts = entries if "Transaction atomic:" in doit and not os.environ.get("NOATTEMPT_ROWS") else 0
        with open(os.environ["MANYTALK_JIT_STATS"], "a") as f:
            f.write(f"jit-stats: run: compiled=11 entries={entries} exit_stress={stress} flushes={flushes} "
                    f"gc_stress={forced} attempt_entries={attempts}\\n")
    state = "#(" + doit.split("[ :i | ")[1][:20] + ")"
    if jit and settings.get("MANYTALK_JIT_STRESS") == "exit" and "oc addLast:" in doit and "Transaction" not in doit:
        state = state.replace(")", " 1)")
    if jit and "--parallel" in args and "on: ZeroDivide" in doit and os.environ.get("SEED_ABORT_ROWS"):
        state = "#(20000 #aborted 20000 #(20000 19901))"
    print(state)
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

    def test_the_broad_form_runs_beside_the_restricted_and_needs_segments(self):
        # ADR-028 K.3 (slice WS-D9.2): --form broad runs the flagged configurations under
        # --level0=broad, each against the same oracle, and a broad run that opened no segment is
        # vacuous; --form restricted alone is the default, the stage-7 gate's comparison.
        with tempfile.TemporaryDirectory() as tmp:
            manytalk = self.standin(Path(tmp), WORKLOAD_STANDIN)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..2", "--form", "broad")
            self.assertEqual(code, 0, out)
            self.assertIn("8 run(s)", out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "3..3", "--form", "broad",
                               "--form", "restricted")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("under reference --level0 differs", found[0])
            self.assertIn("7 run(s)", out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..1", "--form", "broad",
                               "--expression", "(Level0Workload seed: {seed}) digest \"NOSEGMENT\"")
            self.assertEqual(code, 1, out)
            self.assertTrue(all("no segment was opened" in d for d in disagreements(out)), out)
            self.assertEqual(len(disagreements(out)), 3, out)

    def test_the_jit_form_runs_under_the_parallel_executor_alone_and_needs_compiled_code(self):
        # ADR-036 B.8, D.4 (b) (slice WS-J1c): --form jit runs --workers 1 --jit on and --parallel
        # --jit on against the oracle, never --reference --jit on (the stand-in exits 2 there, as
        # the binary's usage error), asks no attempt, and reports a run whose JIT compiled nothing.
        with tempfile.TemporaryDirectory() as tmp:
            manytalk = self.standin(Path(tmp), WORKLOAD_STANDIN)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "4..5", "--form", "jit")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("workload seed 5: the digest under --workers 1 --jit on differs from the oracle's", found[0])
            self.assertIn("6 run(s)", out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "4..5", "--form", "jit",
                               "--expression", "(Level0Workload seed: {seed}) digest \"AGREE\"")
            self.assertEqual(code, 0, out)
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..1", "--form", "jit",
                               "--expression", "(Level0Workload seed: {seed}) digest \"INTERPRETED\"")
            self.assertEqual(code, 1, out)
            self.assertEqual(len(disagreements(out)), 2, out)
            self.assertTrue(all("compiled, entries not above 0" in d for d in disagreements(out)), out)
            # The review of ee8c30a9: methods compiled and never entered, and a setting ignored.
            code, out, _ = run("workloads", "--manytalk", str(manytalk), "--seeds", "1..1", "--form", "jit",
                               "--expression", "(Level0Workload seed: {seed}) digest \"NOENTRY IGNORED\"")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len([d for d in found if "entries not above 0" in d]), 2, out)
            self.assertEqual(len([d for d in found if "the binary ignored MANYTALK_JIT_CODE_BUDGET" in d]), 2, out)

    def test_runs_at_once_report_as_one_at_a_time(self):
        # Slice WS-K85: --jobs N runs the workloads' and the rows' runs N at once, each with a stats
        # file of its own; the report — every line, the disagreements in the seeds' and the rows'
        # order — is the one at --jobs 1.
        with tempfile.TemporaryDirectory() as tmp:
            workloads = self.standin(Path(tmp), WORKLOAD_STANDIN)
            (Path(tmp) / "rows").mkdir()
            rows = self.standin(Path(tmp) / "rows", ROWS_STANDIN)
            for argv in (("workloads", "--manytalk", str(workloads), "--seeds", "1..6"),
                         ("workloads", "--manytalk", str(workloads), "--seeds", "4..6", "--form", "jit"),
                         ("rows", "--manytalk", str(rows), "--iterations", "300")):
                with self.subTest(argv=argv[0:1] + argv[3:]):
                    one = run(*argv)
                    several = run(*argv, "--jobs", "4")
                    self.assertEqual(one[0], 1, one[1])
                    self.assertEqual(several[:2], one[:2])
            self.assertEqual(run("workloads", "--manytalk", str(workloads), "--jobs", "0")[0], 2)

    def test_the_pool_hands_each_answer_over_as_it_is_asked_for(self):
        # The review of WS-K85: the pool collected every run before the first report, so a gate lost
        # its DISAGREEMENT lines as they came, and on a kill the ones found so far. At 1 job each call
        # is made when its answer is asked for; at N the answers come in the calls' order, and a
        # caller that stops asking leaves the calls not yet started uncalled.
        made: list[int] = []
        answers = level0_diff.in_pool(1, [lambda i=i: made.append(i) or i for i in range(3)])
        self.assertEqual(made, [])
        self.assertEqual(next(answers), 0)
        self.assertEqual(made, [0])
        self.assertEqual(list(answers), [1, 2])
        self.assertEqual(made, [0, 1, 2])
        self.assertEqual(list(level0_diff.in_pool(4, [lambda i=i: i * i for i in range(9)])), [i * i for i in range(9)])

        def fails():
            raise level0_diff.InputError("no answer")
        answers = level0_diff.in_pool(2, [lambda: 1, fails, lambda: 3])
        self.assertEqual(next(answers), 1)
        with self.assertRaisesRegex(level0_diff.InputError, "no answer"):
            next(answers)
        made.clear()
        answers = level0_diff.in_pool(1, [lambda i=i: made.append(i) or i for i in range(3)])
        self.assertEqual(next(answers), 0)
        answers.close()
        self.assertEqual(made, [0])

    def test_the_rows_compare_each_configuration_with_the_oracle(self):
        # Slice WS-J1c: every row under --reference and the five configurations, each with its
        # own settings alone whatever the environment holds; the seeded difference (Plain under the
        # exit stress) is the one disagreement; a run that entered no compiled code (the review's
        # seed "interp") and a budget that flushed in no row are reported.
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(
                os.environ, {"MANYTALK_JIT_STRESS": "exit", "MANYTALK_GC_STRESS": "7", "MANYTALK_JIT": "on"}):
            manytalk = self.standin(Path(tmp), ROWS_STANDIN)
            code, out, err = run("rows", "--manytalk", str(manytalk), "--iterations", "300")
            self.assertEqual(code, 1, out + err)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("row Plain: the final state under --workers 1 --jit on, MANYTALK_JIT_STRESS=exit differs",
                          found[0])
            self.assertIn(f"{(len(level0_diff.JIT_ROWS) - 1) * 5 + 5} workload run(s)", out)
            code, out, _ = run("rows", "--manytalk", str(manytalk), "--row", "loop", "--row", "block", "--row", "Array")
            self.assertEqual(code, 0, out)
            self.assertIn("row block at 20000 iterations: 5 configuration(s), every final state the oracle's", out)
            self.assertIn("the rows under --workers 1 --jit on, MANYTALK_JIT_CODE_BUDGET=16K: flushes=4 over the rows",
                          out)
            with mock.patch.dict(os.environ, {"NOJIT_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk), "--row", "send")
            self.assertEqual(code, 1, out)
            self.assertEqual(len([d for d in disagreements(out) if d.startswith("row send under")
                                  and "entries" in d]), 5, out)
            # Under 16K only the rows with sends flush: loop alone flushes nowhere; and with the
            # flush lost in every row, the configuration is reported once.
            code, out, _ = run("rows", "--manytalk", str(manytalk), "--row", "loop")
            self.assertEqual(code, 1, out)
            self.assertIn("MANYTALK_JIT_CODE_BUDGET=16K: flushes=0 over every row run", disagreements(out)[0])
            with mock.patch.dict(os.environ, {"NOFLUSH_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk))
            self.assertEqual(len([d for d in disagreements(out) if "flushes=0 over every row run" in d]), 1, out)
            # The re-review of ae6551b6: GC stress in force (its forced collections over the rows
            # that allocate), and the exit stress's reach (its exits at least 0.9 of the entries).
            self.assertIn("MANYTALK_GC_STRESS=1000: gc_stress=", out)
            with mock.patch.dict(os.environ, {"NOGC_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk))
            self.assertEqual(code, 1, out)
            self.assertEqual([d for d in disagreements(out) if "gc_stress=0 over every row run" in d][:1],
                             [d for d in disagreements(out) if "MANYTALK_GC_STRESS" in d], out)
            with mock.patch.dict(os.environ, {"LOWREACH_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk), "--row", "send", "--row", "Array")
            self.assertEqual(code, 1, out)
            self.assertEqual(len(disagreements(out)), 2, out)
            self.assertTrue(all("exit_stress=1 under 0.9 x entries=5" in d for d in disagreements(out)), out)
            self.assertEqual(run("rows", "--manytalk", str(manytalk), "--row", "nothing")[0], 2)
            self.assertEqual(run("rows", "--manytalk", str(manytalk), "--iterations", "99")[0], 2)

    def test_the_attempt_rows_need_attempts_run_compiled_and_the_restored_state(self):
        # Slice WS-J3b3 (ADR-036 D.3): every run of a row inside an attempt with the JIT on enters
        # code compiled for attempts, and the aborted attempt's row answers the oracle's restored
        # state under every configuration — the seeded wrong answer, the stores' state left on the
        # default worker count, is the one disagreement.
        attempt_rows = [name for name in level0_diff.JIT_ROWS if name.startswith("attempt-")]
        rows = [arg for name in attempt_rows for arg in ("--row", name)]
        with tempfile.TemporaryDirectory() as tmp:
            manytalk = self.standin(Path(tmp), ROWS_STANDIN)
            code, out, err = run("rows", "--manytalk", str(manytalk), *rows)
            self.assertEqual(code, 0, out + err)
            self.assertIn(f"{len(attempt_rows) * 5} workload run(s)", out)
            self.assertIn("row attempt-abort at 20000 iterations: 5 configuration(s), every final state the oracle's",
                          out)
            with mock.patch.dict(os.environ, {"SEED_ABORT_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk), *rows)
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), 1, out)
            self.assertIn("row attempt-abort: the final state under --parallel --jit on differs from the oracle's",
                          found[0])
            # Attempts run interpreted: every run of every attempt row, and no other row, is reported.
            with mock.patch.dict(os.environ, {"NOATTEMPT_ROWS": "1"}):
                code, out, _ = run("rows", "--manytalk", str(manytalk), *rows, "--row", "loop")
            self.assertEqual(code, 1, out)
            found = disagreements(out)
            self.assertEqual(len(found), len(attempt_rows) * 5, out)
            self.assertTrue(all("attempt_entries (each wanted above 0)" in d and "an attempt run interpreted" in d
                                for d in found), out)
            self.assertFalse([d for d in found if d.startswith("row loop ")], out)

    def test_the_tests_command_runs_each_form(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manytalk = self.standin(root, TESTS_STANDIN)
            code, out, err = run("tests", "--manytalk", str(manytalk), "--seed", "2", "--form", "broad",
                                 "--out", str(root / "out"))
            self.assertEqual(code, 0, out + err)
            names = sorted(p.name for p in (root / "out").glob("*.json"))
            self.assertEqual(names, ["oracle.json", "parallel-broad.json", "reference-broad.json"])
            text = (root / "out" / "reference-broad.json.args").read_text(encoding="utf-8")
            self.assertIn("--reference --level0=broad --seed 2", text)


def trace_check(text: str, *flags: str) -> tuple[int, str, str]:
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "trace.log"
        path.write_text(textwrap.dedent(text), encoding="utf-8")
        return run("trace", str(path), *flags)


class TraceCheckTests(unittest.TestCase):
    """ADR-028 K.2's checks over hand-written logs (slice WS-D9.2): a log the projection explains
    passes, and each seeded defect — a stale read, a broken program order, a repeated write, a
    retraction, a read of an undeclared location — is named."""

    GOOD = """\
        # level0-trace: test --reference --level0=broad
        1 1 init c1a.1 n0 exec
        1 2 init c2b.1 n10 exec
        2 1 read c1a.1 n0 exec
        2 2 write c1a.1 n4 release
        2 4 read c2b.1 n10 exec
        3 1 write c2b.1 n20 exec
        2 5 read c2b.1 n20 exec
        2 6 write c2b.1 n420 exec
        1 3 init c1a.1 n7 exec
        1 4 read c1a.1 n7 exec
        # level0-trace: 10 events
        """

    def test_a_log_the_projection_explains_passes(self):
        code, out, err = trace_check(self.GOOD)
        self.assertEqual(code, 0, out + err)
        self.assertIn("level0_diff: trace check passed: 10 event(s), 1 placed at releases", out)
        self.assertIn("1 command(s)", out)

    def test_every_seeded_defect_is_named(self):
        cases = {
            "2 5 read c2b.1 n10 exec": "whose latest write is n20",
            "2 3 read c2b.1 n20 exec": "program order broken",
            "2 6 write c2b.1 n20 exec": "a repeated write",
            "2 5 read c9.1 n20 exec": "which no init declared",
        }
        for line, problem in cases.items():
            seq = line.split()[1]
            text = "\n".join(line if (l.split()[:2] == ["2", seq] or (seq == "3" and l.split()[:2] == ["2", "5"]))
                             else l for l in textwrap.dedent(self.GOOD).splitlines())
            code, out, _ = trace_check(text)
            self.assertEqual(code, 1, line + "\n" + out)
            self.assertIn(problem, out, line)
            self.assertIn("level0_diff: trace check FAILED", out)
        code, out, _ = trace_check(self.GOOD + "2 7 final c2b.1 n20 exec\n")
        self.assertEqual(code, 1, out)
        self.assertIn("a retraction", out)
        code, out, _ = trace_check(self.GOOD + "2 7 final c2b.1 n420 exec\n")
        self.assertEqual(code, 0, out)

    def test_a_vacuous_or_foreign_log_is_reported(self):
        vacuous = self.GOOD.replace(" release", " exec")
        self.assertEqual(trace_check(vacuous)[0], 1)
        self.assertIn("vacuous", trace_check(vacuous)[1])
        self.assertEqual(trace_check(vacuous, "--allow-vacuous")[0], 0)
        parallel = self.GOOD + "# level0-trace: the parallel executor's accesses are not recorded (ADR-028 K.2)\n"
        code, out, _ = trace_check(parallel)
        self.assertEqual(code, 1)
        self.assertIn("the trace check runs under --reference", out)
        self.assertEqual(trace_check("1 1 init c1.1 n0 exec\n")[0], 2)
        self.assertEqual(trace_check("# level0-trace: run\n1 1 bogus c1.1 n0 exec\n")[0], 2)
        code, out, _ = trace_check("# a log without the recorder's header\n")
        self.assertEqual(code, 1)
        self.assertIn("built with --features level0-trace", out)


if __name__ == "__main__":
    unittest.main()
