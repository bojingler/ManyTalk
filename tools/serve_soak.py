#!/usr/bin/env python3
"""The ``serve`` soak (ADR-033 D.1, D.2; slice WS-Z1): a throw-away ``manytalk serve`` and its
tool-session requests, replayed for a while with every session kept open, so that a measuring
build (``gc-log``, ``gc-census``, the nursery knob ``MANYTALK_GC_NURSERY``) reports what a
long-running server's collections and stores are. Zoning's long-running sample, read beside the
counted ones and blocking nothing (ADR-033 question 4, D102).

The server starts on ``--port 0`` (or a port the caller names, 8796 to 8799 by the rules of the
evidence rounds) with a pipe as standard input; its ``serving http://127.0.0.1:<port>/?token=…``
line is read, and ``--sessions`` WebSockets open on ``/ws`` with the token, as
``crates/manytalk/tests/serve.rs`` and ``tools/quickstart_check.py`` open them. The first session
defines a package and a class for the edits (``code.definePackage``, ``code.defineClass``). Then,
until ``--minutes`` have passed, the sessions take turns, each turn one of three kinds of request
the web tools make (``web/mt-browser.js``, ``web/mt-workspace.js``), chosen by a seeded generator:

- **browse**: ``code.packages``, ``code.classes`` of one of them, ``code.protocols`` of one of its
  classes, ``code.source`` of one of its methods;
- **evaluate**: ``eval.evaluate`` of one of :data:`EXPRESSIONS`, doits that build and drop
  collections and strings as a workspace's do;
- **compile**: ``code.save`` of one of :data:`SELECTORS` methods of the soak's class, each save
  replacing the method saved before under that selector.

Nothing waits between requests (``--pause-ms`` adds a pause). At the end every session closes,
``stop`` goes to the server's standard input, and the server's exit status must be 0; a server
that does not stop within ``--grace`` seconds is stopped by its exact pid. The token never reaches
a log: every ``token=…`` the server prints is redacted, and the driver prints no URL. The summary
is one JSON line, ``serve_soak: {...}``: the requests made by kind and operation, the errors, the
seconds, the exit status.

Usage:
    tools/serve_soak.py --manytalk BIN --image IMG [--port 0] [--minutes 10] [--sessions 4]
                        [--seed 1] [--pause-ms 0] [--grace 60] [--log FILE] [-- SERVE-ARGS...]

The server inherits the driver's environment, so ``MANYTALK_GC_LOG``, ``MANYTALK_GC_CENSUS`` and
``MANYTALK_GC_NURSERY`` reach it. Exit codes: 0 the soak ran and the server stopped with status 0;
1 a request failed at the transport, the server printed no URL line, or it stopped otherwise; 2 a
bad argument. Standard library only.
"""

from __future__ import annotations

import argparse
import json
import random
import re
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import proctree  # noqa: E402
from quickstart_check import SERVING, WebSocket, redact  # noqa: E402

#: The soak's package and class, defined by the first session.
PACKAGE = "ServeSoak"
CLASS = "ServeSoakFixture"

#: The workspace doits the evaluate turns choose from: each builds objects that live for the
#: doit, some for its answer's print string.
EXPRESSIONS = (
    "(1 to: 2000) inject: 0 into: [ :a :b | a + b ]",
    "((1 to: 300) collect: [ :i | i printString ]) size",
    "| d | d := Dictionary new. 1 to: 200 do: [ :i | d at: i put: i * i ]. d size",
    "((1 to: 500) select: [ :i | i odd ]) inject: 0 into: [ :a :b | a + b ]",
    "((1 to: 200) inject: '' into: [ :acc :i | acc , i printString , ' ' ]) size",
    "(Array new: 1000) size",
    "((1 to: 100) collect: [ :i | Array new: 10 ]) size",
    "3 + 4",
)

#: The selectors the compile turns save, each a method replaced at every save.
SELECTORS = tuple(f"soak{k}" for k in range(16))


