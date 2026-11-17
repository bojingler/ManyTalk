"""Tests for scripts/stage6-gate.sh, the stage-6 gate as one command (ADR-020 R.6; WS-D6.2): its
soak selects every test a row of stages 1 to 6 lists, M6's runtime suites (R.4), M5's, and M7's
SharedCacheTest, WriteOnceTest and PackageManagerTest (WS-C8.1's, added by WS-D7.2), its
fault-injection runs every suite that injects faults and every row test in such a class, its
interleavings step every interleaving row of stages 5 and 6, so that ``--require-soak`` never
meets a row test the soak did not run; every filter selects a test the corpus defines, so that a
renamed or missing suite fails here instead of passing the soak unrun; and the script parses."""

from __future__ import annotations

import functools
import re
import shlex
import subprocess
import unittest

from helpers import BASH, REPO, check_stage_gate_parts, check_stage_gate_windows_branch

import conformance_sync
import matrixlib
import stage_plan

SCRIPT = REPO / "scripts" / "stage6-gate.sh"
RUST_PREFIX = "mt-conformance::"
FAULT_INJECTION_SKIP = "skip: 'needs feature fault-injection'"

# ADR-020 R.4's runtime suites — NestedTransactionTest, TransactionalCollectionTest and
# FamilyLitmusTest — and the suites of M6 the slices added beside them: ChildFailureExportTest
# (WS-X2.1), TransactionLocalGrantTest (WS-A10.2) and FamilyDiagnosticsTest (WS-E7.1).
M6_SUITES = ("NestedTransactionTest", "TransactionalCollectionTest", "FamilyLitmusTest",
             "ChildFailureExportTest", "TransactionLocalGrantTest", "FamilyDiagnosticsTest")
# ADR-019 Q.4's runtime suites and the M5 suites WS-D5's round 2 added to stage 5's soak.
M5_SUITES = ("TransactionTest", "TransactionLitmusTest", "SharedRegionTest", "AwaitAccessTest",
             "HandOverTest", "SharedCellLitmusTest", "TransactionFailureTest",
             "SharedDictionaryTest", "SharedQueueTest")
# M7's shared facilities and its one writer (ADR-021 C.1, F.2; WS-C8.1's suites, which WS-D7.2
# added to the soak).
M7_SUITES = ("SharedCacheTest", "WriteOnceTest", "PackageManagerTest")


def filters_of(array: str) -> list[str]:
    """The ``--filter`` values of the bash array ``array=( ... )`` in the gate script."""
    text = SCRIPT.read_text(encoding="utf-8")
    match = re.search(rf"^{array}=\((.*?)\)$", text, re.MULTILINE | re.DOTALL)
    if match is None:
        raise AssertionError(f"no {array}=( ... ) in {SCRIPT}")
    words = shlex.split(match.group(1), comments=True)
    values = [b for a, b in zip(words, words[1:]) if a == "--filter"]
    if len(values) * 2 != len(words):
        raise AssertionError(f"{array} holds something besides --filter pairs: {words}")
    return values


def selected(test: str, selection: list[str]) -> bool:
    """Whether ``manytalk test --filter`` selects ``test``: some filter is a substring of its
    ``Package.Class>>selector``."""
    return any(f in test for f in selection)


@functools.cache
def corpus_tests() -> frozenset[str]:
    """``Package.Class>>selector`` of every instance-side ``test*`` method of the corpus."""
    scan = conformance_sync.scan_corpus()
    return frozenset(m.test_id for m in scan.methods
                     if not m.class_side and m.selector.startswith("test"))


@functools.cache
def injecting_suites() -> tuple[str, ...]:
    """``Package.Class`` of every class with a test that skips without the cargo feature."""
    suites = []
    for path in sorted((REPO / "corpus").glob("*/*.class.st")):
        if FAULT_INJECTION_SKIP in path.read_text(encoding="utf-8"):
            suites.append(f"{path.parent.name}.{path.name.removesuffix('.class.st')}")
    return tuple(suites)


def row_tests(stages: range) -> list[str]:
    """The corpus tests of the non-withdrawn matrix rows of ``stages``."""
    reqs = matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")
    return sorted({t for r in reqs if r.stage in stages and r.status != "withdrawn"
                   for t in r.tests if not t.startswith(RUST_PREFIX)})


