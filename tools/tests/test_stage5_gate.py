"""Tests for scripts/stage5-gate.sh, the stage-5 gate as one command (ADR-019 Q.6; WS-D5 round 2):
its soak selections cover every test a row of stages 1 to 5 lists, M5's runtime suites (Q.4) and
every suite that injects faults, so that ``--require-soak`` never meets a row test the soak did
not run; and the script parses."""

from __future__ import annotations

import re
import shlex
import subprocess
import unittest

from helpers import BASH, REPO, check_stage_gate_windows_branch

import matrixlib

SCRIPT = REPO / "scripts" / "stage5-gate.sh"
RUST_PREFIX = "mt-conformance::"


def filters_of(array: str) -> list[str]:
    """The ``--filter`` values of the bash array ``array=( ... )`` in the gate script."""
    text = SCRIPT.read_text(encoding="utf-8")
    match = re.search(rf"^{array}=\((.*?)^\)", text, re.MULTILINE | re.DOTALL)
    if match is None:
        raise AssertionError(f"no {array}=( ... ) in {SCRIPT}")
    words = shlex.split(match.group(1), comments=True)
    values = [b for a, b in zip(words, words[1:]) if a == "--filter"]
    if len(values) * 2 != len(words):
        raise AssertionError(f"{array} holds something besides --filter pairs: {words}")
    return values


def injecting_suites() -> list[str]:
    """``Package.Class`` of every test class with a test that skips without the cargo feature
    (``self skip: 'needs feature fault-injection'``)."""
    suites = []
    for path in sorted((REPO / "corpus").glob("*/*.class.st")):
        if "skip: 'needs feature fault-injection'" in path.read_text(encoding="utf-8"):
            suites.append(f"{path.parent.name}.{path.name.removesuffix('.class.st')}")
    return suites


class Stage5GateSelectionTests(unittest.TestCase):
    def test_the_soak_selects_every_row_test_of_stages_1_to_5(self):
        selection = filters_of("soak_filters")
        reqs = matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")
        tests = sorted({t for r in reqs if 1 <= r.stage <= 5 and r.status != "withdrawn"
                        for t in r.tests if not t.startswith(RUST_PREFIX)})
        self.assertGreater(len(tests), 250)
        missing = [t for t in tests if not any(f in t for f in selection)]
        self.assertEqual(missing, [])

    def test_the_soak_selects_m5s_runtime_suites(self):
        selection = filters_of("soak_filters")
        for suite in ("TransactionTest", "TransactionLitmusTest", "SharedRegionTest", "AwaitAccessTest",
                      "HandOverTest", "SharedCellLitmusTest", "TransactionFailureTest",
                      "SharedDictionaryTest", "SharedQueueTest"):
            with self.subTest(suite=suite):
                self.assertTrue(any(f in f"Kernel-Tests.{suite}>>test" for f in selection))

    def test_the_fault_injection_soak_selects_every_suite_that_injects(self):
        selection = filters_of("fi_soak_filters")
        suites = injecting_suites()
        self.assertIn("Conformance-Exhaustion.ConformanceTransactionExhaustionTest", suites)
        self.assertIn("Kernel-Tests.TransactionFailureTest", suites)
        missing = [s for s in suites if not any(f in f"{s}>>test" for f in selection)]
        self.assertEqual(missing, [])

    def test_the_script_parses(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--seeds N", result.stdout)
        result = subprocess.run([BASH, str(SCRIPT), "--seeds", "0"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)

    def test_the_test_threads_and_the_windows_branch(self):
        # ADR-024 G.3 and C.2 (slice WS-N1.2): the Rust rows' and the exit tests' threads, the
        # Windows step runner, the toolchain in the summary.
        check_stage_gate_windows_branch(self, SCRIPT, "stage5-gate", ("rust-rows", "soak-rust", "exit-tests"))


if __name__ == "__main__":
    unittest.main()
