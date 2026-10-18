#!/usr/bin/env python3
"""Drive the ManyTalk tool page in a real browser (headless Google Chrome on macOS) through the
DevTools protocol, with the Python standard library only.

    manytalk serve --port 8788            # prints serving http://127.0.0.1:8788/?token=...
    python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=...' build/first-light.png
    python3 tools/browser_check.py --two-tabs 'http://127.0.0.1:8788/?token=...' build/two-tabs.png
    python3 tools/browser_check.py --actor-cycle 'http://127.0.0.1:8788/?token=...' build/actor-cycle.png
    python3 tools/browser_check.py --regions 'http://127.0.0.1:8788/?token=...' build/regions.png

Single tab (the default): loads the page, waits for the status element to report "connected",
records which main-menu item is selected (the Browser opens first), switches to the Workspace
view with a real click on the menu item (DevTools input events), evaluates `Transcript show: 'hi
from the browser'; cr. 3 + 4` through the workspace component's doIt(), waits for the transcript
pane to show the output (it travels as a message to the Transcript service actor, whose turn
puts it on the session's SharedQueue, ADR-017 J), evaluates `6 * 7` through a real click on "Do it",
evaluates `1 / 0` to see the error reported, opens the Processes view with real clicks on the
menu item and on "Refresh" and checks its Actors section (ADR-017 J: the actors table lists the
Transcript service, the SystemChangeNotifier and the listener actor `web server`, the wait
chains list is there, and the totals line counts the reclaimed actors — terminated actors whose
records were freed, ADR-017 M4 slice 0 — and the table's capacity), then clicks the Browser menu
item, selects the
package Kernel-Numbers, the class Integer, the protocol arithmetic and the selector + through
clicks on the list items, reads the source pane after each step and checks that it holds the
class definition and then the method source. It collects console errors, exceptions and log
entries (a CSP violation or a 404 would show here), saves a screenshot and prints a JSON summary.
Exit status 0 does not mean success: read the summary (connection_state, initial_view, doIt,
click, error_case, actors.ok, browser, browser_problems). The transcript output travels through
the Transcript service actor and the session's SharedQueue (ADR-017 J). This is the check that found the transcript
component not rendering in a browser while every protocol-level test passed (docs/web-tools.md).

Two tabs (--two-tabs; the exit criterion of ADR-011 I for WS-E): opens two tabs on the same
server, starts a long evaluation in the first through the workspace (a busy loop of several
seconds, not awaited), evaluates `6 * 7` in the second while the first is still busy, opens the
Processes view in the second with real clicks on the menu item and on "Refresh", reads the table
and checks that both connection tasks (`connection <handle>` rows, one of them marked as this
connection) and the listener actor's turn (`web server`) are listed, every row in the `default` pool, then
waits for the long evaluation to finish. The summary's `two_tabs.ok` is true when every one of those checks held; the screenshot
shows the Processes view of the second tab.

Actor cycle (--actor-cycle; ADR-017 J, §31.1): evaluates in the workspace a doit that spawns two
actors of the test fixture ActorTestRecorder and lets the first request the second to ask the
first back — a request cycle no turn can leave (§15.9.1) — then opens the Processes view and
refreshes until diag.waitChains reports a chain whose cycle is true; it checks that the chain is
highlighted, that both actors' rows are marked as on a cycle, and saves a screenshot of the
Actors section. The two actors stay deadlocked for the server's lifetime: run it against a
throw-away server, never against one you keep. `actor_cycle.ok` summarises the checks.

Regions (--regions; ADR-018 K, the region and lease inspector): opens two tabs, the owner and the
observer. (1) Lifecycle: the owner evaluates in the workspace a doit answering a fresh OwnedRegion
with a registered subregion and a registered range, opens the Regions view with real clicks on the
menu item and on "Refresh", and checks that the region is listed under *lifecycle* with its id,
both registrations (kinds, the range's bounds and target class, valid) and nothing lent; a second
screenshot (<name>-lifecycle.png) shows it. (2) Rendering: the view renders synthetic answers —
diag.grants with an allocation lease carrying two fields the page does not know by name and a
temporary-footprint count, lifecycle.regions with a region lending two grants, one of them with an
unknown field — through its own refresh with the page's client stubbed for those two operations,
and the check finds every lease and grant row, the unknown fields as columns of their own and the
counts (WS-A8's allocation leases appear without a change of the page); the view then refreshes
for real. (3)
Diagnostics: the owner starts (not awaited) a doit that lends a subregion exclusively to a child
of a task scope (`fork:under: (BorrowRequest exclusive: footprint)`) which names itself, holds the
lease for three seconds on the monotonic clock, returns it explicitly and lives three seconds more;
the observer refreshes its Regions view until the lease appears under *diagnostics* with its holder
(pid and name) and the owner's scope with its unsettled member, takes the screenshot, then finds
the lease gone while the scope still lives (the return), and both gone once the owner's evaluation
has answered. Plans with borrow requests arrive with ADR-018's round 2 (WS-F3.6): where the image
refuses the lending doit (InvalidCapture), the check records the lease leg as unavailable
(`regions.complete` false, `regions.lease.reason`) and holds a plain scope instead, checking that
the observer sees it with the owner's connection as owner and that it is gone after the answer.
A hold waits on the monotonic clock with yields: written while `SystemClock sleepMillis:` in a
served image ended only on the reference executor's virtual clock — advanced only while no service
operation is pending, which a served image always has —, it works on either clock (since WS-K3
`serve` sleeps on the monotonic clock, ADR-011 notes "WS-K3").
`regions.ok` summarises the checks that ran.

Chrome is expected at CHROME; the DevTools port is PORT; a throw-away profile is used.
"""
import base64, json, os, re, shutil, socket, struct, subprocess, sys, tempfile, time, urllib.request
from http.client import HTTPConnection

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PORT = 9333

