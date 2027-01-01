"""Tests for scripts/release-gate.sh, the release gate as one command (ADR-021 J.1; WS-D7.1 laid
down the frame, WS-D7.2 completed it; WS-D8.2 extended it for M8's release, ADR-022 K.4 and M,
WS-D9.3 for M9's, ADR-028 N.4, and WS-H6.2 for the collector's, ADR-032 G.4), as
test_stage6_gate.py tests the stage-6 gate: the script parses and answers --help; a dry run lists
the thirteen steps of J.1, K.4, N.4 and G.4 — step 1b the stage-7 gate after the stage-6 gate,
reading its results, step 1c the stage-8 gate after both, reading theirs, and step 1d the
collector's checks after them, at the machine's counts —, every one with its real command and its
limit, and runs nothing; --with-benches, --no-browser and --no-build change what J.1 says they
change; step 3 runs the statement without the flag and under either form; step 1d's selections
are the stage-6 gate's; step 8 expects the release's version, 0.11.0 (ADR-021 G.2, D262), of Cargo.toml,
the binary and the CHANGELOG, which its shell checks against stand-ins; since slice WS-J5a, the JIT on by
default under the parallel executor, four runs state --jit off and step 3's check of the default,
whose shell is run against stand-ins, fails when the default compiled nothing where the JIT
compiles, or when the interpreter's runs compiled something; the browser step's flag list
follows D37 with WS-E9.0's four legs and WS-E9.2's two, and a leg tools/browser_check.py does not
offer yet is listed as not built yet; the statement's filter selects the statement's tests, which the corpus
defines; and the session token never reaches a log — tools/browser_legs.py, step 4's driver, run
against a stand-in server and a stand-in browser check that both print the URL, shows neither the
URL nor the token in its output, its saved summaries or the server's log, every ``token=…``
redacted, and every step's log is redacted again by the gate; the driver's verdicts over the
summaries' shapes."""

from __future__ import annotations

import contextlib
import functools
import io
import json
import os
import re
import shlex
import stat
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import BASH, REPO, run_step_harness

import browser_legs
import gc_checks
import machine
import proctree
import conformance_sync
import matrixlib

SCRIPT = REPO / "scripts" / "release-gate.sh"
STATEMENT_ROWS = tuple(f"R-21.1-{n:02d}" for n in range(1, 9))
# D37's legs, WS-E9.0's four (D42), WS-E9.2's two — D37's --cancel, cut for 0.1, and D43's
# --workers —, WS-E10.1's --menus, WS-E10.2's --system, WS-MV5's --disk and D243's --wait, by their
# names in tools/browser_check.py.
FLAGS = ["", "--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit", "--inspect",
         "--reload", "--busy", "--cancel-evaluation", "--takeover", "--cancel", "--workers",
         "--menus", "--system", "--disk", "--wait", "--restart", "--agent",
         "--localhost", "--removing", "--renaming"]
# The steps in their order: J.1's ten with K.4's 1b, N.4's 1c and ADR-032 G.4's 1d.
STEPS = ["0", "1", "1b", "1c", "1d", "2", "3", "4", "5", "6", "7", "8", "9"]
# The order the phases first run a step of each number in (slice WS-K22): A the short steps (0, 8,
# 3, 5, 2, 6, 4), B the stage gates' runs and 1d side by side, C the judging (1, 1b, 1c, then 3's
# matrix), D 7 and 9; with --with-benches step 5's rerun is phase E, last.
RUN_ORDER = ["0", "8", "3", "5", "2", "6", "4", "1", "1b", "1c", "1d", "7", "9"]
# Since slice WS-J5a (ADR-036 F, D164 (2)): the gate's runs that state --jit off, since its review
# the fault-injection soak's among them.
JIT_OFF_RUNS = {("1", "stage6-soak-jit-off"), ("1", "stage6-soak-fi-jit-off"), ("2", "fixpoint-jit-off"),
                ("3", "statement-parallel-jit-off")}
RELEASE_VERSION = "0.11.0"
STAGE6 = REPO / "scripts" / "stage6-gate.sh"


@functools.cache
def script_text() -> str:
    return SCRIPT.read_text(encoding="utf-8")


@functools.cache
def corpus_tests() -> frozenset[str]:
    """``Package.Class>>selector`` of every instance-side ``test*`` method of the corpus."""
    scan = conformance_sync.scan_corpus()
    return frozenset(m.test_id for m in scan.methods
                     if not m.class_side and m.selector.startswith("test"))


def dry_run(*flags: str) -> tuple[subprocess.CompletedProcess, str, bool]:
    """The gate's dry run into a temporary output directory that must stay absent: the result, the
    directory it named as the script shows it (``C:/…`` on Windows, ADR-024 C.1), and whether the
    run created it (the temporary directory is removed)."""
    with tempfile.TemporaryDirectory(prefix="release-gate-test-") as tmp:
        out = Path(tmp) / "out"
        result = subprocess.run([BASH, str(SCRIPT), "--dry-run", "--out", str(out), *flags],
                                capture_output=True, text=True, cwd=REPO)
        return result, out.as_posix(), out.exists()


def threads_passed() -> str:
    """What steps 1, 1b and 1c pass of the machine's choice of test threads (D52; tools/machine.py):
    nothing where cargo's default fits, `` --test-threads N`` otherwise."""
    count, _ = machine.test_threads(machine.facts())
    return "" if count is None else f" --test-threads {count}"


def filters_of(array: str, path: Path = SCRIPT) -> list[str]:
    """The ``--filter`` values of the bash array ``array=( ... )`` in a gate script (as
    test_stage7_gate.py reads them)."""
    match = re.search(rf"^{array}=\((.*?)\)$", path.read_text(encoding="utf-8"), re.MULTILINE | re.DOTALL)
    if match is None:
        raise AssertionError(f"no {array}=( ... ) in {path}")
    words = shlex.split(match.group(1), comments=True)
    values = [b for a, b in zip(words, words[1:]) if a == "--filter"]
    if len(values) * 2 != len(words):
        raise AssertionError(f"{array} holds something besides --filter pairs: {words}")
    return values


def listed_steps(stdout: str) -> dict[str, list[tuple[str, str]]]:
    steps: dict[str, list[tuple[str, str]]] = {}
    for line in stdout.splitlines():
        match = re.match(r"^step (\d+[bcd]?)\s+(\S+)\s+(.*)$", line)
        if match:
            steps.setdefault(match.group(1), []).append((match.group(2), match.group(3)))
    return steps


def command_of(steps: dict, number: str, name: str) -> tuple[int, str]:
    """A listed step's limit and command."""
    rest = dict(steps[number])[name]
    match = re.match(r"^limit\s+(\d+) s\s+(.*)$", rest)
    if match is None:
        raise AssertionError(f"step {number} {name} lists no limit: {rest}")
    return int(match.group(1)), match.group(2)


