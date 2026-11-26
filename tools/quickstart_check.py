#!/usr/bin/env python3
"""The README's quickstart as a test (ADR-021 G.5 as amended at WS-H1.1's merge, J.1 step 6;
slice WS-D7.2): the half of ``scripts/quickstart-check.sh`` that reads the block and runs it.

The block is the one fenced ``sh`` block between ``README.md``'s ``## Quickstart`` heading and the
next ``## `` heading. Every line that is not blank is one command with its expected effect in a
trailing ``#`` comment (a comment-only line runs nothing; a line continued with ``\\`` is
refused). The **build** is a line whose program is ``cargo``; the **serve line** is the last line
and the only one whose program is ``manytalk`` (any path) with the command word ``serve`` (the
word after the program); a **test line** is one whose program is ``manytalk`` with the command
word ``test``.

``run`` runs the block line by line in a directory (the clone; ``--warm``: the checkout), each line
through ``bash -c`` in a process group of its own under its time limit — 600 s for the build,
300 s for a test line (the image's whole suite: about 105 to 115 s on the release machine at
0.6.0, so some 140 s on Windows at 0.5.0's ratio of about 1.24, with twice that as margin; WS-K44b,
after 0.6.0's Windows gate passed 60 s), 60 s for every other line (G.5) —, stopped whole (TERM, then KILL) when the limit passes, and expects
every exit status to be 0. On Windows (ADR-024 C.2, item 4; slice WS-N1.2) a line runs through
PowerShell — ``powershell.exe -NoProfile -NonInteractive``, the line an encoded command, so no
quoting stands between the README and the shell —, since the README says the block runs there as
written (B.9); its status is the native command's (``$LASTEXITCODE``), or 1 when a PowerShell
command failed; every line and the server run as a Job Object (``tools/proctree.py``), which holds
what they start, and the server's output is read on a thread of its own. The serve line's
interaction is the only thing replaced: it starts with ``--port 0`` and a pipe as standard input;
the ``serving http://127.0.0.1:<port>/?token=…`` line is read; one ``code.source`` round trip
(``Integer >> +``) and one ``eval.evaluate`` (``3 + 4`` answers ``7``) go over a WebSocket to
``/ws`` with the token, as ``crates/manytalk/tests/serve.rs`` does; then ``stop`` is written to the pipe and the exit status must be 0. The URL and its token are
never printed: the server's standard error is shown with every ``token=…`` redacted, and the
token reaching it is a failure.

Usage:
    tools/quickstart_check.py lines README.md           print the block's lines with their kind and limit
    tools/quickstart_check.py run [--root DIR] [README.md]
                                                         run the block in DIR (default: README.md's directory)

Exit codes: 0 every line passed (``lines``: the block is well formed); 1 otherwise; 2 a bad
argument. Standard library only.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import shlex
import signal
import socket
import struct
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

import proctree

BUILD_LIMIT = 600.0
TEST_LIMIT = 300.0
LINE_LIMIT = 60.0
GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
SERVING = re.compile(r"^serving http://127\.0\.0\.1:(\d+)/\?token=([0-9a-fA-F]+)\s*$")
TOKEN = re.compile(r"token=[^\s&\"'<>]+")
# A line run through PowerShell on Windows (ADR-024 C.2, item 4): no progress records, the native
# command's status where the line ran one, else whether the line succeeded.
POWERSHELL_LINE = """$ProgressPreference = 'SilentlyContinue'
$global:LASTEXITCODE = $null
{line}
$ok = $?
if ($null -ne $global:LASTEXITCODE) {{ exit $global:LASTEXITCODE }}
if ($ok) {{ exit 0 }} else {{ exit 1 }}
"""


class BlockError(Exception):
    """The README's quickstart block does not have the shape the check runs."""


@dataclass(frozen=True)
class Line:
    number: int        # the line's number in README.md
    text: str          # the line as written
    command: str       # the command, its comment dropped
    comment: str       # the trailing comment: the expected effect
    argv: tuple[str, ...]
    kind: str          # "build", "serve", "test" or "run"

    @property
    def limit(self) -> float:
        return {"build": BUILD_LIMIT, "test": TEST_LIMIT}.get(self.kind, LINE_LIMIT)


def comment_start(line: str) -> int | None:
    """The index of the ``#`` that starts the line's comment as ``sh`` reads it — at the start of a
    word, outside quotes —, or ``None``."""
    quote = None
    i = 0
    while i < len(line):
        c = line[i]
        if quote == "'":
            if c == "'":
                quote = None
        elif quote == '"':
            if c == "\\":
                i += 1
            elif c == '"':
                quote = None
        elif c == "\\":
            i += 1
        elif c in "'\"":
            quote = c
        elif c == "#" and (i == 0 or line[i - 1] in " \t"):
            return i
        i += 1
    return None


