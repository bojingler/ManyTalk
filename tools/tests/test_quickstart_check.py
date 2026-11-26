"""Tests for tools/quickstart_check.py, the half of scripts/quickstart-check.sh that reads and runs
README.md's quickstart block (ADR-021 G.5 as amended at WS-H1.1's merge; slice WS-D7.2), over
fixtures: the block's extraction — the one ``sh`` block between ``## Quickstart`` and the next
``## `` heading, every line one command with its trailing comment —, the build's and the serve
line's detection (the serve line the last and the only ``manytalk serve``), the serve line's
``--port 0``, the token's redaction, a line's limit and its process group stopped whole, and the
serve line's interaction against a stand-in server speaking the WebSocket protocol as
``manytalk serve`` does: the two round trips, the stop line and exit status 0, a wrong answer, a
token leaked to standard error and a server that does not stop. The script itself is checked to
parse and to answer ``--help``; its full run is the release gate's step 6. Since slice WS-N1.2
(ADR-024 C.2, item 4) a line runs through PowerShell on Windows: its command line is checked on
every platform and run on Windows, and the block's lines here are ones both shells run."""

from __future__ import annotations

import base64
import contextlib
import io
import os
import stat
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO

import proctree
import quickstart_check as qc

SCRIPT = REPO / "scripts" / "quickstart-check.sh"
BASH = proctree.which("bash")
WINDOWS = os.name == "nt"
# The interpreter a test's block line names: python3 under bash; on Windows this interpreter by its
# own path, through PowerShell's call operator — python3 there may be an app execution alias, whose
# interpreter Windows starts outside the line's job (ADR-024 C.2, item 3).
PY = f"& '{sys.executable}'" if WINDOWS else "python3"


def readme(block: str, *, before: str = "", after: str = "## Next\n\n```sh\nnot this  # no\n```\n") -> str:
    return (f"# A project\n\n## Status\n\n```sh\nnot this either  # no\n```\n\n## Quickstart\n\n{before}"
            f"```sh\n{textwrap.dedent(block).strip()}\n```\n\nProse.\n\n{after}")


SERVE = "target/release/manytalk serve   # serve the tools; type stop to stop"


