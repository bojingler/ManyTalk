#!/usr/bin/env python3
"""The release gate's browser checks (ADR-021 J.1 step 4, D.9; D37, question 6; slice WS-D7.2):
every leg of ``tools/browser_check.py``, each against a throw-away ``manytalk serve`` of its own.

Every leg's server is the release binary over the gate's fresh image, started with ``--port 0``
(and the options ``SERVER_OPTIONS`` names for its flag: ``--parallel`` for ``--workers``, the
Workers column's leg of slice WS-E9.2, D43, and ``--level0`` for ``--attempts``, whose step
``attempts.level0`` holds a speculative attempt of restricted Level 0, ADR-022 N.3)
and a pipe as standard input in a process group of its own, so that no leg meets what another left
behind — `--actor-cycle`'s deadlocked actors, `--regions`' bound shared region, `--inspect`'s keeper
actor — and no verdict depends on the legs' order; its URL is read from its ``serving
http://127.0.0.1:<port>/?token=…`` line and handed to ``browser_check.py`` as its argument — never
printed, never written to a log. Each leg runs in a process group of its own under a time limit
(``--leg-limit``, 600 s by default) with ``MT_DEVTOOLS_PORT`` passed through, its screenshot in
``--out``; its output and its server's standard error are shown with every ``token=…`` (and the
token itself) redacted, its JSON summary saved there redacted, and its verdict read from the
summary, since ``browser_check.py``'s exit status says nothing about the checks:

- the default leg (no flag): connected before and after, the Browser the first view, the
  workspace's ``3 + 4`` (``7``, the transcript's text) and ``6 * 7`` (``42``) and ``1 / 0``
  reported as an error, ``actors.ok``, the system browser's definition, heading and source;
- a flag ``--name``: the summary's ``name`` section (``two_tabs`` for ``--two-tabs``) has ``ok``
  true and, where it reports one, ``complete`` true;
- every leg: no ``error`` in the summary and no console problem (``browser_problems`` empty).

A flag ``browser_check.py`` does not offer yet — one missing from the flag set of its ``main`` —
is reported **not built yet** and fails, so the gate stays honest until its slice lands (as
``--inspect`` did until WS-E8.3). After its leg each server gets a ``stop`` line; one that has not
exited 10 s later is stopped by its process group (TERM, then KILL). A TERM to this tool (the
gate's limit) stops the running leg and its server first.

Usage:
    tools/browser_legs.py --manytalk BIN --image IMAGE --out DIR [--leg-limit S] -- FLAG...
    tools/browser_legs.py --offered          the flags browser_check.py offers, one per line

    (FLAG '' is the default leg.) Exit 0 when every leg passed, 1 otherwise, 2 a bad argument.
Standard library only.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import selectors
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BROWSER_CHECK = ROOT / "tools" / "browser_check.py"
# The options a leg's throw-away server takes beyond ``serve --image IMAGE --port 0`` (slice
# WS-E9.2): the Workers column's leg needs the parallel executor (the owner's decision D43), the
# attempts leg restricted Level 0 for its step attempts.level0 (ADR-022 N.3; every other step of
# it runs under the flag too).
SERVER_OPTIONS = {"--workers": ("--parallel",), "--attempts": ("--level0",)}
SERVING = re.compile(r"^serving (http://127\.0\.0\.1:(\d+)/\?token=([0-9a-fA-F]+))\s*$")
TOKEN = re.compile(r"token=[^\s&\"'<>\\]+")

running: list[subprocess.Popen] = []  # the server and the current leg, for the TERM handler


def redact(text: str, token: str | None = None) -> str:
    text = TOKEN.sub("token=…", text)
    return text.replace(token, "…") if token else text


def offered_flags(source: str) -> set[str]:
    """The flags ``browser_check.py``'s ``main`` knows: the set literal ``flags = {…}`` in it."""
    match = re.search(r"^def main\(.*?^\s+flags = \{([^}]*)\}", source, re.MULTILINE | re.DOTALL)
    return set(re.findall(r"\"(--[a-z-]+)\"", match.group(1))) if match else set()


def leg_name(flag: str) -> str:
    return flag or "(none)"


def section_key(flag: str) -> str:
    """The summary's section of a flag's leg: ``--two-tabs`` → ``two_tabs``."""
    return flag[2:].replace("-", "_")