class Stage6GateSelectionTests(unittest.TestCase):
    def test_the_soak_selects_every_row_test_of_stages_1_to_6(self):
        selection = filters_of("soak_filters")
        tests = row_tests(range(1, 7))
        self.assertGreater(len(tests), 320)
        self.assertEqual([t for t in tests if not selected(t, selection)], [])
        # ADR-020 R.6: Conformance- selects the two new packages, the examples their package.
        for package in ("Conformance-ClosedChildren", "Conformance-TransactionLocal"):
            self.assertTrue(any(t.startswith(package + ".") for t in tests), package)

    def test_the_soak_selects_m7s_m6s_and_m5s_runtime_suites(self):
        selection = filters_of("soak_filters")
        for suite in M7_SUITES + M6_SUITES + M5_SUITES:
            with self.subTest(suite=suite):
                tests = [t for t in corpus_tests() if t.startswith(f"Kernel-Tests.{suite}>>")]
                self.assertTrue(tests, f"the corpus defines no Kernel-Tests.{suite}")
                self.assertEqual([t for t in tests if not selected(t, selection)], [])

    def test_the_soak_selects_the_family_legs_of_the_tool_session(self):
        # WS-E7.1 added the family legs of the provisional-attempts view to ToolSessionTest.
        selection = filters_of("soak_filters")
        legs = [t for t in corpus_tests()
                if t.startswith("Web-Tools.ToolSessionTest>>") and "Famil" in t]
        self.assertEqual(len(legs), 2)
        self.assertEqual([t for t in legs if not selected(t, selection)], [])

    def test_the_fault_injection_soak_selects_every_suite_that_injects(self):
        selection = filters_of("fi_soak_filters")
        suites = injecting_suites()
        for suite in ("Conformance-Exhaustion.ConformanceTransactionExhaustionTest",
                      "Kernel-Tests.NestedTransactionTest", "Kernel-Tests.ChildFailureExportTest",
                      "Kernel-Tests.TransactionFailureTest"):
            self.assertIn(suite, suites)
        self.assertEqual([s for s in suites if not selected(f"{s}>>test", selection)], [])
        # ADR-020 R.6 soaks TransactionalCollectionTest in the fault-injection build as well.
        self.assertTrue(selected("Kernel-Tests.TransactionalCollectionTest>>test", selection))

    def test_the_fault_injection_reference_run_selects_every_row_test_of_an_injecting_class(self):
        selection = filters_of("reference_fi_filters")
        suites = injecting_suites()
        tests = [t for t in row_tests(range(1, 7)) if t.split(">>")[0] in suites]
        self.assertGreater(len(tests), 25)
        self.assertEqual([t for t in tests if not selected(t, selection)], [])

    def test_the_interleavings_select_every_interleaving_row_of_stages_5_and_6(self):
        selection = filters_of("interleaving_filters")
        reqs = {r.id: r for r in matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")}
        tests = []
        for stage in (5, 6):
            for row in stage_plan.load_plan(stage_plan.plan_path(stage)):
                if row["form"] == "interleaving":
                    tests += [t for t in reqs[row["id"]].tests if not t.startswith(RUST_PREFIX)]
        self.assertGreater(len(tests), 60)
        self.assertEqual([t for t in tests if not selected(t, selection)], [])
        # The M6b examples (E-33.6-24 and E-33.6-25) are interleaving rows of stage 6.
        self.assertTrue(selected("Examples-ProgrammingModel.Example24FailureAwaitsPredecessor>>test", selection))
        self.assertTrue(selected("Examples-ProgrammingModel.Example25ScheduleDependentFailures>>test", selection))

    def test_every_filter_selects_a_test_the_corpus_defines(self):
        for array in ("soak_filters", "fi_soak_filters", "reference_fi_filters", "interleaving_filters"):
            for value in filters_of(array):
                with self.subTest(array=array, filter=value):
                    self.assertTrue(any(value in t for t in corpus_tests()))


class Stage6GateScriptTests(unittest.TestCase):
    def test_the_gate_checks_every_stage_plan_and_ingests_stage_6_after_stage_5(self):
        text = SCRIPT.read_text(encoding="utf-8")
        match = re.search(r"^for stage in ([0-9 ]+); do$", text, re.MULTILINE)
        self.assertIsNotNone(match)
        # ADR-022 K.1 (slice M8.0): the stage-6 gate checks the plans of stages 6 to 2; stage 7's
        # is the stage-7 gate's (WS-D8.2), which loops 7..2.
        self.assertEqual([int(s) for s in match.group(1).split()],
                         sorted((s for s in stage_plan.STAGES if s <= 6), reverse=True))
        dry, gate = text.index("--stage 5"), text.index("--stage 6")
        self.assertLess(dry, gate)
        self.assertIn("--dry-run", text[dry:gate])
        self.assertIn("--include-ignored", text)
        for test in ("tx_stress", "shared_cells", "tx_grants", "tx_families", "family_model",
                     "ledger_rows", "lease_rows", "tx_rows"):
            self.assertIn(f"--test {test}", text)

    def test_the_script_parses(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--seeds N", result.stdout)
        self.assertIn("ADR-020 R.6", result.stdout)
        result = subprocess.run([BASH, str(SCRIPT), "--seeds", "0"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)

    def test_the_test_threads_and_the_windows_branch(self):
        # ADR-024 G.3 and C.2 (slice WS-N1.2): the Rust rows' and the exit tests' threads, not the
        # model check's (about 17 GB whatever the threads), the Windows step runner, the toolchain.
        check_stage_gate_windows_branch(self, SCRIPT, "stage6-gate", ("rust-rows", "soak-rust", "exit-tests"),
                                        ("model-check",))


    def test_the_parts_and_the_memory_token(self):
        # Slice WS-K22 (R1): the release gate runs the runs side by side and the judging after.
        check_stage_gate_parts(self, SCRIPT, "stage6-gate")

if __name__ == "__main__":
    unittest.main()