class WebSocketClient:
    def __init__(self, url):
        assert url.startswith("ws://")
        rest = url[5:]
        hostport, _, path = rest.partition("/")
        host, _, port = hostport.partition(":")
        self.sock = socket.create_connection((host, int(port or 80)), timeout=30)
        key = base64.b64encode(os.urandom(16)).decode()
        req = (f"GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
               f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n")
        self.sock.sendall(req.encode())
        head = b""
        while b"\r\n\r\n" not in head:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise RuntimeError("handshake closed")
            head += chunk
        status = head.split(b"\r\n", 1)[0]
        if b" 101 " not in status:
            raise RuntimeError(f"handshake failed: {status!r}")
        self.buf = head.split(b"\r\n\r\n", 1)[1]

    def _exact(self, n):
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("socket closed")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send_text(self, text):
        payload = text.encode()
        header = bytearray([0x81])
        n = len(payload)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header.append(0x80 | 126); header += struct.pack(">H", n)
        else:
            header.append(0x80 | 127); header += struct.pack(">Q", n)
        mask = os.urandom(4)
        header += mask
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(bytes(header) + masked)

    def recv_text(self):
        fragments = b""
        while True:
            b0, b1 = self._exact(2)
            fin, opcode = b0 & 0x80, b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._exact(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._exact(8))[0]
            if b1 & 0x80:
                mask = self._exact(4)
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(self._exact(n)))
            else:
                data = self._exact(n)
            if opcode == 0x9:  # ping -> pong
                self.sock.sendall(bytes([0x8A, 0x80]) + b"\x00\x00\x00\x00")
                continue
            if opcode == 0x8:
                raise RuntimeError("closed by peer")
            if opcode in (0x1, 0x0):
                fragments += data
                if fin:
                    return fragments.decode()
            # binary / pong frames ignored

class Cdp:
    def __init__(self, url):
        self.ws = WebSocketClient(url)
        self.next_id = 1
        self.events = []

    def call(self, method, **params):
        msg_id = self.next_id; self.next_id += 1
        self.ws.send_text(json.dumps({"id": msg_id, "method": method, "params": params}))
        while True:
            msg = json.loads(self.ws.recv_text())
            if msg.get("id") == msg_id:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result", {})
            if "method" in msg:
                self.events.append(msg)

    def evaluate(self, expression, await_promise=False):
        result = self.call("Runtime.evaluate", expression=expression, awaitPromise=await_promise, returnByValue=True)
        if "exceptionDetails" in result:
            raise RuntimeError(f"evaluate failed: {result['exceptionDetails'].get('text')} {result['result'].get('description')}")
        return result["result"].get("value")

    def drain(self, seconds):
        self.ws.sock.settimeout(seconds)
        try:
            while True:
                msg = json.loads(self.ws.recv_text())
                if "method" in msg:
                    self.events.append(msg)
        except (socket.timeout, TimeoutError):
            pass
        finally:
            self.ws.sock.settimeout(30)

def wait_until(cdp, expression, seconds=10.0):
    """Polls the JavaScript expression until it is truthy; answers its value (None on timeout)."""
    deadline = time.time() + seconds
    while time.time() < deadline:
        value = cdp.evaluate(expression)
        if value:
            return value
        time.sleep(0.1)
    return None

def click_element(cdp, selector_js):
    """Clicks the centre of the element the JavaScript expression answers, through input events."""
    rect = json.loads(cdp.evaluate(f"""
      (() => {{ const el = {selector_js}; if (!el) return 'null';
               el.scrollIntoView({{block: 'nearest'}});
               const r = el.getBoundingClientRect();
               return JSON.stringify({{x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height}}); }})()
    """))
    if rect is None or rect["w"] == 0:
        raise RuntimeError(f"nothing to click for {selector_js}")
    for kind in ("mousePressed", "mouseReleased"):
        cdp.call("Input.dispatchMouseEvent", type=kind, x=rect["x"], y=rect["y"], button="left", clickCount=1)

def select_in_browser(cdp, list_name, value):
    """Waits for the list item and clicks it (a DOM click on the <li>); answers the pane state."""
    item = f"document.querySelector('mt-browser .mt-list[data-list=\"{list_name}\"] .mt-list-item[data-value=\"{value}\"]')"
    if wait_until(cdp, f"!!{item}") is None:
        raise RuntimeError(f"{value} never appeared in the {list_name} list")
    cdp.evaluate(f"{item}.click()")
    wait_until(cdp, f"{item}.getAttribute('aria-selected') === 'true' && document.querySelector('mt-browser .mt-browser-status').dataset.kind !== 'busy'")

