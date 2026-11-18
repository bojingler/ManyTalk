"""Tests for tools/serve_soak.py, the ``serve`` soak of ADR-033 D.1 and D.2 (slice WS-Z1), over a
stand-in for ``manytalk serve``: the URL line read and its token never printed, several sessions
kept open and served in turn, the three kinds of turn (browse, evaluate, compile) and the setup's
package and class, the error replies counted apart, the stop line and the exit status; a server
that prints no URL line fails; a server that ignores the stop line is stopped by its pid; the
seeded plan repeats; the arguments refuse a port outside the throw-away ones. Its runs on a real
build are the slice's readings."""

from __future__ import annotations

import contextlib
import io
import json
import os
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import helpers  # noqa: F401  (puts tools/ on the path)

import serve_soak as soak

# A stand-in for `manytalk serve`: the URL line with a token, WebSockets on /ws (any number, each on
# a thread), the soak's operations answered as the image's ToolSession answers them in shape (an
# event pushed before every reply; eval.evaluate of `3 + 4` an error reply), a stop line on standard
# input ending it with status 0. STUB_MODE varies it.
STUB = '''#!/usr/bin/env python3
import base64, hashlib, json, os, socket, struct, sys, threading
mode = os.environ.get("STUB_MODE", "ok")
if sys.argv[1] != "serve" or "--port" not in sys.argv:
    print("stub: expected serve ... --port", sys.argv[1:], file=sys.stderr); sys.exit(3)
token = "0123456789abcdef0123456789abcdef"
if mode == "nourl":
    print("manytalk serve: no image", flush=True); sys.exit(1)
listener = socket.socket(); listener.bind(("127.0.0.1", 0)); listener.listen(16)
print(f"serving http://127.0.0.1:{listener.getsockname()[1]}/?token={token}", flush=True)
print(f"manytalk serve: the token is {token}", file=sys.stderr, flush=True)
stopped = threading.Event()
def watch():
    for line in sys.stdin:
        if line.strip() == "stop" and mode != "nostop":
            stopped.set()
threading.Thread(target=watch, daemon=True).start()
def answer(message):
    op = message["op"]
    if op == "code.packages": return [{"name": "Kernel-Objects", "classes": 2}]
    if op == "code.classes": return [{"name": "Object"}, {"name": "Gone", "retired": True}]
    if op == "code.protocols": return [{"name": "accessing", "selectors": ["yourself", "size"]}]
    if op == "code.source": return {"source": "yourself\\n\\t^ self", "category": "accessing"}
    if op == "eval.evaluate":
        if message["args"]["source"] == "3 + 4": return None
        return {"printString": "1", "className": "SmallInteger"}
    if op == "code.save": return {"selector": message["args"]["source"].split()[0], "epoch": 1}
    if op in ("code.definePackage", "code.defineClass"): return {"name": "x", "epoch": 1}
    return None
def session(conn):
    head = b""
    while b"\\r\\n\\r\\n" not in head:
        head += conn.recv(4096)
    request = head.decode()
    if f"GET /ws?token={token} " not in request:
        conn.sendall(b"HTTP/1.1 403 Forbidden\\r\\n\\r\\n"); conn.close(); return
    key = [l.split(":", 1)[1].strip() for l in request.split("\\r\\n") if l.lower().startswith("sec-websocket-key")][0]
    accept = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    conn.sendall(f"HTTP/1.1 101 Switching Protocols\\r\\nUpgrade: websocket\\r\\nConnection: Upgrade\\r\\nSec-WebSocket-Accept: {accept}\\r\\n\\r\\n".encode())
    buf = b""
    def exact(n):
        nonlocal buf
        while len(buf) < n:
            chunk = conn.recv(65536)
            if not chunk: raise EOFError
            buf += chunk
        out, buf = buf[:n], buf[n:]
        return out
    def send(obj):
        data = json.dumps(obj).encode()
        header = bytes([0x81, len(data)]) if len(data) < 126 else bytes([0x81, 126]) + struct.pack(">H", len(data))
        conn.sendall(header + data)
    try:
        while True:
            b0, b1 = exact(2); n = b1 & 0x7f
            if n == 126: n = struct.unpack(">H", exact(2))[0]
            mask = exact(4); data = bytes(b ^ mask[i % 4] for i, b in enumerate(exact(n)))
            if b0 & 0x0f == 8:
                conn.sendall(bytes([0x88, 2]) + data[:2]); return
            message = json.loads(data)
            send({"event": "transcript.output", "data": {"text": "noise"}})
            result = answer(message)
            if result is None:
                send({"id": message["id"], "error": {"code": "evaluationFailed", "message": "no"}})
            else:
                send({"id": message["id"], "result": result})
    except (EOFError, OSError):
        return
def accept():
    while True:
        conn, _ = listener.accept()
        threading.Thread(target=session, args=(conn,), daemon=True).start()
threading.Thread(target=accept, daemon=True).start()
stopped.wait()
print("manytalk serve: stopped", file=sys.stderr)
'''


class StubTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.stub = self.root / "manytalk"
        self.stub.write_text(STUB, encoding="utf-8", newline="\n")
        self.stub.chmod(self.stub.stat().st_mode | stat.S_IXUSR)
        self.log = self.root / "soak.log"

    def run_soak(self, mode: str, *extra: str) -> tuple[int, str]:
        out = io.StringIO()
        argv = ["--manytalk", str(self.stub), "--image", str(self.root / "kernel.mtimage"),
                "--minutes", "0.02", "--sessions", "3", "--grace", "3", "--log", str(self.log),
                *extra]
        with mock.patch.dict(os.environ, {"STUB_MODE": mode}), contextlib.redirect_stdout(out):
            status = soak.main(argv)
        return status, out.getvalue()

    def summary(self, text: str) -> dict:
        lines = [line for line in text.splitlines() if line.startswith("serve_soak: {")]
        self.assertEqual(len(lines), 1, text)
        return json.loads(lines[0].removeprefix("serve_soak: "))

    def test_the_turns_the_sessions_and_the_stop(self):
        status, text = self.run_soak("ok")
        self.assertEqual(status, 0, text)
        s = self.summary(text)
        self.assertEqual((s["status"], s["failure"], s["sessions"]), (0, None, 3))
        self.assertEqual(set(s["turns"]), {"browse", "evaluate", "compile"})
        self.assertEqual(s["requests"]["code.definePackage"], 1)
        self.assertEqual(s["requests"]["code.defineClass"], 1)
        for op in ("code.packages", "code.classes", "code.protocols", "code.source", "code.save",
                   "eval.evaluate"):
            self.assertGreater(s["requests"].get(op, 0), 0, op)
        # The stand-in answers `3 + 4` with an error reply: counted apart, the soak goes on.
        self.assertGreater(s["errors"].get("eval.evaluate", 0), 0)
        self.assertNotIn("code.save", s["errors"])
        # Neither the token nor the URL reaches the output or the log; the server's line is there,
        # redacted.
        logged = self.log.read_text(encoding="utf-8")
        for where in (text, logged):
            self.assertNotIn("0123456789abcdef", where)
            self.assertNotIn("?token=", where)
        self.assertIn("serve: | manytalk serve: the token is …", text)

    def test_a_server_without_a_url_line_fails(self):
        status, text = self.run_soak("nourl")
        self.assertEqual(status, 1)
        self.assertIn("serve_soak: FAILED: serve printed no URL line", text)

    def test_a_server_that_ignores_the_stop_line_is_stopped_by_its_pid(self):
        status, text = self.run_soak("nostop")
        self.assertEqual(status, 1, text)
        self.assertIn("did not stop within 3.0 s; stopping pid", text)
        self.assertNotEqual(self.summary(text)["status"], 0)


class PlanTests(unittest.TestCase):
    def test_the_seeded_plan_repeats_and_varies_with_the_seed(self):
        def turns(seed: int) -> list:
            plan = soak.Plan(seed)
            return [(plan.kind(), plan.expression(), plan.method()) for _ in range(50)]

        self.assertEqual(turns(1), turns(1))
        self.assertNotEqual(turns(1), turns(2))
        kinds = {kind for kind, _, _ in turns(1)}
        self.assertEqual(kinds, {"browse", "evaluate", "compile"})

    def test_every_save_differs_and_names_a_soak_selector(self):
        plan = soak.Plan(1)
        sources = [plan.method() for _ in range(40)]
        self.assertTrue(all(sel in soak.SELECTORS and src.startswith(sel + "\n") for sel, src in sources))
        self.assertEqual(len({src for _, src in sources}), 40, "each save a new source")


class ArgumentTests(unittest.TestCase):
    def test_ports_and_sizes(self):
        base = ["--manytalk", "m", "--image", "i"]
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(soak.main(base + ["--port", "8790"]), 2)
            self.assertEqual(soak.main(base + ["--sessions", "0"]), 2)
            self.assertEqual(soak.main(base + ["--", "--port", "8796"]), 2)
        args = soak.parse(base + ["--port", "8797", "--", "--parallel", "--workers", "15"])
        self.assertEqual((args.port, args.serve_args), (8797, ["--parallel", "--workers", "15"]))


if __name__ == "__main__":
    unittest.main()