def is_serve(argv: tuple[str, ...]) -> bool:
    """A ``manytalk serve`` line: the program is ``manytalk`` (any path), the command word ``serve``."""
    return len(argv) >= 2 and Path(argv[0]).name == "manytalk" and argv[1] == "serve"


def is_test(argv: tuple[str, ...]) -> bool:
    """A ``manytalk test`` line: the program is ``manytalk`` (any path), the command word ``test``."""
    return len(argv) >= 2 and Path(argv[0]).name == "manytalk" and argv[1] == "test"


def block_lines(readme: str) -> list[Line]:
    """The commands of the one ``sh`` block under ``## Quickstart`` (G.5), validated."""
    lines = readme.splitlines()
    try:
        start = next(i for i, line in enumerate(lines) if re.match(r"^## Quickstart\s*$", line))
    except StopIteration:
        raise BlockError("README.md has no \"## Quickstart\" heading") from None
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    blocks: list[tuple[str, list[tuple[int, str]]]] = []  # (info string, numbered lines)
    fence = None
    for i in range(start + 1, end):
        line = lines[i]
        if fence is None:
            opening = re.match(r"^(`{3,}|~{3,})\s*([^\s`]*)\s*$", line)
            if opening:
                fence = opening.group(1)
                blocks.append((opening.group(2), []))
            continue
        closing = re.match(r"^\s*(`{3,}|~{3,})\s*$", line)
        if closing and closing.group(1)[0] == fence[0] and len(closing.group(1)) >= len(fence):
            fence = None
        else:
            blocks[-1][1].append((i + 1, line))
    if fence is not None:
        raise BlockError("the quickstart's code block is not closed")
    sh_blocks = [lines_ for info, lines_ in blocks if info == "sh"]
    if len(sh_blocks) != 1:
        raise BlockError(f"the Quickstart section holds {len(sh_blocks)} sh blocks; the check runs exactly one (ADR-021 G.5)")
    commands: list[Line] = []
    for number, text in sh_blocks[0]:
        if not text.strip():
            continue
        if text.rstrip().endswith("\\"):
            raise BlockError(f"README.md line {number} is continued with a backslash: one command per line (ADR-021 G.5)")
        at = comment_start(text)
        if at is not None and not text[:at].strip():
            continue  # a comment-only line runs nothing
        if at is None:
            raise BlockError(f"README.md line {number} has no trailing # comment: every line's expected effect stands beside it")
        command, comment = text[:at].strip(), text[at + 1:].strip()
        try:
            argv = tuple(shlex.split(command))
        except ValueError as error:
            raise BlockError(f"README.md line {number} does not parse as one command: {error}") from None
        kind = ("serve" if is_serve(argv) else "build" if argv and argv[0] == "cargo"
                else "test" if is_test(argv) else "run")
        commands.append(Line(number, text, command, comment, argv, kind))
    if not commands:
        raise BlockError("the quickstart's sh block holds no command")
    serves = [c for c in commands if c.kind == "serve"]
    if len(serves) != 1 or commands[-1].kind != "serve":
        raise BlockError(f"the block has {len(serves)} manytalk serve line(s); the check needs exactly one, the last line (ADR-021 G.5)")
    return commands


def redact(text: str) -> str:
    return TOKEN.sub("token=…", text)


# --- running -----------------------------------------------------------------------------------

running: list[proctree.Tree] = []  # the line's tree, for a TERM to this tool


def on_term(signum, frame):
    """A TERM (the release gate's limit): stop the running line's tree, then end."""
    for tree in list(running):
        if tree.poll() is None:
            tree.stop()
    sys.exit(128 + signum)


def line_argv(command: str, *, windows: bool = proctree.WINDOWS) -> list[str]:
    """How a block line runs: ``bash -c`` on POSIX (G.5); on Windows PowerShell (ADR-024 C.2, item
    4), the line an encoded command (UTF-16LE, base64) wrapped in ``POWERSHELL_LINE``."""
    if not windows:
        return ["bash", "-c", command]
    encoded = base64.b64encode(POWERSHELL_LINE.format(line=command).encode("utf-16-le")).decode("ascii")
    return [proctree.which("powershell", windows=True), "-NoProfile", "-NonInteractive", "-EncodedCommand",
            encoded]


def run_line(line: Line, root: Path) -> tuple[bool, str]:
    """Runs one line in ``root`` under its limit (:func:`line_argv`) as a tree, stopped whole when
    the limit passes; answers (passed, verdict)."""
    started = time.monotonic()
    sys.stdout.flush()
    tree = proctree.Tree.start(line_argv(line.command), cwd=root, stdin=subprocess.DEVNULL)
    running.append(tree)
    try:
        status = tree.wait(timeout=line.limit)
    except subprocess.TimeoutExpired:
        tree.stop()
        return False, f"FAILED: the limit of {line.limit:g} s passed; stopped"
    finally:
        running.remove(tree)
        tree.close()
    elapsed = time.monotonic() - started
    if status != 0:
        return False, f"FAILED: exit status {status} after {elapsed:.1f} s"
    return True, f"exit status 0 in {elapsed:.1f} s"


