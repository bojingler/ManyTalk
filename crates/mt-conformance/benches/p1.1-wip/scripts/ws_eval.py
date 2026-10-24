#!/usr/bin/env python3
"""Evaluate one Smalltalk expression on a running `manytalk serve` through its WebSocket protocol
(docs/web-tools.md, "Protocol": eval.evaluate) and print the answer's printString. Slice P1.1's
reader of `RuntimeDiagnostics tagBudget` around a browser session (ADR-021 E.4 h).

    ws_eval.py 'http://127.0.0.1:8799/?token=...' 'RuntimeDiagnostics tagBudget'
"""
import json
import sys
import urllib.parse

sys.path.insert(0, "/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865/tools")
from browser_check import WebSocketClient  # noqa: E402


def main():
    page_url, source = sys.argv[1], sys.argv[2]
    parts = urllib.parse.urlparse(page_url)
    token = urllib.parse.parse_qs(parts.query)["token"][0]
    ws = WebSocketClient(f"ws://{parts.netloc}/ws?token={token}")
    ws.send_text(json.dumps({"id": 1, "op": "eval.evaluate", "args": {"source": source}}))
    while True:
        message = json.loads(ws.recv_text())
        if message.get("id") == 1:
            break
    if "result" in message:
        print(message["result"]["printString"])
    else:
        print("error: " + json.dumps(message.get("error")))
        sys.exit(1)


if __name__ == "__main__":
    main()
