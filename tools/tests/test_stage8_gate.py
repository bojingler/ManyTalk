"""Tests for scripts/stage8-gate.sh, the stage-8 gate as one command (ADR-028 N.4; WS-D9.3), as
test_stage7_gate.py tests the stage-7 gate: its broad soak is the stage-6 soak's selection verbatim
— which selects every row test of stages 1 to 8, Conformance-LevelZero's and E-33.6-20's example
included — and its fault-injection selections are stage 6's, which select the fault-injection rows'
tests (X-27.6.10-06's among them); its package filter selects every test of Conformance-LevelZero
and E-33.6-20's example and nothing else; every filter selects a test the corpus defines; every
broad run carries --level0=broad and writes a results file the differential check pairs with the
oracle and the ingestion reads, beside the stage-6 and stage-7 gates' files, which are the ones
those gates write; the steps are N.4's — the stage-7 gate inside unless --skip-stage7, the soak's
budget, the workloads under broad, the recorder's trace check over the deterministic form's seeds,
the exit tests under GC stress and the chain's model check at its full bound, the plans of stages 8
to 2, the stage-7 count as a dry run before stage 8's —, every step under a limit; and the script
parses."""

from __future__ import annotations

import re
import subprocess
import unittest

from helpers import BASH, REPO, check_stage_gate_parts, check_stage_gate_windows_branch

import matrixlib
import stage_plan
from test_stage6_gate import RUST_PREFIX, corpus_tests, selected
from test_stage7_gate import filters_of, run_steps

SCRIPT = REPO / "scripts" / "stage8-gate.sh"
STAGE6 = REPO / "scripts" / "stage6-gate.sh"
STAGE7 = REPO / "scripts" / "stage7-gate.sh"
EXAMPLE = "Examples-ProgrammingModel.Example20Level0SuffixRecovery"


def script_text() -> str:
    return SCRIPT.read_text(encoding="utf-8")


def step(name: str) -> tuple[str, str]:
    found = [(limit, command) for n, limit, command in run_steps(script_text()) if n == name]
    if len(found) != 1:
        raise AssertionError(f"{len(found)} run_step calls named {name}")
    return found[0]


def stage_rows(stage: int) -> list[matrixlib.Requirement]:
    reqs = matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")
    return [r for r in reqs if r.stage == stage and r.status != "withdrawn"]