class ExtractionTests(unittest.TestCase):
    def test_the_repositorys_readme_has_a_block_the_check_runs(self):
        lines = qc.block_lines((REPO / "README.md").read_text(encoding="utf-8"))
        self.assertGreaterEqual(len(lines), 3)
        self.assertEqual(lines[0].kind, "build")
        self.assertEqual(lines[0].argv[:2], ("cargo", "build"))
        self.assertEqual(lines[-1].kind, "serve")
        self.assertEqual([line.kind for line in lines].count("serve"), 1)
        self.assertTrue(all(line.comment for line in lines))
        self.assertEqual(lines[0].limit, 600)
        tests = [line for line in lines if line.kind == "test"]
        self.assertEqual(len(tests), 2)
        self.assertTrue(all(line.limit == 300 for line in tests))
        self.assertTrue(all(line.limit == 60 for line in lines[1:] if line.kind != "test"))

    def test_the_block_is_the_one_sh_block_under_the_quickstart_heading(self):
        lines = qc.block_lines(readme(f"""
            cargo build --release            # the build
            target/release/manytalk run --eval '3 + 4'   # prints 7

            # a comment-only line runs nothing
            {SERVE}
            """, before="Some prose.\n\n```text\nan output block, not sh\n```\n\n"))
        self.assertEqual([line.command for line in lines],
                         ["cargo build --release", "target/release/manytalk run --eval '3 + 4'",
                          "target/release/manytalk serve"])
        self.assertEqual([line.comment for line in lines], ["the build", "prints 7", "serve the tools; type stop to stop"])
        self.assertEqual(lines[1].argv, ("target/release/manytalk", "run", "--eval", "3 + 4"))
        self.assertEqual([line.kind for line in lines], ["build", "run", "serve"])

    def test_a_hash_inside_quotes_or_a_word_is_not_a_comment(self):
        lines = qc.block_lines(readme(f"""
            target/release/manytalk run --eval '#(1 2) size'   # prints 2
            echo a#b "c # d"   # the shell's rule
            {SERVE}
            """))
        self.assertEqual(lines[0].argv[-1], "#(1 2) size")
        self.assertEqual(lines[1].argv, ("echo", "a#b", "c # d"))
        self.assertEqual(lines[1].comment, "the shell's rule")

    def test_the_block_must_have_the_shape_the_check_runs(self):
        cases = {
            "no Quickstart heading": "# A project\n\n## Usage\n\n```sh\nls  # x\n```\n",
            "no sh block": readme("ls  # x").replace("```sh", "```text"),
            "two sh blocks": readme(f"ls  # x\n{SERVE}", before="```sh\nls  # x\n```\n\n"),
            "a line without its comment": readme(f"ls\n{SERVE}"),
            "a continued line": readme(f"cargo build \\\n  --release  # x\n{SERVE}"),
            "no serve line": readme("ls  # x"),
            "the serve line not last": readme(f"{SERVE}\nls  # x"),
            "two serve lines": readme(f"{SERVE}\n{SERVE}"),
            "an unclosed fence": "## Quickstart\n\n```sh\nls  # x\n",
            "an unbalanced quote": readme(f"echo 'oops  # x\n{SERVE}"),
        }
        for name, text in cases.items():
            with self.subTest(case=name):
                with self.assertRaises(qc.BlockError):
                    qc.block_lines(text)

    def test_the_serve_line_is_any_manytalk_with_the_command_word_serve(self):
        self.assertTrue(qc.is_serve(("target/release/manytalk", "serve")))
        self.assertTrue(qc.is_serve(("./manytalk", "serve", "--open")))
        self.assertTrue(qc.is_serve(("manytalk", "serve")))
        self.assertFalse(qc.is_serve(("target/release/manytalk", "test")))
        self.assertFalse(qc.is_serve(("cargo", "run", "serve")))
        self.assertFalse(qc.is_serve(("echo", "manytalk", "serve")))
        self.assertFalse(qc.is_serve(("target/release/manytalk",)))

    def test_the_serve_line_runs_on_port_0(self):
        self.assertEqual(qc.serve_argv(("m", "serve")), ["m", "serve", "--port", "0"])
        self.assertEqual(qc.serve_argv(("m", "serve", "--port", "8790", "--open")), ["m", "serve", "--port", "0", "--open"])
        self.assertEqual(qc.serve_argv(("m", "serve", "--port=8790")), ["m", "serve", "--port=0"])

    def test_the_token_is_redacted(self):
        self.assertEqual(qc.redact("serving http://127.0.0.1:1234/?token=0123abcd and more"),
                         "serving http://127.0.0.1:1234/?token=… and more")
        self.assertEqual(qc.redact('{"url": "/ws?token=ff00"}'), '{"url": "/ws?token=…"}')

    def test_the_lines_command(self):
        result = subprocess.run([sys.executable, "-B", str(REPO / "tools" / "quickstart_check.py"), "lines",
                                 str(REPO / "README.md")], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        kinds = [line.split("\t")[0] for line in result.stdout.splitlines()]
        self.assertEqual(kinds[0], "build")
        self.assertEqual(kinds[-1], "serve")


# A stand-in for `manytalk serve` (and nothing else): the URL line with a token, a WebSocket on /ws
# answering code.source and eval.evaluate as the image's ToolSession does (an event pushed before
# each reply), a stop line on standard input ending it with status 0. STUB_MODE varies it.
STUB = '''#!/usr/bin/env python3
import base64, hashlib, json, os, socket, struct, sys, threading
mode = os.environ.get("STUB_MODE", "ok")
if sys.argv[1:3] != ["serve", "--port"] or sys.argv[3] != "0":
    print("stub: expected serve --port 0, got", sys.argv[1:], file=sys.stderr); sys.exit(3)
token = "0123456789abcdef0123456789abcdef"
listener = socket.socket(); listener.bind(("127.0.0.1", 0)); listener.listen(1)
print(f"serving http://127.0.0.1:{listener.getsockname()[1]}/?token={token}", flush=True)
print("send a line stop (or close standard input) to stop the server cleanly", flush=True)
if mode == "leak":
    print(f"manytalk serve: the token is {token}", file=sys.stderr, flush=True)
stopped = threading.Event()
def watch():
    for line in sys.stdin:
        if line.strip() == "stop" and mode != "nostop":
            stopped.set()
threading.Thread(target=watch, daemon=True).start()
conn, _ = listener.accept()
head = b""
while b"\\r\\n\\r\\n" not in head:
    head += conn.recv(4096)
request = head.decode()
if f"GET /ws?token={token} " not in request:
    conn.sendall(b"HTTP/1.1 403 Forbidden\\r\\n\\r\\n"); conn.close(); stopped.wait(); sys.exit(0)
key = [l.split(":", 1)[1].strip() for l in request.split("\\r\\n") if l.lower().startswith("sec-websocket-key")][0]
accept = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
conn.sendall(f"HTTP/1.1 101 Switching Protocols\\r\\nUpgrade: websocket\\r\\nConnection: Upgrade\\r\\nSec-WebSocket-Accept: {accept}\\r\\n\\r\\n".encode())
buf = b""
def exact(n):
    global buf
    while len(buf) < n:
        chunk = conn.recv(65536)
        if not chunk: raise SystemExit(0)
        buf += chunk
    out, buf = buf[:n], buf[n:]
    return out
def send(obj):
    data = json.dumps(obj).encode()
    header = bytes([0x81, len(data)]) if len(data) < 126 else bytes([0x81, 126]) + struct.pack(">H", len(data))
    conn.sendall(header + data)
while True:
    b0, b1 = exact(2); n = b1 & 0x7f
    if n == 126: n = struct.unpack(">H", exact(2))[0]
    mask = exact(4); data = bytes(b ^ mask[i % 4] for i, b in enumerate(exact(n)))
    if b0 & 0x0f == 8:
        conn.sendall(bytes([0x88, 2]) + data[:2]); break
    message = json.loads(data)
    send({"event": "transcript.output", "data": {"text": "noise"}})
    if message["op"] == "code.source":
        send({"id": message["id"], "result": {"source": "+ aNumber\\n\\t<primitive: #integerArithmetic>", "category": "arithmetic"}})
    elif message["op"] == "eval.evaluate":
        send({"id": message["id"], "result": {"printString": "8" if mode == "wrong" else "7", "className": "SmallInteger"}})
stopped.wait()
print("manytalk serve: stopped", file=sys.stderr)
'''


class StubTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        stub = self.root / "bin" / "manytalk"
        stub.parent.mkdir()
        stub.write_text(STUB, encoding="utf-8", newline="\n")
        stub.chmod(stub.stat().st_mode | stat.S_IXUSR)

    def serve_line(self) -> qc.Line:
        return qc.block_lines(readme("bin/manytalk serve   # the stand-in"))[-1]

    def interact(self, mode: str) -> tuple[bool, str, list[str]]:
        said: list[str] = []
        with mock.patch.dict(os.environ, {"STUB_MODE": mode}), mock.patch.object(qc, "LINE_LIMIT", 10.0):
            passed, verdict = qc.interact(self.serve_line(), self.root, said.append)
        return passed, verdict, said

    def test_the_round_trips_and_the_stop(self):
        passed, verdict, said = self.interact("ok")
        self.assertTrue(passed, (verdict, said))
        self.assertEqual(verdict, "stopped by a stop line, exit status 0")
        text = "\n".join(said)
        self.assertIn("code.source of Integer >> + answered its source", text)
        self.assertIn("eval.evaluate of 3 + 4 answered 7", text)
        self.assertIn("manytalk serve: stopped", text)
        self.assertNotIn("0123456789abcdef0123456789abcdef", text + verdict)

    def test_a_wrong_answer_fails(self):
        passed, verdict, said = self.interact("wrong")
        self.assertFalse(passed)
        self.assertIn("eval.evaluate of 3 + 4 answered", verdict)
        self.assertNotIn("0123456789abcdef0123456789abcdef", "\n".join(said) + verdict)

    def test_the_token_on_standard_error_fails_and_is_redacted(self):
        passed, verdict, said = self.interact("leak")
        self.assertFalse(passed)
        self.assertIn("the session token reached the server's output", verdict)
        self.assertNotIn("0123456789abcdef0123456789abcdef", "\n".join(said) + verdict)
        self.assertIn("token is", "\n".join(said))

    def test_a_server_that_does_not_stop_is_stopped_and_fails(self):
        started = time.monotonic()
        with mock.patch.object(qc, "LINE_LIMIT", 3.0), mock.patch.dict(os.environ, {"STUB_MODE": "nostop"}):
            passed, verdict = qc.interact(self.serve_line(), self.root, lambda _: None)
        self.assertFalse(passed)
        self.assertIn("did not stop", verdict)
        self.assertLess(time.monotonic() - started, 20)

    def test_a_serve_line_whose_program_is_missing_fails(self):
        # The build failed, so target/release/manytalk does not exist: a failure, not a traceback.
        line = qc.block_lines(readme("target/release/manytalk serve   # never built"))[-1]
        passed, verdict = qc.interact(line, self.root, lambda _: None)
        self.assertFalse(passed)
        self.assertIn("cannot start target/release/manytalk", verdict)

    def test_a_block_runs_line_by_line_and_every_status_counts(self):
        # Lines both shells run: bash on POSIX, PowerShell on Windows (ADR-024 C.2, item 4).
        (self.root / "README.md").write_text(readme(f"""
            {PY} -c "open('one.txt','w').write('one')"     # writes one.txt
            {PY} -c "import os; os.stat('one.txt')"        # finds it: the lines share the directory
            bin/manytalk serve                                # the stand-in server
            """), encoding="utf-8", newline="\n")
        out = io.StringIO()
        with mock.patch.dict(os.environ, {"STUB_MODE": "ok"}), contextlib.redirect_stdout(out):
            self.assertEqual(qc.run_block(self.root / "README.md", self.root), 0, out.getvalue())
        self.assertIn("quickstart: passed: all 3 lines, every exit status 0", out.getvalue())
        (self.root / "README.md").write_text(readme(f"""
            {PY} -c "raise SystemExit(1)"   # fails
            bin/manytalk serve                 # the stand-in server
            """), encoding="utf-8", newline="\n")
        out = io.StringIO()
        with mock.patch.dict(os.environ, {"STUB_MODE": "ok"}), contextlib.redirect_stdout(out):
            self.assertEqual(qc.run_block(self.root / "README.md", self.root), 1)
        self.assertIn("quickstart: line 1: FAILED: exit status 1", out.getvalue())
        self.assertIn("quickstart: FAILED: 1 of 2 lines", out.getvalue())

    def test_a_line_over_its_limit_is_stopped_with_its_process_group(self):
        sleepers = (f'{PY} -c "import subprocess, sys, time; '
                    "subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(30)']); time.sleep(30)\"")
        line = qc.block_lines(readme(f"{sleepers}   # two sleepers\n{SERVE}"))[0]
        started = time.monotonic()
        with mock.patch.object(qc, "LINE_LIMIT", 1.0):
            passed, verdict = qc.run_line(line, self.root)
        self.assertFalse(passed)
        self.assertIn("the limit of 1 s passed", verdict)
        self.assertLess(time.monotonic() - started, 15)
        line = qc.block_lines(readme(f"exit 3   # fails\n{SERVE}"))[0]
        passed, verdict = qc.run_line(line, self.root)
        self.assertFalse(passed)
        self.assertIn("exit status 3", verdict)


class PowerShellTests(unittest.TestCase):
    """ADR-024 C.2, item 4: on Windows a block line runs through PowerShell as an encoded command."""

    def test_the_line_is_an_encoded_command_that_answers_its_status(self):
        command = "target/release/manytalk run --eval '3 + 4'"
        argv = qc.line_argv(command, windows=True)
        self.assertEqual(argv[1:4], ["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        self.assertEqual(Path(argv[0]).stem.lower(), "powershell")
        script = base64.b64decode(argv[4]).decode("utf-16-le")
        self.assertEqual(script.splitlines()[2], command)
        self.assertIn("$ProgressPreference = 'SilentlyContinue'", script)
        self.assertIn("if ($null -ne $global:LASTEXITCODE) { exit $global:LASTEXITCODE }", script)
        self.assertIn("if ($ok) { exit 0 } else { exit 1 }", script)
        self.assertEqual(qc.line_argv(command, windows=False), ["bash", "-c", command])

    @unittest.skipUnless(WINDOWS, "Windows: PowerShell runs the line")
    def test_powershell_answers_the_native_status_and_a_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            for text, passed, said in (("cmd /c exit 3   # fails", False, "exit status 3"),
                                       ("Write-Output hi   # a cmdlet", True, "exit status 0"),
                                       ("Get-Item C:\\no-such-file-n12   # fails", False, "exit status 1")):
                with self.subTest(line=text):
                    line = qc.block_lines(readme(f"{text}\n{SERVE}"))[0]
                    result = qc.run_line(line, Path(tmp))
                    self.assertEqual(result[0], passed, result)
                    self.assertIn(said, result[1])


class ScriptTests(unittest.TestCase):
    def test_the_script_parses_and_answers_help(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        for flag in ("--warm", "--repo PATH|URL", "--commit REV", "--fresh-cargo-home", "--keep"):
            self.assertIn(flag, result.stdout)
        self.assertIn("ADR-021 G.5", result.stdout)
        self.assertIn("CARGO_NET_OFFLINE=true", result.stdout)
        self.assertIn("ADR-024 C.2", result.stdout)
        result = subprocess.run([BASH, str(SCRIPT), "--bogus"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        result = subprocess.run([BASH, str(SCRIPT), "--warm", "--commit", "HEAD"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)

    def test_the_script_holds_g5s_conditions(self):
        text = SCRIPT.read_text(encoding="utf-8")
        for part in ("git clone", "checkout --quiet --detach", "already has a target/", "CARGO_NET_OFFLINE=true",
                     "CARGO_TARGET_DIR=$root/target", "rustc --version", "tools/quickstart_check.py\" run",
                     "unset MANYTALK_IMAGE"):
            self.assertIn(part, text)


if __name__ == "__main__":
    unittest.main()
