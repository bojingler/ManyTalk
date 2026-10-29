"""Tests for scripts/release-gate.sh, the release gate of ManyTalk 0.1 as one command (ADR-021
J.1; WS-D7.1 laid down the frame, WS-D7.2 completed it), as test_stage6_gate.py tests the stage-6
gate: the script parses and answers --help; a dry run lists the ten steps of J.1, every one with
its real command and its limit, and runs nothing; --with-benches, --no-browser and --no-build
change what J.1 says they change; the browser step's flag list follows D37 (no --cancel), and a
leg tools/browser_check.py does not offer yet is listed as not built yet; the statement's filter
selects the statement's tests, which the corpus defines; and the session token never reaches a
log — tools/browser_legs.py, step 4's driver, run against a stand-in server and a stand-in
browser check that both print the URL, shows neither the URL nor the token in its output, its
saved summaries or the server's log, every ``token=…`` redacted, and every step's log is redacted
again by the gate; the driver's verdicts over the summaries' shapes."""

from __future__ import annotations

import contextlib
import functools
import io
import json
import re
import shlex
import stat
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO

import browser_legs
import conformance_sync
import matrixlib

SCRIPT = REPO / "scripts" / "release-gate.sh"
STATEMENT_ROWS = tuple(f"R-21.1-{n:02d}" for n in range(1, 9))
FLAGS = ["", "--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit", "--inspect"]


@functools.cache
def script_text() -> str:
    return SCRIPT.read_text(encoding="utf-8")


@functools.cache
def corpus_tests() -> frozenset[str]:
    """``Package.Class>>selector`` of every instance-side ``test*`` method of the corpus."""
    scan = conformance_sync.scan_corpus()
    return frozenset(m.test_id for m in scan.methods
                     if not m.class_side and m.selector.startswith("test"))


def dry_run(*flags: str) -> tuple[subprocess.CompletedProcess, Path, bool]:
    """The gate's dry run into a temporary output directory that must stay absent: the result, the
    directory it named, and whether the run created it (the temporary directory is removed)."""
    with tempfile.TemporaryDirectory(prefix="release-gate-test-") as tmp:
        out = Path(tmp) / "out"
        result = subprocess.run(["bash", str(SCRIPT), "--dry-run", "--out", str(out), *flags],
                                capture_output=True, text=True, cwd=REPO)
        return result, out, out.exists()


def listed_steps(stdout: str) -> dict[int, list[tuple[str, str]]]:
    steps: dict[int, list[tuple[str, str]]] = {}
    for line in stdout.splitlines():
        match = re.match(r"^step (\d)\s+(\S+)\s+(.*)$", line)
        if match:
            steps.setdefault(int(match.group(1)), []).append((match.group(2), match.group(3)))
    return steps


def command_of(steps: dict, number: int, name: str) -> tuple[int, str]:
    """A listed step's limit and command."""
    rest = dict(steps[number])[name]
    match = re.match(r"^limit\s+(\d+) s\s+(.*)$", rest)
    if match is None:
        raise AssertionError(f"step {number} {name} lists no limit: {rest}")
    return int(match.group(1)), match.group(2)