class WebSocket:
    """A minimal RFC 6455 client: the opening handshake with its accept check, masked text
    frames out, unmasked frames in (pings answered, fragments joined), a close."""

    def __init__(self, port: int, path: str, timeout: float) -> None:
        self.sock = socket.create_connection(("127.0.0.1", port), timeout=timeout)
        key = base64.b64encode(os.urandom(16)).decode()
        self.sock.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n"
                           f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        head = b""
        while b"\r\n\r\n" not in head:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise RuntimeError("the server closed the connection during the WebSocket handshake")
            head += chunk
        head, _, self.buffer = head.partition(b"\r\n\r\n")
        status = head.split(b"\r\n", 1)[0].decode("latin-1")
        if " 101 " not in status + " ":
            raise RuntimeError(f"the WebSocket handshake was answered {status!r}")
        accept = base64.b64encode(hashlib.sha1((key + GUID).encode()).digest()).decode()
        if f"sec-websocket-accept: {accept}".lower() not in head.decode("latin-1").lower():
            raise RuntimeError("the WebSocket handshake's Sec-WebSocket-Accept does not match the key")

    def _exact(self, n: int) -> bytes:
        while len(self.buffer) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("the server closed the WebSocket")
            self.buffer += chunk
        out, self.buffer = self.buffer[:n], self.buffer[n:]
        return out

    def _send(self, opcode: int, payload: bytes) -> None:
        header = bytearray([0x80 | opcode])
        n = len(payload)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header += bytes([0x80 | 126]) + struct.pack(">H", n)
        else:
            header += bytes([0x80 | 127]) + struct.pack(">Q", n)
        mask = os.urandom(4)
        self.sock.sendall(bytes(header) + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(payload)))

    def send_text(self, text: str) -> None:
        self._send(0x1, text.encode())

    def recv_text(self) -> str:
        message = b""
        while True:
            b0, b1 = self._exact(2)
            opcode, n = b0 & 0x0F, b1 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._exact(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._exact(8))[0]
            mask = self._exact(4) if b1 & 0x80 else None
            data = self._exact(n)
            if mask:
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
            if opcode == 0x9:
                self._send(0xA, data)
            elif opcode == 0x8:
                raise RuntimeError("the server closed the WebSocket")
            elif opcode in (0x0, 0x1):
                message += data
                if b0 & 0x80:
                    return message.decode()

    def request(self, id_: int, op: str, args: dict) -> dict:
        """Sends one request and answers its reply, skipping pushed events."""
        self.send_text(json.dumps({"id": id_, "op": op, "args": args}))
        while True:
            frame = json.loads(self.recv_text())
            if frame.get("id") == id_:
                return frame

    def close(self) -> None:
        try:
            self._send(0x8, struct.pack(">H", 1000))
            self.sock.settimeout(2)
            self._exact(2)
        except (OSError, RuntimeError):
            pass
        finally:
            self.sock.close()


def serve_argv(argv: tuple[str, ...]) -> list[str]:
    """The serve line's arguments with ``--port 0`` (replacing a port the line names)."""
    out = list(argv)
    for i, arg in enumerate(out):
        if arg == "--port" and i + 1 < len(out):
            out[i + 1] = "0"
            return out
        if arg.startswith("--port="):
            out[i] = "--port=0"
            return out
    return out + ["--port", "0"]


def result_field(reply: dict, name: str):
    """``reply["result"][name]``, or ``None`` when the reply is an error or has no such field."""
    result = reply.get("result")
    return result.get(name) if isinstance(result, dict) else None


