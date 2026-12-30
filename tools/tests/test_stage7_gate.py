"""Tests for scripts/stage7-gate.sh, the stage-7 gate as one command (ADR-022 K.4; WS-D8.2), as
test_stage6_gate.py tests the stage-6 gate: its flagged soak is the stage-6 soak's selection
verbatim — which selects every row test of stages 1 to 7, Conformance-LevelZero's included — and
its fault-injection selections are stage 6's; its package filter selects every test of
Conformance-LevelZero, the rows' tests among them; every filter selects a test the corpus defines;
every flagged run carries --level0 and writes a results file the differential check pairs with the
oracle and the ingestion reads; the steps are K.4's — the stage-6 gate inside unless
--skip-stage6, the soak's budget, the exit tests and the model check at its full bound under GC
stress, the plans of stages 7 to 2, the stage-6 count as a dry run before stage 7's —, every step
under a limit; and the script parses."""

from __future__ import annotations

import re
import shlex
import subprocess
import unittest

from helpers import BASH, REPO, check_stage_gate_parts, check_stage_gate_windows_branch

import matrixlib
import stage_plan
from test_stage6_gate import RUST_PREFIX, corpus_tests, selected

SCRIPT = REPO / "scripts" / "stage7-gate.sh"
STAGE6 = REPO / "scripts" / "stage6-gate.sh"


def script_text() -> str:
    return SCRIPT.read_text(encoding="utf-8")


def filters_of(array: str, path=SCRIPT) -> list[str]:
    """The ``--filter`` values of the bash array ``array=( ... )`` in a gate script."""
    text = path.read_text(encoding="utf-8")
    match = re.search(rf"^{array}=\((.*?)\)$", text, re.MULTILINE | re.DOTALL)
    if match is None:
        raise AssertionError(f"no {array}=( ... ) in {path}")
    words = shlex.split(match.group(1), comments=True)
    values = [b for a, b in zip(words, words[1:]) if a == "--filter"]
    if len(values) * 2 != len(words):
        raise AssertionError(f"{array} holds something besides --filter pairs: {words}")
    return values


def run_steps(text: str) -> list[tuple[str, str, str]]:
    """``(name, limit, command)`` of every run_step call, its continuation lines joined."""
    joined = re.sub(r"\s*\\\n\s*", " ", text)
    steps = []
    for line in joined.splitlines():
        match = re.match(r'^\s*run_step\s+("?[^"\s]+"?)\s+(\S+)\s+(.*)$', line)
        if match:
            steps.append((match.group(1).strip('"'), match.group(2), match.group(3)))
    return steps


def step(name: str) -> tuple[str, str]:
    found = [(limit, command) for n, limit, command in run_steps(script_text()) if n == name]
    if len(found) != 1:
        raise AssertionError(f"{len(found)} run_step calls named {name}")
    return found[0]


class Stage7GateSelectionTests(unittest.TestCase):
    def test_the_flagged_soak_is_the_stage6_soak_and_selects_every_row_test_of_stages_1_to_7(self):
        # K.4 step 3: the stage-6 soak's selection plus Conformance-LevelZero, which Conformance-
        # selects already; the two stay equal, so a suite the stage-6 soak gains is soaked flagged.
        selection = filters_of("soak_filters")
        self.assertEqual(selection, filters_of("soak_filters", STAGE6))
        reqs = matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")
        tests = sorted({t for r in reqs if 1 <= r.stage <= 7 and r.status != "withdrawn"
                        for t in r.tests if not t.startswith(RUST_PREFIX)})
        self.assertEqual([t for t in tests if not selected(t, selection)], [])
        stage7 = [t for r in reqs if r.stage == 7 for t in r.tests]
        self.assertEqual(len(stage7), 7)
        self.assertTrue(all(selected(t, selection) for t in stage7))

    def test_the_fault_injection_selections_are_stage_6s(self):
        for array in ("reference_fi_filters", "fi_soak_filters"):
            with self.subTest(array=array):
                self.assertEqual(filters_of(array), filters_of(array, STAGE6))

    def test_the_package_filter_selects_every_test_of_conformance_levelzero(self):
        selection = filters_of("level0_filters")
        package = sorted(t for t in corpus_tests() if t.startswith("Conformance-LevelZero."))
        self.assertGreaterEqual(len(package), 47)
        self.assertTrue(all(selected(t, selection) for t in package))
        self.assertFalse([t for t in corpus_tests() if selected(t, selection) and t not in package])

    def test_every_filter_selects_a_test_the_corpus_defines(self):
        for array in ("soak_filters", "reference_fi_filters", "fi_soak_filters", "level0_filters"):
            for value in filters_of(array):
                with self.subTest(array=array, filter=value):
                    self.assertTrue(any(value in t for t in corpus_tests()))