class Stage8GateSelectionTests(unittest.TestCase):
    def test_the_broad_soak_is_the_stage6_soak_and_selects_every_row_test_of_stages_1_to_8(self):
        # N.4 step 3: the stage-6 soak's selection verbatim; the two stay equal, so a suite the
        # stage-6 soak gains is soaked under broad too.
        selection = filters_of("soak_filters", SCRIPT)
        self.assertEqual(selection, filters_of("soak_filters", STAGE6))
        reqs = matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")
        tests = sorted({t for r in reqs if 1 <= r.stage <= 8 and r.status != "withdrawn"
                        for t in r.tests if not t.startswith(RUST_PREFIX)})
        fault_injection = [t for t in tests if t.startswith("Conformance-Exhaustion.")]
        self.assertEqual([t for t in tests if not selected(t, selection) and t not in fault_injection], [])
        stage8 = [t for r in stage_rows(8) for t in r.tests if not t.startswith(RUST_PREFIX)]
        self.assertGreaterEqual(len(stage8), 8)
        self.assertTrue(all(selected(t, selection) for t in stage8))

    def test_the_fault_injection_selections_are_stage_6s_and_select_the_fault_injection_rows(self):
        for array in ("reference_fi_filters", "fi_soak_filters"):
            with self.subTest(array=array):
                self.assertEqual(filters_of(array, SCRIPT), filters_of(array, STAGE6))
        # X-27.6.10-06's two tests (ConformanceLevel0ExhaustionTest, F.2) run in both.
        x06 = [r for r in stage_rows(8) if r.id == "X-27.6.10-06"]
        self.assertEqual(len(x06), 1)
        self.assertEqual(len(x06[0].tests), 2)
        for array in ("reference_fi_filters", "fi_soak_filters"):
            selection = filters_of(array, SCRIPT)
            for test in x06[0].tests:
                with self.subTest(array=array, test=test):
                    self.assertTrue(selected(test, selection))

    def test_the_package_filter_selects_conformance_levelzero_and_the_example_alone(self):
        selection = filters_of("broad_filters", SCRIPT)
        wanted = sorted(t for t in corpus_tests() if t.startswith(("Conformance-LevelZero.", f"{EXAMPLE}>>")))
        self.assertGreaterEqual(len([t for t in wanted if t.startswith(EXAMPLE)]), 2)
        self.assertTrue(all(selected(t, selection) for t in wanted))
        self.assertFalse([t for t in corpus_tests() if selected(t, selection) and t not in wanted])
        # The interleaving rows of stage 8 (N.2) are all among them, so steps 2 and 3 run them over
        # the deterministic form's seeds, under GC stress and on one worker.
        interleaving = [t for r in stage_rows(8) for t in r.tests
                        if not t.startswith((RUST_PREFIX, "Conformance-Exhaustion."))]
        self.assertTrue(interleaving)
        self.assertTrue(all(selected(t, selection) for t in interleaving))

    def test_every_filter_selects_a_test_the_corpus_defines(self):
        for array in ("soak_filters", "reference_fi_filters", "fi_soak_filters", "broad_filters"):
            for value in filters_of(array, SCRIPT):
                with self.subTest(array=array, filter=value):
                    self.assertTrue(any(value in t for t in corpus_tests()))