def verdict(flag: str, summary: dict) -> list[str]:
    """The problems of a leg's summary; empty when the leg passed."""
    problems = []
    if summary.get("error"):
        problems.append(f"error: {summary['error']}")
    if summary.get("browser_problems"):
        problems.append(f"console problems: {summary['browser_problems']}")
    if not flag:
        expect = {
            "connected": summary.get("connection_state") == "connected"
                         and summary.get("connection_state_after") == "connected",
            "the Browser first": summary.get("initial_view") == "browser",
            "3 + 4 answered 7": (summary.get("doIt") or {}).get("kind") == "result"
                                and (summary.get("doIt") or {}).get("result") == "7",
            "the transcript shows the output": "hi from the browser" in str((summary.get("doIt") or {}).get("transcript")),
            "the Do it click answered 42": (summary.get("click") or {}).get("kind") == "result"
                                           and (summary.get("click") or {}).get("result") == "42",
            "1 / 0 reported as an error": (summary.get("error_case") or {}).get("kind") == "error",
            "the Actors section (actors.ok)": bool((summary.get("actors") or {}).get("ok")),
            "the system browser's definition, heading and source": all(
                (summary.get("browser") or {}).get(key) for key in ("definition_ok", "heading_ok", "source_ok")),
        }
        problems += [f"not: {name}" for name, held in expect.items() if not held]
        return problems
    section = summary.get(section_key(flag))
    if not isinstance(section, dict):
        return problems + [f"the summary has no {section_key(flag)!r} section"]
    if section.get("ok") is not True:
        failed = [key for key, value in section.items() if key not in ("ok", "complete")
                  and (value is False or (isinstance(value, dict) and value.get("ok") is False))]
        problems.append(f"{section_key(flag)}.ok is {section.get('ok')!r}"
                        + (f" (failed: {', '.join(failed)})" if failed else "")
                        + (f" ({section['error']})" if section.get("error") else ""))
    if section.get("complete") is False:
        problems.append(f"{section_key(flag)}.complete is false" + (f": {section['note']}" if section.get("note") else ""))
    return problems


def summary_of(output: str) -> dict | None:
    """The JSON summary ``browser_check.py`` prints last (``json.dumps(summary, indent=2)``): the
    text from the last line that opens an object to the end."""
    lines = output.splitlines(keepends=True)
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line))
    for i in range(len(lines) - 1, -1, -1):
        if lines[i].rstrip() in ("{", "{}"):
            try:
                value = json.loads(output[offsets[i]:])
            except ValueError:
                continue
            return value if isinstance(value, dict) else None
    return None


def stop_group(proc: subprocess.Popen, grace: float = 5.0) -> None:
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(proc.pid, sig)
        except (ProcessLookupError, PermissionError):
            return
        try:
            proc.wait(timeout=grace)
            return
        except subprocess.TimeoutExpired:
            continue


def on_term(signum, frame):  # the gate's limit: stop what runs, then end
    for proc in reversed(running):
        if proc.poll() is None:
            stop_group(proc, grace=1.0)
    sys.exit(128 + signum)


def read_url(proc: subprocess.Popen, seconds: float) -> tuple[str | None, str]:
    """The server's first line, parsed: (URL, "") or (None, the reason)."""
    selector = selectors.DefaultSelector()
    selector.register(proc.stdout, selectors.EVENT_READ)
    data, deadline = b"", time.monotonic() + seconds
    try:
        while not data.endswith(b"\n"):
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not selector.select(timeout=remaining):
                return None, f"the server printed no URL line within {seconds:g} s"
            byte = os.read(proc.stdout.fileno(), 1)
            if not byte:
                return None, f"the server ended before its URL line (exit status {proc.wait()})"
            data += byte
    finally:
        selector.close()
    match = SERVING.match(data.decode(errors="replace"))
    if match is None:
        return None, f"unexpected first line {redact(data.decode(errors='replace')).strip()!r}"
    return match.group(1), ""