class Plan:
    """The seeded sequence of turns: ``kind`` and the arguments each request needs."""

    def __init__(self, seed: int) -> None:
        self.random = random.Random(seed)
        self.saves = 0

    def kind(self) -> str:
        """The next turn's kind: browse, evaluate or compile, in equal shares."""
        return self.random.choice(("browse", "evaluate", "compile"))

    def pick(self, items):
        return items[self.random.randrange(len(items))] if items else None

    def expression(self) -> str:
        return self.pick(EXPRESSIONS)

    def method(self) -> tuple[str, str]:
        """A selector of :data:`SELECTORS` and a source for it, different at every save."""
        self.saves += 1
        selector = self.pick(SELECTORS)
        return selector, f"{selector}\n\t^ (1 to: {self.saves % 97 + 3}) inject: 0 into: [ :a :b | a + b ]"


def result_of(reply: dict):
    """A reply's ``result``, or ``None`` for an error reply."""
    return reply.get("result") if "error" not in reply else None


class Soak:
    """One soak: the server's process and its sessions."""

    def __init__(self, args: argparse.Namespace, say) -> None:
        self.args = args
        self.say = say
        self.plan = Plan(args.seed)
        self.counts: dict[str, int] = {}
        self.errors: dict[str, int] = {}
        self.ids = 0
        self.token: str | None = None
        self.proc: subprocess.Popen | None = None
        self.lines: list[str] = []
        self.drains: list[threading.Thread] = []

    def request(self, ws: WebSocket, op: str, payload: dict) -> dict:
        self.ids += 1
        reply = ws.request(self.ids, op, payload)
        self.counts[op] = self.counts.get(op, 0) + 1
        if "error" in reply:
            self.errors[op] = self.errors.get(op, 0) + 1
        return reply

    def start(self) -> int:
        argv = [str(self.args.manytalk), "serve", "--image", str(self.args.image),
                "--port", str(self.args.port), *self.args.serve_args]
        # On Windows a `#!` script (the tests' stub) runs under its interpreter, as every tool's
        # commands do (proctree.args); on POSIX the argv is unchanged.
        self.proc = subprocess.Popen(proctree.args(argv), stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.say(f"serve_soak: started the server, pid {self.proc.pid}")
        first = self.proc.stdout.readline().decode(errors="replace")
        match = SERVING.match(first)
        if match is None:
            raise RuntimeError(f"serve printed no URL line (it printed {redact(first).strip()!r})")
        port, self.token = int(match.group(1)), match.group(2)
        self.say(f"serve_soak: listening on 127.0.0.1:{port} (the URL and its token are not printed)")
        # The server's later output, read on threads so that its pipes never fill.
        for stream in (self.proc.stdout, self.proc.stderr):
            drain = threading.Thread(target=self.drain, args=(stream,), daemon=True)
            drain.start()
            self.drains.append(drain)
        return port

    def drain(self, stream) -> None:
        for raw in iter(stream.readline, b""):
            line = raw.decode(errors="replace").rstrip("\n")
            if self.token:
                line = line.replace(self.token, "…")
            self.lines.append(redact(line))

    def setup(self, ws: WebSocket) -> None:
        self.request(ws, "code.definePackage", {"name": PACKAGE, "requires": ["Kernel-Objects"],
                                                "comment": "The serve soak's edits (slice WS-Z1)."})
        definition = (f"Class {{ #name : #{CLASS}, #superclass : #IdentityObject, "
                      f"#category : '{PACKAGE}' }}")
        self.request(ws, "code.defineClass", {"package": PACKAGE, "definition": definition,
                                              "comment": "The class the soak's saves edit."})

    def browse(self, ws: WebSocket) -> None:
        packages = result_of(self.request(ws, "code.packages", {})) or []
        package = self.plan.pick([p.get("name") for p in packages if isinstance(p, dict)])
        if package is None:
            return
        classes = result_of(self.request(ws, "code.classes", {"package": package})) or []
        name = self.plan.pick([c.get("name") for c in classes
                               if isinstance(c, dict) and not c.get("retired")])
        if name is None:
            return
        protocols = result_of(self.request(ws, "code.protocols",
                                           {"class": name, "side": "instance"})) or []
        selectors = [s for p in protocols if isinstance(p, dict) for s in p.get("selectors", [])]
        selector = self.plan.pick(selectors)
        if selector is None:
            return
        self.request(ws, "code.source", {"class": name, "side": "instance", "selector": selector})

    def turn(self, ws: WebSocket) -> str:
        kind = self.plan.kind()
        if kind == "browse":
            self.browse(ws)
        elif kind == "evaluate":
            self.request(ws, "eval.evaluate", {"source": self.plan.expression()})
        else:
            _, source = self.plan.method()
            self.request(ws, "code.save", {"class": CLASS, "side": "instance", "source": source,
                                           "category": "soak"})
        return kind

    def stop(self) -> int:
        """Stops the server (the stop line, else its exact pid) and answers its exit status, its
        output read to the end and its pipes closed."""
        assert self.proc is not None
        status = self.stop_process()
        for drain in self.drains:
            drain.join(timeout=10)
        for stream in (self.proc.stdout, self.proc.stderr):
            stream.close()
        return status

    def stop_process(self) -> int:
        assert self.proc is not None
        try:
            self.proc.stdin.write(b"stop\n")
            self.proc.stdin.flush()
            self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=self.args.grace)
        except subprocess.TimeoutExpired:
            self.say(f"serve_soak: the server did not stop within {self.args.grace} s; "
                     f"stopping pid {self.proc.pid}")
            self.proc.send_signal(signal.SIGTERM)
            try:
                return self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                return self.proc.wait()

    def run(self) -> dict:
        started = time.monotonic()
        port = self.start()
        sessions = [WebSocket(port, f"/ws?token={self.token}", 60.0)
                    for _ in range(self.args.sessions)]
        turns: dict[str, int] = {}
        failure = None
        try:
            self.setup(sessions[0])
            deadline = time.monotonic() + self.args.minutes * 60.0
            k = 0
            while time.monotonic() < deadline:
                kind = self.turn(sessions[k % len(sessions)])
                turns[kind] = turns.get(kind, 0) + 1
                k += 1
                if self.args.pause_ms:
                    time.sleep(self.args.pause_ms / 1000.0)
        except (OSError, RuntimeError, ValueError) as error:
            failure = redact(str(error))
        finally:
            for ws in sessions:
                ws.close()
        status = self.stop()
        return {
            "turns": turns,
            "requests": self.counts,
            "errors": self.errors,
            "failure": failure,
            "seconds": round(time.monotonic() - started, 3),
            "status": status,
            "sessions": self.args.sessions,
            "seed": self.args.seed,
        }