def browser_pane(cdp):
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               return JSON.stringify({ heading: b.querySelector('.mt-browser-heading').textContent,
                                       text: b.querySelector('.mt-browser-text').textContent,
                                       kind: b.querySelector('.mt-browser-text').dataset.kind,
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       counts: [...b.querySelectorAll('.mt-list')].map(l => Number(l.dataset.count || 0)) }); })()
    """))

def run_browser_steps(cdp, summary):
    # the Browser menu item, through a real click
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
    wait_until(cdp, "document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view === 'browser' && !document.getElementById('view-browser').hidden")
    result = {"view": cdp.evaluate("document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view")}
    select_in_browser(cdp, "packages", "Kernel-Numbers")
    select_in_browser(cdp, "classes", "Integer")
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-text').textContent.includes('#name : #Integer')")
    pane = browser_pane(cdp)
    result["definition_head"] = pane["text"][:80]
    result["definition_ok"] = "#name : #Integer" in pane["text"] and "#superclass : #Number" in pane["text"]
    result["class_heading"] = pane["heading"]
    select_in_browser(cdp, "protocols", "arithmetic")
    select_in_browser(cdp, "selectors", "+")
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-text').dataset.kind === 'method'")
    pane = browser_pane(cdp)
    result["method_heading"] = pane["heading"]
    result["source_head"] = pane["text"][:60]
    result["source_ok"] = pane["text"].startswith("+ aNumber") and "integerArithmetic" in pane["text"]
    result["heading_ok"] = "Integer >> +" in pane["heading"] and "arithmetic" in pane["heading"]
    result["list_counts"] = pane["counts"]
    result["selection"] = json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-browser').selection)"))
    result["remembered_view"] = cdp.evaluate("sessionStorage.getItem('manytalk.view')")
    summary["browser"] = result

def refresh_processes(cdp):
    """Opens the Processes view (a real click on the menu item) and clicks Refresh; waits for the
    refresh to finish."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
    wait_until(cdp, "!document.getElementById('view-processes').hidden")
    click_element(cdp, "[...document.querySelectorAll('mt-processes button')].find(b => b.textContent === 'Refresh')")
    wait_until(cdp, "document.querySelector('mt-processes .mt-processes-status').dataset.kind !== 'busy'", 10.0)

def actors_view(cdp):
    """The Actors section as the processes tool shows it."""
    return json.loads(cdp.evaluate("""
      (() => { const p = document.querySelector('mt-processes');
               return JSON.stringify({ actors: p.actors, chains: p.waitChains, totals: p.actorTotals,
                                       note: p.querySelector('.mt-actors-count').textContent,
                                       section: !!p.querySelector('.mt-actors .mt-actors-table'),
                                       rows: Number(p.querySelector('.mt-actors-rows').dataset.count),
                                       highlightedRows: p.querySelectorAll('.mt-actors-rows tr[data-cycle="true"]').length,
                                       highlightedChains: p.querySelectorAll('.mt-chain[data-cycle="true"]').length,
                                       chainTexts: [...p.querySelectorAll('.mt-chain')].map(c => c.textContent),
                                       problem: p.querySelector('.mt-actors-problem').hidden ? null : p.querySelector('.mt-actors-problem').textContent }); })()
    """))

def run_actor_steps(cdp, summary):
    """The Actors section of the processes tool (ADR-017 J): the system services and the listener
    actor are listed, the wait chains list is there, and the totals count the reclaimed actors and
    name the capacity (M4 slice 0)."""
    refresh_processes(cdp)
    wait_until(cdp, "Number(document.querySelector('mt-processes .mt-actors-rows').dataset.count) > 0", 10.0)
    view = actors_view(cdp)
    names = [a["name"] for a in view["actors"]]
    expected = ["Transcript", "SystemChangeNotifier", "web server"]
    totals = view["totals"] or {}
    counted = (isinstance(totals.get("reclaimed"), int) and totals["reclaimed"] >= 0
               and isinstance(totals.get("capacity"), int) and totals["capacity"] >= len(names)
               and "reclaimed" in view["note"])
    summary["actors"] = {
        "names": names,
        "section": view["section"],
        "chains": len(view["chains"]),
        "totals": totals,
        "note": view["note"],
        "problem": view["problem"],
        "ok": view["section"] and all(name in names for name in expected) and counted
              and view["problem"] is None,
    }

def run_steps(cdp, summary):
    # 0. the page opens on the Browser; switch to the Workspace view through a real menu click
    summary["initial_view"] = cdp.evaluate("(document.querySelector('.mt-menu [aria-selected=\"true\"]') || {}).dataset?.view ?? null")
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"workspace\"]')")
    wait_until(cdp, "!document.getElementById('view-workspace').hidden")
    summary["workspace_view"] = cdp.evaluate("document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view")
    # 1. the component's own entry point, as the keyboard shortcut uses it
    summary["doIt"] = json.loads(cdp.evaluate("""
      (async () => {
        const ws = document.querySelector('mt-workspace');
        const ta = ws.querySelector('textarea');
        ta.value = "Transcript show: 'hi from the browser'; cr. 3 + 4";
        ta.focus(); ta.setSelectionRange(0, ta.value.length);
        await ws.doIt();
        const st = ws.querySelector('.mt-workspace-status');
        return JSON.stringify({ result: st.textContent, kind: st.dataset.kind });
      })()
    """, await_promise=True))
    # the transcript output arrives after the reply: Transcript service turn -> session queue
    wait_until(cdp, "document.querySelector('mt-transcript pre').textContent.includes('hi from the browser')", 5.0)
    summary["doIt"]["transcript"] = cdp.evaluate("document.querySelector('mt-transcript pre').textContent")
    # 2. a real click on the "Do it" button through input events
    rect = json.loads(cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace');
               const ta = ws.querySelector('textarea');
               ta.value = '6 * 7'; ta.focus(); ta.setSelectionRange(0, ta.value.length);
               const b = [...ws.querySelectorAll('button')].find(b => b.textContent === 'Do it');
               const r = b.getBoundingClientRect();
               return JSON.stringify({x: r.x + r.width / 2, y: r.y + r.height / 2}); })()
    """))
    for kind in ("mousePressed", "mouseReleased"):
        cdp.call("Input.dispatchMouseEvent", type=kind, x=rect["x"], y=rect["y"], button="left", clickCount=1)
    time.sleep(0.8)
    summary["click"] = json.loads(cdp.evaluate("""
      (() => { const st = document.querySelector('mt-workspace .mt-workspace-status');
               return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """))
    # 3. an evaluation error is reported, not fatal
    summary["error_case"] = json.loads(cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = '1 / 0'; ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                     await new Promise(r => setTimeout(r, 400));
                     const st = ws.querySelector('.mt-workspace-status');
                     return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """, await_promise=True))
    # 4. the Actors section of the processes tool
    run_actor_steps(cdp, summary)
    # 5. the system browser: menu, lists and the source pane
    run_browser_steps(cdp, summary)

