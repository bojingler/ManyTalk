"""Tests for tools/machine.py, the machine's facts for the gates, the baseline check and the benches
(ADR-024 C.2 item 5, F.3; the owner's decision D52; slice WS-N1.2): ``top``'s second sample read as
the owner's quiet rule reads it; ``/proc/stat``'s busy and total time; the Windows reading summed
over the processor groups; the gates' test threads — cargo's default where it fits in three
quarters of the memory at 4 GiB a thread, the bound otherwise: on the release machine nothing, on
the owner's machine 47 —; the description naming each count for what it counts; and the command
line on the machine the tests run on."""

from __future__ import annotations

import contextlib
import io
import unittest

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import machine

GIB = 2 ** 30
# The release machine (ADR-021 E.6, D39) and the owner's Windows machine (ADR-024, D52), as
# machine.py reads them.
RELEASE = machine.Facts("macOS", "Apple M4 Max", 16, 16, 1, 16, 128 * GIB, "Mac16,6", 12, 4)
OWNERS = machine.Facts("Windows", "AMD Ryzen Threadripper PRO 9985WX 64-Cores", 64, 128, 2, 64, 274175221760)


class ReadingTests(unittest.TestCase):
    def test_tops_second_sample(self):
        text = ("Processes: 600 total\nCPU usage: 30.0% user, 10.0% sys, 60.0% idle\n"
                "Processes: 601 total\nCPU usage: 2.50% user, 1.25% sys, 96.25% idle\n")
        self.assertAlmostEqual(machine.top_usage(text), 3.75)
        # User and sys that disagree with idle by more than a point: 100 − idle.
        self.assertAlmostEqual(machine.top_usage("CPU usage: 2.0% user, 1.0% sys, 90.0% idle\n"), 10.0)
        self.assertIsNone(machine.top_usage("no such line\n"))

    def test_proc_stat(self):
        self.assertEqual(machine.proc_stat_times("cpu  10 0 5 80 5 0 0 0 0 0\ncpu0 1 2 3 4\n"), (15, 100))
        self.assertIsNone(machine.proc_stat_times("intr 1 2 3\n"))

    def test_the_windows_reading_sums_the_processor_groups(self):
        # (idle, kernel, user) seconds per group, two readings: group 0 idle, group 1 half busy; the
        # kernel time includes the idle time, as GetSystemTimes reports it.
        first = [(100.0, 100.0, 0.0), (100.0, 100.0, 0.0)]
        second = [(228.0, 228.0, 0.0), (164.0, 196.0, 32.0)]
        self.assertAlmostEqual(machine.usage_of(first, second), 25.0)
        # The calling group alone would have read 0 %: what one GetSystemTimes call answers.
        self.assertAlmostEqual(machine.usage_of(first[:1], second[:1]), 0.0)
        self.assertIsNone(machine.usage_of(first, first))


class TestThreadTests(unittest.TestCase):
    def test_cargos_default_stays_where_it_fits(self):
        count, why = machine.test_threads(RELEASE, environ={})
        self.assertIsNone(count)
        self.assertIn("cargo's default, 16 test threads (available_parallelism)", why)

    def test_the_owners_machine_gets_47(self):
        count, why = machine.test_threads(OWNERS, environ={})
        self.assertEqual(count, 47)
        self.assertIn("cargo's default, 64 (available_parallelism), would ask about 256 GiB", why)

    def test_rust_test_threads_is_cargos_default_where_set(self):
        self.assertEqual(machine.test_threads(RELEASE, environ={"RUST_TEST_THREADS": "40"})[0], 24)
        self.assertIsNone(machine.test_threads(OWNERS, environ={"RUST_TEST_THREADS": "8"})[0])
        self.assertEqual(machine.test_threads(OWNERS, environ={"RUST_TEST_THREADS": "x"})[0], 47)

    def test_at_least_one_thread_and_the_parameters(self):
        small = machine.Facts("Linux", "x", 8, 8, 1, 8, 2 * GIB)
        self.assertEqual(machine.test_threads(small, environ={})[0], 1)
        self.assertEqual(machine.test_threads(OWNERS, per_thread_gib=8, environ={})[0], 23)
        self.assertEqual(machine.test_threads(OWNERS, share=0.5, environ={})[0], 31)


class DescriptionTests(unittest.TestCase):
    def test_every_count_is_named(self):
        self.assertEqual(OWNERS.describe(),
                         "AMD Ryzen Threadripper PRO 9985WX 64-Cores (Windows): 64 cores, 128 logical processors in "
                         "2 processor groups of up to 64 (available_parallelism 64); 255 GiB of memory")
        self.assertEqual(RELEASE.describe(),
                         "Apple M4 Max (macOS, Mac16,6): 16 cores (12 performance, 4 efficiency), 16 logical "
                         "processors (available_parallelism 16); 128 GiB of memory")

    def test_this_machine(self):
        facts = machine.facts()
        self.assertTrue(facts.processor)
        self.assertGreaterEqual(facts.logical, facts.parallelism)
        self.assertGreaterEqual(facts.parallelism, 1)
        self.assertGreater(facts.memory, 0)
        self.assertGreaterEqual(facts.groups, 1)


class CommandLineTests(unittest.TestCase):
    @staticmethod
    def run_main(*argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = machine.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_describe_name_and_test_threads(self):
        facts = machine.facts()
        self.assertEqual(self.run_main("describe")[1].strip(), facts.describe())
        self.assertEqual(self.run_main()[1].strip(), facts.describe())
        self.assertEqual(self.run_main("name")[1].strip(), facts.processor)
        code, out, err = self.run_main("test-threads", "--explain")
        self.assertEqual(code, 0)
        expected, _ = machine.test_threads(facts)
        self.assertEqual(out.strip(), "" if expected is None else str(expected))
        self.assertIn("machine: ", err)

    def test_the_cpu_usage(self):
        code, out, err = self.run_main("cpu", "--interval", "0.3")
        if code == 1:
            self.assertIn("cannot be read here", err)
            return
        self.assertEqual(code, 0, err)
        self.assertTrue(0.0 <= float(out) <= 100.0, out)


if __name__ == "__main__":
    unittest.main()