def converse(proc: proctree.Tree, out: proctree.LineReader, deadline: float, secret: dict,
             say) -> tuple[bool, str]:
    """Reads the URL line, makes the two round trips and stops the server (G.5 (4))."""
    first = out.readline(deadline)
    match = SERVING.match(first.decode(errors="replace")) if first else None
    if match is None:
        return False, ("FAILED: serve printed no \"serving http://127.0.0.1:<port>/?token=…\" line"
                       + (f" (it printed {redact(first.decode(errors='replace')).strip()!r})" if first else ""))
    port, secret["token"] = int(match.group(1)), match.group(2)
    say(f"serve: listening on 127.0.0.1:{port} (the URL and its token are not printed)")
    ws = WebSocket(port, f"/ws?token={secret['token']}", max(1.0, deadline - time.monotonic()))
    try:
        reply = ws.request(1, "code.source", {"class": "Integer", "side": "instance", "selector": "+"})
        source = result_field(reply, "source")
        if not (isinstance(source, str) and source.startswith("+ ")):
            return False, f"FAILED: code.source of Integer >> + answered {redact(json.dumps(reply))[:200]}"
        say(f"serve: code.source of Integer >> + answered its source ({source.splitlines()[0].strip()!r} …)")
        reply = ws.request(2, "eval.evaluate", {"source": "3 + 4"})
        if result_field(reply, "printString") != "7":
            return False, f"FAILED: eval.evaluate of 3 + 4 answered {redact(json.dumps(reply))[:200]}"
        say("serve: eval.evaluate of 3 + 4 answered 7")
    finally:
        ws.close()
    proc.stdin.write(b"stop\n")
    proc.stdin.flush()
    proc.stdin.close()
    try:
        status = proc.wait(timeout=max(1.0, deadline - time.monotonic()))
    except subprocess.TimeoutExpired:
        return False, "FAILED: serve did not stop within the line's limit after the stop line"
    if status != 0:
        return False, f"FAILED: serve exited with status {status} after the stop line"
    return True, "stopped by a stop line, exit status 0"


def interact(line: Line, root: Path, say) -> tuple[bool, str]:
    """The serve line's interaction (G.5 (4)) under the line's limit; answers (passed, verdict).
    Nothing it prints carries the URL or the token; the token in the server's later output is a
    failure."""
    deadline = time.monotonic() + line.limit
    argv = serve_argv(line.argv)
    try:
        proc = proctree.Tree.start(argv, cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE)
    except OSError as error:
        return False, f"FAILED: cannot start {argv[0]}: {error.strerror}"
    say(f"serve: started as {shlex.join(argv)}, standard input a pipe")
    running.append(proc)
    out, errors = proctree.LineReader(proc.stdout), proctree.LineReader(proc.stderr)
    secret: dict = {"token": None}
    try:
        passed, verdict = converse(proc, out, deadline, secret, say)
    except (OSError, RuntimeError, ValueError) as error:
        passed, verdict = False, f"FAILED: {redact(str(error))}"
    finally:
        if proc.poll() is None:
            proc.stop()
        running.remove(proc)
    rest = out.rest().decode(errors="replace")
    err = errors.rest().decode(errors="replace")
    proc.close()
    token = secret["token"]
    for text in (rest, err):
        for out_line in text.splitlines():
            say(f"serve: | {redact(out_line.replace(token, '…') if token else out_line)}")
    if token and (token in rest or token in err):
        return False, "FAILED: the session token reached the server's output after its URL line"
    return passed, verdict


def run_block(readme: Path, root: Path) -> int:
    def say(text: str) -> None:
        print(f"quickstart: {text}", flush=True)

    try:
        lines = block_lines(readme.read_text(encoding="utf-8"))
    except (OSError, BlockError) as error:
        say(f"FAILED: {error}")
        return 1
    say(f"{len(lines)} lines from {readme.name}'s Quickstart block, run in {root}")
    failures = 0
    for index, line in enumerate(lines, 1):
        say(f"line {index}/{len(lines)} (README.md:{line.number}, limit {line.limit:g} s): {line.command}   # {line.comment}")
        if line.kind == "serve":
            passed, verdict = interact(line, root, say)
        else:
            passed, verdict = run_line(line, root)
        say(f"line {index}: {verdict}")
        failures += 0 if passed else 1
    if failures:
        say(f"FAILED: {failures} of {len(lines)} lines")
        return 1
    say(f"passed: all {len(lines)} lines, every exit status 0")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Read and run README.md's quickstart block (ADR-021 G.5).")
    sub = parser.add_subparsers(dest="command", required=True)
    p_lines = sub.add_parser("lines", help="print the block's lines with their kind and limit")
    p_lines.add_argument("readme", nargs="?", default="README.md")
    p_run = sub.add_parser("run", help="run the block line by line")
    p_run.add_argument("readme", nargs="?", default="README.md")
    p_run.add_argument("--root", help="the directory the lines run in (default: README.md's)")
    args = parser.parse_args(argv)
    readme = Path(args.readme)
    if args.command == "lines":
        try:
            lines = block_lines(readme.read_text(encoding="utf-8"))
        except (OSError, BlockError) as error:
            print(f"quickstart: FAILED: {error}", file=sys.stderr)
            return 1
        for line in lines:
            print(f"{line.kind}\t{line.limit:g}\t{line.command}")
        return 0
    root = Path(args.root) if args.root else readme.resolve().parent
    signal.signal(signal.SIGTERM, on_term)
    return run_block(readme, root)


if __name__ == "__main__":
    sys.exit(main())