def wait_for_devtools():
    deadline = time.time() + 20
    while True:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/version", timeout=2) as r:
                json.load(r); return
        except Exception:
            if time.time() > deadline:
                raise RuntimeError("chrome did not expose the devtools port")
            time.sleep(0.25)

def open_tab(page_url):
    """Opens page_url in a new tab and answers a Cdp session on it with the domains enabled."""
    conn = HTTPConnection("127.0.0.1", PORT, timeout=10)
    conn.request("PUT", "/json/new?" + page_url)
    resp = conn.getresponse()
    body = resp.read()
    if resp.status != 200:
        raise RuntimeError(f"/json/new -> {resp.status}: {body[:200]!r}")
    target = json.loads(body)
    cdp = Cdp(target["webSocketDebuggerUrl"])
    cdp.call("Runtime.enable"); cdp.call("Log.enable"); cdp.call("Page.enable")
    return cdp

ELEMENTS = ["mt-transcript", "mt-workspace", "mt-browser", "mt-processes", "mt-regions"]

def wait_connected(cdp, seconds=15):
    """Polls the page's status element until it reports connected, then waits until every tool
    element is defined — the tool modules load beside the WebSocket (each asset is one request
    to the image's server), so the page may connect before a later module has run and a view be
    clicked before its element exists; answers the last state seen."""
    state = None
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            state = cdp.evaluate("(document.getElementById('status') || {}).dataset?.state ?? null")
        except RuntimeError:
            state = None
        if state == "connected":
            break
        time.sleep(0.3)
    if state == "connected":
        wait_until(cdp, "%s.every((name) => customElements.get(name) !== undefined)" % json.dumps(ELEMENTS), seconds)
    return state

def problems_of(cdp):
    problems = []
    for ev in cdp.events:
        m = ev["method"]
        if m == "Runtime.exceptionThrown":
            problems.append("exception: " + ev["params"]["exceptionDetails"].get("text", ""))
        elif m == "Runtime.consoleAPICalled" and ev["params"]["type"] in ("error", "warning"):
            problems.append("console." + ev["params"]["type"] + ": " + " ".join(str(a.get("value", a.get("description"))) for a in ev["params"]["args"]))
        elif m == "Log.entryAdded" and ev["params"]["entry"]["level"] in ("error", "warning"):
            problems.append("log." + ev["params"]["entry"]["level"] + ": " + ev["params"]["entry"]["text"])
    return problems

def screenshot(cdp, shot_path):
    shot = cdp.call("Page.captureScreenshot", format="png")
    with open(shot_path, "wb") as f:
        f.write(base64.b64decode(shot["data"]))

def single_tab(page_url, shot_path):
    """The default check: one tab through the workspace, the transcript and the browser."""
    summary = {}
    cdp = open_tab(page_url)
    summary["connection_state"] = wait_connected(cdp)
    summary["status_text"] = cdp.evaluate("document.getElementById('status').textContent")
    summary["title"] = cdp.evaluate("document.title")
    summary["dom"] = json.loads(cdp.evaluate("""
      JSON.stringify({
        defined: [customElements.get('mt-workspace') != null, customElements.get('mt-transcript') != null,
                  customElements.get('mt-browser') != null, customElements.get('mt-processes') != null,
                  customElements.get('mt-regions') != null],
        browser: !!document.querySelector('mt-browser .mt-browser-text'),
        menu: [...document.querySelectorAll('.mt-menu [role="tab"]')].map(b => b.dataset.view),
        workspace: !!document.querySelector('mt-workspace'),
        textarea: !!document.querySelector('mt-workspace textarea'),
        workspaceStatus: !!document.querySelector('mt-workspace .mt-workspace-status'),
        transcript: !!document.querySelector('mt-transcript'),
        transcriptPre: !!document.querySelector('mt-transcript pre'),
        transcriptHtml: (document.querySelector('mt-transcript') || {}).innerHTML?.slice(0, 200) ?? null,
        processes: !!document.querySelector('mt-processes .mt-table'),
        scripts: [...document.scripts].map(s => s.src)
      })"""))
    cdp.drain(0.5)
    summary["early_problems"] = [json.dumps(e)[:300] for e in cdp.events if e["method"] in ("Runtime.exceptionThrown", "Log.entryAdded") or (e["method"] == "Runtime.consoleAPICalled" and e["params"]["type"] in ("error", "warning"))]
    try:
        run_steps(cdp, summary)
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        summary["error"] = str(e)
    summary["connection_state_after"] = cdp.evaluate("document.getElementById('status').dataset.state")
    cdp.drain(1.0)
    screenshot(cdp, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

LONG_DOIT = "[ 1 to: 20000000 do: [:i | i * i ] ] value. 'long done'"

def show_workspace(cdp):
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"workspace\"]')")
    wait_until(cdp, "!document.getElementById('view-workspace').hidden")

def workspace_status(cdp):
    return json.loads(cdp.evaluate("""
      (() => { const st = document.querySelector('mt-workspace .mt-workspace-status');
               return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """))