class Stage8GateScriptTests(unittest.TestCase):
    BROAD = ("reference-broad", "reference-fi-broad", "interleavings-broad", "gc-stress-broad",
             "soak-broad", "soak-fi-broad", "one-worker-broad", "gc-stress-parallel-broad")
    STAGE6_FILES = ("results", "results-fi", "rust", "results-soak", "results-fi-soak")

    def results(self) -> str:
        return re.search(r"^results=\((.*?)\)$", script_text(), re.MULTILINE | re.DOTALL).group(1)

    def test_every_broad_run_carries_the_form_and_is_compared_and_ingested(self):
        text = script_text()
        _, differential = step("differential")
        _, gate = step("gate-stage8")
        results = self.results()
        for name in self.BROAD:
            with self.subTest(step=name):
                _, command = step(name)
                self.assertIn("--level0=broad", command)
                self.assertNotRegex(command, r"--level0(?!=broad)")
                self.assertIn("--coverage", command)
                written = re.search(r'-o "\$out/([^"]+)"', command).group(1)
                self.assertRegex(differential, rf'--pair "\$oracle(_fi)?" "\$out/{re.escape(written)}"')
                self.assertIn(f'"$out/{written}"', results)
        self.assertIn('"${results[@]}"', gate)
        # The oracle is the stage-6 gate's reference runs without the flag (K.3), the plain
        # build's and, for the fault-injection runs, the fault-injection build's too.
        self.assertIn('oracle="$stage6_out/results.json"', text)
        self.assertIn('oracle_fi="$stage6_out/results.json,$stage6_out/results-fi.json"', text)
        self.assertIn('--pair "$oracle_fi" "$out/results-broad-fi.json"', differential)
        self.assertIn('--pair "$oracle_fi" "$out/results-broad-fi-soak.json"', differential)
        for part in ("results --traces", "--require-passing Level0WorkloadTest"):
            self.assertIn(part, differential)
        for name in self.STAGE6_FILES:
            self.assertIn(f'"$stage6_out/{name}.json"', results)

    def test_the_stage7_files_read_are_the_ones_the_stage7_gate_writes(self):
        # The stage-7 gate clears its results files by name before it runs; the stage-8 gate
        # ingests every one of them (and checks them with --skip-stage7), and no other.
        stage7 = STAGE7.read_text(encoding="utf-8")
        match = re.search(r"^\s*for name in (results-level0 .*?); do$", stage7, re.MULTILINE | re.DOTALL)
        written = match.group(1).replace("\\\n", " ").split()
        self.assertEqual(len(written), 8)
        read = re.findall(r'"\$stage7_out/([^"]+)\.json"', self.results())
        self.assertEqual(read, written)
        text = script_text()
        checked = re.search(r"^    for name in (results-level0 .*?); do$", text, re.MULTILINE | re.DOTALL)
        self.assertEqual(checked.group(1).replace("\\\n", " ").split(), written)
        checked6 = re.search(r"^    for name in (results results-fi .*?); do$", text, re.MULTILINE)
        self.assertEqual(checked6.group(1).split(), list(self.STAGE6_FILES))
        # The stage-7 gate's default for the stage-6 directory is the stage-8 gate's.
        self.assertIn("stage6_out=${stage6_out:-$out/stage6}", stage7)
        self.assertIn("stage6_out=${stage6_out:-$stage7_out/stage6}", text)
        self.assertIn("stage7_out=${stage7_out:-$out/stage7}", text)

    def test_the_steps_are_n4s(self):
        text = script_text()
        _, stage7 = step("stage7-gate")
        for part in ("scripts/stage7-gate.sh --seeds", '--out "$stage7_out"', '--stage6-out "$stage6_out"',
                     "--no-build", '${stage7_threads[@]+"${stage7_threads[@]}"}'):
            self.assertIn(part, stage7)
        self.assertIn("--skip-stage7) stage7=", text)
        # Step 0: the recorder's binary beside the plain and the fault-injection builds (K.2).
        self.assertEqual(step("build-trace")[1],
                         "cargo build --release --features level0-trace -p manytalk --target-dir target/l0t")
        self.assertIn("trace_release=./target/l0t/release/manytalk", text)
        # The soak's budget: the stage-6 soak's (WS-D8.1's departure 12).
        self.assertIn("--test-budget 100", step("soak-broad")[1])
        self.assertIn("--test-budget 100", step("soak-fi-broad")[1])
        self.assertIn('--seeds "1..$seeds"', step("soak-broad")[1])
        self.assertIn("--parallel", step("soak-broad")[1])
        self.assertIn("interleaving_seeds=300", text)
        self.assertIn('--seeds "1..$interleaving_seeds"', step("interleavings-broad")[1])
        self.assertNotIn("--parallel", step("reference-broad")[1])
        self.assertIn("--workers 1", step("one-worker-broad")[1])
        for name in ("gc-stress-broad", "gc-stress-parallel-broad", "exit-tests"):
            self.assertIn("MANYTALK_GC_STRESS=", step(name)[1])
        for test in ("level0_rows", "level0_model", "level0_chain_model", "tx_grants"):
            self.assertIn(f"--test {test}", step("exit-tests")[1])
        self.assertIn("--test level0_chain_model -- --include-ignored", step("model-check")[1])
        # Step 4: the workloads under broad, the stage-7 kinds and K.3's chain kinds; the trace
        # check over the recorder's logs of the deterministic form (K.2).
        for name in ("workloads", "workloads-chain"):
            self.assertIn("tools/level0_diff.py workloads", step(name)[1])
            self.assertIn("--form broad", step(name)[1])
            self.assertIn('--seeds "1..$few"', step(name)[1])
        self.assertIn('--expression "$chain_workload"', step("workloads-chain")[1])
        self.assertIn("kinds: #(#stores #shared #recovered)", text)
        _, trace = step("trace")
        for part in ("tools/level0_diff.py trace", '--manytalk "$trace_release"', '--image "$image"',
                     '--seeds "1..$interleaving_seeds"', '--out "$out/trace"'):
            self.assertIn(part, trace)
        match = re.search(r"^for stage in ([0-9 ]+); do$", text, re.MULTILINE)
        self.assertIsNotNone(match)
        self.assertEqual([int(s) for s in match.group(1).split()], sorted(stage_plan.STAGES, reverse=True))
        self.assertIn("tools/spec_matrix.py --check", step("statement-matrix")[1])
        self.assertIn("tools/conformance_sync.py --check", step("conformance-sync")[1])
        dry, gate = step("gate-stage7")[1], step("gate-stage8")[1]
        self.assertIn("--stage 7", dry)
        self.assertIn("--dry-run", dry)
        self.assertIn("--stage 8 --require-mode reference,parallel --require-soak", gate)
        self.assertLess(text.index("run_step gate-stage7"), text.index("run_step gate-stage8"))
        # Below the gate's 1000 seeds the ingestion and the stage-7 gate inside are dry runs (N.4).
        self.assertIn("gate_seeds=1000", text)
        self.assertIn("rehearsal=--dry-run", text)
        self.assertIn("stage7_dry_run=${dry_run:-$rehearsal}", text)
        # The steps in N.4's order: 0 the builds, 1 the stage-7 gate, 2 reference, 3 parallel,
        # 4 the differential and trace checks, 5 the exit tests, 6 the plans and the matrix.
        order = [n for n, _, _ in run_steps(text)]
        positions = [order.index(n) for n in ("build-trace", "image", "stage7-gate", "reference-broad", "soak-broad",
                                              "differential", "workloads", "trace", "exit-tests", "model-check",
                                              "plan-stage$stage", "gate-stage7", "gate-stage8")]
        self.assertEqual(positions, sorted(positions))

    def test_every_step_carries_a_limit(self):
        steps = run_steps(script_text())
        self.assertGreaterEqual(len(steps), 24)
        for name, limit, _ in steps:
            with self.subTest(step=name):
                self.assertTrue(re.match(r"^[0-9]+$", limit) or limit.startswith("$(("), f"{name}: {limit}")
        # The stage-7 gate inside holds the stage-6 gate's limit and its own (the release gate's
        # 3600 + 24·N and 3600 + 32·N, rounded up).
        self.assertIn("run_step stage7-gate $((7200 + 60 * seeds)) scripts/stage7-gate.sh", script_text())

    def test_the_script_parses(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for part in ("--seeds N", "--out DIR", "--dry-run", "--no-build", "--skip-stage7", "--stage7-out DIR",
                     "--stage6-out DIR", "--test-threads N", "ADR-028 N.4", "tools/level0_diff.py", "level0-trace",
                     "level0-trace-tests.toml", "--level0=broad"):
            self.assertIn(part, result.stdout)
        for number in range(7):
            self.assertRegex(result.stdout, rf"(?m)^\s*{number}\. ")
        for argv in (["--seeds", "0"], ["--seeds", "x"], ["--bogus"]):
            result = subprocess.run([BASH, str(SCRIPT), *argv], capture_output=True, text=True)
            self.assertEqual(result.returncode, 2, argv)

    def test_the_test_threads_and_the_windows_branch(self):
        # ADR-024 G.3 and C.2 (slice WS-N1.2): the exit tests — Level 0's Rust rows among them —
        # take the threads, the chain's model check does not, and the stage-7 gate inside gets
        # them too; step 4's comma-joined oracle needs C:/… paths on Windows (C.1).
        check_stage_gate_windows_branch(self, SCRIPT, "stage8-gate", ("exit-tests",), ("model-check",))
        text = script_text()
        for name in ("out", "stage7_out", "stage6_out"):
            self.assertIn(f'{name}=$(cygpath -m "${name}")', text)


    def test_the_parts_and_the_memory_token(self):
        # Slice WS-K22 (R1): the release gate runs the runs side by side and the judging after.
        check_stage_gate_parts(self, SCRIPT, "stage8-gate",
                               ("--skip-stage7", "--stage7-out", "{out}/stage7", "--stage6-out", "{out}/stage6"))

if __name__ == "__main__":
    unittest.main()
