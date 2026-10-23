"""Tests for scripts/release-gate.sh, the release gate of ManyTalk 0.1 as one command (ADR-021
J.1; WS-D7.1), as test_stage6_gate.py tests the stage-6 gate, as far as the steps exist: the
script parses and answers --help; a dry run lists the ten steps of J.1 with their commands and
limits and runs nothing; the steps run what J.1 names — the stage-6 gate with --no-build, the
fixpoint with --fixpoint --parallel, the statement under both executors with spec_matrix.py
--check, scripts/check.sh, the version line and the CHANGELOG heading, scripts/package.sh and the
archive's smoke test —; the browser step's flag list follows D37 (no --cancel); every step has a
limit; the stubs of D7.2 are reported "not built yet"; and the statement's filter selects the
statement's tests, which the corpus defines."""

from __future__ import annotations

import functools
import re
import shlex
import subprocess
import tempfile
import unittest
from pathlib import Path

from helpers import REPO

import conformance_sync
import matrixlib

SCRIPT = REPO / "scripts" / "release-gate.sh"
STATEMENT_ROWS = tuple(f"R-21.1-{n:02d}" for n in range(1, 9))


@functools.cache
def script_text() -> str:
    return SCRIPT.read_text(encoding="utf-8")


@functools.cache
def corpus_tests() -> frozenset[str]:
    """``Package.Class>>selector`` of every instance-side ``test*`` method of the corpus."""
    scan = conformance_sync.scan_corpus()
    return frozenset(m.test_id for m in scan.methods
                     if not m.class_side and m.selector.startswith("test"))


def dry_run(*flags: str) -> tuple[subprocess.CompletedProcess, Path]:
    """The gate's dry run into a temporary output directory that must stay absent."""
    tmp = Path(tempfile.mkdtemp(prefix="release-gate-test-"))
    out = tmp / "out"
    result = subprocess.run(["bash", str(SCRIPT), "--dry-run", "--out", str(out), *flags],
                            capture_output=True, text=True, cwd=REPO)
    return result, out


