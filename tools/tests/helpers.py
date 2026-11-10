"""Shared fixtures for the tools tests: temporary corpus trees and matrices; since slice WS-N1.2
the bash the scripts run under and a harness for a gate's step runner (ADR-024 C.2).

Run the suite with ``python3 -B -m unittest discover -s tools/tests`` from the repository root.
Fixture files are written with LF on every platform (ADR-024 B.7).
"""

from __future__ import annotations

import contextlib
import io
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent
REPO = TOOLS.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import matrixlib  # noqa: E402
import proctree  # noqa: E402
from matrixlib import Requirement  # noqa: E402

# The statuses a committed row may read where a test checks the committed matrix (ADR-029 K row 7;
# slice WS-K13): a stage's gate records a row `passing` in its first run over 1000 seeds, so a test
# of the committed plan reads the status and accepts either — pinning the day's status failed the
# gates of 0.2.0 and 0.3.0 (36c8d8e2, 700b76a8) —, and `failing`, `missing` or `withdrawn` still
# fail it.
GATE_STATUSES = ("planned", "passing")

# The bash the scripts run under: PATH's — on Windows Git Bash's, never System32's, which is WSL's
# (ADR-024 C.2, item 3).
BASH = proctree.which("bash")


def run_step_harness(script: Path, calls: str, out: Path, platform: str = "windows") -> subprocess.CompletedProcess:
    """Runs ``calls`` — ``run_step …`` lines — against a gate script's own step runner, taken from
    its text (its ``limit_pl``, ``redact_pl`` and ``summary_re`` strings and its ``record`` and
    ``run_step`` functions), with ``platform`` as the script's ``$platform`` (``windows``: the
    Windows branch on any machine, ADR-024 C.2) and ``out`` as its ``$out``, in the repository's root
    as the scripts run; answers the run, whose standard output ends with ``failed=<0|1>``."""
    text = script.read_text(encoding="utf-8")
    parts = []
    for name in ("limit_pl", "redact_pl", "summary_re"):
        match = re.search(rf"^{name}='.*?'$", text, re.MULTILINE | re.DOTALL)
        if match:
            parts.append(match.group(0))
    for function in ("record", "run_step"):
        match = re.search(rf"^{function}\(\) \{{\n.*?^\}}$", text, re.MULTILINE | re.DOTALL)
        if match:
            parts.append(match.group(0))
    program = "\n".join(["set -uo pipefail", f"platform={platform}", 'out="$1"', "dry_run=", "summary=()", "failed=0",
                         "listed=0", *parts, calls, 'printf "failed=%s\\n" "$failed"'])
    # On Windows the program travels in MSYS's quoting (proctree.args): it holds regular expressions
    # that MSYS would glob in an unquoted argument.
    return subprocess.run(proctree.args([BASH, "-c", program, "harness", out.as_posix()]), capture_output=True,
                          text=True, cwd=REPO, timeout=120)


def gate_steps(text: str) -> dict[str, str]:
    """A stage gate's ``run_step NAME LIMIT COMMAND`` calls, continuation lines joined: name →
    command (the last call of a name)."""
    joined = re.sub(r"\s*\\\n\s*", " ", text)
    steps = {}
    for line in joined.splitlines():
        match = re.match(r'^\s*run_step\s+("?[^"\s]+"?)\s+(\S+)\s+(.*)$', line)
        if match:
            steps[match.group(1).strip('"')] = match.group(3)
    return steps