def two_tabs(page_url, shot_path):
    """The exit criterion of ADR-011 I for WS-E: two tabs evaluate concurrently and the
    processes tool, opened in the second, lists both connection tasks while the first is busy."""
    summary = {"two_tabs": {}}
    result = summary["two_tabs"]
    first = open_tab(page_url)
    result["first_state"] = wait_connected(first)
    second = open_tab(page_url)
    result["second_state"] = wait_connected(second)
    try:
        # 1. the first tab starts a long evaluation and does not wait for it
        show_workspace(first)
        first.evaluate("""
          (() => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                   ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length);
                   ws.doIt(); return 'started'; })()
        """ % json.dumps(LONG_DOIT))
        started = time.time()
        wait_until(first, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'busy'", 5.0)
        # 2. the second tab evaluates while the first is busy
        show_workspace(second)
        result["second_doIt"] = json.loads(second.evaluate("""
          (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                         ta.value = '6 * 7'; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                         const st = ws.querySelector('.mt-workspace-status');
                         return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
        """, await_promise=True))
        result["second_answered_after_s"] = round(time.time() - started, 3)
        result["first_still_busy"] = workspace_status(first)["kind"] == "busy"
        # 3. the Processes view in the second tab, through real clicks on the menu item and Refresh
        click_element(second, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
        wait_until(second, "!document.getElementById('view-processes').hidden")
        click_element(second, "[...document.querySelectorAll('mt-processes button')].find(b => b.textContent === 'Refresh')")
        wait_until(second, "document.querySelector('mt-processes .mt-processes-status').dataset.kind === 'idle' && Number(document.querySelector('mt-processes tbody').dataset.count) > 0", 10.0)
        rows = json.loads(second.evaluate("JSON.stringify(document.querySelector('mt-processes').processes)"))
        result["self_name"] = second.evaluate("document.querySelector('mt-processes').selfName")
        result["self_line"] = second.evaluate("document.querySelector('mt-processes .mt-processes-self').textContent")
        result["rows"] = rows
        connection_rows = [row for row in rows if (row["name"] or "").startswith("connection ")]
        result["connection_rows"] = len(connection_rows)
        result["self_row_marked"] = any(row["self"] for row in connection_rows)
        result["acceptor_listed"] = any(row["name"] == "web server" for row in rows)
        # every process of a server started without --secondary-pool is in the default pool (§6.6)
        result["pools"] = sorted({row.get("pool") for row in rows}, key=str)
        result["kinds_labelled"] = json.loads(second.evaluate(
            "JSON.stringify([...document.querySelectorAll('mt-processes .mt-kind')].map(k => k.dataset.kind))"))
        result["ledger_keys"] = json.loads(second.evaluate(
            "JSON.stringify([...document.querySelectorAll('mt-processes .mt-processes-ledger dd')].map(d => d.dataset.key))"))
        # 4. the long evaluation finishes on its own connection
        finished = wait_until(first, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 180.0)
        result["first_doIt"] = workspace_status(first)
        result["first_answered_after_s"] = round(time.time() - started, 3) if finished else None
        result["ok"] = (result["second_doIt"]["kind"] == "result" and result["second_doIt"]["result"] == "42"
                        and result["first_still_busy"] and result["connection_rows"] >= 2 and result["self_row_marked"]
                        and result["acceptor_listed"] and result["pools"] == ["default"]
                        and result["first_doIt"]["kind"] == "result"
                        and result["first_doIt"]["result"] == "'long done'")
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    second.drain(1.0)
    first.drain(0.5)
    screenshot(second, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

def cycle_doit(suffix):
    """A workspace doit that spawns two ActorTestRecorder actors and starts the request cycle of
    F-34.3-114: A's turn requests B to ask A back while A's turn waits (§15.9.1)."""
    return ("| a b | "
            f"a := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleA{suffix}')) reference. "
            f"b := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleB{suffix}')) reference. "
            "a send: #relayTo: with: b. "
            "'cycle started'")

def actor_cycle(page_url, shot_path):
    """--actor-cycle: an actor wait cycle created from the workspace, shown highlighted in the
    Actors section of the processes tool (§31.1)."""
    summary = {"actor_cycle": {}}
    result = summary["actor_cycle"]
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    names = [f"cycleA{suffix}", f"cycleB{suffix}"]
    try:
        show_workspace(cdp)
        result["doIt"] = json.loads(cdp.evaluate("""
          (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                         ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                         const st = ws.querySelector('.mt-workspace-status');
                         return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
        """ % json.dumps(cycle_doit(suffix)), await_promise=True))
        view = None
        deadline = time.time() + 20
        while time.time() < deadline:
            refresh_processes(cdp)
            view = actors_view(cdp)
            if any(chain["cycle"] for chain in view["chains"]):
                break
            time.sleep(0.3)
        cycle_chains = [chain for chain in view["chains"] if chain["cycle"]]
        marked = [a["name"] for a in view["actors"] if a["cycle"]]
        result["cycle_chains"] = len(cycle_chains)
        result["chain_texts"] = [text for text in view["chainTexts"] if "cycleA" in text or "cycleB" in text]
        result["marked_actors"] = marked
        result["highlighted_rows"] = view["highlightedRows"]
        result["highlighted_chains"] = view["highlightedChains"]
        result["ok"] = (result["doIt"]["kind"] == "result" and len(cycle_chains) >= 1
                        and all(name in marked for name in names)
                        and view["highlightedRows"] >= 2 and view["highlightedChains"] >= 1)
        cdp.evaluate("document.querySelector('mt-processes .mt-actors').scrollIntoView({block: 'start'})")
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    screenshot(cdp, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

# --regions (ADR-018 K) ------------------------------------------------------------------------

REGION_DOIT = ("| region box items | "
               "region := OwnedRegion create. "
               "box := region allocateDuring: [ Array new: 4 ]. "
               "items := region allocateDuring: [ Array new: 8 ]. "
               "region registerSubregionContaining: { box }. "
               "region registerRangeOf: items from: 1 length: 4. "
               "region")

def hold(variable, millis):
    """Statements that wait `millis` on the monotonic clock, yielding: a hold that ends on time in
    a served image under any clock (before WS-K3, `SystemClock sleepMillis:` there ended on the
    reference executor's virtual clock, advanced only while no service operation is pending)."""
    return (f"{variable} := SystemClock monotonicMillis + {millis}. "
            f"[ SystemClock monotonicMillis < {variable} ] whileTrue: [ Processor yield ]")

def lend_doit(holder):
    """The owner lends a subregion of a fresh region exclusively to a child of a task scope
    (ADR-018 B.3, `fork:under:` of WS-F3.6), which names itself `holder`, holds the lease for 3 s,
    returns it explicitly (`BorrowLease >> return`, B.6) and lives 3 s more. A scope that fails
    answers 'refused: <the cause's class>' — before WS-F3.6 the plan's request is refused with
    InvalidCapture, which the scope's boundary turns into a ScopeFailure whose cause it is."""
    return ("| region box footprint | "
            "region := OwnedRegion create. "
            "box := region allocateDuring: [ Array new: 4 ]. "
            "footprint := region registerSubregionContaining: { box }. "
            "[ TaskScope run: [ :scope | "
            "scope fork: [ :authority | | lent returned | "
            f"Processor activeProcess name: '{holder}'. "
            f"{hold('lent', 3000)}. "
            "authority leases do: [ :lease | lease return ]. "
            f"{hold('returned', 3000)} ] "
            "under: (BorrowRequest exclusive: footprint). "
            "scope join ]. "
            "'lent and returned' ] "
            "on: ScopeFailure "
            "do: [ :failure | 'refused: ', (failure cause ifNil: [ 'no cause' ] ifNotNil: [ :cause | cause class name asString ]) ]")

def scope_doit(holder):
    """A task scope whose one child, named `holder`, holds for 4 s: the round-1 stand-in for the
    lending doit (no plan with requests before WS-F3.6)."""
    return ("TaskScope run: [ :scope | "
            "scope fork: [ | until | "
            f"Processor activeProcess name: '{holder}'. "
            f"{hold('until', 4000)} ]. "
            "scope join ]. "
            "'scope held'")

SYNTHETIC_GRANTS = {
    "leases": {"total": 3, "byKind": {"allocation": 1, "exclusive": 1, "readOnly": 1}, "byClass": {"ordinary": 3},
               "byState": {"active": 3}, "byCoverage": {"fresh": 1, "range": 1, "subtree": 1},
               "byDepth": {"0": 2, "1": 1}, "maxDepth": 1,
               "records": [
                   {"kind": "allocation", "class": "ordinary", "state": "active", "holderPid": 9001,
                    "holderName": "synthetic grower", "depth": 0, "coverage": "fresh", "field7": 4096,
                    "field8": "region 77"},
                   {"kind": "exclusive", "class": "ordinary", "state": "active", "holderPid": 9002,
                    "holderName": None, "depth": 1, "coverage": "range"},
                   {"kind": "readOnly", "class": "ordinary", "state": "active", "holderPid": 9003,
                    "holderName": "synthetic reader", "depth": 0, "coverage": "subtree"}]},
    "scopes": {"total": 0, "byKind": {}, "byState": {}, "unsettled": 0, "records": []},
    "ledger": {"regions": 3, "leases": 3, "leasesCapacity": 16384, "scopes": 0, "aggregatesCapacity": 4096,
               "temporaryFootprints": 2, "count16": 5},
}

SYNTHETIC_REGIONS = {
    "kept": 1, "limit": 16,
    "regions": [{"id": 77, "sealed": False, "owner": True,
                 "registrations": [{"kind": "subregion", "valid": True, "first": None, "length": None,
                                    "target": None, "parts": None}],
                 "grants": [{"mode": "exclusive", "footprintKind": "subregion", "holderPid": 9002, "state": "active"},
                            {"mode": "allocation", "footprintKind": "fresh", "holderPid": 9001, "state": "active",
                             "field5": 4096}]}],
}

def start_doit(cdp, source):
    """Starts an evaluation through the workspace component without waiting for its answer."""
    cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
               ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length);
               ws.doIt(); return 'started'; })()
    """ % json.dumps(source))
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'busy'", 5.0)

def run_doit(cdp, source):
    """Evaluates through the workspace component and answers its status."""
    return json.loads(cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                     const st = ws.querySelector('.mt-workspace-status');
                     return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """ % json.dumps(source), await_promise=True))