def run_leg(flag: str, url: str, token: str, out: Path, limit: float, say,
            browser_check: Path = BROWSER_CHECK) -> list[str]:
    """Runs one leg; answers its problems (empty: passed)."""
    name = section_key(flag) if flag else "default"
    shot = out / f"{name}.png"
    argv = [sys.executable, "-B", str(browser_check)] + ([flag] if flag else []) + [url, str(shot)]
    say(f"browser leg {leg_name(flag)}: python3 tools/browser_check.py {flag + ' ' if flag else ''}<the URL, not shown> {shot}")
    started = time.monotonic()
    proc = subprocess.Popen(argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            start_new_session=True)
    running.append(proc)
    try:
        output, _ = proc.communicate(timeout=limit)
        timed_out = False
    except subprocess.TimeoutExpired:
        stop_group(proc)
        output, _ = proc.communicate()
        timed_out = True
    finally:
        running.remove(proc)
    text = redact(output.decode(errors="replace"), token)
    for line in text.splitlines():
        say(f"  | {line}")
    elapsed = time.monotonic() - started
    if timed_out:
        return [f"the limit of {limit:g} s passed; the leg was stopped"]
    summary = summary_of(text)
    if summary is None:
        return [f"no JSON summary (exit status {proc.returncode}, {elapsed:.0f} s)"]
    (out / f"{name}.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    problems = verdict(flag, summary)
    if proc.returncode != 0:
        problems.insert(0, f"exit status {proc.returncode}")
    say(f"browser leg {leg_name(flag)}: {elapsed:.0f} s")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Run tools/browser_check.py's legs, each against a throw-away "
                                                 "server of its own (ADR-021 J.1 step 4).")
    parser.add_argument("--manytalk", help="the release binary")
    parser.add_argument("--image", help="the image the server serves")
    parser.add_argument("--out", help="the directory for the screenshots, the summaries and the server's log")
    parser.add_argument("--leg-limit", type=float, default=600.0, help="each leg's time limit in seconds (default 600)")
    parser.add_argument("--offered", action="store_true",
                        help="print the flags tools/browser_check.py offers, one per line, and run nothing")
    parser.add_argument("--browser-check", default=str(BROWSER_CHECK),
                        help="the browser check to run (default tools/browser_check.py; the tests' stand-in)")
    parser.add_argument("flags", nargs="*", help="the legs' flags; '' is the default leg")
    args = parser.parse_args(argv)
    browser_check = Path(args.browser_check)
    if args.offered:
        for flag in sorted(offered_flags(browser_check.read_text(encoding="utf-8"))):
            print(flag)
        return 0
    if not (args.manytalk and args.image and args.out):
        parser.error("--manytalk, --image and --out are required to run the legs")
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    def say(text: str) -> None:
        print(text, flush=True)

    signal.signal(signal.SIGTERM, on_term)
    offered = offered_flags(browser_check.read_text(encoding="utf-8"))
    say(f"browser checks: legs {', '.join(leg_name(f) for f in args.flags)}, each against a throw-away server "
        f"of its own; tools/browser_check.py offers {', '.join(sorted(offered)) or 'no flag'} beside the default "
        f"leg; DevTools port {os.environ.get('MT_DEVTOOLS_PORT', '9333 (the default)')}")
    results: list[tuple[str, list[str]]] = []
    stops: list[str] = []
    for flag in args.flags:
        if flag and flag not in offered:
            problems = [f"not built yet: tools/browser_check.py offers no {flag}"]
        else:
            problems, how = leg_on_its_server(flag, args, out, browser_check, say)
            stops.append(how)
        results.append((flag, problems))
        say(f"browser leg {leg_name(flag)}: " + ("passed" if not problems else "FAILED: " + "; ".join(problems)))
    clean = sum(1 for how in stops if how.startswith("stopped by a stop line, exit status 0"))
    say(f"browser checks: {len(stops)} throw-away server(s), {clean} stopped by a stop line with exit status 0"
        + ("" if clean == len(stops) else "; the others: " + "; ".join(h for h in stops if not h.startswith("stopped by a stop line, exit status 0"))))
    passed = sum(1 for _, problems in results if not problems)
    say(f"browser checks: {passed} of {len(results)} legs passed"
        + ("" if passed == len(results) else "; failed: " + ", ".join(leg_name(f) for f, p in results if p)))
    return 0 if passed == len(results) and results else 1


def leg_on_its_server(flag: str, args, out: Path, browser_check: Path, say) -> tuple[list[str], str]:
    """Starts a throw-away server for one leg, runs the leg against it and stops it; answers the
    leg's problems and how the server ended."""
    name = section_key(flag) if flag else "default"
    err_path = out / f"serve-{name}.err"
    with open(err_path, "wb") as err:
        server = subprocess.Popen([args.manytalk, "serve", "--image", args.image, "--port", "0",
                                   *SERVER_OPTIONS.get(flag, ())], cwd=ROOT,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err, start_new_session=True)
    running.append(server)
    token = None
    try:
        url, reason = read_url(server, 60.0)
        if url is None:
            problems = [f"its throw-away server did not start: {reason}"]
        else:
            match = SERVING.match(f"serving {url}")
            token = match.group(3)
            options = " ".join(SERVER_OPTIONS.get(flag, ()))
            say(f"browser leg {leg_name(flag)}: a throw-away server{' (' + options + ')' if options else ''}, pid {server.pid}, "
                f"on 127.0.0.1:{match.group(2)} (the URL and its token are not shown)")
            problems = run_leg(flag, url, token, out, args.leg_limit, say, browser_check)
    finally:
        if server.poll() is None:
            try:
                server.stdin.write(b"stop\n")
                server.stdin.close()
                server.wait(timeout=10)
                how = f"stopped by a stop line, exit status {server.returncode}"
            except (OSError, subprocess.TimeoutExpired):
                stop_group(server)
                how = f"stopped by its process group (exit status {server.returncode})"
        else:
            how = f"had already ended (exit status {server.returncode})"
        running.remove(server)
        for stream in (server.stdin, server.stdout):
            try:
                stream.close()
            except OSError:
                pass
        log = redact(err_path.read_text(encoding="utf-8", errors="replace"), token)
        err_path.write_text(log, encoding="utf-8")
        for line in log.splitlines():
            say(f"  serve | {line}")
        say(f"browser leg {leg_name(flag)}: its throw-away server {how}")
    return problems, how


if __name__ == "__main__":
    sys.exit(main())