def check_stage_gate_windows_branch(case: unittest.TestCase, script: Path, gate: str,
                                    threaded: tuple[str, ...], unthreaded: tuple[str, ...] = ()) -> None:
    """ADR-024 G.3 and C.2 (slice WS-N1.2), for a stage gate: ``--test-threads`` refuses what is no
    positive count and is documented; the Rust rows and the exit tests (``threaded``) carry it,
    the model check (``unthreaded``) does not; the summary names the toolchain; and the Windows
    branch's step runner — run here through the platform switch — runs a step under
    tools/proctree.py, reads its peak from the log and reports the limit's status 124."""
    for bad in ("0", "x"):
        result = subprocess.run([BASH, str(script), "--test-threads", bad], capture_output=True, text=True)
        case.assertEqual(result.returncode, 2, bad)
        case.assertIn("--test-threads needs a positive count", result.stderr)
    case.assertIn("--test-threads N", subprocess.run([BASH, str(script), "--help"], capture_output=True,
                                                     text=True).stdout)
    text = script.read_text(encoding="utf-8")
    steps = gate_steps(text)
    for name in threaded:
        case.assertIn('${rust_threads[@]+"${rust_threads[@]}"}', steps[name], name)
    for name in unthreaded:
        case.assertNotIn("rust_threads", steps[name], name)
    case.assertIn("tools/machine.py test-threads", text)
    case.assertIn("rustc --version", text[text.rindex("gate over %s seed(s)"):])
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        result = run_step_harness(script, "\n".join([
            "run_step demo 60 python3 -c \"import sys; print('demo out'); sys.exit(3)\"",
            "run_step slow 1 python3 -c \"import time; time.sleep(30)\"",
        ]), out)
        case.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        case.assertRegex(result.stdout, r"demo +FAILED \(exit 3\) +\d+ s +\d+ MB")
        case.assertRegex(result.stdout, r"slow +FAILED \(exit 124, time limit\)")
        case.assertTrue(result.stdout.rstrip().endswith("failed=1"), result.stdout)
        log = (out / "demo.log").read_text(encoding="utf-8")
        case.assertIn("demo out", log)
        case.assertRegex(log, r"proctree: peak memory \d+ MB \(.*\); exit status 3 after")
        case.assertIn(f"{gate}: the limit of 1 s passed; stopping the step",
                      (out / "slow.log").read_text(encoding="utf-8"))

SOURCE = "spec/foundation_specification.md:8134"


def req(id_: str, stage: int = 1, tests: tuple[str, ...] | list[str] = (), status: str = "missing",
        group: str = "general", text: str | None = None, notes: str = "") -> Requirement:
    return Requirement(id_, group, text or f"requirement {id_}", SOURCE, stage, list(tests), status, notes)


def tonel_class(name: str, package: str, methods: str, superclass: str = "TestCase") -> str:
    """A Tonel class file with ``methods`` (already in Tonel method syntax) appended."""
    return textwrap.dedent(f'''
        "
        I am {name}; my comment mentions a stray ] and a stray [ on purpose.
        "
        Class {{
        \t#name : #{name},
        \t#superclass : #{superclass},
        \t#category : #'{package}'
        }}

        ''').lstrip("\n") + textwrap.dedent(methods).lstrip("\n")


def test_method(class_name: str, selector: str, ids: tuple[str, ...] | list[str], body: str = "\tself assert: true",
                class_side: bool = False, category: str = "tests") -> str:
    side = " class" if class_side else ""
    pragmas = "".join(f"\t<conforms: '{id_}'>\n" for id_ in ids)
    return f"{{ #category : #{category} }}\n{class_name}{side} >> {selector} [\n{pragmas}{body}\n]\n\n"


class ToolCase(unittest.TestCase):
    """A temporary directory with helpers to lay out corpus files and matrices."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.matrix_path = self.root / "conformance" / "matrix.toml"
        self.coverage_path = self.root / "docs" / "coverage.md"
        self.corpus_path = self.root / "corpus"

    def write(self, rel: str, content: str) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(textwrap.dedent(content).lstrip("\n"), encoding="utf-8", newline="\n")
        return path

    def write_corpus(self, files: dict[str, str]) -> Path:
        """``{"Package/File.st": content}`` below ``<tmp>/corpus``; packages get a manifest."""
        self.corpus_path.mkdir(parents=True, exist_ok=True)
        for rel, content in files.items():
            self.write(f"corpus/{rel}", content)
        for package_dir in {p.parent for p in self.corpus_path.rglob("*.st")}:
            manifest = package_dir / "package.st"
            if not manifest.exists() and package_dir != self.corpus_path:
                manifest.write_text(f"Package {{ #name : #'{package_dir.name}' }}\n", encoding="utf-8", newline="\n")
        return self.corpus_path

    def write_matrix(self, reqs: list[Requirement]) -> Path:
        matrixlib.write_matrix(reqs, self.matrix_path)
        matrixlib.write_coverage(reqs, self.coverage_path)
        return self.matrix_path

    def read_matrix(self) -> dict[str, Requirement]:
        return {r.id: r for r in matrixlib.load_matrix(self.matrix_path)}

    def paths(self) -> list[str]:
        return ["--corpus", str(self.corpus_path), "--matrix", str(self.matrix_path),
                "--coverage", str(self.coverage_path)]

    @staticmethod
    def run_main(main, argv: list[str]) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = main(argv)
        return code, out.getvalue(), err.getvalue()
