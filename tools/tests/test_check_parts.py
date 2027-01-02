"""Tests for scripts/check.sh's parts (decision D269): ``--part NAME`` runs one part of the check,
and the parts together are the whole. The script runs here in a checkout of stand-ins — ``cargo``,
``rustc``, ``python3`` and the three ``manytalk`` binaries are shell scripts that write down how
they were called and what of the environment decides what they do —, once whole and once for each
part, so that a run, a lane or a build that belongs to no part, or to a part with other flags, fails
here. Then what a system cannot run: the end of the check names it, on Linux the JIT's gates, the
Windows targets that are not installed, an assembler that is missing. And the workflow that runs the
parts at GitHub, ``.github/workflows/checks.yml``: every part has a job, a job has a time limit, and
nothing there has more rights than reading."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path

from helpers import BASH, REPO

import proctree

CHECK = REPO / "scripts" / "check.sh"
WORKFLOW = REPO / ".github" / "workflows" / "checks.yml"
PARTS = ["lint", "tools", "tests", "solo", "features", "level0", "suite", "verify", "tessera", "jit"]
MAC, LINUX = "aarch64-apple-darwin", "x86_64-unknown-linux-gnu"
WINDOWS_TARGETS = ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")

# A call's line: the program, the variables that decide what it does, its arguments. Each call has a file of
# its own: a line can be longer than what a shell writes at once, and runs that go side by side would write
# theirs into each other.
NOTE = """note() {
    local line
    line="$1 $(env | grep -E '^(MANYTALK_|CARGO_TARGET_DIR=|RUSTDOCFLAGS=)' | LC_ALL=C sort | tr '\\n' ' ')"
    shift
    printf '%s| %s\\n' "$line" "$*" > "$(mktemp "$STAND_IN_CALLS/XXXXXXXXXX")"
    # As a test that forgets its own: a file left in the temporary directory, whose name is noted.
    printf '%s|%s|%s\\n' "${TMPDIR:-}" "${TMP:-}" "${TEMP:-}" > "$(mktemp "$STAND_IN_CALLS/../places/XXXXXXXXXX")"
    mktemp "${TMPDIR:-/nowhere}/left-XXXXXX" > /dev/null
}
"""
CARGO = "#!/bin/bash\n" + NOTE + 'note cargo "$@"\n'
RUSTC = """#!/bin/bash
case $1 in
    -vV) printf 'rustc 1.0.0\\nhost: %s\\n' "$STAND_IN_HOST" ;;
    --print) echo "$STAND_IN_SYSROOT" ;;
esac
"""
# The interpreter itself for the script's own one-liners; else the tool noted, and what the script
# reads of the tools' work written.
PYTHON = "#!/bin/bash\n" + NOTE + """for argument in "$@"; do
    if [[ $argument == -c ]]; then exec "$STAND_IN_PYTHON" "$@"; fi
done
note python3 "$@"
all="$*"
case $all in
    *suite_shards.py*)
        out=${all##*--out }
        mkdir -p "$out"
        echo "--filter=one" > "$out/shard-1.args"
        echo "--filter=two" > "$out/shard-2.args" ;;
    *golden_check.py*)
        if [[ -n ${STAND_IN_NO_ASSEMBLER:-} ]]; then echo "golden_check: skipped, no assembler installed"; fi ;;
esac
"""
MANYTALK = "#!/bin/bash\n" + NOTE + """note "$0" "$@"
if [[ -n ${MANYTALK_LOCAL_REPORT:-} ]]; then
    echo "local-space: objects=5 violations=0 foreign=0 compactions=2 stop_words=9" > "$MANYTALK_LOCAL_REPORT"