def open_regions(cdp):
    """Opens the Regions view (a real click on the menu item) and clicks Refresh; waits for the
    refresh to finish."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"regions\"]')")
    wait_until(cdp, "!document.getElementById('view-regions').hidden")
    click_element(cdp, "[...document.querySelectorAll('mt-regions button')].find(b => b.textContent === 'Refresh')")
    wait_until(cdp, "document.querySelector('mt-regions .mt-processes-status').dataset.kind !== 'busy'", 10.0)

def regions_view(cdp, refresh=False):
    """The Regions view as the component shows it, after one more refresh when `refresh`."""
    return json.loads(cdp.evaluate("""
      (async () => { const r = document.querySelector('mt-regions');
                     if (%s) { await r.refresh(); }
                     const text = (selector) => (r.querySelector(selector) || {}).textContent ?? null;
                     return JSON.stringify({ selfName: r.selfName, regions: r.regions, leases: r.leases, scopes: r.scopes,
                                             leaseTotals: r.leaseTotals, scopeTotals: r.scopeTotals, ledger: r.ledger,
                                             status: text('.mt-processes-status'),
                                             kinds: [...r.querySelectorAll('.mt-kind')].map(k => k.dataset.kind),
                                             cards: r.querySelectorAll('.mt-region').length,
                                             leaseRows: r.querySelectorAll('.mt-leases-table tbody tr').length,
                                             scopeRows: r.querySelectorAll('.mt-scopes-table tbody tr').length,
                                             notes: { regions: text('.mt-regions-count'), leases: text('.mt-leases-count'),
                                                      scopes: text('.mt-scopes-count') } }); })()
    """ % ("true" if refresh else "false"), await_promise=True))

def synthetic_rendering(cdp):
    """Renders SYNTHETIC_GRANTS and SYNTHETIC_REGIONS through the component's own refresh, the
    page's client stubbed for diag.grants and lifecycle.regions alone, and refreshes for real
    afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-regions');
        const synthetic = { 'diag.grants': %s, 'lifecycle.regions': %s };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        const texts = (table, selector) => (table ? [...table.querySelectorAll(selector)].map((cell) => cell.textContent) : []);
        try {
          await view.refresh();
          const table = view.querySelector('.mt-leases-table');
          const grants = view.querySelector('.mt-region[data-region-id="77"] .mt-grants');
          return JSON.stringify({
            rows: view.leases.length,
            kinds: view.leases.map((lease) => lease.kind),
            heads: texts(table, 'th'),
            extraHeads: texts(table, 'th.mt-table-extra'),
            cells: table ? [...table.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map((td) => td.textContent)) : [],
            note: view.querySelector('.mt-leases-count').textContent,
            ledger: view.ledger,
            ledgerText: view.querySelector('.mt-regions-ledger').textContent,
            grantRows: grants ? grants.querySelectorAll('tbody tr').length : 0,
            grantExtraHeads: texts(grants, 'th.mt-table-extra'),
            grantModes: grants ? [...grants.querySelectorAll('tbody tr')].map((tr) => tr.dataset.mode) : [],
            regionSummary: (view.querySelector('.mt-region[data-region-id="77"] .mt-region-summary') || {}).textContent ?? null });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (json.dumps(SYNTHETIC_GRANTS), json.dumps(SYNTHETIC_REGIONS))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    first = shown["cells"][0] if shown["cells"] else []
    shown["ok"] = (shown["rows"] == 3 and shown["kinds"] == ["allocation", "exclusive", "readOnly"]
                   and shown["extraHeads"] == ["field7", "field8"] and "4096" in first and "region 77" in first
                   and "9001 'synthetic grower'" in first and (shown["ledger"] or {}).get("temporaryFootprints") == 2
                   and "temporary footprints" in shown["ledgerText"] and "count16" in shown["ledgerText"]
                   and "3 live leases" in shown["note"]
                   and shown["grantRows"] == 2 and shown["grantExtraHeads"] == ["field5"]
                   and shown["grantModes"] == ["exclusive", "allocation"]
                   and "2 grants lent now" in (shown["regionSummary"] or ""))
    return shown

def owned_scope(view, owner_name):
    """The scope row of the view owned by the task named owner_name, or None."""
    return next((s for s in view["scopes"] if s.get("ownerName") == owner_name and s.get("kind") == "scope"), None)

def held_lease(view, holder):
    """The lease row of the view held by the process named holder, or None."""
    return next((lease for lease in view["leases"] if lease.get("holderName") == holder), None)

def poll_view(cdp, predicate, seconds):
    """Refreshes the view until predicate(view) holds; answers (view, held)."""
    deadline = time.time() + seconds
    view = regions_view(cdp, refresh=True)
    while not predicate(view) and time.time() < deadline:
        time.sleep(0.2)
        view = regions_view(cdp, refresh=True)
    return view, predicate(view)

def regions(page_url, shot_path):
    """--regions (ADR-018 K): the region and lease inspector in two tabs."""
    summary = {"regions": {}}
    result = summary["regions"]
    owner = open_tab(page_url)
    result["owner_state"] = wait_connected(owner)
    observer = open_tab(page_url)
    result["observer_state"] = wait_connected(observer)
    suffix = str(int(time.time()))
    holder = f"borrower {suffix}"
    stem, ext = os.path.splitext(shot_path)
    lifecycle_shot = f"{stem}-lifecycle{ext or '.png'}"
    try:
        # 1. lifecycle: a region with a subregion and a range, kept by the owner's session
        show_workspace(owner)
        lifecycle = {"doIt": run_doit(owner, REGION_DOIT)}
        match = re.search(r"OwnedRegion\((\d+)\)", lifecycle["doIt"]["result"])
        region_id = int(match.group(1)) if match else None
        open_regions(owner)
        view = regions_view(owner)
        owner_name = view["selfName"]
        region = next((r for r in view["regions"] if r.get("id") == region_id), None)
        registrations = (region or {}).get("registrations") or []
        subregion = next((r for r in registrations if r.get("kind") == "subregion"), None)
        range_ = next((r for r in registrations if r.get("kind") == "range"), None)
        lifecycle.update(region_id=region_id, owner_name=owner_name, region=region, cards=view["cards"],
                         kinds=view["kinds"], note=view["notes"]["regions"])
        lifecycle["ok"] = (lifecycle["doIt"]["kind"] == "result" and region is not None and region.get("owner") is True
                           and region.get("sealed") is False and region.get("grants") == []
                           and subregion is not None and subregion.get("valid") is True
                           and range_ is not None and range_.get("valid") is True
                           and range_.get("first") == 1 and range_.get("length") == 4 and range_.get("target") == "Array"
                           and "lifecycle" in view["kinds"] and "diagnostics" in view["kinds"])
        result["lifecycle"] = lifecycle
        screenshot(owner, lifecycle_shot)
        result["lifecycle_screenshot"] = lifecycle_shot

        # 2. rendering: lease kinds and fields the page does not know by name
        result["rendering"] = synthetic_rendering(owner)

        # 3. diagnostics: a lease held in the owner's tab, seen from the observer's
        show_workspace(owner)
        start_doit(owner, lend_doit(holder))
        open_regions(observer)
        lease = {"holder": holder}
        result["lease"] = lease
        view, seen = poll_view(observer, lambda v: held_lease(v, holder) is not None
                               or workspace_status(owner)["kind"] != "busy", 20.0)
        answered = workspace_status(owner)
        if held_lease(view, holder) is not None:
            lease["available"] = True
            lease["row"] = held_lease(view, holder)
            lease["scope_while_held"] = owned_scope(view, owner_name)
            lease["totals"] = view["leaseTotals"]
            observer.evaluate("document.querySelector('mt-regions .mt-leases').scrollIntoView({block: 'start'})")
            screenshot(observer, shot_path)
            view, returned = poll_view(observer, lambda v: held_lease(v, holder) is None, 10.0)
            lease["returned_while_scope_lives"] = returned and owned_scope(view, owner_name) is not None
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            lease["doIt"] = workspace_status(owner)
            view, gone = poll_view(observer, lambda v: held_lease(v, holder) is None
                                   and owned_scope(v, owner_name) is None, 10.0)
            lease["gone_after_answer"] = gone
            row = lease["row"]
            scope = lease["scope_while_held"] or {}
            lease["ok"] = (row.get("kind") == "exclusive" and row.get("class") == "ordinary"
                           and row.get("state") == "active" and isinstance(row.get("holderPid"), int)
                           and row.get("coverage") == "subtree" and scope.get("unsettled") == 1
                           and lease["returned_while_scope_lives"] and gone
                           and lease["doIt"]["kind"] == "result" and lease["doIt"]["result"] == "'lent and returned'")
            result["complete"] = True
        else:
            # Round 1 (before WS-F3.6): the image refuses a plan with a borrow request, which is
            # the one acceptable reason for not seeing the lease.
            lease["available"] = False
            lease["reason"] = answered["result"] if answered["kind"] != "busy" else "the lease never appeared"
            lease["ok"] = answered["kind"] == "result" and "refused: InvalidCapture" in answered["result"]
            result["complete"] = False
            if answered["kind"] == "busy":
                wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            standin = {"holder": holder}
            result["scope"] = standin
            start_doit(owner, scope_doit(holder))
            view, seen = poll_view(observer, lambda v: owned_scope(v, owner_name) is not None, 20.0)
            standin["row"] = owned_scope(view, owner_name)
            standin["totals"] = view["scopeTotals"]
            standin["ledger"] = view["ledger"]
            observer.evaluate("document.querySelector('mt-regions .mt-scopes').scrollIntoView({block: 'start'})")
            screenshot(observer, shot_path)
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            standin["doIt"] = workspace_status(owner)
            view, gone = poll_view(observer, lambda v: owned_scope(v, owner_name) is None, 10.0)
            standin["gone_after_answer"] = gone
            row = standin["row"] or {}
            standin["ok"] = (seen and row.get("state") in ("open", "settling") and row.get("unsettled") == 1
                             and row.get("positions") == 1 and isinstance(row.get("ownerPid"), int)
                             and (standin["ledger"] or {}).get("scopes", 0) >= 1 and gone
                             and standin["doIt"]["kind"] == "result" and standin["doIt"]["result"] == "'scope held'")
        diagnostics_ok = result["lease"]["ok"] and (result["complete"] or result["scope"]["ok"])
        result["ok"] = bool(result["lifecycle"]["ok"] and result["rendering"]["ok"] and diagnostics_ok)
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        try:
            screenshot(observer, shot_path)
        except Exception:
            pass
    owner.drain(0.5)
    observer.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(owner) + problems_of(observer)
    try:
        observer.call("Browser.close")
    except Exception:
        pass
    return summary

def main():
    flags = {"--two-tabs", "--actor-cycle", "--regions"}
    args = [a for a in sys.argv[1:] if a not in flags]
    if "--two-tabs" in sys.argv[1:]:
        mode = two_tabs
    elif "--actor-cycle" in sys.argv[1:]:
        mode = actor_cycle
    elif "--regions" in sys.argv[1:]:
        mode = regions
    else:
        mode = single_tab
    page_url, shot_path = args[0], args[1]
    profile = tempfile.mkdtemp(prefix="mt-chrome-")
    chrome = subprocess.Popen([CHROME, "--headless=new", f"--remote-debugging-port={PORT}", f"--user-data-dir={profile}",
                               "--no-first-run", "--no-default-browser-check", "--disable-gpu", "--window-size=1200,800",
                               "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    summary = {}
    try:
        wait_for_devtools()
        summary = mode(page_url, shot_path)
    finally:
        try:
            chrome.wait(timeout=5)
        except Exception:
            chrome.kill()
        shutil.rmtree(profile, ignore_errors=True)
    print(json.dumps(summary, indent=2))

if __name__ == "__main__":
    main()