class ReleaseGateScriptTests(unittest.TestCase):
    def test_the_script_parses_and_answers_help(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for flag in ("--seeds N", "--out DIR", "--dry-run", "--no-build", "--no-browser", "--with-benches"):
            self.assertIn(flag, result.stdout)
        for part in ("ADR-021 J.1", "ADR-022 K.4", "tools/browser_legs.py", "tools/baseline_check.py",
                     "scripts/quickstart-check.sh", "scripts/package.sh --out DIR/package --no-build", "token=… redacted",
                     "scripts/stage7-gate.sh --seeds N --out", "--skip-stage6 --stage6-out DIR/stage6", RELEASE_VERSION, "D94", "ADR-034 F.3", "ADR-033 H.3", "ADR-035 I", "ADR-036 F", "D181", "D182", "D198",
                     "D204", "D206", "D207", "D208", "D213", "D215", "D217", "D241", "D258",
                     "stage6-soak-jit-off", "stage6-soak-fi-jit-off", "fixpoint-jit-off", "statement-parallel-jit-off",
                     "jit-default",
                     "scripts/stage8-gate.sh --seeds N --out", "--skip-stage7 --stage7-out DIR/stage7", "ADR-028 N.4",
                     "--brackets off", "--level0=broad", "level0-trace", "ADR-032 G.4", "tools/gc_checks.py",
                     "copier-oracle,gc-log", "target/oracle/release", "MT_COPY_COUNTS"):
            self.assertIn(part, result.stdout)
        for number in STEPS:
            self.assertRegex(result.stdout, rf"(?m)^\s*{number}\. ")
        result = subprocess.run([BASH, str(SCRIPT), "--seeds", "0"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        result = subprocess.run([BASH, str(SCRIPT), "--bogus"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("unknown argument", result.stderr)

    def test_the_dry_run_lists_every_steps_real_command_and_limit_and_runs_nothing(self):
        result, out, created = dry_run("--seeds", "7")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(created, "a dry run creates no output directory")
        self.assertEqual(result.stderr, "")
        steps = listed_steps(result.stdout)
        self.assertEqual(list(steps), RUN_ORDER, result.stdout)
        counts = gc_checks.counts_of(machine.facts())
        # Step 1d's parts: the heap's tests, a suite per executor and count, GC stress under both,
        # the two aligned comparisons, the two determinism tests and the soak, and since slice
        # WS-RC1 the compaction's eight (ADR-034 E.4); since slice WS-FC4 (ADR-033 H.3) the ten
        # comparisons and determinism tests again without the frozen region (-off) and the four
        # verifier runs; since slice WS-K84's review the run chain's tests alone after the lanes;
        # steps 1, 1b and 1c each their runs and their judging (slice WS-K22); step 0 since WS-FC4
        # five builds.
        self.assertEqual(len(steps["1d"]), 31 + 2 * len(counts.copies))
        # Step 0 since slice WS-K48 the third-party notice's list first (D154); since slice WS-J5a
        # the four runs with --jit off (the fault-injection soak's since its review) and step 3's
        # check of the JIT's default.
        self.assertEqual(sum(len(v) for v in steps.values()), 32 + 31 + 2 * len(counts.copies))
        # Exactly the runs JIT_OFF_RUNS names state --jit off; every other runs as the release ships.
        self.assertEqual({(number, name) for number, parts in steps.items() for name, rest in parts
                          if " --jit off" in rest}, JIT_OFF_RUNS)
        image = f"{out}/kernel.mtimage"
        token = f"{out}/memory-token"
        threads = threads_passed()
        expected = {
            ("0", "notices"): (120, "python3 -B tools/third_party_notices.py check"),
            # On Linux linked in an older system, as the archive's program is.
            ("0", "build-release"): (3600, "scripts/linux-build.sh" if sys.platform == "linux"
                                     else "cargo build --release -p manytalk"),
            ("0", "build-fi"): (3600, "cargo build --release --features fault-injection -p manytalk --target-dir target/fi"),
            ("0", "build-trace"): (3600, "cargo build --release --features level0-trace -p manytalk --target-dir target/l0t"),
            ("0", "build-oracle"): (3600, "cargo build --release --features copier-oracle,gc-log -p manytalk "
                                          "--target-dir target/oracle"),
            ("0", "build-verify"): (3600, "cargo build --release --features barrier-verify,heap-verify,frozen-verify "
                                          "--config profile.release.debug-assertions=true "
                                          "-p manytalk --target-dir target/barrier-verify"),
            ("0", "image"): (600, f"./target/release/manytalk build corpus -o {image}"),
            ("1", "stage6-runs"): (3600 + 24 * 7, f"scripts/stage6-gate.sh --seeds 7 --out {out}/stage6 --no-build"
                                                  f"{threads} --dry-run --part runs --memory-token {token}"),
            ("1b", "stage7-runs"): (3600 + 32 * 7, f"scripts/stage7-gate.sh --seeds 7 --out {out}/stage7 --no-build "
                                                   f"--skip-stage6 --stage6-out {out}/stage6{threads} --dry-run "
                                                   f"--part runs --memory-token {token}"),
            ("1c", "stage8-runs"): (3600 + 32 * 7, f"scripts/stage8-gate.sh --seeds 7 --out {out}/stage8 --no-build "
                                                   f"--skip-stage7 --stage7-out {out}/stage7 --stage6-out {out}/stage6"
                                                   f"{threads} --dry-run --part runs --memory-token {token}"),
            ("1", "stage6-judge"): (600, f"scripts/stage6-gate.sh --seeds 7 --out {out}/stage6 --no-build"
                                         f"{threads} --dry-run --part judge"),
            ("1b", "stage7-judge"): (600, f"scripts/stage7-gate.sh --seeds 7 --out {out}/stage7 --no-build "
                                          f"--skip-stage6 --stage6-out {out}/stage6{threads} --dry-run --part judge"),
            ("1c", "stage8-judge"): (600, f"scripts/stage8-gate.sh --seeds 7 --out {out}/stage8 --no-build "
                                          f"--skip-stage7 --stage7-out {out}/stage7 --stage6-out {out}/stage6"
                                          f"{threads} --dry-run --part judge"),
            ("1", "stage6-soak-jit-off"): (1800 + 12 * 7, f"./target/release/manytalk test --image {image} --parallel "
                                                         f"--jit off --seeds 1..7 --test-budget 100 "
                                                         + " ".join(f"--filter {f}" for f in filters_of("gc_soak_filters"))
                                                         + f" --coverage -o {out}/stage6-soak-jit-off.json"),
            ("1", "stage6-soak-fi-jit-off"): (1800 + 3 * 7, f"./target/fi/release/manytalk test --image {image} "
                                                           f"--parallel --jit off --seeds 1..7 "
                                                           + " ".join(f"--filter {f}" for f in filters_of("fi_soak_filters", STAGE6))
                                                           + f" --coverage -o {out}/stage6-soak-fi-jit-off.json"),
            ("2", "fixpoint"): (1800, f"./target/release/manytalk verify corpus {image} --fixpoint --parallel"),
            ("2", "fixpoint-jit-off"): (1800, f"./target/release/manytalk verify corpus {image} --fixpoint --parallel "
                                              f"--jit off"),
            ("3", "statement-reference"): (600, f"./target/release/manytalk test --image {image} --filter Conformance-Statement "
                                                f"--coverage -o {out}/statement.json"),
            ("3", "statement-parallel"): (600, f"./target/release/manytalk test --image {image} --parallel --filter "
                                               f"Conformance-Statement --coverage -o {out}/statement-parallel.json"),
            ("3", "statement-reference-level0"): (600, f"./target/release/manytalk test --image {image} --level0 --filter "
                                                       f"Conformance-Statement --coverage -o {out}/statement-level0.json"),
            ("3", "statement-parallel-level0"): (600, f"./target/release/manytalk test --image {image} --parallel --level0 "
                                                      f"--filter Conformance-Statement --coverage -o "
                                                      f"{out}/statement-parallel-level0.json"),
            ("3", "statement-reference-broad"): (600, f"./target/release/manytalk test --image {image} --level0=broad "
                                                      f"--filter Conformance-Statement --coverage -o {out}/statement-broad.json"),
            ("3", "statement-parallel-broad"): (600, f"./target/release/manytalk test --image {image} --parallel "
                                                     f"--level0=broad --filter Conformance-Statement --coverage -o "
                                                     f"{out}/statement-parallel-broad.json"),
            ("3", "statement-parallel-jit-off"): (600, f"./target/release/manytalk test --image {image} --parallel "
                                                       f"--jit off --filter Conformance-Statement --coverage -o "
                                                       f"{out}/statement-parallel-jit-off.json"),
            ("3", "jit-default"): (120, f"bash -c <release-gate-jit-default> ./target/release/manytalk {image} {out}"),
            ("3", "statement-matrix"): (600, "python3 tools/spec_matrix.py --check"),
            ("4", "browser-checks"): (600 + 600 * len(FLAGS), f"python3 -B tools/browser_legs.py --manytalk ./target/release/manytalk "
                                                              f"--image {image} --out {out}/browser --leg-limit 600 -- "
                                                              + " ".join(f or "''" for f in FLAGS)),
            ("5", "baseline"): (120, "python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md"),
            ("6", "quickstart"): (1800, "scripts/quickstart-check.sh"),
            ("7", "check"): (3600, "scripts/check.sh"),
            ("8", "version"): (60, f"bash -c <release-gate-version> ./target/release/manytalk {RELEASE_VERSION}"),
            ("9", "package"): (1800, f"scripts/package.sh --out {out}/package --no-build"),
        }
        for (number, name), (limit, command) in expected.items():
            with self.subTest(step=number, name=name):
                self.assertEqual(command_of(steps, number, name), (limit, command))
        self.assertEqual(set(expected) | {("1d", name) for name, _ in steps["1d"]},
                         {(number, name) for number, parts in steps.items() for name, _ in parts})
        self.assertIn("nothing run", result.stdout)
        # A leg tools/browser_check.py does not offer yet is listed as not built yet (--inspect was, until WS-E8.3).
        offered = set(subprocess.run([sys.executable, "-B", str(REPO / "tools" / "browser_legs.py"), "--offered"],
                                     capture_output=True, text=True, check=True).stdout.split())
        for flag in FLAGS[1:]:
            self.assertEqual(f"({flag}: not built yet" in result.stdout, flag not in offered, flag)

    def test_the_test_threads_reach_every_stage_gate(self):
        # ADR-024 G.3 (D52): --test-threads N, or the machine's choice, passed to steps 1, 1b and 1c.
        steps = listed_steps(dry_run("--seeds", "3", "--test-threads", "5")[0].stdout)
        for number, name in (("1", "stage6-runs"), ("1b", "stage7-runs"), ("1c", "stage8-runs"),
                             ("1", "stage6-judge"), ("1b", "stage7-judge"), ("1c", "stage8-judge")):
            with self.subTest(step=number):
                self.assertIn(" --test-threads 5 ", command_of(steps, number, name)[1] + " ")
        for bad in ("0", "x", "-3"):
            result, _, created = dry_run("--test-threads", bad)
            self.assertEqual(result.returncode, 2, bad)
            self.assertIn("--test-threads needs a positive count", result.stderr)
        self.assertIn("--test-threads N", subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True,
                                                         text=True).stdout)

    def test_the_windows_branch_runs_each_step_as_a_tree(self):
        # ADR-024 C.2, item 1: on Windows (here through the platform switch) a step runs under
        # tools/proctree.py, its log ends with the tree's peak, and the summary line reads it; the
        # limit's status 124 is reported as the perl runner's is.
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            result = run_step_harness(SCRIPT, "\n".join([
                "run_step 9 demo 60 python3 -c \"import sys; print('demo out'); sys.exit(3)\"",
                "run_step 9 slow 1 python3 -c \"import time; time.sleep(30)\"",
                "run_step 9 fine 60 python3 -c \"print('token=0123abcd')\"",
            ]), out)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("==> step 9 demo: python3 -c", result.stdout)
            self.assertRegex(result.stdout, r"9 +demo +FAILED \(exit 3\) +\d+ s +\d+ MB")
            self.assertRegex(result.stdout, r"9 +slow +FAILED \(exit 124, time limit\) +\d+ s")
            self.assertRegex(result.stdout, r"9 +fine +passed +\d+ s +\d+ MB")
            self.assertTrue(result.stdout.rstrip().endswith("failed=1"), result.stdout)
            log = (out / "9-demo.log").read_text(encoding="utf-8")
            self.assertIn("demo out", log)
            self.assertRegex(log, r"proctree: peak memory \d+ MB \(.*\); exit status 3 after")
            self.assertIn("release-gate: the limit of 1 s passed; stopping the step",
                          (out / "9-slow.log").read_text(encoding="utf-8"))
            self.assertIn("token=…", (out / "9-fine.log").read_text(encoding="utf-8"), "the log is redacted")

    def test_the_summary_names_the_toolchain_and_windows_paths_are_mixed(self):
        # ADR-024 C.2, item 7: the summary names rustc --version; C.1: on Windows an absolute DIR
        # is written C:/…, so a comma-joined list of paths reaches a native program whole.
        text = script_text()
        self.assertIn("rustc --version", text[text.index('printf \'\\nrelease gate over'):])
        self.assertIn('out_abs=$(cygpath -m "$out_abs")', text)
        self.assertIn("[A-Za-z]:[\\\\/]*) out_abs=$out ;;", text)

    def test_with_benches_reruns_the_regression_rows(self):
        result, _, _ = dry_run("--with-benches")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(command_of(listed_steps(result.stdout), "5", "baseline"),
                         (3600, "python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches"))

    def test_a_full_run_lets_the_stage_gates_write_the_matrix(self):
        result, _, _ = dry_run("--seeds", "1000", "--no-build")
        self.assertEqual(result.returncode, 0, result.stderr)
        for script in ("stage6-gate.sh", "stage7-gate.sh", "stage8-gate.sh"):
            with self.subTest(script=script):
                lines = [line for line in result.stdout.splitlines() if script in line]
                self.assertEqual(len(lines), 2, "the runs and the judging")
                for line in lines:
                    self.assertNotIn("--dry-run", line)
        self.assertNotIn("build-release", result.stdout)
        self.assertNotIn("build-fi", result.stdout)
        self.assertNotIn("build-trace", result.stdout)
        self.assertNotIn("build-oracle", result.stdout)
        self.assertNotIn("build-verify", result.stdout)

    def test_step_1b_runs_the_stage7_gate_on_step_1s_results(self):
        # ADR-022 K.4: step 1b without its own stage-6 gate, reading step 1's directory; its runs
        # beside step 1's (they read nothing of stage 6's), its judging after step 1's (slice WS-K22).
        text = script_text()
        self.assertLess(text.index("run_step 1 stage6-runs"), text.index("run_step 1b stage7-runs"))
        self.assertLess(text.index("run_step 1 stage6-judge"), text.index("run_step 1b stage7-judge"))
        steps = listed_steps(dry_run("--seeds", "3")[0].stdout)
        for name in ("stage7-runs", "stage7-judge"):
            _, command = command_of(steps, "1b", name)
            self.assertIn("--skip-stage6 --stage6-out", command)
            self.assertRegex(command, r"--out (\S+)/stage7 .*--stage6-out \1/stage6")

    def test_step_1c_runs_the_stage8_gate_on_the_results_of_steps_1_and_1b(self):
        # ADR-028 N.4 (slice WS-D9.3): step 1c after steps 1 and 1b, without its own stage-7 gate,
        # reading step 1b's directory and the oracle from step 1's.
        text = script_text()
        self.assertLess(text.index("run_step 1b stage7-runs"), text.index("run_step 1c stage8-runs"))
        self.assertLess(text.index("run_step 1b stage7-judge"), text.index("run_step 1c stage8-judge"))
        # Step 0 builds the recorder the stage-8 gate's trace check runs (K.2), which --no-build
        # passes over.
        self.assertLess(text.index("run_step 0 build-trace"), text.index("run_step 0 image"))
        steps = listed_steps(dry_run("--seeds", "3")[0].stdout)
        for name in ("stage8-runs", "stage8-judge"):
            _, command = command_of(steps, "1c", name)
            self.assertIn("--no-build --skip-stage7 --stage7-out", command)
            self.assertRegex(command, r"--out (\S+)/stage8 .*--stage7-out \1/stage7 --stage6-out \1/stage6")

    def test_step_1d_runs_g4s_checks_at_the_machines_counts(self):
        # ADR-032 G.4 (slice WS-H6.2): after steps 1 to 1c and before step 2, at the machine's
        # counts as tools/gc_checks.py reads them (1, 4, 8, 15 on the release machine), each part
        # with its limit; the oracle build of step 0 for the comparisons, the soak's seeds the
        # stage gates' N up to 100.
        text = script_text()
        self.assertLess(text.index("run_step 1c stage8-runs"), text.index("run_step 1d gc-heap-tests"))
        self.assertLess(text.index("run_step 1d gc-oversubscribed"), text.index("run_step 1 stage6-judge"))
        self.assertLess(text.index("run_step 0 build-oracle"), text.index("run_step 0 image"))
        result, out, _ = dry_run("--seeds", "7")
        steps = listed_steps(result.stdout)
        counts = gc_checks.counts_of(machine.facts())
        listed = ",".join(str(n) for n in counts.copies)
        image = f"{out}/kernel.mtimage"
        release, oracle = "./target/release/manytalk", "./target/oracle/release/manytalk"
        self.assertEqual(command_of(steps, "1d", "gc-heap-tests"),
                         (1800, f"python3 -B tools/gc_checks.py heap-tests --counts {listed} --run-chain skip"
                                f"{threads_passed()}"))
        # The run chain's tests alone, after the lanes (slice WS-K84's review).
        self.assertEqual(command_of(steps, "1d", "gc-heap-run-chain"),
                         (600, f"python3 -B tools/gc_checks.py heap-tests --counts {listed} --run-chain only"))
        self.assertLess(text.index("wait_lanes\n\n"), text.index("run_step 1d gc-heap-run-chain"))
        self.assertLess(text.index("run_step 1d gc-heap-run-chain"), text.index("run_step 1 stage6-judge"))
        for count in counts.copies:
            with self.subTest(count=count):
                self.assertEqual(command_of(steps, "1d", f"gc-suite-reference-{count}"),
                                 (900, f"env MANYTALK_GC_EAGER=1 {release} test --image {image} --gc-threads {count}"))
                self.assertEqual(command_of(steps, "1d", f"gc-suite-parallel-{count}"),
                                 (900, f"env MANYTALK_GC_EAGER=1 {release} test --image {image} --parallel "
                                       f"--gc-threads {count}"))
        for executor, flag in (("reference", ""), ("parallel", " --parallel")):
            self.assertEqual(command_of(steps, "1d", f"gc-stress-{executor}"),
                             (1200, f"env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 {release} test --image {image}"
                                    f"{flag} --gc-threads {counts.cores_less_one}"))
        # ADR-033 H.3 (slice WS-FC4): every aligned comparison and determinism test with the frozen
        # region formed (the default that ships, D136) and beside it without (-off), the setting
        # stated on every run.
        interleavings = " ".join(f"--filter {value}" for value in filters_of("interleaving_filters", STAGE6))
        for frozen, tail in (("on", ""), ("off", "-off")):
            with self.subTest(frozen=frozen):
                for program in ("suite", "fixpoint"):
                    limit, command = command_of(steps, "1d", f"gc-aligned-{program}{tail}")
                    self.assertEqual(limit, 1800)
                    self.assertTrue(command.startswith(
                        f"python3 -B tools/gc_checks.py aligned --manytalk {oracle} --image {image} --out "
                        f"{out}/gc/aligned{tail} --counts {listed} --program {program} --gc-frozen-code {frozen}"),
                        command)
                self.assertIn("--exclude Web-Tools.ToolSessionTest",
                              command_of(steps, "1d", f"gc-aligned-suite{tail}")[1])
                for setting, option in (("rule", "--stress 1000"), ("fixed", "--heap-fixed 20480K")):
                    self.assertEqual(command_of(steps, "1d", f"gc-determinism-{setting}{tail}"),
                                     (1800, f"python3 -B tools/gc_checks.py determinism --manytalk {oracle} --image "
                                            f"{image} --out {out}/gc/determinism-{setting}{tail} --threads "
                                            f"{counts.cores_less_one} --seeds 1..300 {option} --gc-frozen-code {frozen} "
                                            f"-- {interleavings}"))
        # ADR-034 E.4 (slice WS-RC1): the compaction's checks, every collection compacting.
        for executor, flag in (("reference", ""), ("parallel", " --parallel")):
            self.assertEqual(command_of(steps, "1d", f"gc-stress-{executor}-compact"),
                             (1200, f"env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 {release} test --image {image}"
                                    f"{flag} --gc-threads {counts.cores_less_one} --gc-compact always"))
        for frozen, tail in (("on", ""), ("off", "-off")):
            with self.subTest(frozen=frozen):
                for program in ("suite", "fixpoint"):
                    limit, command = command_of(steps, "1d", f"gc-aligned-{program}-compact{tail}")
                    self.assertEqual(limit, 1800)
                    self.assertTrue(command.startswith(
                        f"python3 -B tools/gc_checks.py aligned --manytalk {oracle} --image {image} --out "
                        f"{out}/gc/aligned-compact{tail} --counts {listed} --program {program} --gc-compact always "
                        f"--gc-frozen-code {frozen}"), command)
                for setting, option in (("rule", "--stress 1000"), ("fixed", "--heap-fixed 20480K")):
                    self.assertEqual(command_of(steps, "1d", f"gc-determinism-{setting}-compact{tail}"),
                                     (1800, f"python3 -B tools/gc_checks.py determinism --manytalk {oracle} --image "
                                            f"{image} --out {out}/gc/determinism-{setting}-compact{tail} --threads "
                                            f"{counts.cores_less_one} --seeds 1..300 {option} --gc-compact always "
                                            f"--gc-frozen-code {frozen} -- {interleavings}"))
                for form in ("restricted", "broad"):
                    self.assertEqual(command_of(steps, "1d", f"gc-determinism-{form}-compact{tail}"),
                                     (1800, f"python3 -B tools/gc_checks.py determinism --manytalk {oracle} --image "
                                            f"{image} --out {out}/gc/determinism-{form}-compact{tail} --threads "
                                            f"{counts.cores_less_one} --seeds 1..300 --stress 1000 --gc-compact always "
                                            f"--level0 {form} --gc-frozen-code {frozen} -- --filter Conformance-LevelZero"))
        # ADR-033 G.8, H.3 (slice WS-FC4): check.sh's verifier runs at the machine's counts, on the
        # verifying binary step 0 builds, the region formed but in the last.
        verify = "./target/barrier-verify/release/manytalk"
        stress = f"env MANYTALK_GC_STRESS=10000 MANYTALK_GC_EAGER=1 {verify} test --image {image}"
        less_one = counts.cores_less_one
        for name, rest in (("gc-verify-reference", f" --gc-threads {less_one} --gc-frozen-code on"),
                           ("gc-verify-workers", f" --workers {less_one} --gc-threads {less_one} --gc-frozen-code on"),
                           ("gc-verify-compact", f" --workers {less_one} --gc-threads {less_one} --gc-compact always "
                                                 f"--gc-frozen-code on"),
                           ("gc-verify-compact-off", f" --workers {less_one} --gc-threads {less_one} --gc-compact always "
                                                     f"--gc-frozen-code off")):
            with self.subTest(name=name):
                self.assertEqual(command_of(steps, "1d", name), (1200, stress + rest))
        self.assertLess(text.index("run_step 0 build-verify"), text.index("run_step 0 image"))
        limit, command = command_of(steps, "1d", "gc-oversubscribed")
        self.assertEqual(limit, 1800 + 60 * 7)
        self.assertTrue(command.startswith(f"env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 {release} test --image "
                                           f"{image} --parallel --gc-threads {counts.oversubscribed} --seeds 1..7 "
                                           f"--test-budget 100 --filter Conformance- "), command)
        self.assertGreater(counts.oversubscribed, machine.facts().logical)
        _, command = command_of(listed_steps(dry_run("--seeds", "1000", "--no-build")[0].stdout), "1d",
                                "gc-oversubscribed")
        self.assertIn(" --seeds 1..100 ", command)
        # The test threads of the stage gates reach the heap's tests.
        _, command = command_of(listed_steps(dry_run("--seeds", "3", "--test-threads", "5")[0].stdout), "1d",
                                "gc-heap-tests")
        self.assertTrue(command.endswith(" --test-threads 5"), command)
        # Should the counts not be read, the step fails with the tool's own answer.
        self.assertIn('run_step 1d gc-counts 60 bash -c "$gc_counts_sh"', text)

    def test_the_phases_run_the_short_steps_first_and_the_runs_side_by_side(self):
        # Slice WS-K22 (the review's R1 and R2): phase A's short steps, B's lanes (four, since slice
        # WS-J5a five), C's judging
        # in order, D's check and archive, E's quiet rerun; every step listed as J.1 numbers it.
        text = script_text()
        order = ["start_lane build_release", "wait_lanes\nfi", "run_step 0 image", "run_step 8 version",
                 "run_step 3 statement-reference ", "run_step 5 baseline 120", "run_step 2 fixpoint",
                 "run_step 6 quickstart", "run_step 4 browser-checks", "start_lane lane_stage6",
                 "start_lane lane_stage7", "start_lane lane_stage8", "start_lane lane_gc",
                 "start_lane lane_jit_off", "wait_lanes\n\n", "run_step 1d gc-heap-run-chain",
                 "run_step 1 stage6-judge", "run_step 1b stage7-judge", "run_step 1c stage8-judge",
                 "run_step 3 statement-matrix", "run_step 7 check", "run_step 9 package",
                 "run_step 5 baseline 3600"]
        positions = [text.index(part) for part in order]
        self.assertEqual(positions, sorted(positions), order)
        for build in ("build_release", "build_fi", "build_trace", "build_oracle", "build_verify"):
            self.assertIn(f"start_lane {build}\n", text)
        # The memory token: the three runs pass it, step 1d's heap tests take it, the judges don't.
        result, out, _ = dry_run("--seeds", "3")
        steps = listed_steps(result.stdout)
        for number, name in (("1", "stage6-runs"), ("1b", "stage7-runs"), ("1c", "stage8-runs")):
            self.assertTrue(command_of(steps, number, name)[1].endswith(f" --part runs --memory-token {out}/memory-token"),
                            name)
        for number, name in (("1", "stage6-judge"), ("1b", "stage7-judge"), ("1c", "stage8-judge")):
            self.assertNotIn("--memory-token", command_of(steps, number, name)[1])
            self.assertTrue(command_of(steps, number, name)[1].endswith(" --part judge"), name)
        uses = re.search(r"^uses_token\(\) \{\n(.*?)^\}$", text, re.MULTILINE | re.DOTALL).group(1)
        self.assertIn("gc-heap-tests) return 0", uses)
        self.assertIn("local memory_token=$memory_token_dir", text[text.index("lane_gc() {"):])
        # The summary in J.1's order whatever order the phases ran the steps in.
        self.assertEqual(re.search(r"^STEP_ORDER=\((.*)\)$", text, re.MULTILINE).group(1).split(), STEPS)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            (out / "summary").mkdir()
            result = run_step_harness(SCRIPT, "\n".join([
                "run_step 9 last 60 python3 -c \"print(9)\"",
                "run_step 1b middle 60 python3 -c \"import sys; sys.exit(2)\"",
                "run_step 0 first 60 python3 -c \"print(0)\"",
            ]), out, preamble=f"STEP_ORDER=({' '.join(STEPS)})\nsummary_dir={(out / 'summary').as_posix()}")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            lines = [(out / "summary" / name).read_text(encoding="utf-8").split()[:2]
                     for name in sorted(p.name for p in (out / "summary").iterdir() if p.name[0].isdigit())]
            self.assertEqual(lines, [["0", "first"], ["1b", "middle"], ["9", "last"]])
            self.assertTrue((out / "summary" / "FAILED").exists(), "a lane's failure reaches the verdict")
        # With --with-benches step 5 is the last step listed, alone.
        listed = [line for line in dry_run("--with-benches")[0].stdout.splitlines() if line.startswith("step ")]
        self.assertRegex(listed[-1], r"^step 5 +baseline +limit +3600 s ")
        self.assertEqual(sum(1 for line in listed if re.match(r"^step 5 ", line)), 1)

    def test_step_1ds_selections_are_the_stage6_gates(self):
        # The determinism test's interleaving rows and the soak's selection, verbatim.
        self.assertEqual(filters_of("gc_interleaving_filters"), filters_of("interleaving_filters", STAGE6))
        self.assertEqual(filters_of("gc_soak_filters"), filters_of("soak_filters", STAGE6))
        # Since slice WS-J5a's review: the fault-injection soak's selection under the interpreter.
        self.assertEqual(filters_of("jit_off_fi_soak_filters"), filters_of("fi_soak_filters", STAGE6))

    def test_step_8_expects_the_release_version_of_cargo_the_binary_and_the_changelog(self):
        # 0.11.0, remote objects and loans of parts (the integrator's decision D262); the shell
        # checks all three, in a scratch tree.
        self.assertIn(f"release_version={RELEASE_VERSION}", script_text())
        program = re.search(r"^version_sh='\n(.*?)\n'$", script_text(), re.MULTILINE | re.DOTALL).group(1)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary = root / "manytalk"

            def attempt(workspace: str, line: str, heading: str) -> subprocess.CompletedProcess:
                (root / "Cargo.toml").write_text(f'[workspace.package]\nversion = "{workspace}"\n', encoding="utf-8", newline="\n")
                (root / "CHANGELOG.md").write_text(f"# Changelog\n\n## [Unreleased]\n\n{heading}\n", encoding="utf-8", newline="\n")
                binary.write_text(f"#!/bin/sh\necho '{line}'\n", encoding="utf-8", newline="\n")
                binary.chmod(binary.stat().st_mode | stat.S_IXUSR)
                argv = [BASH, "-c", program, "release-gate-version", str(binary), RELEASE_VERSION]
                return subprocess.run(proctree.args(argv), capture_output=True, text=True, cwd=root)

            good = "manytalk 0.11.0 (image format 4, bytecode 2, runtime layout 16)"
            result = attempt("0.11.0", good, "## [0.11.0] - 2026-12-XX")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            for part in ("workspace version 0.11.0 in Cargo.toml is the release version", "version line matches 0.11.0",
                         "CHANGELOG.md has ## [0.11.0]"):
                self.assertIn(part, result.stdout)
            result = attempt("0.1.0", good, "## [0.11.0] - 2026-12-XX")
            self.assertEqual(result.returncode, 1)
            self.assertIn("the workspace version in Cargo.toml is 0.1.0, not the release version 0.11.0", result.stderr)
            result = attempt("0.11.0", "manytalk 0.1.0 (image format 4, bytecode 2, runtime layout 16)", "## [0.11.0]")
            self.assertEqual(result.returncode, 1)
            self.assertIn("the version line is not", result.stderr)
            result = attempt("0.11.0", good, "## [0.10.2] - 2026-12-28")
            self.assertEqual(result.returncode, 1)
            self.assertIn("CHANGELOG.md has no ## [0.11.0] heading", result.stderr)

    def test_step_3_checks_the_jits_default_as_it_ships(self):
        # Slice WS-J5a (ADR-036 F, D164 (2)): the shell runs a stand-in binary without an option
        # (D269), under the parallel executor, the reference executor and --jit off, rustc's host a
        # stand-in's too; the first two must compile where the JIT compiles and nothing elsewhere, the
        # other two never, and no run may print C.1's notice.
        program = re.search(r"^jit_default_sh='\n(.*?)\n'$", script_text(), re.MULTILINE | re.DOTALL).group(1)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            bin_dir = root / "bin"
            bin_dir.mkdir()
            binary = root / "manytalk"
            binary.write_text(textwrap.dedent("""\
                #!/bin/sh
                off=
                for a in "$@"; do case $a in --reference | off) off=1 ;; esac; done
                c=0; e=0; a=0
                if [ -z "$off" ] && [ "$STANDIN" != dead ]; then c=12; e=40; a=3; fi
                if [ "$STANDIN" = always ]; then c=1; e=1; a=1; fi
                if [ "$STANDIN" = notice ]; then echo "manytalk: the JIT is off: refused (ADR-036 C.1)" >&2; fi
                echo "jit-stats: run: compiled=$c refused=0 entries=$e attempt_entries=$a gc_stress=0" >> "$MANYTALK_JIT_STATS"
                echo "#(4501500 4501500)"
                """), encoding="utf-8", newline="\n")
            binary.chmod(binary.stat().st_mode | stat.S_IXUSR)
            rustc = bin_dir / "rustc"

            def attempt(host: str, standin: str) -> subprocess.CompletedProcess:
                rustc.write_text(f"#!/bin/sh\necho 'rustc 1.0.0'\necho 'host: {host}'\n", encoding="utf-8", newline="\n")
                rustc.chmod(rustc.stat().st_mode | stat.S_IXUSR)
                env = dict(os.environ, STANDIN=standin, PATH=str(bin_dir) + os.pathsep + os.environ.get("PATH", ""))
                argv = [BASH, "-c", program, "release-gate-jit-default", str(binary), "image", str(root)]
                return subprocess.run(proctree.args(argv), capture_output=True, text=True, cwd=root, env=env)

            for host in ("aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"):
                with self.subTest(host=host):
                    result = attempt(host, "")
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    for run in ("plain (run)", "parallel (run --parallel)"):
                        self.assertIn(f"jit-default: {run}: exit 0, answer #(4501500 4501500), compiled=12 entries=40 "
                                      f"attempt_entries=3", result.stdout)
                    self.assertIn("jit-default: reference (run --reference): exit 0, answer #(4501500 4501500), "
                                  "compiled=0", result.stdout)
                    self.assertIn(f"on by default for run and under the parallel executor and compiles on {host}",
                                  result.stdout)
                    result = attempt(host, "dead")
                    self.assertEqual(result.returncode, 1, result.stdout)
                    for run in ("plain", "parallel"):
                        self.assertIn(f"{run} ran no compiled code on {host}, where the JIT compiles", result.stderr)
            result = attempt("aarch64-unknown-linux-gnu", "dead")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("on by default for run and under the parallel executor, off under", result.stdout)
            result = attempt("aarch64-unknown-linux-gnu", "")
            self.assertEqual(result.returncode, 1, result.stdout)
            self.assertIn("jit-default: plain counted compiled code", result.stderr)
            self.assertIn("jit-default: parallel counted compiled code", result.stderr)
            result = attempt("aarch64-apple-darwin", "always")
            self.assertEqual(result.returncode, 1, result.stdout)
            self.assertIn("jit-default: reference counted compiled code", result.stderr)
            self.assertIn("jit-default: parallel-jit-off counted compiled code", result.stderr)
            result = attempt("aarch64-apple-darwin", "notice")
            self.assertEqual(result.returncode, 1, result.stdout)
            self.assertIn("jit-default: parallel printed the notice that the JIT is off", result.stderr)

    def test_no_browser_skips_step_4(self):
        result, _, _ = dry_run("--no-browser")
        self.assertEqual(result.returncode, 0, result.stderr)
        line = next(line for line in result.stdout.splitlines() if re.match(r"^step 4\s", line))
        self.assertIn("skipped", line)
        self.assertIn("--no-browser", line)
        self.assertNotIn("not built yet", result.stdout)

    def test_the_browser_flags_follow_d37_and_the_steps_run_what_j1_names(self):
        text = script_text()
        match = re.search(r"^browser_flags=\((.*?)\)$", text, re.MULTILINE | re.DOTALL)
        self.assertIsNotNone(match)
        flags = shlex.split(match.group(1), comments=True)
        self.assertEqual(flags, FLAGS)
        # No stub is left: every step runs its command (D7.1's stubs and guards are gone).
        self.assertNotIn("stub_step", text)
        self.assertNotIn("help verify", text)
        for part in ("scripts/stage6-gate.sh --seeds", "scripts/stage7-gate.sh --seeds", "scripts/stage8-gate.sh --seeds",
                     "--no-build",
                     "--fixpoint --parallel", "--filter Conformance-Statement", "tools/spec_matrix.py --check",
                     "scripts/check.sh", "tools/browser_legs.py", "tools/baseline_check.py", "--with-benches",
                     "scripts/quickstart-check.sh", "scripts/package.sh --out", 'grep -q "^## \\[$expected\\]" CHANGELOG.md',
                     "cargo build --release -p manytalk", "--features fault-injection", "build corpus -o"):
            self.assertIn(part, text)
        # Step 3 runs the statement under both executors without the flag and with either form
        # (ADR-022 K.4; ADR-028 N.4), since slice WS-J5a under the parallel executor with --jit off
        # too, and checks the JIT's default (ADR-036 F).
        self.assertEqual(re.findall(r"^run_step 3 (\S+)", text, re.MULTILINE),
                         ["statement-reference", "statement-parallel", "statement-reference-level0",
                          "statement-parallel-level0", "statement-reference-broad", "statement-parallel-broad",
                          "statement-parallel-jit-off", "jit-default", "statement-matrix"])
        # Every run_step call carries a numeric limit (or an arithmetic one over the seeds or the legs).
        calls = re.findall(r"^\s*run_step\s+(\S+)\s+(\S+)\s+(\S+)", text, re.MULTILINE)
        self.assertGreaterEqual(len(calls), 18)
        self.assertEqual(sorted({number for number, _, _ in calls}, key=STEPS.index), STEPS)
        for number, name, limit in calls:
            self.assertRegex(number, r"^[0-9][bcd]?$", name)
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

    def test_the_summary_repeats_the_lines_that_say_why(self):
        pattern = re.search(r"^summary_re='(.*)'$", script_text(), re.MULTILINE).group(1)
        said = [
            "1527 tests: 1481 passed, 0 failed, 0 errors, 46 skipped (26.6 s, seed 1)",
            "leftover turns: 6 actor turn(s) outlived the seed of their test, 0 of them of actors the test spawned, "
            "after 6 test(s) — a report, not a failure:",
            "conformance_results: stage gate 6 passed: all 286 row(s) passing",
            "stage-7 gate FAILED",
            "    stage-7 gate passed",
            "stage-8 gate FAILED",
            "    level0_diff: trace check passed: 300 log(s), 41 233 event(s), every read the latest write's",
            "    level0_diff: trace check FAILED: 1 problem(s)",
            "    level0_diff: differential check passed: 1666 test outcome(s), 65 trace(s), 0 workload run(s) compared, "
            "none disagreeing with the oracle",
            "    level0_diff: DISAGREEMENT P.C>>testX: the oracle passed (results.json), under the flag failed: boom (x.json)",
            "fixpoint: 5953 methods, 6672 blocks, 0 differences",
            "workspace version 0.11.0 in Cargo.toml is the release version (ADR-021 G.2, D262)",
            "release-gate: the workspace version in Cargo.toml is 0.1.0, not the release version 0.11.0 (the round sets it, ADR-021 G.2, "
            "D258)",
            "release-gate: CHANGELOG.md has no ## [0.1.0] heading (the round cuts the section, ADR-021 G.6; D262)",
            "jit-default: parallel (run --parallel): exit 0, answer #(4501500 4501500), compiled=12 entries=40 "
            "attempt_entries=3",
            "jit-default: the JIT is on by default under the parallel executor and compiles on aarch64-apple-darwin, "
            "off under the reference executor and with --jit off (ADR-036 F)",
            "release-gate: jit-default: parallel ran no compiled code on aarch64-apple-darwin, where the JIT compiles "
            "(ADR-036 F, D164 (2))",
            "gc_checks: passed: cargo test -p mt-heap at 1,4,8,15 copy threads (MT_COPY_COUNTS): 120 passed, 0 failed, "
            "0 ignored in 3 test binaries",
            "gc_checks: suite-threads-15: equal to the oracle over 958 collections (1575052054 words copied) of its 958",
            "gc_checks: FAILED: C.3's determinism test over seeds 1..300 under --heap-fixed 16M: 1 problem(s)",
            "browser leg --edit: FAILED: edit.complete is false",
            "browser checks: 5 of 7 legs passed; failed: --edit, --inspect",
            "browser checks: 7 throw-away server(s), 7 stopped by a stop line with exit status 0",
            "baseline_check: RESULTS.md has no level-2 section whose heading names the §34.4 baseline (ADR-021 E.3)",
            "baseline_check: commit 4ff745d (from its heading): 60 file(s) changed since: re-measure",
            "baseline_check: machine: not the release machine (D39): the release machine is Mac16,6, 12 performance "
            "and 4 efficiency cores (from its **Machine:** paragraph), this machine is Mac15,14, 24 performance and "
            "8 efficiency cores; a rerun's numbers are data here, not the gate's verdict",
            "baseline_check: bench data G.5's 10 µs bodies inside one transaction (at least 5× on 15 workers): 4.50× — "
            "data on this machine, not the release machine (D39)",
            "baseline_check: category garbage collection: no row",
            "baseline_check: recorded check G.5's 10 µs bodies inside one transaction (at least 5×): 1.79× is under 5×",
            "baseline_check: FAILED: 2 problem(s)",
            "quickstart: line 7: exit status 0 in 26.5 s",
            "quickstart-check: passed: the README quickstart runs on a clean machine",
            "archive: /x/manytalk-0.1.0-macos-arm64.tar.gz (7427476 bytes, 7.1 MiB)",
            "sha256: 69feee29 (/x/manytalk-0.1.0-macos-arm64.tar.gz.sha256)",
        ]
        quiet = [
            "==> the sources and documents: the tracked files of corpus docs README.md CHANGELOG.md SECURITY.md LICENSE",
            "staged: CHANGELOG.md LICENSE README.md SECURITY.md corpus docs kernel.mtimage manytalk",
            "browser leg --edit: python3 tools/browser_check.py --edit <the URL, not shown> /x/edit.png",
            "browser leg --edit: 22 s",
            "browser leg --edit: its throw-away server stopped by a stop line, exit status 0",
            "baseline_check: category ownership checks: `tx_costs`' `Plain` loop | +9.4 %",
            "quickstart: line 7/9 (README.md:61, limit 60 s): target/release/manytalk test",
        ]
        result = subprocess.run(["grep", "-E", pattern], input="\n".join(said + quiet) + "\n",
                                capture_output=True, text=True)
        self.assertEqual(result.stdout.splitlines(), said)

    def test_every_steps_log_is_redacted(self):
        program = re.search(r"^redact_pl='(.*)'$", script_text(), re.MULTILINE).group(1)
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "4-browser-checks.log"
            log.write_text("open http://127.0.0.1:5/?token=0123456789abcdef0123456789abcdef now\n"
                           "\"url\": \"/ws?token=ff00ff00\"\nno secret here\n", encoding="utf-8", newline="\n")
            # The log by a path with forward slashes, as the gate's logs are: perl's in-place edit
            # finds no directory in a Windows path with backslashes (its work file then lands in
            # the current directory, on another drive; ADR-024 C.1).
            subprocess.run(proctree.args(["perl", "-pi", "-e", program, log.as_posix()]), check=True)
            text = log.read_text(encoding="utf-8")
        self.assertEqual(text, "open http://127.0.0.1:5/?token=… now\n\"url\": \"/ws?token=…\"\nno secret here\n")
        self.assertIn('perl -pi -e "$redact_pl" "$log"', script_text())
        self.assertIn('grep -E "$summary_re" "$log"', script_text())


# Step 4's driver over stand-ins: a server printing its URL and waiting for a stop line, and a
# browser check — offering --two-tabs and --edit, not --inspect — that prints the URL it was given
# to both its streams and into its summary, as a careless check might.
SERVER = textwrap.dedent('''\
    #!/usr/bin/env python3
    import sys
    token = "0123456789abcdef0123456789abcdef"
    print(f"serving http://127.0.0.1:43210/?token={token}", flush=True)
    print(f"a careless line on standard error: /?token={token}", file=sys.stderr, flush=True)
    for line in sys.stdin:
        if line.strip() == "stop":
            break
    print("manytalk serve: stopped", file=sys.stderr)
''')

CHECK = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, sys
    def main():
        flags = {"--two-tabs", "--edit"}
        args = [a for a in sys.argv[1:] if a not in flags]
        url, shot = args[0], args[1]
        print("browser_check: driving", url)
        print("browser_check: the token is", url.split("token=")[1], file=sys.stderr)
        summary = {"connection_state": "connected", "connection_state_after": "connected",
                   "initial_view": "browser", "doIt": {"result": "7", "kind": "result", "transcript": "hi from the browser\\n"},
                   "click": {"result": "42", "kind": "result"}, "error_case": {"result": "ZeroDivide", "kind": "error"},
                   "begin": {"ok": True}, "actors": {"ok": True}, "browser": {"definition_ok": True, "heading_ok": True, "source_ok": True}, "approvals": {"ok": True}, "first_work": {"ok": True}, "comment_line": {"ok": True},
                   "page": url, "browser_problems": []}
        if "--two-tabs" in sys.argv:
            summary["two_tabs"] = {"ok": True}
        if "--edit" in sys.argv:
            summary["edit"] = {"ok": True, "complete": False, "note": "the class-header part is slice E8.2's"}
        print(json.dumps(summary, indent=2))
    if __name__ == "__main__":
        main()
''')


class BrowserStepTests(unittest.TestCase):
    TOKEN = "0123456789abcdef0123456789abcdef"

    def test_the_token_never_reaches_the_output_the_summaries_or_the_servers_log(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            server, check = root / "manytalk", root / "browser_check.py"
            for path, text in ((server, SERVER), (check, CHECK)):
                path.write_text(text, encoding="utf-8", newline="\n")
                path.chmod(path.stat().st_mode | stat.S_IXUSR)
            out = root / "browser"
            result = subprocess.run([sys.executable, "-B", str(REPO / "tools" / "browser_legs.py"), "--manytalk", str(server),
                                     "--image", str(root / "kernel.mtimage"), "--out", str(out), "--browser-check", str(check),
                                     "--", "", "--two-tabs", "--edit", "--inspect"],
                                    capture_output=True, text=True, timeout=120)
            output = result.stdout + result.stderr
            saved = "".join(p.read_text(encoding="utf-8") for p in sorted(out.iterdir()) if p.suffix in (".json", ".err"))
            self.assertEqual(result.returncode, 1, output)
            for text in (output, saved):
                self.assertNotIn(self.TOKEN, text)
                self.assertNotRegex(text, r"token=(?!…)")
            self.assertIn("token=…", output)
            self.assertIn("<the URL, not shown>", output)
            self.assertIn("browser leg (none): passed", output)
            self.assertIn("browser leg --two-tabs: passed", output)
            self.assertIn("browser leg --edit: FAILED: edit.complete is false: the class-header part is slice E8.2's", output)
            self.assertIn("browser leg --inspect: FAILED: not built yet: tools/browser_check.py offers no --inspect", output)
            for leg in ("(none)", "--two-tabs", "--edit"):
                self.assertIn(f"browser leg {leg}: its throw-away server stopped by a stop line, exit status 0", output)
            self.assertIn("browser checks: 3 throw-away server(s), 3 stopped by a stop line with exit status 0", output)
            self.assertEqual(sorted(p.name for p in out.iterdir() if p.suffix == ".err"),
                             ["serve-default.err", "serve-edit.err", "serve-two_tabs.err"])
            self.assertIn("browser checks: 2 of 4 legs passed; failed: --edit, --inspect", output)
            self.assertEqual(json.loads((out / "default.json").read_text(encoding="utf-8"))["page"],
                             "http://127.0.0.1:43210/?token=…")

    def test_the_offered_flags_are_read_from_the_checks_main(self):
        self.assertEqual(browser_legs.offered_flags(CHECK), {"--two-tabs", "--edit"})
        flags = browser_legs.offered_flags((REPO / "tools" / "browser_check.py").read_text(encoding="utf-8"))
        self.assertTrue({"--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit"} <= flags, flags)
        self.assertEqual(browser_legs.section_key("--actor-cycle"), "actor_cycle")

    def test_the_verdicts(self):
        good = {"connection_state": "connected", "connection_state_after": "connected", "initial_view": "browser",
                "doIt": {"result": "7", "kind": "result", "transcript": "hi from the browser\n"},
                "click": {"result": "42", "kind": "result"}, "error_case": {"result": "ZeroDivide", "kind": "error"},
                "begin": {"ok": True}, "actors": {"ok": True}, "browser": {"definition_ok": True, "heading_ok": True, "source_ok": True}, "approvals": {"ok": True}, "first_work": {"ok": True}, "comment_line": {"ok": True},
                "browser_problems": []}
        self.assertEqual(browser_legs.verdict("", good), [])
        broken = dict(good, click={"result": "", "kind": "busy"}, browser_problems=["log.error: 404"])
        problems = browser_legs.verdict("", broken)
        self.assertIn("not: the Do it click answered 42", problems)
        self.assertTrue(any("console problems" in p for p in problems))
        self.assertEqual(browser_legs.verdict("--regions", {"regions": {"ok": True, "complete": True}}), [])
        self.assertEqual(browser_legs.verdict("--attempts", {"attempts": {"ok": False, "held": True, "families": False,
                                                                          "rendering": {"ok": False}}}),
                         ["attempts.ok is False (failed: families, rendering)"])
        self.assertEqual(browser_legs.verdict("--inspect", {"error": "boom"}),
                         ["error: boom", "the summary has no 'inspect' section"])

    def test_the_summary_is_the_last_json_object(self):
        self.assertEqual(browser_legs.summary_of('noise {\n{\n  "a": 1\n}\n'), {"a": 1})
        self.assertEqual(browser_legs.summary_of("{}\n"), {})
        self.assertIsNone(browser_legs.summary_of("Traceback: no summary\n"))


if __name__ == "__main__":
    unittest.main()