fi
while [[ $# -gt 0 ]]; do
    if [[ $1 == -o ]]; then echo "written" > "$2"; fi
    shift
done
"""


@unittest.skipIf(proctree.WINDOWS, "the stand-in programs are shell scripts, which Windows does not start")
class PartsTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "checkout"
        self.write("scripts/check.sh", CHECK.read_text(encoding="utf-8"))
        self.write("scripts/own-tmp.sh", (REPO / "scripts" / "own-tmp.sh").read_text(encoding="utf-8"))
        # The system's temporary directory, as the runs here are told.
        self.system = Path(tmp.name).resolve() / "system"
        self.system.mkdir()
        often = (REPO / "scripts" / "often-collected.txt").read_text(encoding="utf-8")
        self.write("scripts/often-collected.txt", often)
        for name in often.split("\n"):
            if name and not name.startswith("#"):
                self.write(f"corpus/Some-Tests/{name}.class.st", "")
        for name, text in (("cargo", CARGO), ("rustc", RUSTC), ("python3", PYTHON)):
            self.write(f"bin/{name}", text)
        for directory in ("debug", "release", "barrier-verify/release"):
            self.write(f"target/{directory}/manytalk", MANYTALK)
        (self.root / "target" / "check-level0").mkdir()
        self.targets(*WINDOWS_TARGETS)

    def write(self, name: str, text: str) -> None:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        path.chmod(0o755)

    def targets(self, *names: str) -> None:
        """The toolchain's installed targets, these alone."""
        installed = self.root / "sysroot" / "lib" / "rustlib"
        installed.mkdir(parents=True, exist_ok=True)
        for old in installed.iterdir():
            old.rmdir()
        for name in names:
            (installed / name).mkdir()

    def check(self, *arguments: str, host: str = MAC, **variables: str) -> tuple[subprocess.CompletedProcess, list[str]]:
        """The script's run and the calls it made."""
        calls, places = self.root / "calls", self.root / "places"
        for directory in (calls, places):
            shutil.rmtree(directory, ignore_errors=True)
            directory.mkdir()
        environment = {name: value for name, value in os.environ.items()
                       if not name.startswith(("MANYTALK_", "MT_", "CARGO", "RUST"))}
        environment.update(PATH=f"{self.root / 'bin'}{os.pathsep}{environment['PATH']}", STAND_IN_CALLS=str(calls),
                           STAND_IN_HOST=host, STAND_IN_SYSROOT=str(self.root / "sysroot"),
                           STAND_IN_PYTHON=sys.executable, TMPDIR=str(self.system), **variables)
        done = subprocess.run([BASH, str(self.root / "scripts" / "check.sh"), *arguments], env=environment,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=300)
        return done, [line for call in sorted(calls.iterdir()) for line in call.read_text(encoding="utf-8").splitlines()]

    @staticmethod
    def pairs(calls: list[str]) -> tuple[Counter, set[str]]:
        """The calls without the pairing of the ``--low-latency`` legs, which a part asks of its own
        legs alone, and what is asked there, option by option."""
        asked, rest = set(), []
        for call in calls:
            if "level0_diff.py results" in call and "/low-latency-" in call:
                asked.update(re.split(r" (?=--)", call.split("results ", 1)[1]))
            else:
                rest.append(call)
        return Counter(rest), asked

    def test_the_parts_together_are_the_whole(self):
        done, calls = self.check()
        self.assertEqual(done.returncode, 0, done.stdout[-4000:])
        self.assertIn("==> all gates passed", done.stdout)
        self.assertNotIn("not run on this system", done.stdout)
        whole, asked = self.pairs(calls)
        self.assertGreater(len(whole), 80)
        self.assertEqual(len(asked), 8, "four legs paired, one of them in two shards; all but the stress leg counted")
        together, asked_together = Counter(), set()
        for part in PARTS:
            with self.subTest(part=part):
                done, calls = self.check("--part", part)
                self.assertEqual(done.returncode, 0, done.stdout[-4000:])
                self.assertIn(f"==> the part {part} passed", done.stdout)
                self.assertNotIn("all gates passed", done.stdout)
                own, asked_here = self.pairs(calls)
                self.assertTrue(own, "a part that runs nothing")
                together |= own
                asked_together |= asked_here
        self.assertEqual(asked_together, asked)
        # The whole's image comes from the debug binary; a part that builds none has its own from
        # the release binary, the same bytes.
        image = [call for call in together if "/target/release/manytalk" in call and "| build corpus -o" in call]
        self.assertEqual(len(image), 1, image)
        del together[image[0]]
        self.assertEqual(sorted((together - whole).elements()), [], "a part runs what the whole does not")
        self.assertEqual(sorted((whole - together).elements()), [], "no part runs what the whole does")

    def test_a_group_at_a_time_runs_the_same(self):
        whole = Counter(self.check("--part", "verify")[1])
        done, calls = self.check("--part", "verify", MT_TAIL_JOBS="3")
        self.assertEqual(done.returncode, 0, done.stdout[-4000:])
        self.assertEqual(Counter(calls), whole)
        self.assertEqual(self.check("--part", "verify", MT_TAIL_JOBS="0")[0].returncode, 2)

    def test_nothing_is_written_into_the_systems_temporary_directory(self):
        # Every program of the check finds one directory of the run's own in the three variables that name
        # one, and each leaves a file there; afterwards the system's is as it was.
        (self.system / "another's").write_text("", encoding="utf-8")
        done, _ = self.check()
        self.assertEqual(done.returncode, 0, done.stdout[-2000:])
        self.assertTrue(done.stdout.rstrip().splitlines()[-1].startswith("==> all gates passed"), done.stdout[-300:])
        places = {line for call in (self.root / "places").iterdir()
                  for line in call.read_text(encoding="utf-8").splitlines()}
        self.assertEqual(len(places), 1, places)
        place, *others = places.pop().split("|")
        self.assertEqual(others, [place, place])
        self.assertRegex(place, rf"^{re.escape(str(self.system))}/mtt\d+\.\w{{4}}$")
        self.assertEqual([path.name for path in self.system.iterdir()], ["another's"])

    def test_what_a_failed_check_wrote_stays_and_the_last_line_says_where(self):
        self.write("bin/cargo", CARGO + 'case $* in fmt*) exit 1 ;; esac\n')
        done, _ = self.check("--part", "lint")
        self.assertEqual(done.returncode, 1, done.stdout[-2000:])
        (stays,) = self.system.iterdir()
        self.assertEqual(done.stdout.rstrip().splitlines()[-1],
                         f"check.sh: what the tests wrote stays in {stays}; a run after a day removes it")
        self.assertEqual(len(list(stays.glob("left-*"))), 1)

    def test_the_arguments(self):
        done, calls = self.check("--parts")
        self.assertEqual((done.returncode, done.stdout.split()), (0, PARTS))
        self.assertEqual(calls, [])
        for arguments in (("--part",), ("--part", "all"), ("--part", "lint tools"), ("lint",)):
            with self.subTest(arguments=arguments):
                done, calls = self.check(*arguments)
                self.assertEqual((done.returncode, calls), (2, []), done.stdout)
        done, _ = self.check("--help")
        self.assertEqual(done.returncode, 0)
        for part in PARTS:
            self.assertRegex(done.stdout, rf"(?m)^  {part} ")

    def test_linux_names_what_it_does_not_run(self):
        self.targets()
        done, calls = self.check(host=LINUX, STAND_IN_NO_ASSEMBLER="1")
        self.assertEqual(done.returncode, 0, done.stdout[-4000:])
        self.assertIn("==> all gates passed", done.stdout)
        end = done.stdout[done.stdout.index("==> not run on this system"):]
        for what in ("clippy and rustdoc for Windows (ADR-024 A.5): not installed: x86_64-pc-windows-msvc "
                     "aarch64-pc-windows-msvc", "the JIT's arm64 golden encodings: no assembler installed",
                     "the JIT's x86-64 golden encodings and listing: no assembler installed"):
            self.assertIn(f"  {what}", end)
        # Since 0.12 an archive is made for Linux on x86-64 too, so the notice's list has it.
        self.assertNotIn("the third-party notice's list", end)
        # And the JIT compiles there.
        self.assertNotIn("the JIT's gates", end)
        self.assertNotEqual([call for call in calls if "--jit on" in call], [])
        self.assertEqual([call for call in calls if "windows-msvc" in call], [])

    def test_with_the_targets_linux_lints_for_windows(self):
        done, calls = self.check("--part", "lint", host=LINUX)
        self.assertEqual(done.returncode, 0, done.stdout[-4000:])
        self.assertNotIn("not run on this system", done.stdout)
        self.assertEqual(len([call for call in calls if "windows-msvc" in call]), 5)

    def test_the_mac_needs_the_targets(self):
        self.targets(WINDOWS_TARGETS[0])
        done, _ = self.check("--part", "lint")
        self.assertEqual(done.returncode, 1)
        self.assertIn(f"the target {WINDOWS_TARGETS[1]} is not installed", done.stdout)

    def test_the_part_of_the_jit_fails_where_nothing_of_it_runs(self):
        arm = "aarch64-unknown-linux-gnu"
        done, calls = self.check("--part", "jit", host=arm)
        self.assertEqual((done.returncode, calls), (1, []))
        self.assertIn(f"nothing of the part jit runs on {arm}", done.stdout)


class WorkflowTests(unittest.TestCase):
    """The workflow as text: the tools read no YAML (standard library only)."""

    workflow = WORKFLOW

    def setUp(self) -> None:
        # Without its comments, but with the version beside an action's hash.
        text = self.workflow.read_text(encoding="utf-8")
        self.lines = [line for line in text.splitlines() if line.strip() and not line.lstrip().startswith("#")]
        self.text = "\n".join(self.lines)

    def test_every_part_has_its_job(self):
        jobs = [dict(field.split(": ", 1) for field in found.split(", "))
                for found in re.findall(r"^ +- \{ (.*) \}$", self.text, re.MULTILINE)]
        on = {}
        for job in jobs:
            on.setdefault(job["system"], []).append(job["part"])
            self.assertIn(job["part"], PARTS)
            self.assertLessEqual(int(job["minutes"]), 90, job)
        self.assertEqual(sorted(on["Linux"]), sorted(PARTS))
        self.assertEqual(sorted(on["Windows"]), ["jit", "suite"])
        self.assertEqual(on["macOS"], ["suite"], "the JIT is off on GitHub's Macs, which are virtual machines")
        self.assertIn("scripts/check.sh --part", self.text)
        self.assertEqual(self.text.count("runs-on:"), self.text.count("timeout-minutes:"))

    def test_it_can_only_read(self):
        self.assertIn("\npermissions:\n  contents: read\n", self.text)
        self.assertEqual(self.text.count("permissions:"), 1)
        for word in ("secrets.", "github.token", "GITHUB_TOKEN", "pull_request_target", "workflow_run", "self-hosted"):
            self.assertNotIn(word, self.text)
        self.assertIn("persist-credentials: false", self.text)

    def test_every_action_is_named_by_its_commit_and_its_version(self):
        actions = [line.strip() for line in self.lines if re.match(r"\s*(- )?uses:", line)]
        self.assertTrue(actions)
        for action in actions:
            self.assertRegex(action, r"^(- )?uses: actions/[\w-]+@[0-9a-f]{40} # v\d+\.\d+\.\d+$")


class PackageWorkflowTests(WorkflowTests):
    """The Linux archive's own workflow (.github/workflows/package.yml), with the same rights."""

    workflow = WORKFLOW.with_name("package.yml")

    def test_every_part_has_its_job(self):
        # Another workflow than the check's: it makes the archive and tries it, and runs for no push to main.
        self.assertNotIn("check.sh", self.text)
        self.assertIn('on:\n  push:\n    branches: ["package/**"]\n  workflow_dispatch:\n', self.text)
        self.assertIn("\nname: package\n", "\n" + self.text)
        self.assertIn("group: ${{ github.workflow }}-${{ github.ref }}", self.text)
        self.assertIn("scripts/package.sh --out", self.text)
        self.assertGreaterEqual(len(re.findall(r"^ +try \S+:\S+", self.text, re.MULTILINE)), 2)
        self.assertNotIn("upload", self.text, "the archive stays on the machine that made it")

    def test_there_is_no_other_workflow(self):
        # So that each one's rights are tested here.
        self.assertEqual(sorted(path.name for path in WORKFLOW.parent.iterdir()), ["checks.yml", "package.yml"])


if __name__ == "__main__":
    unittest.main()