class ReleaseGateScriptTests(unittest.TestCase):
    def test_the_script_parses_and_answers_help(self):
        result = subprocess.run(["bash", "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run(["bash", str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for flag in ("--seeds N", "--out DIR", "--dry-run", "--no-build", "--no-browser", "--with-benches"):
            self.assertIn(flag, result.stdout)
        for part in ("ADR-021 J.1", "tools/browser_legs.py", "tools/baseline_check.py", "scripts/quickstart-check.sh",
                     "scripts/package.sh --out DIR/package --no-build", "token=… redacted"):
            self.assertIn(part, result.stdout)
        for number in range(10):
            self.assertRegex(result.stdout, rf"(?m)^\s*{number}\. ")
        result = subprocess.run(["bash", str(SCRIPT), "--seeds", "0"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        result = subprocess.run(["bash", str(SCRIPT), "--bogus"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("unknown argument", result.stderr)

    def test_the_dry_run_lists_every_steps_real_command_and_limit_and_runs_nothing(self):
        result, out, created = dry_run("--seeds", "7")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(created, "a dry run creates no output directory")
        self.assertEqual(result.stderr, "")
        steps = listed_steps(result.stdout)
        self.assertEqual(sorted(steps), list(range(10)), result.stdout)
        self.assertEqual(sum(len(v) for v in steps.values()), 14)
        image = f"{out}/kernel.mtimage"
        expected = {
            (0, "build-release"): (3600, "cargo build --release -p manytalk"),
            (0, "build-fi"): (3600, "cargo build --release --features fault-injection -p manytalk --target-dir target/fi"),
            (0, "image"): (600, f"./target/release/manytalk build corpus -o {image}"),
            (1, "stage6-gate"): (3600 + 12 * 7, f"scripts/stage6-gate.sh --seeds 7 --out {out}/stage6 --no-build --dry-run"),
            (2, "fixpoint"): (1800, f"./target/release/manytalk verify corpus {image} --fixpoint --parallel"),
            (3, "statement-reference"): (600, f"./target/release/manytalk test --image {image} --filter Conformance-Statement "
                                              f"--coverage -o {out}/statement.json"),
            (3, "statement-parallel"): (600, f"./target/release/manytalk test --image {image} --parallel --filter "
                                             f"Conformance-Statement --coverage -o {out}/statement-parallel.json"),
            (3, "statement-matrix"): (600, "python3 tools/spec_matrix.py --check"),
            (4, "browser-checks"): (600 + 600 * len(FLAGS), f"python3 -B tools/browser_legs.py --manytalk ./target/release/manytalk "
                                                            f"--image {image} --out {out}/browser --leg-limit 600 -- "
                                                            + " ".join(f or "''" for f in FLAGS)),
            (5, "baseline"): (120, "python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md"),
            (6, "quickstart"): (1800, "scripts/quickstart-check.sh"),
            (7, "check"): (3600, "scripts/check.sh"),
            (8, "version"): (60, "bash -c <release-gate-version> ./target/release/manytalk 0.1.0"),
            (9, "package"): (1800, f"scripts/package.sh --out {out}/package --no-build"),
        }
        for (number, name), (limit, command) in expected.items():
            with self.subTest(step=number, name=name):
                self.assertEqual(command_of(steps, number, name), (limit, command))
        self.assertIn("nothing run", result.stdout)
        # A leg tools/browser_check.py does not offer yet is listed as not built yet (--inspect was, until WS-E8.3).
        offered = set(subprocess.run(["python3", "-B", str(REPO / "tools" / "browser_legs.py"), "--offered"],
                                     capture_output=True, text=True, check=True).stdout.split())
        for flag in FLAGS[1:]:
            self.assertEqual(f"({flag}: not built yet" in result.stdout, flag not in offered, flag)

    def test_with_benches_reruns_the_regression_rows(self):
        result, _, _ = dry_run("--with-benches")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(command_of(listed_steps(result.stdout), 5, "baseline"),
                         (3600, "python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches"))

    def test_a_full_run_lets_the_stage6_gate_write_the_matrix(self):
        result, _, _ = dry_run("--seeds", "1000", "--no-build")
        self.assertEqual(result.returncode, 0, result.stderr)
        stage6 = next(line for line in result.stdout.splitlines() if "stage6-gate.sh" in line)
        self.assertNotIn("--dry-run", stage6)
        self.assertNotIn("build-release", result.stdout)
        self.assertNotIn("build-fi", result.stdout)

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
        # D37, question 6: the --cancel leg is cut; only the comments that say so mention it.
        code_lines = [line for line in text.splitlines() if not line.lstrip().startswith("#")]
        self.assertFalse([line for line in code_lines if "--cancel" in line])
        # No stub is left: every step runs its command (D7.1's stubs and guards are gone).
        self.assertNotIn("stub_step", text)
        self.assertNotIn("help verify", text)
        for part in ("scripts/stage6-gate.sh --seeds", "--no-build", "--fixpoint --parallel",
                     "--filter Conformance-Statement", "tools/spec_matrix.py --check", "scripts/check.sh",
                     "tools/browser_legs.py", "tools/baseline_check.py", "--with-benches", "scripts/quickstart-check.sh",
                     "scripts/package.sh --out", 'grep -q "^## \\[$expected\\]" CHANGELOG.md',
                     "cargo build --release -p manytalk", "--features fault-injection", "build corpus -o"):
            self.assertIn(part, text)
        # Every run_step call carries a numeric limit (or an arithmetic one over the seeds or the legs).
        calls = re.findall(r"^\s*run_step\s+(\S+)\s+(\S+)\s+(\S+)", text, re.MULTILINE)
        self.assertGreaterEqual(len(calls), 15)
        self.assertEqual(sorted({int(number) for number, _, _ in calls}), list(range(10)))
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

    def test_the_summary_repeats_the_lines_that_say_why(self):
        pattern = re.search(r"^summary_re='(.*)'$", script_text(), re.MULTILINE).group(1)
        said = [
            "1527 tests: 1481 passed, 0 failed, 0 errors, 46 skipped (26.6 s, seed 1)",
            "leftover turns: 6 actor turn(s) outlived the seed of their test, 0 of them of actors the test spawned, "
            "after 6 test(s) — a report, not a failure (ADR-022 J row 8):",
            "conformance_results: stage gate 6 passed: all 286 row(s) passing",
            "fixpoint: 5953 methods, 6672 blocks, 0 differences",
            "release-gate: CHANGELOG.md has no ## [0.1.0] heading (round 3 cuts the section, ADR-021 G.6)",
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
                           "\"url\": \"/ws?token=ff00ff00\"\nno secret here\n", encoding="utf-8")
            subprocess.run(["perl", "-pi", "-e", program, str(log)], check=True)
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
                   "initial_view": "browser", "doIt": {"result": "7", "kind": "result", "transcript": "hi from the browser"},
                   "click": {"result": "42", "kind": "result"}, "error_case": {"result": "ZeroDivide", "kind": "error"},
                   "actors": {"ok": True}, "browser": {"definition_ok": True, "heading_ok": True, "source_ok": True},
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
                path.write_text(text, encoding="utf-8")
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
                "actors": {"ok": True}, "browser": {"definition_ok": True, "heading_ok": True, "source_ok": True},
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