class ReleaseGateScriptTests(unittest.TestCase):
    def test_the_script_parses_and_answers_help(self):
        result = subprocess.run(["bash", "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run(["bash", str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for flag in ("--seeds N", "--out DIR", "--dry-run", "--no-build", "--no-browser", "--with-benches"):
            self.assertIn(flag, result.stdout)
        self.assertIn("ADR-021 J.1", result.stdout)
        for number in range(10):
            self.assertRegex(result.stdout, rf"(?m)^\s*{number}\. ")
        result = subprocess.run(["bash", str(SCRIPT), "--seeds", "0"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        result = subprocess.run(["bash", str(SCRIPT), "--bogus"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("unknown argument", result.stderr)

    def test_the_dry_run_lists_the_ten_steps_and_runs_nothing(self):
        result, out = dry_run("--seeds", "7")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(out.exists(), "a dry run creates no output directory")
        self.assertEqual(result.stderr, "")
        lines = result.stdout.splitlines()
        steps = {}
        for line in lines:
            match = re.match(r"^step (\d)\s+(\S+)\s+(.*)$", line)
            if match:
                steps.setdefault(int(match.group(1)), []).append((match.group(2), match.group(3)))
        self.assertEqual(sorted(steps), list(range(10)), result.stdout)
        names = {name for entries in steps.values() for name, _ in entries}
        for name in ("build-release", "build-fi", "image", "stage6-gate", "fixpoint", "statement-reference",
                     "statement-parallel", "statement-matrix", "browser-checks", "baseline", "quickstart",
                     "check", "version", "package"):
            self.assertIn(name, names)
        # The stubs of D7.2 are listed as not built yet; the gate's listing says so for the fixpoint
        # and the archive as well while their slices have not landed.
        for number in (4, 5, 6):
            self.assertTrue(all(rest.startswith("not built yet") for _, rest in steps[number]), steps[number])
        # The stage-6 gate runs over the gate's seeds with --no-build, into DIR/stage6, and as a
        # rehearsal (fewer than 1000 seeds) with --dry-run.
        stage6 = steps[1][0][1]
        for part in ("scripts/stage6-gate.sh", "--seeds 7", "--no-build", "--dry-run", "/stage6"):
            self.assertIn(part, stage6)
        # The statement under both executors, then the matrix with the statement's check.
        statement = [rest for _, rest in steps[3]]
        self.assertTrue(any("--filter Conformance-Statement" in s and "--parallel" not in s for s in statement))
        self.assertTrue(any("--filter Conformance-Statement" in s and "--parallel" in s for s in statement))
        self.assertTrue(any("tools/spec_matrix.py --check" in s for s in statement))
        self.assertIn("--fixpoint --parallel", steps[2][0][1])
        self.assertIn("scripts/check.sh", steps[7][0][1])
        # Every run step lists its limit.
        for number, entries in steps.items():
            for name, rest in entries:
                if not rest.startswith(("not built yet", "skipped")):
                    self.assertRegex(rest, r"^limit\s+\d+ s\s", f"step {number} {name}: {rest}")
        self.assertIn("nothing run", result.stdout)

    def test_a_full_run_lets_the_stage6_gate_write_the_matrix(self):
        result, _ = dry_run("--seeds", "1000", "--no-build")
        self.assertEqual(result.returncode, 0, result.stderr)
        stage6 = next(line for line in result.stdout.splitlines() if "stage6-gate.sh" in line)
        self.assertNotIn("--dry-run", stage6)
        self.assertNotIn("build-release", result.stdout)
        self.assertNotIn("build-fi", result.stdout)

    def test_no_browser_skips_step_4(self):
        result, _ = dry_run("--no-browser")
        self.assertEqual(result.returncode, 0, result.stderr)
        line = next(line for line in result.stdout.splitlines() if re.match(r"^step 4\s", line))
        self.assertIn("skipped", line)
        self.assertIn("--no-browser", line)

    def test_the_browser_flags_follow_d37_and_the_steps_run_what_j1_names(self):
        text = script_text()
        match = re.search(r"^browser_flags=\((.*?)\)$", text, re.MULTILINE | re.DOTALL)
        self.assertIsNotNone(match)
        flags = shlex.split(match.group(1), comments=True)
        self.assertEqual(flags, ["", "--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit", "--inspect"])
        # D37, question 6: the --cancel leg is cut; only the comments that say so mention it.
        code_lines = [line for line in text.splitlines() if not line.lstrip().startswith("#")]
        self.assertFalse([line for line in code_lines if "--cancel" in line])
        for part in ("scripts/stage6-gate.sh --seeds", "--no-build", "--fixpoint --parallel",
                     "--filter Conformance-Statement", "tools/spec_matrix.py --check", "scripts/check.sh",
                     "scripts/package.sh --out", "./manytalk --version", "3 + 4", "verify corpus kernel.mtimage",
                     'grep -q "^## \\[$expected\\]" CHANGELOG.md', "cargo build --release -p manytalk",
                     "--features fault-injection", "build corpus -o"):
            self.assertIn(part, text)
        # Every run_step call carries a numeric limit (or an arithmetic one over the seeds).
        calls = re.findall(r"^\s*run_step\s+(\S+)\s+(\S+)\s+(\S+)", text, re.MULTILINE)
        self.assertGreaterEqual(len(calls), 10)
        for number, name, limit in calls:
            self.assertRegex(number, r"^[0-9]$", name)
            self.assertTrue(re.match(r"^[0-9]+$", limit) or limit.startswith("$(("), f"{name}: {limit}")

    def test_the_statement_filter_selects_the_statements_tests(self):
        tests = sorted(t for t in corpus_tests() if "Conformance-Statement" in t)
        self.assertGreaterEqual(len(tests), 8)
        reqs = {r.id: r for r in matrixlib.load_matrix(REPO / "conformance" / "matrix.toml")}
        for rid in STATEMENT_ROWS:
            with self.subTest(row=rid):
                self.assertIn(rid, reqs)
                self.assertEqual(reqs[rid].stage, 1)
                self.assertTrue(reqs[rid].tests, f"{rid} lists no test")
                for test in reqs[rid].tests:
                    self.assertIn(test, tests)


if __name__ == "__main__":
    unittest.main()