def parse(argv: list[str]) -> argparse.Namespace:
    if "--" in argv:
        at = argv.index("--")
        argv, serve_args = argv[:at], argv[at + 1:]
    else:
        serve_args = []
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--manytalk", type=Path, required=True)
    parser.add_argument("--image", type=Path, required=True)
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--minutes", type=float, default=10.0)
    parser.add_argument("--sessions", type=int, default=4)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--pause-ms", type=float, default=0.0)
    parser.add_argument("--grace", type=float, default=60.0)
    parser.add_argument("--log", type=Path)
    args = parser.parse_args(argv)
    if args.port != 0 and not 8796 <= args.port <= 8799:
        parser.error("--port is 0 or one of 8796 to 8799 (the throw-away servers' ports)")
    if args.sessions < 1 or args.minutes <= 0:
        parser.error("--sessions is at least 1 and --minutes more than 0")
    if any(re.match(r"--port(=|$)", a) for a in serve_args):
        parser.error("the port is the driver's --port")
    args.serve_args = serve_args
    return args


def main(argv: list[str] | None = None) -> int:
    try:
        args = parse(sys.argv[1:] if argv is None else argv)
    except SystemExit as exit_:
        return 2 if exit_.code else 0
    log = open(args.log, "a", encoding="utf-8") if args.log else None

    def say(text: str) -> None:
        text = redact(text)
        print(text, flush=True)
        if log:
            log.write(text + "\n")
            log.flush()

    soak = Soak(args, say)
    try:
        try:
            summary = soak.run()
        except (OSError, RuntimeError) as error:
            say(f"serve_soak: FAILED: {redact(str(error))}")
            if soak.proc is not None:
                soak.stop()
            return 1
        for line in soak.lines:
            say(f"serve: | {line}")
        say("serve_soak: " + json.dumps(summary, sort_keys=True))
        return 0 if summary["status"] == 0 and summary["failure"] is None else 1
    finally:
        if log:
            log.close()


if __name__ == "__main__":
    sys.exit(main())