class Stage7GateScriptTests(unittest.TestCase):
    FLAGGED = ("reference-level0", "reference-fi-level0", "interleavings-level0", "gc-stress-level0",
               "soak-level0", "soak-fi-level0", "one-worker-level0", "gc-stress-parallel-level0")

    def test_every_flagged_run_carries_the_flag_and_is_compared_and_ingested(self):
        text = script_text()
        _, differential = step("differential")
        _, gate = step("gate-stage7")
        results = re.search(r"^results=\((.*?)\)$", text, re.MULTILINE | re.DOTALL).group(1)
        for name in self.FLAGGED:
            with self.subTest(step=name):
                _, command = step(name)
                self.assertIn("--level0", command)
                self.assertIn("--coverage -o", command)
                written = re.search(r'-o "\$out/([^"]+)"', command).group(1)
                self.assertRegex(differential, rf'--pair "\$oracle(_fi)?" "\$out/{re.escape(written)}"')
                self.assertIn(f'"$out/{written}"', results)
        self.assertIn('"${results[@]}"', gate)
        # The oracle is the stage-6 gate's reference runs without the flag (A.2, F.2), the plain
        # build's and, for the fault-injection runs, the fault-injection build's too.
        self.assertIn('oracle="$stage6_out/results.json"', text)
        self.assertIn('oracle_fi="$stage6_out/results.json,$stage6_out/results-fi.json"', text)
        self.assertIn('--pair "$oracle_fi" "$out/results-level0-fi.json"', differential)
        self.assertIn('--pair "$oracle_fi" "$out/results-level0-fi-soak.json"', differential)
        for part in ("results --traces", "--require-passing Level0WorkloadTest"):
            self.assertIn(part, differential)
        for name in ("results", "results-fi", "rust", "results-soak", "results-fi-soak"):
            self.assertIn(f'"$stage6_out/{name}.json"', results)

    def test_the_steps_are_k4s(self):
        text = script_text()
        self.assertIn("scripts/stage6-gate.sh --seeds", step("stage6-gate")[1])
        self.assertIn("--no-build", step("stage6-gate")[1])
        self.assertIn("--skip-stage6) stage6=", text)
        # The soak's budget: D8.1's line for PackageManagerTest's two walks (departure 12).
        self.assertIn("--test-budget 100", step("soak-level0")[1])
        self.assertIn("--test-budget 100", step("soak-fi-level0")[1])
        self.assertIn('--seeds "1..$seeds"', step("soak-level0")[1])
        self.assertIn("--seeds 1..300", step("interleavings-level0")[1])
        self.assertNotIn("--parallel", step("reference-level0")[1])
        self.assertIn("--workers 1", step("one-worker-level0")[1])
        for name in ("gc-stress-level0", "gc-stress-parallel-level0", "exit-tests"):
            self.assertIn("MANYTALK_GC_STRESS=", step(name)[1])
        for test in ("level0_rows", "level0_model", "tx_grants"):
            self.assertIn(f"--test {test}", step("exit-tests")[1])
        self.assertIn("--test level0_model -- --include-ignored", step("model-check")[1])
        self.assertIn("tools/level0_diff.py workloads", step("workloads")[1])
        match = re.search(r"^for stage in ([0-9 ]+); do$", text, re.MULTILINE)
        self.assertIsNotNone(match)
        # ADR-028 N.1 (slice M9.0): the stage-7 gate keeps checking the plans of stages 7 to 2;
        # stage 8's is the stage-8 gate's (WS-D9.3), which loops 8..2.
        self.assertEqual([int(s) for s in match.group(1).split()],
                         sorted((s for s in stage_plan.STAGES if s <= 7), reverse=True))
        self.assertIn("tools/spec_matrix.py --check", step("statement-matrix")[1])
        dry, gate = step("gate-stage6")[1], step("gate-stage7")[1]
        self.assertIn("--stage 6", dry)
        self.assertIn("--dry-run", dry)
        self.assertIn("--stage 7 --require-mode reference,parallel --require-soak", gate)
        self.assertLess(text.index("run_step gate-stage6"), text.index("run_step gate-stage7"))
        # Below the gate's 1000 seeds the ingestion and the stage-6 gate inside are dry runs (K.4).
        self.assertIn("gate_seeds=1000", text)
        self.assertIn("rehearsal=--dry-run", text)
        # The steps in K.4's order: 1 the flag off, 2 reference, 3 parallel, 4 the differential,
        # 5 the exit tests, 6 the plans and the matrix.
        order = [n for n, _, _ in run_steps(text)]
        positions = [order.index(n) for n in ("stage6-gate", "reference-level0", "soak-level0", "differential",
                                              "exit-tests", "plan-stage$stage", "gate-stage7")]
        self.assertEqual(positions, sorted(positions))

    def test_every_step_carries_a_limit(self):
        steps = run_steps(script_text())
        self.assertGreaterEqual(len(steps), 20)
        for name, limit, _ in steps:
            with self.subTest(step=name):
                self.assertTrue(re.match(r"^[0-9]+$", limit) or limit.startswith("$(("), f"{name}: {limit}")

    def test_the_script_parses(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for part in ("--seeds N", "--out DIR", "--dry-run", "--no-build", "--skip-stage6", "--stage6-out DIR",
                     "ADR-022 K.4", "tools/level0_diff.py", "level0-trace-tests.toml"):
            self.assertIn(part, result.stdout)
        for number in range(7):
            self.assertRegex(result.stdout, rf"(?m)^\s*{number}\. ")
        for argv in (["--seeds", "0"], ["--seeds", "x"], ["--bogus"]):
            result = subprocess.run([BASH, str(SCRIPT), *argv], capture_output=True, text=True)
            self.assertEqual(result.returncode, 2, argv)

    def test_the_test_threads_and_the_windows_branch(self):
        # ADR-024 G.3 and C.2 (slice WS-N1.2): the exit tests — Level 0's Rust rows among them —
        # take the threads, the model check does not, and the stage-6 gate inside gets them too;
        # step 4's comma-joined oracle needs C:/… paths on Windows (C.1).
        check_stage_gate_windows_branch(self, SCRIPT, "stage7-gate", ("exit-tests",), ("model-check",))
        self.assertIn('${stage6_threads[@]+"${stage6_threads[@]}"}', step("stage6-gate")[1])
        text = script_text()
        self.assertIn('stage6_out=$(cygpath -m "$stage6_out")', text)
        self.assertIn('out=$(cygpath -m "$out")', text)


    def test_the_parts_and_the_memory_token(self):
        # Slice WS-K22 (R1): the release gate runs the runs side by side and the judging after.
        check_stage_gate_parts(self, SCRIPT, "stage7-gate", ("--skip-stage6", "--stage6-out", "{out}/stage6"))

if __name__ == "__main__":
    unittest.main()
