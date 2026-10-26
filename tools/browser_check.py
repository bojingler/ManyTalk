#!/usr/bin/env python3
"""Drive the ManyTalk tool page in a real browser (headless Google Chrome on macOS) through the
DevTools protocol, with the Python standard library only.

    manytalk serve --port 8788            # prints serving http://127.0.0.1:8788/?token=...
    python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=...' build/first-light.png
    python3 tools/browser_check.py --two-tabs 'http://127.0.0.1:8788/?token=...' build/two-tabs.png
    python3 tools/browser_check.py --actor-cycle 'http://127.0.0.1:8788/?token=...' build/actor-cycle.png
    python3 tools/browser_check.py --regions 'http://127.0.0.1:8788/?token=...' build/regions.png
    python3 tools/browser_check.py --attempts 'http://127.0.0.1:8788/?token=...' build/attempts.png
    python3 tools/browser_check.py --edit 'http://127.0.0.1:8788/?token=...' build/edit.png
    python3 tools/browser_check.py --inspect 'http://127.0.0.1:8788/?token=...' build/inspect.png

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

Regions (--regions; ADR-018 K, ADR-019 J.9, the region and lease inspector): opens two tabs, the
owner and the observer, on a throw-away server. (1) Lifecycle: the owner evaluates in the workspace
a doit answering a fresh OwnedRegion with a registered subregion and a registered range, opens the
Regions view with real clicks on the menu item and on "Refresh", and checks that the region is
listed under *lifecycle*, in the group of owned regions, with its id, both registrations (kinds,
the range's bounds and target class, valid) and nothing lent; a second screenshot
(<name>-lifecycle.png) shows it. (2) Rendering: the view renders synthetic answers — diag.grants
with an allocation lease carrying two fields the page does not know by name and a
temporary-footprint count, lifecycle.regions with an owned region lending two grants, one of them
with an unknown field, a shared region its connection manages lending one, a shared region it only
holds and a region of a kind the page does not know — through its own refresh with the page's
client stubbed for those two operations, and the check finds every lease and grant row, the
unknown fields as columns of their own, the counts and each region in its kind's group (WS-A8's
allocation leases appear without a change of the page); the view then refreshes for real. (3)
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
`serve` sleeps on the monotonic clock, ADR-011 notes "WS-K3"). (4) Shared regions (ADR-019 J.9):
the owner evaluates a doit answering a fresh SharedRegion — two objects allocated into it by
selection, one registered as a subregion and four slots of the other as a range by the region's
manager, the owner's connection task — which it also binds to the global `SharedRegionCheck<n>`,
and finds it under *lifecycle* in the group of shared regions, apart from the owned region of (1):
managed, its id, never sealed, both registrations, nothing lent (<name>-shared.png). The observer
evaluates the global and keeps the same region as any holder sees it: managed elsewhere, without
id, registrations or grants (<name>-shared-held.png). Then the owner starts a doit that lends the
subregion exclusively to a scope's child named `shared borrower <n>`, which holds it for four
seconds, and the observer finds the lease under *diagnostics* with its holder
(<name>-shared-lease.png). A tab's session answers no request while its own evaluation runs, and
only the manager inspects a shared region's grants, so the lending doit itself takes the session's
lifecycle description of the region while the child holds — ToolSession's regionsDescription in
the manager's task, what lifecycle.regions answers — and answers it as JSON; the check finds the
grant there with the holder pid diagnostics showed, renders that answer through the owner's view
(the grant row in the shared region's card, <name>-shared-lent.png), finds the lease gone from the
observer's diagnostics once the doit has answered, and refreshes the owner's view for real:
nothing lent. The global stays bound and the region lives for the server's lifetime (shared
regions do not retire in M5): a throw-away server. `regions.shared.ok` summarises that leg;
`regions.ok` summarises the checks that ran.

Attempts (--attempts; ADR-019 N, I.4, the provisional-attempts view of the processes tool): opens
two tabs, the owner and the observer. (1) Held: the owner starts (not awaited) a doit that installs
a ScheduleScript and runs a transaction in a future named `attempt <suffix>` whose body writes a
SharedStorage cell and then arrives at a checkpoint the script holds until a second checkpoint has
been arrived at; the observer refreshes its Processes view until the attempt is listed under
*Provisional attempts* (badge *diagnostics*) — parked on the checkpoint, no retry, one read and one
buffered write — and its process is marked in the processes table, the owner's and the observer's
connection tasks not, while lifecycle.self and lifecycle.regions answer nothing of it; then the
screenshot, and the observer releases the hold by arriving at the second checkpoint from its own
workspace: the owner's doit answers 'committed 1', and the observer finds the attempt and the mark
gone. (2) Rendering: the view renders synthetic answers through its own refresh, the page's client
stubbed for diag.processes, diag.attempts and diag.waitChains — attempts in every state, one with a
field the page does not know by name, and a wait cycle through an access edge — and the check finds
the rows, the unknown field as a column of its own, the totals line, the access edge's sentence and
the cycle highlighted with its processes and attempt; the view then refreshes for real. (3) Access:
the owner starts a doit that lends a SharedStorage read-only to a task scope's child named
`holder <suffix>` and runs, in a task named `waiter <suffix>`, a transaction whose `awaitAt:put:`
the borrow suspends, so that it waits at its retry point (ADR-019 I.3), then hands the waiter's
observation to the holder, which waits for it: a wait cycle through the access edge. The observer
refreshes until the waiter is listed retrying on access and the wait chains show its access edge
to the holder, the chain a cycle, highlighted with both processes (a second screenshot,
<name>-access.png); it releases the doit through a checkpoint, the doit cancels the waiter at its
retry point and answers '#cancelled, cell 0', and the observer finds the chain and the attempt gone.
Each doit gives up after a minute and releases its hold itself. `attempts.ok` summarises the
checks; `attempts.complete` is false when the access leg could not be set up (its reason recorded).
(4) Families (ADR-020 N.2, `attempts.families`; slice WS-E7.1, and the window since M6's round 3):
the owner starts a doit whose future, named `family <suffix>`, lends three fresh SharedStorages,
one to each member, inside a transaction whose `parallelCollect:` has three members (`member
<suffix> <i>`), the third admitting a nested `parallelCollect:` of its own before it answers, and a
ScheduleScript holds the transaction's owner after the first member's establishment
(`#childEstablished`, its first). Under the server's speculation window (ADR-020 J.2; the family
entry's `window`, 16 by default) the later members have run ahead as candidates by then: the script
holds the first member until the second has arrived at `#childCompleted` (ADR-020 K.2's forced
order, slice WS-E8.3: unforced, a second member still running at the first establishment was
promoted to the head at its turn, J.3, and the leg failed on its mode whenever the scheduler ran it
late), so the second has completed ahead of the frontier and waits on `#turn` for its
establishment, and the third waits for its turn at its nested admission (`#awaitingTurn`, J.3).
Under a window of 0 (M6a's serial readiness) nothing is forced: the second runs as the head after
the first's establishment and the third has not started. The observer refreshes — up to
FAMILY_WAIT_S, until the state it asserts holds (family_reason), the reason recorded when it does
not — until the family is listed under *Provisional attempts* as a tree: the owner's row, the
family's row (three positions, one established, a success, the window, the positions not started),
the waiting members' rows indented under it in position order — each marked head or candidate as
the window decides, the second complete with a candidate success marked *provisional*, the third
awaiting its turn, each one's transaction-local grant counted —, the members' processes marked in
the processes table, diag.grants listing their grants as `transactionLocal` with their
transaction's age under `transaction`, and lifecycle.self and lifecycle.regions answering nothing
of it; then a screenshot (<name>-family.png), the release from the observer's workspace, the
owner's doit answering 'committed 60' and the family gone. The synthetic family rendering
(`attempts.families_rendering`: a family with a head and a candidate member, both complete and
provisional, a nested family under a member, a re-executing member and one whose parent is not
listed) checks the page's marks with stubbed answers.

Edit (--edit; ADR-021 D.1, D.4, D.9, the editing half of the browser, its method half — slice
WS-E8.1): opens two tabs on the fixture class ToolSessionEditFixture (package Web-Tools, protocol
fixture). In the first, New method… puts the template in the editor (a <textarea>) with the
protocol field on the selected protocol; a method that does not compile is saved and the compile
error is marked under the editor at its line and column (compile_error_marker spells the marker the
page shows), nothing installed; then a method of this run's own (edit_method_source) is saved with
a real click on Save: the reply selects the saved selector in the refreshed list, the editor shows
the source the image re-read through code.source with its epoch, and the second tab's selectors list
gains the selector without a click — the code.changed event the save published (every tab that
subscribed sees another tab's save). The second tab then saves a new body for the same method, and
the first tab — showing it, unmodified — reloads it and marks it "changed elsewhere". Remove method…
(the confirmation accepted) removes it, and both lists lose it. Last, Export as Tonel of the class
shows its file in a read-only pane with a Copy button, and of the package every file of Web-Tools.
`edit.ok` summarises the method half; `edit.complete` is false and names what is slice E8.2's: the
class-header part of D.9's leg (the classifier's refusal, the new version, the two descriptor
versions in inspect.object). The method is removed again: a throw-away server all the same.

Inspect (--inspect; ADR-021 D.3, D.9, the inspector — slice WS-E8.3): one tab. The Inspector is
the sixth menu item and shows nothing before the first Inspect it. (1) A value: the workspace holds
`3/4` and a real click on Inspect it opens it in the Inspector view — kind value with its badge,
class Fraction, a value, not retired, its hash equal to its identity hash, its descriptor (fields
numerator and denominator, the numeric domain) on the page's one line (inspector_descriptor_text
mirrors mt-inspector.js), its two fields readable and without handles, the owner section under the
badge diagnostics saying a value has no owner (inspector_owner_sentence), no object ID shown —; a
real click on Observe ID shows the refusal: a value has no object ID. (2) An identity object
through Ctrl-I: an OrderedCollection of 3 and 4 — kind identity, no descriptor, its three fields in
slot order, the internal Array with a handle and an Inspect button —; Inspect on that field opens
the Array (the trail), Back returns, and Observe ID shows the numeric ID, the same that inspect.id
answers when asked again. (3) A shared region's object — a collection a future allocated into a
SharedRegion it created —: readable, every field readable, the owner the shared domain. (4) Another
principal's object (foreign_holder_doit): a holder, readable, whose field `held` is the retained
alias of the root of a unit a keeper actor took — listed as not readable from this session, with a
handle —; Inspect on it shows the object not readable (OwnershipError, class Array), nothing of its
state, Observe ID off, and the owner an actor (a diagnostic, which reads no contents);
inspect.object, inspect.fields and inspect.id through the page's client answer notReadable with
OwnershipError, and none of the unit's contents reaches the page (<name>-foreign.png). (5) Back to
the holder and Release: the view says released, and inspect.object on its handle answers notFound.
(6) Rendering: synthetic answers through the component's own inspect(), the page's client stubbed
for the inspector's operations (SYNTHETIC_INSPECT: a retired value with a nominal domain, a field
the page does not know by name in the object and in the owner, a field not readable, Observe ID),
then a field not readable (SYNTHETIC_NOT_READABLE, AccessSuspended), and Back. `inspect.ok`
summarises; a console problem fails it. The keeper actor lives on: a throw-away server.

Chrome is expected at CHROME; the DevTools port is PORT (MT_DEVTOOLS_PORT, default 9333): the
check refuses to start while something listens there already — another check's browser —, so that
it never drives or closes a browser it did not start; a throw-away profile is used.
"""
import base64, json, os, re, shutil, socket, struct, subprocess, sys, tempfile, time, urllib.request
from http.client import HTTPConnection

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PORT = int(os.environ.get("MT_DEVTOOLS_PORT", "9333"))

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
    """The source pane: the heading, the text (the editor's while a method is shown, since the
    editing half of M7; the read-only pane's otherwise), its kind, the status and the list counts."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const editor = b.querySelector('.mt-browser-editor');
               const pre = b.querySelector('.mt-browser-text');
               return JSON.stringify({ heading: b.querySelector('.mt-browser-heading').textContent,
                                       text: editor && !editor.hidden ? editor.value : pre.textContent,
                                       kind: pre.dataset.kind,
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

ELEMENTS = ["mt-transcript", "mt-workspace", "mt-browser", "mt-processes", "mt-regions", "mt-inspector"]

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
    "kept": 4, "limit": 16,
    "regions": [{"id": 79, "kind": "actor", "sealed": False, "owner": True, "registrations": [], "grants": []},
                {"id": None, "kind": "shared", "sealed": False, "managed": False, "registrations": None,
                 "grants": None},
                {"id": 78, "kind": "shared", "sealed": False, "managed": True,
                 "registrations": [{"kind": "range", "valid": True, "first": 1, "length": 4, "target": "Array",
                                    "parts": None}],
                 "grants": [{"mode": "readOnly", "footprintKind": "range", "holderPid": 9003, "state": "active"}]},
                {"id": 77, "kind": "owned", "sealed": False, "owner": True,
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
                                             groups: r.regionGroups,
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
            regionSummary: (view.querySelector('.mt-region[data-region-id="77"] .mt-region-summary') || {}).textContent ?? null,
            groups: view.regionGroups,
            groupHeadings: texts(view, '.mt-regions-group-heading'),
            sharedNote: (view.querySelector('.mt-regions-group[data-kind="shared"] .mt-regions-group-note') || {}).textContent ?? null,
            sharedGrantPids: [...view.querySelectorAll('.mt-region[data-region-id="78"] .mt-grants tbody tr')].map((tr) => tr.dataset.holderPid),
            sharedSummary: (view.querySelector('.mt-region[data-region-id="78"] .mt-region-summary') || {}).textContent ?? null,
            elsewhere: [...view.querySelectorAll('.mt-region[data-kind="shared"][data-managed="false"]')].map((card) => card.textContent),
            regionsNote: view.querySelector('.mt-regions-count').textContent });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (json.dumps(SYNTHETIC_GRANTS), json.dumps(SYNTHETIC_REGIONS))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    first = shown["cells"][0] if shown["cells"] else []
    groups = {group["kind"]: group for group in shown["groups"]}
    ids = lambda kind: [card.get("regionId") for card in groups.get(kind, {}).get("cards", [])]
    shared_note = shown["sharedNote"] or ""
    shown["ok"] = (shown["rows"] == 3 and shown["kinds"] == ["allocation", "exclusive", "readOnly"]
                   and shown["extraHeads"] == ["field7", "field8"] and "4096" in first and "region 77" in first
                   and "9001 'synthetic grower'" in first and (shown["ledger"] or {}).get("temporaryFootprints") == 2
                   and "temporary footprints" in shown["ledgerText"] and "count16" in shown["ledgerText"]
                   and "3 live leases" in shown["note"]
                   and shown["grantRows"] == 2 and shown["grantExtraHeads"] == ["field5"]
                   and shown["grantModes"] == ["exclusive", "allocation"]
                   and "2 grants lent now" in (shown["regionSummary"] or "")
                   # each region in its kind's group, the known kinds first, an unknown kind after them
                   and [group["kind"] for group in shown["groups"]] == ["owned", "shared", "actor"]
                   and ids("owned") == ["77"] and ids("shared") == ["", "78"] and ids("actor") == ["79"]
                   and shown["groupHeadings"][:2] == ["Owned regions", "Shared regions"]
                   and "allocate" in shared_note and "read and write" in shared_note and "manager" in shared_note
                   and shown["sharedGrantPids"] == ["9003"] and "managed by this connection" in (shown["sharedSummary"] or "")
                   and "1 grant lent now" in (shown["sharedSummary"] or "")
                   and len(shown["elsewhere"]) == 1 and "managed elsewhere" in shown["elsewhere"][0]
                   and "1 owned, 2 shared, 1 actor" in shown["regionsNote"])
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

# The shared-region leg (ADR-019 J.9) ----------------------------------------------------------

def shared_region_doit(suffix):
    """A fresh shared region of ordinary objects (ADR-019 J.1; §4.14.5) with two objects allocated
    into it by selection (J.2), one registered as a subregion and four slots of the other as a
    range by its manager — this tab's connection task, which creates it (J.6) —, bound to the
    global `SharedRegionCheck<suffix>` so that the lending doit and the observer reach it, and
    answered: the session keeps it."""
    return ("| shared box counters | "
            "shared := SharedRegion create. "
            "box := shared allocateDuring: [ Array new: 4 ]. "
            "counters := shared allocateDuring: [ Array new: 8 ]. "
            "shared registerSubregionContaining: { box }. "
            "shared control registerRangeOf: counters from: 1 length: 4. "
            f"Smalltalk at: #SharedRegionCheck{suffix} put: shared. "
            "shared")

def shared_lend_doit(suffix, holder):
    """The manager lends the registered subregion of the shared region bound to
    `SharedRegionCheck<suffix>` exclusively to a child of a task scope (`fork:under:
    (BorrowRequest exclusive: footprint)`; ADR-019 J.6), which names itself `holder` and holds the
    lease for 4 s on the monotonic clock. While the child holds it, the doit takes the session's
    own lifecycle description of the region — `ToolSession >> regionsDescription` run in this
    task, the manager's, which is what lifecycle.regions answers: the tab's session serves no
    request while its evaluation runs — and answers it as JSON once the scope has joined."""
    return ("| shared footprint answer | "
            f"shared := Smalltalk at: #SharedRegionCheck{suffix}. "
            "footprint := shared registeredFootprints detect: [ :each | each kind == #subregion ]. "
            "answer := TaskScope run: [ :scope | | flag seen | "
            "flag := SharedStorage size: 1 initial: 0. "
            "scope fork: [ | until | "
            f"Processor activeProcess name: '{holder}'. "
            "flag at: 1 put: 1. "
            f"{hold('until', 4000)} ] "
            "under: (BorrowRequest exclusive: footprint). "
            "[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. "
            "seen := (ToolSession on: nil) keepIfRegion: shared; regionsDescription. "
            "scope join. "
            "seen ]. "
            "Json render: answer")

def shared_regions_of(view):
    """The shared regions of a view's lifecycle part, newest first."""
    return [r for r in view["regions"] if r.get("kind") == "shared"]

def group_ids(view, kind):
    """The region ids of the cards in a view's group of `kind` ('' for a card without an id)."""
    group = next((g for g in view["groups"] if g["kind"] == kind), None)
    return None if group is None else [card.get("regionId") for card in group["cards"]]

def smalltalk_string(text):
    """The contents of a Smalltalk String's printString: the quotes stripped, doubled quotes undone."""
    if len(text) >= 2 and text[0] == "'" and text[-1] == "'":
        return text[1:-1].replace("''", "'")
    return text

def render_lifecycle_answer(cdp, answer):
    """Renders a lifecycle.regions answer through the view's own refresh (the page's client stubbed
    for that operation alone) and answers what the lifecycle part shows; the caller refreshes for
    real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-regions');
        const answer = %s;
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op === 'lifecycle.regions' ? Promise.resolve(answer) : real.call(client, op, args));
        try {
          await view.refresh();
          const cards = [...view.querySelectorAll('.mt-regions-group[data-kind="shared"] .mt-region')];
          return JSON.stringify({
            groups: view.regionGroups,
            cards: cards.map((card) => ({ id: card.dataset.regionId, managed: card.dataset.managed,
              heading: (card.querySelector('.mt-region-heading') || {}).textContent ?? null,
              summary: (card.querySelector('.mt-region-summary') || {}).textContent ?? null,
              grants: [...card.querySelectorAll('.mt-grants tbody tr')].map((tr) => ({ mode: tr.dataset.mode,
                holderPid: tr.dataset.holderPid, state: tr.dataset.state })) })) });
        } finally {
          delete client.request;
        }
      })()
    """ % json.dumps(answer)
    return json.loads(cdp.evaluate(script, await_promise=True))

def shared_leg(owner, observer, suffix, owned_id, shot_path):
    """(4) of --regions: a shared region kept and described under lifecycle in the manager's tab
    and in a holder's, and its lending seen under lifecycle (the description the lending doit
    takes in the manager's task) and under diagnostics (the observer's tab)."""
    stem, ext = os.path.splitext(shot_path)
    shots = {"lifecycle": f"{stem}-shared{ext or '.png'}", "held": f"{stem}-shared-held{ext or '.png'}",
             "lease": f"{stem}-shared-lease{ext or '.png'}", "lent": f"{stem}-shared-lent{ext or '.png'}"}
    holder = f"shared borrower {suffix}"
    leg = {"holder": holder, "screenshots": shots}

    # (a) the manager's tab keeps the region it created and describes it as its manager
    show_workspace(owner)
    leg["doIt"] = run_doit(owner, shared_region_doit(suffix))
    open_regions(owner)
    view = regions_view(owner)
    managed = next((r for r in shared_regions_of(view) if r.get("managed") is True), None)
    registrations = (managed or {}).get("registrations") or []
    kinds = sorted(r.get("kind") for r in registrations)
    range_ = next((r for r in registrations if r.get("kind") == "range"), None)
    leg["managed"] = managed
    leg["groups"] = view["groups"]
    leg["note"] = view["notes"]["regions"]
    shared_ids = group_ids(view, "shared") or []
    leg["managed_ok"] = bool(leg["doIt"]["kind"] == "result" and leg["doIt"]["result"] == "a SharedRegion"
                             and managed is not None and isinstance(managed.get("id"), int)
                             and managed.get("sealed") is False and managed.get("grants") == []
                             and kinds == ["range", "subregion"] and all(r.get("valid") is True for r in registrations)
                             and range_ is not None and range_.get("first") == 1 and range_.get("length") == 4
                             and range_.get("target") == "Array"
                             and shared_ids == [str(managed.get("id"))]
                             and str(owned_id) in (group_ids(view, "owned") or [])
                             and "1 shared" in (leg["note"] or ""))
    # both groups: the owned region of (1) above, the shared region apart from it
    owner.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"owned\"]').scrollIntoView({block: 'start'})")
    screenshot(owner, shots["lifecycle"])

    # (b) a holder that does not manage it: the observer's tab keeps it as any holder sees it
    show_workspace(observer)
    leg["holderDoIt"] = run_doit(observer, f"Smalltalk at: #SharedRegionCheck{suffix}")
    open_regions(observer)
    view = regions_view(observer)
    held = shared_regions_of(view)
    leg["held"] = held
    leg["held_ok"] = bool(leg["holderDoIt"]["kind"] == "result" and leg["holderDoIt"]["result"] == "a SharedRegion"
                          and len(held) == 1 and held[0].get("managed") is False and held[0].get("id") is None
                          and held[0].get("registrations") is None and held[0].get("grants") is None
                          and held[0].get("sealed") is False and group_ids(view, "shared") == [""])
    observer.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"shared\"]').scrollIntoView({block: 'start'})")
    screenshot(observer, shots["held"])

    # (c) the manager lends the subregion: the lease under diagnostics in the observer's tab...
    show_workspace(owner)
    start_doit(owner, shared_lend_doit(suffix, holder))
    view, seen = poll_view(observer, lambda v: held_lease(v, holder) is not None
                           or workspace_status(owner)["kind"] != "busy", 20.0)
    lease = held_lease(view, holder)
    leg["lease"] = lease
    if lease is not None:
        observer.evaluate("document.querySelector('mt-regions .mt-leases').scrollIntoView({block: 'start'})")
        screenshot(observer, shots["lease"])
    # ... and the grant in the lifecycle description the doit took while the child held it
    wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
    leg["lendDoIt"] = workspace_status(owner)
    try:
        answer = json.loads(smalltalk_string(leg["lendDoIt"]["result"]))
    except ValueError:
        answer = None
    lent = next((r for r in (answer or {}).get("regions", []) if r.get("kind") == "shared"), None)
    grants = (lent or {}).get("grants") or []
    leg["lifecycle_while_lent"] = lent
    view, gone = poll_view(observer, lambda v: held_lease(v, holder) is None, 10.0)
    leg["lease_gone_after_answer"] = gone
    lease = lease or {}
    leg["lent_ok"] = bool(seen and lease.get("kind") == "exclusive" and lease.get("class") == "ordinary"
                          and lease.get("state") == "active" and lease.get("coverage") == "subtree"
                          and isinstance(lease.get("holderPid"), int)
                          and leg["lendDoIt"]["kind"] == "result" and lent is not None
                          and lent.get("managed") is True and lent.get("id") == (managed or {}).get("id")
                          and len(grants) == 1 and grants[0].get("mode") == "exclusive"
                          and grants[0].get("footprintKind") == "subregion"
                          and grants[0].get("holderPid") == lease.get("holderPid")
                          and grants[0].get("state") == "active" and gone)

    # (d) that description rendered by the manager's view: the grant row in the shared region's card;
    #     then the view refreshed for real, nothing lent
    open_regions(owner)
    shown = render_lifecycle_answer(owner, answer) if answer is not None else {"groups": [], "cards": []}
    leg["rendered"] = shown
    owner.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"shared\"]').scrollIntoView({block: 'start'})")
    screenshot(owner, shots["lent"])
    card = next((c for c in shown["cards"] if c["id"] == str((managed or {}).get("id"))), None)
    view = regions_view(owner, refresh=True)
    after = next((r for r in shared_regions_of(view) if r.get("id") == (managed or {}).get("id")), None)
    leg["after"] = after
    leg["rendered_ok"] = bool(card is not None and card["managed"] == "true"
                              and [g["mode"] for g in card["grants"]] == ["exclusive"]
                              and card["grants"][0]["holderPid"] == str(lease.get("holderPid"))
                              and "1 grant lent now" in (card["summary"] or "")
                              and after is not None and after.get("grants") == [])
    leg["ok"] = bool(leg["managed_ok"] and leg["held_ok"] and leg["lent_ok"] and leg["rendered_ok"])
    return leg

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
                         kinds=view["kinds"], note=view["notes"]["regions"], groups=view["groups"])
        lifecycle["ok"] = (lifecycle["doIt"]["kind"] == "result" and region is not None and region.get("owner") is True
                           and region.get("kind") == "owned" and group_ids(view, "owned") == [str(region_id)]
                           and group_ids(view, "shared") == []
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

        # 4. shared regions (ADR-019 J.9): kept and described in the manager's tab and in a
        #    holder's, the lending seen under lifecycle and under diagnostics
        result["shared"] = shared_leg(owner, observer, suffix, region_id, shot_path)
        result["ok"] = bool(result["lifecycle"]["ok"] and result["rendering"]["ok"] and diagnostics_ok
                            and result["shared"]["ok"])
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

# --attempts (ADR-019 N, I.4) -----------------------------------------------------------------

def held_attempt_doit(suffix):
    """A transaction held at a checkpoint inside its body (ADR-019 N's browser check), as
    TransactionTest holds one: a ScheduleScript binds the checkpoint `#held<suffix>` to the process
    named `attempt <suffix>` and orders `#released<suffix>` before it, so the attempt — which has
    read a SharedStorage cell and buffered a write — stays parked there until some process arrives
    at `#released<suffix>` (the observer's workspace). The doit waits for the transaction's future
    on the monotonic clock and, after a minute, uninstalls the script, which releases the hold."""
    return ("| cell script task until waited | "
            "cell := SharedStorage size: 1 initial: 0. "
            f"script := ScheduleScript named: #heldAttempt{suffix}. "
            f"script checkpoint: #held{suffix} for: 'attempt {suffix}'. "
            f"script checkpoint: #released{suffix}. "
            f"script order: #released{suffix} before: #held{suffix}. "
            "script install. "
            f"task := [ Processor activeProcess name: 'attempt {suffix}'. "
            "Transaction atomic: [ "
            "cell at: 1 put: (cell at: 1) + 1. "
            f"Checkpoint reach: #held{suffix}. "
            "cell at: 1 ] ] future. "
            "until := SystemClock monotonicMillis + 60000. "
            "waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] "
            "whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] "
            "ensure: [ script uninstall ]. "
            "(waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'committed ', task value printString")

def access_cycle_doit(suffix):
    """A transaction waiting at its retry point for a borrow's return (ADR-019 I.3), and a wait
    cycle through its access edge (I.4), as AwaitAccessTest builds them: a task scope's child
    named `holder <suffix>` holds a read-only borrow of a SharedStorage; a task named
    `waiter <suffix>` runs `Transaction atomic: [ ref awaitAt: 1 put: #w ]`, which the borrow
    suspends, so the attempt rolls back and waits at its retry point; the holder is then handed
    the waiter's observation and waits for it. A ScheduleScript declares `#accessReleased<suffix>`
    only, so that its status says when someone (the observer) has arrived there; the doit then
    cancels the waiter at its retry point and joins the scope. After a minute it goes on by
    itself."""
    waiting = (f"(RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'waiter {suffix}' "
               "and: [ (row at: 5) == #access ] ])")
    released = "((ScheduleScript status at: 1) or: [ SystemClock monotonicMillis >= until ])"
    return ("| control ref handoff script until | "
            "control := SharedStorage managedSize: 1 initial: 0. "
            "ref := control readWrite. "
            "handoff := SharedStorage size: 3 initial: nil. "
            f"script := ScheduleScript named: #accessCycle{suffix}. "
            f"script checkpoint: #accessReleased{suffix}. "
            "script install. "
            "until := SystemClock monotonicMillis + 60000. "
            "[ TaskScope run: [ :scope | | w | "
            "scope "
            "fork: [ "
            f"Processor activeProcess name: 'holder {suffix}'. "
            "handoff at: 2 put: #holding. "
            "[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ]. "
            "handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ] "
            "under: (BorrowRequest readOnly: control footprint). "
            "[ (handoff at: 2) = #holding ] whileFalse: [ Processor yield ]. "
            f"w := Task execute: [ Processor activeProcess name: 'waiter {suffix}'. "
            "Transaction atomic: [ ref awaitAt: 1 put: #w ] ]. "
            f"[ {waiting} or: [ {released} ] ] whileFalse: [ SystemClock sleepMillis: 10 ]. "
            "handoff at: 1 put: w observation. "
            f"[ {released} ] whileFalse: [ SystemClock sleepMillis: 20 ]. "
            "w cancel. "
            "w awaitOutcome. "
            "scope join ] ] "
            "ensure: [ script uninstall ]. "
            "(handoff at: 3) printString, ', cell ', (ref at: 1) printString")

def processes_view(cdp, refresh=False):
    """The Processes view as the component shows it, after one more refresh when `refresh`."""
    return json.loads(cdp.evaluate("""
      (async () => { const p = document.querySelector('mt-processes');
                     if (%s) { await p.refresh(); }
                     const text = (selector) => (p.querySelector(selector) || {}).textContent ?? null;
                     const section = p.querySelector('.mt-attempts');
                     return JSON.stringify({ selfName: p.selfName, processes: p.processes, attempts: p.attempts,
                                             attemptTotals: p.attemptTotals, chains: p.waitChains,
                                             status: text('.mt-processes-status'),
                                             attemptsNote: text('.mt-attempts-count'),
                                             attemptsBadge: section ? (section.querySelector('.mt-kind') || {}).dataset?.kind ?? null : null,
                                             attemptsHeading: section ? (section.querySelector('.mt-processes-heading') || {}).textContent ?? null : null,
                                             attemptsProblem: p.querySelector('.mt-attempts-problem').hidden ? null : text('.mt-attempts-problem'),
                                             attemptRows: [...p.querySelectorAll('.mt-attempts-table tbody tr:not(.mt-family-row)')].map((tr) => ({ name: tr.dataset.name, state: tr.dataset.state, cycle: tr.dataset.cycle })),
                                             families: p.families,
                                             familyRows: [...p.querySelectorAll('.mt-attempts-table .mt-family-row')].map((tr) => ({ owner: tr.dataset.owner, depth: tr.dataset.depth, text: tr.textContent })),
                                             memberRows: [...p.querySelectorAll('.mt-attempts-table .mt-member-row')].map((tr) => ({ name: tr.dataset.name, pid: tr.dataset.pid, depth: tr.dataset.depth, member: tr.dataset.member, mode: tr.dataset.mode, outcome: tr.dataset.outcome, provisional: tr.dataset.provisional, parent: tr.dataset.parent, badges: [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent), grants: (tr.querySelector('.mt-table-grants') || {}).textContent ?? null, memberText: (tr.querySelector('.mt-table-member') || {}).textContent ?? null })),
                                             rowOrder: [...p.querySelectorAll('.mt-attempts-table tbody tr')].map((tr) => tr.classList.contains('mt-family-row') ? 'family ' + tr.dataset.owner : 'pid ' + tr.dataset.pid),
                                             attemptHeads: [...p.querySelectorAll('.mt-attempts-table th')].map((th) => th.textContent),
                                             attemptExtraHeads: [...p.querySelectorAll('.mt-attempts-table th.mt-table-extra')].map((th) => th.textContent),
                                             lifecycle: text('.mt-processes-self'),
                                             chainTexts: [...p.querySelectorAll('.mt-chain')].map((c) => c.textContent),
                                             accessEdgeTexts: [...p.querySelectorAll('.mt-chain-edge[data-wait-kind="access"]')].map((e) => e.textContent),
                                             highlightedChains: p.querySelectorAll('.mt-chain[data-cycle="true"]').length,
                                             markedProcesses: p.querySelectorAll('.mt-table-rows tr[data-transaction="true"]').length }); })()
    """ % ("true" if refresh else "false"), await_promise=True))

def poll_processes(cdp, predicate, seconds):
    """Refreshes the Processes view until predicate(view) holds; answers (view, held)."""
    deadline = time.time() + seconds
    view = processes_view(cdp, refresh=True)
    while not predicate(view) and time.time() < deadline:
        time.sleep(0.25)
        view = processes_view(cdp, refresh=True)
    return view, predicate(view)

def named(rows, name):
    """The row of rows whose name is name, or None."""
    return next((row for row in rows if row.get("name") == name), None)

def lifecycle_keys(cdp):
    """The keys of lifecycle.self's and lifecycle.regions' answers, asked through the page's client."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const self = await client.request('lifecycle.self');
                     const regions = await client.request('lifecycle.regions');
                     return JSON.stringify({ self: Object.keys(self).sort(), regions: Object.keys(regions).sort(),
                                             regionCount: (regions.regions || []).length }); })()
    """, await_promise=True))

def release(cdp, checkpoint):
    """Arrives at `checkpoint` from this tab's own session (eval.evaluate through the page's
    client, not the workspace: a best-effort release after a failure)."""
    try:
        cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         await client.request('eval.evaluate', { source: %s }); return 'released'; })()
        """ % json.dumps(f"Checkpoint reach: #{checkpoint}. 'released'"), await_promise=True)
    except Exception:
        pass

def release_from_workspace(cdp, checkpoint):
    """Arrives at `checkpoint` through this tab's workspace (the Workspace view, a real click on the
    menu item), and comes back to the Processes view; answers the workspace's status."""
    show_workspace(cdp)
    status = run_doit(cdp, f"Checkpoint reach: #{checkpoint}. 'released'")
    refresh_processes(cdp)
    return status

# ADR-019 N's eight fields as the Provisional attempts table titles them, in their order (ADR-020
# N.2's Member column stands after Name since WS-E7.1).
ATTEMPT_HEADS = ["Pid", "Name", "State", "Wait", "Retries", "Read set", "Redo buffer", "Undo log"]

SYNTHETIC_PROCESSES = {
    "processes": [
        {"pid": 9101, "name": "synthetic parked", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "checkpoint", "steps": 10, "inTransaction": True},
        {"pid": 9102, "name": "synthetic retrying", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "access", "steps": 20, "inTransaction": True},
        {"pid": 9103, "name": None, "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "checkpoint", "steps": 30, "inTransaction": True},
        {"pid": 9104, "name": "synthetic holder", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "future", "steps": 40, "inTransaction": False}],
    "ledger": {"children": 4, "childrenCapacity": 65536, "endpoints": 0, "endpointsCapacity": 16384,
               "pendingEndpoints": 0, "readyEndpoints": 0, "abandonedEndpoints": 0, "discardedUnits": 0,
               "regions": 3, "sharedStorages": 2},
}

SYNTHETIC_ATTEMPTS = {
    "total": 4, "byState": {"committing": 1, "parked": 1, "retrying": 1, "running": 1}, "retries": 4,
    "attempts": [
        {"pid": 9101, "name": "synthetic parked", "retries": 0, "state": "parked", "waitKind": "checkpoint",
         "reads": 2, "redo": 1, "undo": 3},
        {"pid": 9102, "name": "synthetic retrying", "retries": 3, "state": "retrying", "waitKind": "access",
         "reads": 0, "redo": 0, "undo": 0, "field9": 2},
        {"pid": 9103, "name": None, "retries": 1, "state": "committing", "waitKind": "checkpoint",
         "reads": 5, "redo": 2, "undo": 0}],
}

SYNTHETIC_CHAINS = {
    "total": 1, "cycles": 1,
    "chains": [{"cycle": True, "edges": [
        {"pid": 9102, "actor": None, "waitKind": "access", "request": None, "target": None, "targetPid": 9104,
         "known": True},
        {"pid": 9104, "actor": None, "waitKind": "future", "request": None, "target": None, "targetPid": 9102,
         "known": True}]}],
}

def synthetic_attempts_rendering(cdp):
    """Renders SYNTHETIC_PROCESSES, SYNTHETIC_ATTEMPTS and SYNTHETIC_CHAINS through the processes
    tool's own refresh, the page's client stubbed for those three operations alone, and refreshes
    for real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-processes');
        const synthetic = { 'diag.processes': %s, 'diag.attempts': %s, 'diag.waitChains': %s };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        try {
          await view.refresh();
          const table = view.querySelector('.mt-attempts-table');
          return JSON.stringify({
            rows: view.attempts.map((row) => ({ pid: row.pid, state: row.state, cycle: row.cycle })),
            heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
            extraHeads: table ? [...table.querySelectorAll('th.mt-table-extra')].map((th) => th.textContent) : [],
            cells: table ? [...table.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map((td) => td.textContent)) : [],
            note: view.querySelector('.mt-attempts-count').textContent,
            totals: view.attemptTotals,
            marked: view.processes.filter((row) => row.inTransaction).map((row) => row.pid),
            markText: [...view.querySelectorAll('.mt-table-rows tr[data-transaction="true"] .mt-table-inTransaction')].map((td) => td.textContent),
            cycleProcesses: view.processes.filter((row) => row.cycle).map((row) => row.pid),
            highlightedChains: view.querySelectorAll('.mt-chain[data-cycle="true"]').length,
            edges: [...view.querySelectorAll('.mt-chain-edge')].map((e) => e.textContent),
            accessEdges: [...view.querySelectorAll('.mt-chain-edge[data-wait-kind="access"]')].map((e) => e.textContent) });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (json.dumps(SYNTHETIC_PROCESSES), json.dumps(SYNTHETIC_ATTEMPTS), json.dumps(SYNTHETIC_CHAINS))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    access = shown["accessEdges"][0] if shown["accessEdges"] else ""
    by_pid = {row["pid"]: row for row in shown["rows"]}
    unnamed = shown["cells"][2] if len(shown["cells"]) > 2 else []
    shown["ok"] = (len(shown["rows"]) == 3 and [row["state"] for row in shown["rows"]] == ["parked", "retrying", "committing"]
                   and shown["extraHeads"] == ["field9"]
                   and [h for h in shown["heads"] if h in ATTEMPT_HEADS] == ATTEMPT_HEADS
                   and "(unnamed)" in unnamed
                   and "4 live transactions" in shown["note"] and "1 retrying" in shown["note"]
                   and "4 attempts discarded so far" in shown["note"] and "showing 3, the oldest first" in shown["note"]
                   and (shown["totals"] or {}).get("total") == 4
                   and shown["marked"] == [9101, 9102, 9103] and shown["markText"] == ["attempt"] * 3
                   and sorted(shown["cycleProcesses"]) == [9102, 9104]
                   and by_pid.get(9102, {}).get("cycle") is True and by_pid.get(9101, {}).get("cycle") is False
                   and shown["highlightedChains"] == 1
                   and "process 9102 'synthetic retrying', a transaction at its retry point," in access
                   and "shared storage" in access and "process 9104 'synthetic holder'" in access
                   and "process 9104 'synthetic holder' waits on a future produced by process 9102 'synthetic retrying'"
                       in shown["edges"])
    return shown

# The family leg (ADR-020 N.2; WS-E7.1) --------------------------------------------------------

def family_doit(suffix):
    """A transaction held with members waiting for their turn (ADR-020 N.2's browser leg, J.2–J.3):
    a future named `family <suffix>` creates three SharedStorages — it manages them — and, inside
    Transaction atomic:, lends one to each of the three members of a parallelCollect:
    (`BorrowRequest exclusiveEach:`, a per-position transaction-local grant), each naming itself
    `member <suffix> <i>` and answering i * 10, the third after a nested parallelCollect: of its
    own, which a candidate admits only at its turn. A ScheduleScript holds the owner after the first
    member's establishment (`#childEstablished`, its first arrival) until `#familyReleased<suffix>`
    has been arrived at (the observer's workspace). Under a window above 0 the script also forces
    ADR-020 K.2's schedule, as ToolSessionTest's family test does: the first member (position 0)
    holds at `#familyFirstHeld<suffix>`, which its callback reaches after naming its process, until
    the second member has arrived at `#childCompleted`, so the second completes ahead of the
    frontier — a candidate — before position 0 is established. Without that order the second
    member's mode was a race (slice WS-E8.3): when it had not completed by the first
    establishment, the frontier reached it as a running candidate and promoted it to the head
    (J.3), and the leg saw `head`. Then the second member waits on #turn, complete; the third,
    under a window above 0 a candidate too, waits for its turn at its nested admission, and under a
    window of 0 has not started (M6a's serial readiness, where the second runs as the head after
    the first's establishment and nothing is forced). The doit waits for the future on the
    monotonic clock and, after a minute, uninstalls the script, which releases every hold; it
    answers 'committed ' and the members' sum, 60."""
    return ("| script task until waited | "
            f"script := ScheduleScript named: #familyHeld{suffix}. "
            f"script checkpoint: #childEstablished for: 'family {suffix}' occurrence: 1. "
            f"script checkpoint: #familyReleased{suffix}. "
            f"script order: #familyReleased{suffix} before: #childEstablished. "
            "RuntimeDiagnostics speculationWindow > 0 ifTrue: [ "
            f"script checkpoint: #familyFirstHeld{suffix} for: 'member {suffix} 1' occurrence: 1. "
            f"script checkpoint: #childCompleted for: 'member {suffix} 2' occurrence: 1. "
            f"script order: #childCompleted before: #familyFirstHeld{suffix} ]. "
            "script install. "
            "task := [ | storages plan | "
            f"Processor activeProcess name: 'family {suffix}'. "
            "storages := (1 to: 3) collect: [ :k | SharedStorage managedSize: 1 initial: 0 ]. "
            "plan := BorrowRequest exclusiveEach: (storages collect: [ :each | each footprint ]). "
            "Transaction atomic: [ "
            "(#(1 2 3) parallelCollect: [ :i | "
            f"Processor activeProcess name: 'member {suffix} ' , i printString. "
            f"(i = 1 and: [ RuntimeDiagnostics speculationWindow > 0 ]) ifTrue: [ Checkpoint reach: #familyFirstHeld{suffix} ]. "
            "i = 3 ifTrue: [ #(1 2) parallelCollect: [ :j | j ] ]. "
            "i * 10 ] under: plan) inject: 0 into: [ :sum :each | sum + each ] ] ] future. "
            "until := SystemClock monotonicMillis + 60000. "
            "waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] "
            "whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] "
            "ensure: [ script uninstall ]. "
            "(waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'committed ', task value printString")

# How long the family leg waits for the held state it asserts (the doit itself gives up after 60 s).
FAMILY_WAIT_S = 45.0

def family_reason(view, owner_name, member_name, next_name):
    """Why the processes view does not (yet) show the family leg's held state, or None when it does:
    the owner's attempt with its family at a frontier of 1, the member named member_name complete,
    waiting on turn and marked as the family's window decides — a candidate under a window above 0,
    which the doit's forced order makes it (family_doit), the head under a window of 0 —, and,
    under a window above 0, the member named next_name awaiting its turn at its nested admission
    (ADR-020 J.3); under a window of 0 that member has not started. The leg polls until this is
    None, under FAMILY_WAIT_S, and reports the last reason when the bound passes."""
    owner = named(view["attempts"], owner_name)
    if owner is None:
        return f"the owner's attempt '{owner_name}' is not listed"
    family = owner.get("family") if isinstance(owner.get("family"), dict) else None
    if family is None:
        return f"the owner's attempt '{owner_name}' carries no family"
    if family.get("frontier") != 1:
        return f"the family's frontier is {family.get('frontier')}, not 1 (the first establishment is not done)"
    window = family.get("window")
    member = named(view["attempts"], member_name)
    if member is None:
        return f"'{member_name}' is not listed"
    if member.get("member") != "complete" or member.get("waitKind") != "turn":
        return f"'{member_name}' is {member.get('member')} waiting on {member.get('waitKind')}, not complete waiting on turn"
    mode = "candidate" if isinstance(window, int) and window > 0 else "head"
    if member.get("mode") != mode:
        return (f"'{member_name}' is {member.get('mode')} where a {mode} is expected under window {window}"
                + (": it did not complete before position 0's establishment, so its turn promoted it (ADR-020 J.3)"
                   if mode == "candidate" else ""))
    if window == 0:
        return None
    following = named(view["attempts"], next_name)
    if following is None:
        return f"'{next_name}' is not listed"
    if following.get("member") != "awaitingTurn" or following.get("waitKind") != "turn":
        return f"'{next_name}' is {following.get('member')} waiting on {following.get('waitKind')}, not awaiting its turn"
    return None

def family_seen(view, owner_name, member_name, next_name):
    """Whether the processes view lists the family leg's held state (family_reason answers None)."""
    return family_reason(view, owner_name, member_name, next_name) is None

def assess_family(view, owner_name, member_name, next_name, local_leases):
    """The family leg's checks over one processes view (ADR-020 N.1, N.2, J.2–J.3): the owner's
    record and its family entry, the waiting members' records, the rows the page drew — the
    owner's, the family's and the members', in that order, the members indented, each marked head
    or candidate as the family's window decides, the second complete and marked provisional, each
    one's grant counted —, the members' processes marked, and their transaction-local leases in
    diag.grants (`local_leases`: the records of class transactionLocal). Under a window of 0 (M6a)
    the second member is the head and the third has not started; under a wider one both have run
    ahead as candidates, the third awaiting its turn at its nested admission. Answers (ok,
    details)."""
    owner = named(view["attempts"], owner_name) or {}
    member = named(view["attempts"], member_name) or {}
    following = named(view["attempts"], next_name) or {}
    family = owner.get("family") if isinstance(owner.get("family"), dict) else {}
    window = family.get("window")
    ahead = isinstance(window, int) and window > 0
    mode = "candidate" if ahead else "head"
    owner_pid, member_pid, next_pid = owner.get("pid"), member.get("pid"), following.get("pid")
    rows = {r.get("name"): r for r in view.get("memberRows", [])}
    row, next_row = rows.get(member_name, {}), rows.get(next_name, {})
    family_row = next((r for r in view.get("familyRows", []) if r.get("owner") == str(owner_pid)), {})
    family_text = family_row.get("text") or ""
    processes = {r.get("name"): r for r in view.get("processes", [])}
    order = view.get("rowOrder", [])
    at = lambda entry: order.index(entry) if entry in order else -1
    waiting = [(member_name, member_pid), (next_name, next_pid)] if ahead else [(member_name, member_pid)]
    leases = lambda pid: [lease for lease in local_leases if lease.get("holderPid") == pid]
    checks = {
        "family": isinstance(window, int) and window >= 0
                  and {key: family.get(key) for key in ("positions", "frontier", "succeeded", "failed", "cancelled",
                                                         "invalidations", "reexecutions", "unstarted", "doomed")}
                  == {"positions": 3, "frontier": 1, "succeeded": 1, "failed": 0, "cancelled": 0,
                      "invalidations": 0, "reexecutions": 0, "unstarted": 0 if ahead else 1, "doomed": False},
        "family_members": family.get("members") == [pid for _, pid in waiting] and family.get("owner") == owner_pid,
        "owner": owner.get("depth") == 0 and owner.get("member") is None and owner.get("state") == "parked",
        "member": (member.get("parent") == owner_pid and member.get("position") == 1 and member.get("mode") == mode
                   and member.get("member") == "complete" and member.get("outcome") == "succeeded"
                   and member.get("state") == "parked" and member.get("waitKind") == "turn"
                   and member.get("grants") == 1 and member.get("depth") == 1 and member.get("reexecutions") == 0),
        "next_member": (not following) if not ahead else (
                   following.get("parent") == owner_pid and following.get("position") == 2
                   and following.get("mode") == "candidate" and following.get("member") == "awaitingTurn"
                   and following.get("outcome") is None and following.get("state") == "parked"
                   and following.get("waitKind") == "turn" and following.get("grants") == 1
                   and following.get("depth") == 1 and following.get("reexecutions") == 0),
        "tree_rows": (owner_pid is not None and at(f"pid {owner_pid}") >= 0
                      and at(f"family {owner_pid}") == at(f"pid {owner_pid}") + 1
                      and at(f"pid {member_pid}") == at(f"family {owner_pid}") + 1
                      and (not ahead or at(f"pid {next_pid}") == at(f"pid {member_pid}") + 1)),
        "family_row": (family_row.get("depth") == "1" and "Family of 3 positions, 1 established" in family_text
                       and (f"window {window}: candidates may run ahead of the frontier" if ahead
                            else "window 0: one member after another") in family_text
                       and ("0 not started" if ahead else "1 not started") in family_text),
        "member_row": (row.get("depth") == "1" and row.get("mode") == mode and row.get("provisional") == "true"
                       and "provisional" in row.get("badges", []) and mode in row.get("badges", [])
                       and row.get("grants") == "1" and "complete: succeeded" in (row.get("memberText") or "")),
        "next_row": (not next_row) if not ahead else (
                       next_row.get("depth") == "1" and next_row.get("mode") == "candidate"
                       and "candidate" in next_row.get("badges", []) and "provisional" not in next_row.get("badges", [])
                       and next_row.get("grants") == "1" and "awaiting its turn" in (next_row.get("memberText") or "")),
        "marked": all(processes.get(name, {}).get("inTransaction") is True for name, _ in waiting),
        "local_grant": all(len(leases(pid)) == 1 and isinstance(leases(pid)[0].get("transaction"), int)
                           for _, pid in waiting),
    }
    return all(checks.values()), checks

def local_grants(cdp):
    """The transaction-local lease records diag.grants answers, asked through the page's client."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const grants = await client.request('diag.grants', { limit: 1000 });
                     return JSON.stringify(((grants.leases || {}).records || []).filter((r) => r.class === 'transactionLocal')); })()
    """, await_promise=True))

def family_leg(owner, observer, suffix, shot_path):
    """(4) The family leg (ADR-020 N.2): see the module documentation. Answers its result."""
    stem, ext = os.path.splitext(shot_path)
    family_shot = f"{stem}-family{ext or '.png'}"
    owner_name, member_name, next_name = f"family {suffix}", f"member {suffix} 2", f"member {suffix} 3"
    leg = {"owner": owner_name, "member": member_name, "next": next_name}
    show_workspace(owner)
    start_doit(owner, family_doit(suffix))
    released = False
    try:
        refresh_processes(observer)
        view, seen = poll_processes(observer, lambda v: family_seen(v, owner_name, member_name, next_name)
                                    or workspace_status(owner)["kind"] != "busy", FAMILY_WAIT_S)
        reason = family_reason(view, owner_name, member_name, next_name)
        seen = reason is None
        leg["seen"] = seen
        if not seen:
            answered = workspace_status(owner)
            leg["reason"] = (f"the held state was not reached within {FAMILY_WAIT_S:.0f} s: {reason}"
                             if answered["kind"] == "busy" else
                             f"the owner's doit answered before the held state was reached ({answered['result']}): {reason}")
        leg["owner_record"] = named(view["attempts"], owner_name)
        leg["member_record"] = named(view["attempts"], member_name)
        leg["next_record"] = named(view["attempts"], next_name)
        family = (leg["owner_record"] or {}).get("family") or {}
        leg["window"] = family.get("window")
        # ADR-020 J.2–J.3, round 3: a live candidate's marking under the server's window.
        leg["candidate"] = {"window": leg["window"],
                            "modes": [(r or {}).get("mode") for r in (leg["member_record"], leg["next_record"])],
                            "states": [(r or {}).get("member") for r in (leg["member_record"], leg["next_record"])]}
        leg["family_rows"] = view["familyRows"]
        leg["member_rows"] = [r for r in view["memberRows"] if r.get("name", "").startswith(f"member {suffix}")]
        leg["row_order"] = view["rowOrder"]
        leg["note"] = view["attemptsNote"]
        local = local_grants(observer)
        leg["local_grants"] = local
        leg["lifecycle_keys"] = lifecycle_keys(observer)
        leg["lifecycle_text"] = view["lifecycle"]
        ok, checks = assess_family(view, owner_name, member_name, next_name, local) if seen else (False, {})
        leg["checks"] = checks
        if seen and not ok:
            leg["reason"] = "the held state was reached, but these checks failed: " + ", ".join(
                name for name, held in checks.items() if not held)
        observer.evaluate("document.querySelector('mt-processes .mt-attempts').scrollIntoView({block: 'start'})")
        screenshot(observer, family_shot)
        leg["screenshot"] = family_shot
        leg["release"] = release_from_workspace(observer, f"familyReleased{suffix}")
        released = True
        wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        leg["doIt"] = workspace_status(owner)
        view, gone = poll_processes(observer, lambda v: named(v["attempts"], owner_name) is None
                                    and not any(r.get("name", "").startswith(f"member {suffix}") for r in v["attempts"]), 10.0)
        leg["gone_after_commit"] = gone
        keys = leg["lifecycle_keys"]
        leg["ok"] = bool(ok and keys["self"] == ["name", "priority"] and keys["regions"] == ["kept", "limit", "regions"]
                         and keys["regionCount"] == 0 and "member" not in (leg["lifecycle_text"] or "")
                         and ("1 family, 2 members: 1 awaitingTurn, 1 complete" if (leg["window"] or 0) > 0
                              else "1 family, 1 member: 1 complete") in (leg["note"] or "")
                         and leg["release"]["kind"] == "result" and leg["release"]["result"] == "'released'"
                         and leg["doIt"]["kind"] == "result" and leg["doIt"]["result"] == "'committed 60'"
                         and gone)
    finally:
        if not released:
            release(observer, f"familyReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 70.0)
    return leg

SYNTHETIC_FAMILY_ATTEMPTS = {
    "total": 6, "byState": {"parked": 5, "running": 1}, "retries": 0, "families": 2, "members": 5,
    "byMember": {"complete": 2, "reexecuting": 1, "running": 2},
    "attempts": [
        {"pid": 9201, "name": "synthetic owner", "retries": 0, "state": "parked", "waitKind": "scope",
         "reads": 1, "redo": 0, "undo": 0, "grants": 1, "layers": 0, "parent": None, "position": None, "mode": None,
         "member": None, "outcome": None, "reexecutions": None, "depth": 0,
         "family": {"owner": 9201, "positions": 4, "frontier": 1, "succeeded": 1, "failed": 0, "cancelled": 0,
                    "invalidations": 1, "reexecutions": 1, "window": 2, "unstarted": 0, "doomed": False,
                    "members": [9211, 9212, 9213]}},
        {"pid": 9211, "name": "synthetic head", "retries": 0, "state": "parked", "waitKind": "turn",
         "reads": 2, "redo": 1, "undo": 0, "grants": 1, "layers": 0, "parent": 9201, "position": 1, "mode": "head",
         "member": "complete", "outcome": "failed", "reexecutions": 0, "family": None, "depth": 1},
        {"pid": 9212, "name": "synthetic candidate", "retries": 0, "state": "parked", "waitKind": "turn",
         "reads": 1, "redo": 1, "undo": 0, "grants": 0, "layers": 0, "parent": 9201, "position": 2,
         "mode": "candidate", "member": "complete", "outcome": "succeeded", "reexecutions": 0, "family": None,
         "depth": 1, "field18": 7},
        {"pid": 9213, "name": "synthetic nester", "retries": 0, "state": "parked", "waitKind": "scope",
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 1, "parent": 9201, "position": 3,
         "mode": "candidate", "member": "running", "outcome": None, "reexecutions": 1, "depth": 1,
         "family": {"owner": 9213, "positions": 2, "frontier": 0, "succeeded": 0, "failed": 0, "cancelled": 0,
                    "invalidations": 0, "reexecutions": 0, "window": 0, "unstarted": 1, "doomed": False,
                    "members": [9221]}},
        {"pid": 9221, "name": "synthetic nested", "retries": 0, "state": "running", "waitKind": None,
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": 9213, "position": 0, "mode": "head",
         "member": "reexecuting", "outcome": None, "reexecutions": 2, "family": None, "depth": 2},
        {"pid": 9231, "name": "synthetic stray", "retries": 0, "state": "parked", "waitKind": "checkpoint",
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": 9299, "position": 0, "mode": "head",
         "member": "running", "outcome": None, "reexecutions": 0, "family": None, "depth": 0}],
}

def synthetic_family_rendering(cdp):
    """Renders SYNTHETIC_FAMILY_ATTEMPTS (ADR-020 N.2: a family of a head and a candidate member,
    both complete and provisional, and of a member that is the parent of a nested family whose
    member re-executes; a member whose parent is not listed; a field the page does not know)
    through the processes tool's own refresh, the page's client stubbed for diag.attempts alone,
    and refreshes for real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-processes');
        const synthetic = { 'diag.attempts': %s };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        try {
          await view.refresh();
          const table = view.querySelector('.mt-attempts-table');
          const rows = table ? [...table.querySelectorAll('tbody tr')] : [];
          return JSON.stringify({
            order: rows.map((tr) => tr.classList.contains('mt-family-row') ? 'family ' + tr.dataset.owner : 'pid ' + tr.dataset.pid),
            depths: rows.map((tr) => tr.dataset.depth),
            families: view.families.map((f) => ({ owner: f.owner, depth: f.depth, members: f.members, text: f.text })),
            provisional: rows.filter((tr) => tr.dataset.provisional === 'true').map((tr) => tr.dataset.pid),
            badges: rows.map((tr) => [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent)),
            modes: [...table.querySelectorAll('.mt-mode[data-mode="candidate"]')].length,
            memberTexts: rows.map((tr) => (tr.querySelector('.mt-table-member') || {}).textContent ?? null),
            extraHeads: table ? [...table.querySelectorAll('th.mt-table-extra')].map((th) => th.textContent) : [],
            heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
            note: view.querySelector('.mt-attempts-count').textContent,
            totals: view.attemptTotals });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % json.dumps(SYNTHETIC_FAMILY_ATTEMPTS)
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    texts = dict(zip(shown["order"], shown["memberTexts"]))
    by_owner = {f["owner"]: f for f in shown["families"]}
    shown["ok"] = (shown["order"] == ["pid 9201", "family 9201", "pid 9211", "pid 9212", "pid 9213", "family 9213",
                                      "pid 9221", "pid 9231"]
                   and shown["depths"] == ["0", "1", "1", "1", "1", "2", "2", "0"]
                   and shown["provisional"] == ["9211", "9212"] and shown["modes"] == 2
                   and "provisional" in shown["badges"][2] and "candidate" in shown["badges"][3]
                   and "provisional" not in shown["badges"][4]
                   and "C1 · complete: failed" in (texts.get("pid 9211") or "")
                   and "C2 · complete: succeeded" in (texts.get("pid 9212") or "")
                   and shown["badges"][2] == ["head", "provisional"] and shown["badges"][3] == ["candidate", "provisional"]
                   and "re-executing · re-executed 2 times" in (texts.get("pid 9221") or "")
                   and "member of process 9299" in (texts.get("pid 9231") or "")
                   and shown["extraHeads"] == ["field18"]
                   and {"Layers", "Local grants", "Member"} <= set(shown["heads"])
                   and "window 2: candidates may run ahead of the frontier" in by_owner.get(9201, {}).get("text", "")
                   and "1 invalidation, 1 re-execution" in by_owner.get(9201, {}).get("text", "")
                   and by_owner.get(9213, {}).get("depth") == 2 and by_owner.get(9213, {}).get("members") == [9221]
                   and "2 families, 5 members: 2 complete, 1 reexecuting, 2 running" in shown["note"]
                   and (shown["totals"] or {}).get("families") == 2)
    return shown

def attempts(page_url, shot_path):
    """--attempts (ADR-019 N, I.4; ADR-020 N.2): the provisional-attempts view, the access edges and
    the families in two tabs."""
    summary = {"attempts": {}}
    result = summary["attempts"]
    owner = open_tab(page_url)
    result["owner_state"] = wait_connected(owner)
    observer = open_tab(page_url)
    result["observer_state"] = wait_connected(observer)
    suffix = str(int(time.time()))
    stem, ext = os.path.splitext(shot_path)
    access_shot = f"{stem}-access{ext or '.png'}"
    pending = []  # the checkpoints still to release should a step fail
    try:
        # The owner's connection task, before its tab is busy evaluating.
        refresh_processes(owner)
        owner_name = processes_view(owner)["selfName"]
        result["owner_name"] = owner_name

        # 1. an attempt held at a checkpoint in the owner's tab, listed in the observer's
        name = f"attempt {suffix}"
        held = {"name": name}
        result["held"] = held
        show_workspace(owner)
        start_doit(owner, held_attempt_doit(suffix))
        pending.append(f"released{suffix}")
        refresh_processes(observer)
        view, seen = poll_processes(observer, lambda v: named(v["attempts"], name) is not None
                                    or workspace_status(owner)["kind"] != "busy", 20.0)
        record = named(view["attempts"], name)
        held["record"] = record
        held["totals"] = view["attemptTotals"]
        held["note"] = view["attemptsNote"]
        held["badge"] = view["attemptsBadge"]
        held["heading"] = view["attemptsHeading"]
        held["problem"] = view["attemptsProblem"]
        held["lifecycle_text"] = view["lifecycle"]
        held["lifecycle_keys"] = lifecycle_keys(observer)
        row = next((r for r in view["processes"] if record and r["pid"] == record.get("pid")), None)
        owner_row = named(view["processes"], owner_name)
        self_row = next((r for r in view["processes"] if r["self"]), None)
        held["process_row"] = row
        held["owner_marked"] = owner_row["inTransaction"] if owner_row else None
        held["self_marked"] = self_row["inTransaction"] if self_row else None
        held["table_row"] = named(view["attemptRows"], name)
        # the processes table with the attempt's mark, the Provisional attempts section below it
        observer.evaluate("document.querySelector('mt-processes .mt-processes-section[data-kind=\"diagnostics\"]').scrollIntoView({block: 'start'})")
        screenshot(observer, shot_path)
        held["release"] = release_from_workspace(observer, f"released{suffix}")
        pending.remove(f"released{suffix}")
        wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        held["doIt"] = workspace_status(owner)
        view, gone = poll_processes(observer, lambda v: named(v["attempts"], name) is None
                                    and not any(r["inTransaction"] for r in v["processes"] if r["name"] == name), 10.0)
        held["gone_after_commit"] = gone
        keys = held["lifecycle_keys"]
        held["ok"] = bool(seen and record is not None and record.get("state") == "parked"
                          and record.get("waitKind") == "checkpoint" and record.get("retries") == 0
                          and record.get("reads") == 1 and record.get("redo") == 1 and record.get("undo") == 0
                          and isinstance(record.get("pid"), int)
                          and row is not None and row["inTransaction"] is True
                          and held["owner_marked"] is False and held["self_marked"] is False
                          and held["table_row"] is not None and held["badge"] == "diagnostics"
                          and "Provisional attempts" in (held["heading"] or "") and held["problem"] is None
                          and "attempt" not in (held["lifecycle_text"] or "")
                          and keys["self"] == ["name", "priority"] and keys["regions"] == ["kept", "limit", "regions"]
                          and (held["totals"] or {}).get("total", 0) >= 1
                          and held["release"]["kind"] == "result" and held["release"]["result"] == "'released'"
                          and held["doIt"]["kind"] == "result" and held["doIt"]["result"] == "'committed 1'"
                          and gone)

        # 2. rendering: every state, a field the page does not know by name, a cycle through an
        #    access edge
        result["rendering"] = synthetic_attempts_rendering(observer)

        # 3. a transaction waiting at its retry point for a borrow's return, its access edge and
        #    the cycle the holder closes
        waiter, holder = f"waiter {suffix}", f"holder {suffix}"
        access = {"waiter": waiter, "holder": holder}
        result["access"] = access
        show_workspace(owner)
        start_doit(owner, access_cycle_doit(suffix))
        pending.append(f"accessReleased{suffix}")
        refresh_processes(observer)

        def access_seen(v):
            w, h = named(v["processes"], waiter), named(v["processes"], holder)
            if w is None or h is None:
                return False
            edge = next((e for c in v["chains"] if c["cycle"] for e in c["edges"]
                         if e.get("pid") == w["pid"] and e.get("waitKind") == "access"), None)
            return edge is not None and edge.get("targetPid") == h["pid"] and named(v["attempts"], waiter) is not None

        view, seen = poll_processes(observer, lambda v: access_seen(v) or workspace_status(owner)["kind"] != "busy", 20.0)
        seen = access_seen(view)
        access["available"] = seen
        if seen:
            w, h = named(view["processes"], waiter), named(view["processes"], holder)
            record = named(view["attempts"], waiter)
            chain = next(c for c in view["chains"] if c["cycle"] and any(e.get("pid") == w["pid"] for e in c["edges"]))
            access["waiter_row"] = w
            access["holder_row"] = h
            access["record"] = record
            access["chain"] = chain
            access["edge_texts"] = [t for t in view["accessEdgeTexts"] if waiter in t]
            access["highlighted_chains"] = view["highlightedChains"]
            access["attempt_row"] = named(view["attemptRows"], waiter)
            observer.evaluate("document.querySelector('mt-processes .mt-chains').scrollIntoView({block: 'center'})")
            screenshot(observer, access_shot)
            result["access_screenshot"] = access_shot
            access["release"] = release_from_workspace(observer, f"accessReleased{suffix}")
            pending.remove(f"accessReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            access["doIt"] = workspace_status(owner)
            view, gone = poll_processes(observer, lambda v: named(v["attempts"], waiter) is None
                                        and not any(waiter in text for text in v["accessEdgeTexts"]), 10.0)
            access["gone_after_cancel"] = gone
            texts = access["edge_texts"]
            access["ok"] = bool(record.get("state") == "retrying" and record.get("waitKind") == "access"
                                and record.get("retries", 0) >= 1 and record.get("reads") == 0
                                and w["inTransaction"] is True and w["waitKind"] == "access" and w["cycle"] is True
                                and h["inTransaction"] is False and h["cycle"] is True
                                and access["attempt_row"] is not None and access["attempt_row"]["cycle"] == "true"
                                and access["highlighted_chains"] >= 1
                                and any("a transaction at its retry point" in t and "shared storage" in t
                                        and f"process {h['pid']} '{holder}'" in t for t in texts)
                                and access["release"]["kind"] == "result"
                                and access["doIt"]["kind"] == "result" and access["doIt"]["result"] == "'#cancelled, cell 0'"
                                and gone)
            result["complete"] = True
        else:
            answered = workspace_status(owner)
            access["reason"] = answered["result"] if answered["kind"] != "busy" else "the access edge never appeared"
            access["ok"] = False
            result["complete"] = False
            release(observer, f"accessReleased{suffix}")
            pending.remove(f"accessReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 70.0)
            access["doIt"] = workspace_status(owner)
        # 4. families (ADR-020 N.2): the synthetic tree, then a transaction held with a member
        #    waiting for its turn
        result["families_rendering"] = synthetic_family_rendering(observer)
        result["families"] = family_leg(owner, observer, suffix, shot_path)
        result["ok"] = bool(result["held"]["ok"] and result["rendering"]["ok"] and result["access"]["ok"]
                            and result["families_rendering"]["ok"] and result["families"]["ok"])
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        for checkpoint in pending:
            release(observer, checkpoint)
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

# --edit (ADR-021 D.1, D.4, D.9; slice WS-E8.1: the method half) -------------------------------

EDIT_PACKAGE, EDIT_CLASS, EDIT_PROTOCOL = "Web-Tools", "ToolSessionEditFixture", "fixture"
METHOD_KINDS = ("methodAdded", "methodChanged", "methodRemoved")
CLASS_KINDS = ("classDeclared", "classDefined", "classRemoved", "classVersioned", "packageDefined", "packageRemoved")

def edit_method_source(suffix, body="checked"):
    """The method the --edit leg saves into ToolSessionEditFixture: a selector of this run's own."""
    return f"browserCheck{suffix}\n\t\"saved from the browser check\"\n\t^ '{body} {suffix}'"

def broken_method_source(suffix):
    """A method that does not compile: `bar` is undeclared on line 2, column 4 (a tab, the caret,
    a space, then the name)."""
    return f"browserBroken{suffix}\n\t^ bar baz"

def compile_error_marker(source, line, column, text):
    """The marker the page shows under the editor for a compileFailed error (mt-browser.js's
    compileErrorMarker): the position and message, the offending line as written, and a caret under
    its column with the line's own tabs copied, so that it aligns at any tab size; the message alone
    without a usable position."""
    lines = str(source or "").split("\n")
    if not isinstance(line, int) or line < 1 or line > len(lines):
        return f"compile error: {text}"
    shown = lines[line - 1]
    where = min(column, len(shown) + 1) if isinstance(column, int) and column >= 1 else 1
    caret = "".join("\t" if c == "\t" else " " for c in shown[:where - 1]) + "^"
    return f"line {line}, column {where}: {text}\n{shown}\n{caret}"

def edit_refresh_plan(selection, event, own=False, dirty=False):
    """What a code.changed event asks the browser to refresh, given its selection (mt-browser.js's
    refreshPlan; ADR-021 C.7): `lists` is 'protocols' (the shown class and side) for a method change
    there, 'packages' (the whole tree) for a class or package change, None otherwise; `source` is
    'reload' when the shown method changed under an unmodified editor, 'mark' when the editor holds
    unsaved text, 'removed' when the shown method was removed, 'class' when the shown class's header
    changed, None otherwise. A change the tab made itself (`own`) refreshes the lists only."""
    kind = str(event.get("kind", ""))
    if kind in METHOD_KINDS:
        if event.get("class") != selection.get("klass") or event.get("side") != selection.get("side"):
            return {"lists": None, "source": None}
        shown = selection.get("selector") is not None and selection.get("selector") == event.get("selector")
        if not shown or own:
            return {"lists": "protocols", "source": None}
        if kind == "methodRemoved":
            return {"lists": "protocols", "source": "removed"}
        return {"lists": "protocols", "source": "mark" if dirty else "reload"}
    if kind in CLASS_KINDS:
        return {"lists": "packages", "source": None}
    if kind == "classChanged":
        return {"lists": None, "source": "class" if event.get("class") == selection.get("klass") else None}
    return {"lists": None, "source": None}

def editor_state(cdp):
    """The browser's editor and lists as the page shows them."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const shown = (selector) => { const el = b.querySelector(selector); return el && !el.hidden ? el.textContent : null; };
               const values = (list) => [...b.querySelectorAll('.mt-list[data-list="' + list + '"] .mt-list-item')].map((li) => li.dataset.value);
               const editor = b.querySelector('.mt-browser-editor');
               const heading = b.querySelector('.mt-browser-heading');
               return JSON.stringify({ selection: b.selection, editing: b.editing, dirty: b.isDirty,
                                       editorShown: !editor.hidden, source: editor.value,
                                       protocol: b.querySelector('.mt-browser-protocol input').value,
                                       heading: heading.textContent, changed: heading.dataset.changed ?? null,
                                       marker: shown('.mt-browser-marker'),
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       statusKind: b.querySelector('.mt-browser-status').dataset.kind,
                                       protocols: values('protocols'), selectors: values('selectors'),
                                       exportShown: !b.querySelector('.mt-browser-export').hidden,
                                       exportFiles: [...b.querySelectorAll('.mt-browser-export-files option')].map((o) => o.textContent),
                                       exportText: b.querySelector('.mt-browser-export-text').value }); })()
    """))

def browser_button(label, column=None):
    """The mt-browser button labelled `label` (in the list column `column` when given), as a
    JavaScript expression."""
    scope = f"document.querySelector('mt-browser .mt-browser-column[data-list=\"{column}\"]')" if column else "document.querySelector('mt-browser')"
    return f"[...{scope}.querySelectorAll('button')].find((b) => b.textContent === {json.dumps(label)})"

def browser_idle(cdp, extra="true", seconds=10.0):
    """Waits until the browser's status is not busy (and `extra` holds)."""
    return wait_until(cdp, f"document.querySelector('mt-browser .mt-browser-status').dataset.kind !== 'busy' && ({extra})", seconds)

def open_browser_on(cdp, package, klass, protocol=None):
    """Opens the Browser view (a real click on the menu item) and selects a package, a class and a
    protocol through clicks on the list items."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
    wait_until(cdp, "!document.getElementById('view-browser').hidden")
    select_in_browser(cdp, "packages", package)
    select_in_browser(cdp, "classes", klass)
    if protocol is not None:
        select_in_browser(cdp, "protocols", protocol)

def set_editor(cdp, text):
    """Puts `text` into the browser's editor, as typing would."""
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-browser .mt-browser-editor'); ta.value = %s; ta.focus(); return 'set'; })()
    """ % json.dumps(text))

def method_source_of(cdp, klass, selector):
    """code.source of a method, asked through the page's client; the error's tag when it fails."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     try { return JSON.stringify(await client.request('code.source', { class: %s, side: 'instance', selector: %s })); }
                     catch (error) { return JSON.stringify({ error: error.tag }); } })()
    """ % (json.dumps(klass), json.dumps(selector)), await_promise=True))

def save_through_client(cdp, klass, source, category):
    """code.save through the page's client (another tab's save, as far as the first tab can tell)."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     try { return JSON.stringify(await client.request('code.save', { class: %s, side: 'instance', source: %s, category: %s })); }
                     catch (error) { return JSON.stringify({ error: error.tag, text: error.message }); } })()
    """ % (json.dumps(klass), json.dumps(source), json.dumps(category)), await_promise=True))

def has_selector(selector):
    """A JavaScript expression: whether the selectors list holds `selector`."""
    return f"[...document.querySelectorAll('mt-browser .mt-list[data-list=\"selectors\"] .mt-list-item')].some((li) => li.dataset.value === {json.dumps(selector)})"

def edit(page_url, shot_path):
    """--edit (ADR-021 D.9, the method half): save a method from the browser, see the code.changed
    event refresh the method list in both tabs, re-read the source through code.source, remove the
    method; the compile error's marker, a change elsewhere, the Tonel export."""
    summary = {"edit": {}}
    result = summary["edit"]
    first = open_tab(page_url)
    result["first_state"] = wait_connected(first)
    second = open_tab(page_url)
    result["second_state"] = wait_connected(second)
    suffix = str(int(time.time()))
    selector, broken = f"browserCheck{suffix}", f"browserBroken{suffix}"
    stem, ext = os.path.splitext(shot_path)
    export_shot = f"{stem}-export{ext or '.png'}"
    result["selector"] = selector
    try:
        # 1. both tabs on the fixture class and its protocol; the second subscribed as every tab is
        open_browser_on(first, EDIT_PACKAGE, EDIT_CLASS, EDIT_PROTOCOL)
        open_browser_on(second, EDIT_PACKAGE, EDIT_CLASS, EDIT_PROTOCOL)
        before = editor_state(second)
        result["before"] = {"selectors": before["selectors"], "ok": "original" in before["selectors"] and selector not in before["selectors"]}

        # 2. New method…: the template in the editor, the protocol field on the selected protocol
        click_element(first, browser_button("New method…", "selectors"))
        wait_until(first, "document.querySelector('mt-browser').editing !== null && !document.querySelector('mt-browser .mt-browser-editor').hidden")
        state = editor_state(first)
        result["template"] = {"heading": state["heading"], "source": state["source"], "protocol": state["protocol"],
                              "ok": "(new method)" in state["heading"] and state["source"].startswith("selector")
                                    and state["protocol"] == EDIT_PROTOCOL and state["editing"]["selector"] is None}

        # 3. a method that does not compile: the marker at its line, nothing installed
        set_editor(first, broken_method_source(suffix))
        click_element(first, browser_button("Save"))
        wait_until(first, "!document.querySelector('mt-browser .mt-browser-marker').hidden", 10.0)
        state = editor_state(first)
        expected = compile_error_marker(broken_method_source(suffix), 2, 4, "undeclared variable bar")
        not_installed = method_source_of(first, EDIT_CLASS, broken)
        result["compile_error"] = {"marker": state["marker"], "expected": expected, "status": state["status"],
                                   "ok": state["marker"] == expected and state["statusKind"] == "error"
                                         and "compileFailed" in state["status"] and not_installed.get("error") == "notFound"}

        # 4. the save: the reply selects the saved method in the refreshed list, the editor shows the
        #    source the image answers, with its epoch
        set_editor(first, edit_method_source(suffix))
        click_element(first, browser_button("Save"))
        browser_idle(first, f"document.querySelector('mt-browser').selection.selector === {json.dumps(selector)}", 15.0)
        state = editor_state(first)
        source = method_source_of(first, EDIT_CLASS, selector)
        result["save"] = {"status": state["status"], "selectors": state["selectors"], "selection": state["selection"],
                          "source": source, "editing": state["editing"],
                          "ok": state["status"].startswith("Saved") and selector in state["selectors"]
                                and state["selection"]["selector"] == selector and state["selection"]["protocol"] == EDIT_PROTOCOL
                                and source.get("source") == edit_method_source(suffix) and source.get("category") == EDIT_PROTOCOL
                                and isinstance(source.get("epoch"), int) and state["source"] == edit_method_source(suffix)
                                and state["editing"]["epoch"] == source.get("epoch") and not state["dirty"]}
        screenshot(first, shot_path)

        # 5. the other tab's list refreshed by the code.changed event, without a click
        seen = wait_until(second, has_selector(selector), 10.0)
        state2 = editor_state(second)
        result["other_tab"] = {"refreshed": bool(seen), "selectors": state2["selectors"],
                               "ok": bool(seen) and state2["selection"]["protocol"] == EDIT_PROTOCOL}

        # 6. a change elsewhere: the second tab saves a new body while the first shows the method
        #    unmodified; the first reloads it and marks it changed elsewhere
        changed = save_through_client(second, EDIT_CLASS, edit_method_source(suffix, "changed"), EDIT_PROTOCOL)
        marked = wait_until(first, "document.querySelector('mt-browser .mt-browser-heading').dataset.changed === 'elsewhere'", 10.0)
        browser_idle(first)
        state = editor_state(first)
        result["changed_elsewhere"] = {"reply": changed, "status": state["status"], "source": state["source"], "marked": bool(marked),
                                       "ok": bool(marked) and changed.get("selector") == selector and state["source"] == edit_method_source(suffix, "changed")
                                             and "reloaded" in state["status"] and state["statusKind"] == "changed"
                                             and state["editing"]["epoch"] == changed.get("epoch")}

        # 7. Remove method… (the confirmation accepted): both lists lose it, the pane shows the class
        first.evaluate("window.confirm = () => true; 'confirmations accepted'")
        click_element(first, browser_button("Remove method…", "selectors"))
        browser_idle(first, f"!({has_selector(selector)})", 10.0)
        gone = wait_until(second, f"!({has_selector(selector)})", 10.0)
        state = editor_state(first)
        removed = method_source_of(first, EDIT_CLASS, selector)
        result["remove"] = {"status": state["status"], "selectors": state["selectors"], "other_tab_gone": bool(gone),
                            "ok": state["status"].startswith("Removed") and selector not in state["selectors"] and bool(gone)
                                  and not state["editorShown"] and removed.get("error") == "notFound"
                                  and state["selection"]["protocol"] == EDIT_PROTOCOL and state["selection"]["selector"] is None}

        # 8. Export as Tonel: the class's file in the read-only pane, then every file of the package
        click_element(first, browser_button("Export as Tonel", "classes"))
        browser_idle(first, "!document.querySelector('mt-browser .mt-browser-export').hidden", 15.0)
        state = editor_state(first)
        result["export_class"] = {"heading": state["heading"], "files": state["exportFiles"], "text_head": state["exportText"][:80],
                                  "ok": state["exportShown"] and state["heading"].startswith(f"Tonel of {EDIT_CLASS}")
                                        and f"{EDIT_CLASS} >> original [" in state["exportText"] and selector not in state["exportText"]
                                        and state["exportText"].startswith('"Fixture of ToolSessionTest')}
        screenshot(first, export_shot)
        result["export_screenshot"] = export_shot
        click_element(first, browser_button("Export as Tonel", "packages"))
        browser_idle(first, "document.querySelector('mt-browser .mt-browser-export').dataset.files > 1", 30.0)
        state = editor_state(first)
        result["export_package"] = {"heading": state["heading"], "files": state["exportFiles"],
                                    "ok": state["exportShown"] and f"{EDIT_PACKAGE}/ToolSession.class.st" in state["exportFiles"]
                                          and f"{EDIT_PACKAGE}/{EDIT_CLASS}.class.st" in state["exportFiles"]
                                          and state["exportFiles"] == sorted(state["exportFiles"])}
        click_element(first, browser_button("Close"))
        wait_until(first, "document.querySelector('mt-browser .mt-browser-export').hidden")
        result["closed"] = not editor_state(first)["exportShown"]
        result["ok"] = bool(result["before"]["ok"] and result["template"]["ok"] and result["compile_error"]["ok"]
                            and result["save"]["ok"] and result["other_tab"]["ok"] and result["changed_elsewhere"]["ok"]
                            and result["remove"]["ok"] and result["export_class"]["ok"] and result["export_package"]["ok"]
                            and result["closed"])
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        try:
            screenshot(first, shot_path)
        except Exception:
            pass
    finally:
        # the method is removed whatever happened (a throw-away server all the same)
        try:
            first.evaluate("""
              (async () => { const { client } = await import('/web/app.js');
                             try { await client.request('code.removeMethod', { class: %s, side: 'instance', selector: %s }); } catch (error) {}
                             return 'cleaned'; })()
            """ % (json.dumps(EDIT_CLASS), json.dumps(selector)), await_promise=True)
        except Exception:
            pass
    result["complete"] = False
    result["note"] = ("the method half of D.9's --edit leg; the class-header part — the classifier's refusal, "
                      "the new version, the two descriptor versions in inspect.object — is slice E8.2's")
    first.drain(0.5)
    second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

# --inspect (ADR-021 D.3, D.9; slice WS-E8.3: the inspector) ------------------------------------

INSPECT_VALUE = "3/4"
INSPECT_IDENTITY = "OrderedCollection new add: 3; add: 4; yourself"
INSPECTOR_KIND_LABELS = {"identity": "identity object", "value": "value", "class": "class", "protocol": "protocol object"}

def shared_object_doit(suffix):
    """An object of a shared region another process created (§4.14.5): a future creates a
    SharedRegion and allocates a collection into it, which every holder of a reference may read —
    the connection's task among them."""
    return ("[ | shared | shared := SharedRegion create. "
            f"shared allocateDuring: [ OrderedCollection new add: #shared{suffix}; add: 2; yourself ] ] future value")

def foreign_holder_doit(suffix):
    """A holder (ToolSessionInspectFixture, default printString) of another principal's object: the
    retained alias of the root of a unit a keeper actor took — the fixture as the actor's behaviour,
    whose keep: turn holds the root (ADR-017 B.4; §4.2, §34.1; PrimitiveBarrierTest's construction).
    A process holds no reference to another process's owned storage outside a borrow (§7), so an
    actor's storage stands for another principal's. The keeper lives for the server's lifetime: a
    throw-away server."""
    return ("| keeper envelope root | "
            f"keeper := (Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'inspect keeper {suffix}')) reference. "
            f"envelope := TransferResult build: [ Array with: #secret{suffix} with: 42 ]. "
            "root := envelope root. "
            "keeper send: #keep: with: envelope. "
            "(keeper request: #yourself) value. "
            "ToolSessionInspectFixture holding: root")

def inspector_kind_label(kind):
    """The page's name for an inspect.object kind (mt-inspector.js's kindLabel)."""
    return INSPECTOR_KIND_LABELS.get(kind, "" if kind is None else str(kind))

def inspector_descriptor_text(descriptor):
    """A value descriptor as the page's one line (mt-inspector.js's describeDescriptor)."""
    if not isinstance(descriptor, dict):
        return ""
    names = lambda key: ", ".join(descriptor[key]) if isinstance(descriptor.get(key), list) and descriptor[key] else "none"
    domain = descriptor.get("domain")
    domain_text = f"nominal domain {domain}" if isinstance(domain, (int, float)) and not isinstance(domain, bool) else f"{domain} domain"
    return (f"version {descriptor.get('version')} · fields {names('fields')} · equality key {names('equalityKey')}"
            f" · {domain_text}")

def inspector_owner_sentence(owner):
    """diag.owner's record as the page's sentence (mt-inspector.js's ownerSentence)."""
    if not isinstance(owner, dict):
        return ""
    domain = owner.get("domain")
    if domain == "process":
        sentence = "Owned by a process." if owner.get("pid") is None else f"Owned by process {owner['pid']}."
    elif domain == "actor":
        sentence = ("Owned by an actor." if owner.get("actor") is None else
                    f"Owned by the actor whose reference hash is {owner['actor']} (the referenceHash of the Processes view's Actors).")
    else:
        sentence = {
            "shared": "In a shared region of ordinary objects: every execution holding a reference may read and write it (§4.14.5).",
            "image": "In region 0, the boot's shared storage: the globals, the class-side bindings and their facilities.",
            "value": "A value: no owner (§4.3).",
            "runtime": "Runtime-protected metadata: a class, a method or another object the runtime keeps.",
            "readOnly": "A read-only identity object: a literal or a descriptor.",
            "escrow": "A transfer unit in escrow, between its producer and its recipient.",
            "discarded": "A discarded transfer unit.",
            "retired": "Retired: its region went with its owner.",
        }.get(domain, f"Owned by the domain {domain}.")
    return f"{sentence} Reference-free." if owner.get("referenceFree") is True else sentence

def inspect_view(cdp):
    """The Inspector view as the component shows it."""
    return json.loads(cdp.evaluate("""
      (() => { const i = document.querySelector('mt-inspector');
               const text = (selector) => (i.querySelector(selector) || {}).textContent ?? null;
               const pairs = (selector) => Object.fromEntries([...i.querySelectorAll(selector + ' dd')].map((dd) => [dd.dataset.key, dd.textContent]));
               return JSON.stringify({ state: i.state, ref: i.ref, object: i.object, fields: i.fields, owner: i.owner,
                                       refusal: i.refusal, observed: i.observedId, trail: i.trail,
                                       heading: text('.mt-inspector-heading'), lead: text('.mt-inspector-lead'),
                                       kindBadge: text('.mt-inspector-kind'),
                                       summary: pairs('.mt-inspector-summary'),
                                       extraRows: [...i.querySelectorAll('.mt-inspector-summary dt.mt-table-extra')].map((dt) => dt.textContent),
                                       idLine: text('.mt-inspector-id'),
                                       fieldRows: [...i.querySelectorAll('.mt-inspector-fields tbody tr')].map((tr) => ({ name: tr.dataset.name, readable: tr.dataset.readable, ref: tr.dataset.ref, cells: [...tr.children].map((td) => td.textContent), button: !!tr.querySelector('button') })),
                                       fieldsNote: text('.mt-inspector-fields-note'),
                                       ownerText: text('.mt-inspector-owner-text'),
                                       ownerList: pairs('.mt-inspector-owner-list'),
                                       badges: [...i.querySelectorAll('.mt-inspector-section > .mt-processes-heading .mt-kind')].map((b) => b.dataset.kind),
                                       status: text('.mt-processes-status'),
                                       selectedView: (document.querySelector('.mt-menu [aria-selected="true"]') || {}).dataset?.view ?? null,
                                       buttons: Object.fromEntries([...i.querySelectorAll('.mt-toolbar button')].map((b) => [b.textContent, !b.disabled])) }); })()
    """))

def inspector_settled(cdp, seconds=15.0, ref=None):
    """Waits until the Inspector is shown and settled (neither empty nor loading) — on `ref` when
    given —; answers its view."""
    target = "true" if ref is None else f"document.querySelector('mt-inspector').ref === {int(ref)}"
    wait_until(cdp, "document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view === 'inspector' && "
                    f"!['empty', 'loading'].includes(document.querySelector('mt-inspector').state) && {target}", seconds)
    return inspect_view(cdp)

def inspect_it(cdp, source, how="button"):
    """Puts `source` into the workspace and presses Inspect it — a real click on the button, or
    Ctrl-I as key events in the textarea —, then waits for the Inspector view to settle on the new
    handle; answers (the workspace's status, the view)."""
    show_workspace(cdp)
    before = cdp.evaluate("document.querySelector('mt-inspector').ref")
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-workspace textarea'); ta.value = %s; ta.focus();
               ta.setSelectionRange(0, ta.value.length); return 'set'; })()
    """ % json.dumps(source))
    if how == "key":
        for kind in ("keyDown", "keyUp"):
            cdp.call("Input.dispatchKeyEvent", type=kind, modifiers=2, key="i", code="KeyI", windowsVirtualKeyCode=73)
    else:
        click_element(cdp, "[...document.querySelectorAll('mt-workspace button')].find((b) => b.textContent === 'Inspect it')")
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
    status = workspace_status(cdp)
    if status["kind"] != "result" or "opened in the Inspector" not in status["result"]:
        return status, inspect_view(cdp)
    wait_until(cdp, f"document.querySelector('mt-inspector').ref !== {json.dumps(before)}", 10.0)
    return status, inspector_settled(cdp)

def inspector_button(label):
    """The Inspector's tool-bar button labelled `label`, as a JavaScript expression."""
    return f"[...document.querySelectorAll('mt-inspector .mt-toolbar button')].find((b) => b.textContent === {json.dumps(label)})"

def field_row(view, name):
    """The fields table's row named `name` in a view, or {}."""
    return next((row for row in view.get("fieldRows", []) if row.get("name") == name), {})

def assess_value_view(view):
    """The value leg's checks over one Inspector view (3/4): shown in the Inspector view, kind value
    with its badge, class Fraction, a value, not retired, its hash equal to its identity hash, its
    descriptor (fields, numeric domain) rendered as describeDescriptor does, its two fields readable
    and without handles, its owner the value domain as ownerSentence says, the sections' badges,
    and no object ID unasked. Answers (ok, checks)."""
    obj = view.get("object") or {}
    descriptor = obj.get("descriptor") or {}
    owner = view.get("owner") or {}
    rows = view.get("fieldRows", [])
    checks = {
        "shown": view.get("state") == "shown" and view.get("selectedView") == "inspector",
        "kind": obj.get("kind") == "value" and view.get("kindBadge") == inspector_kind_label("value"),
        "class": obj.get("className") == "Fraction" and obj.get("isValue") is True and obj.get("retired") is False,
        "hash": isinstance(obj.get("hash"), int) and obj.get("hash") == obj.get("identityHash"),
        "descriptor": (descriptor.get("fields") == ["numerator", "denominator"] and descriptor.get("domain") == "numeric"
                       and (view.get("summary") or {}).get("descriptor") == inspector_descriptor_text(descriptor)),
        "fields": ([row.get("cells", [None] * 3)[2] for row in rows] == ["3", "4"]
                   and [row.get("name") for row in rows] == ["numerator", "denominator"]
                   and all(row.get("readable") == "true" and not row.get("button") for row in rows)),
        "owner": owner.get("domain") == "value" and view.get("ownerText") == inspector_owner_sentence(owner),
        "badges": view.get("badges") == ["lifecycle", "lifecycle", "diagnostics"],
        "no_id_unasked": "not observed" in (view.get("idLine") or ""),
    }
    return all(checks.values()), checks

def assess_identity_view(view):
    """The identity leg's checks over one Inspector view (an OrderedCollection of 3 and 4): kind
    identity, not a value, no descriptor, both hashes, its three fields in slot order with the
    internal Array's handle and an Inspect button on it only, owned by a process (this connection's
    task), no object ID unasked. Answers (ok, checks)."""
    obj = view.get("object") or {}
    owner = view.get("owner") or {}
    array = field_row(view, "array")
    checks = {
        "shown": view.get("state") == "shown",
        "kind": obj.get("kind") == "identity" and view.get("kindBadge") == inspector_kind_label("identity"),
        "class": (obj.get("className") == "OrderedCollection" and obj.get("isValue") is False
                  and "descriptor" not in obj and obj.get("printString") == "an OrderedCollection(3 4)"),
        "hash": isinstance(obj.get("hash"), int) and isinstance(obj.get("identityHash"), int),
        "fields": ([row.get("name") for row in view.get("fieldRows", [])] == ["array", "firstIndex", "lastIndex"]
                   and array.get("button") is True and array.get("ref", "") != ""
                   and not field_row(view, "firstIndex").get("button")),
        "owner": owner.get("domain") == "process" and isinstance(owner.get("pid"), int)
                 and view.get("ownerText") == inspector_owner_sentence(owner),
        "no_id_unasked": "not observed" in (view.get("idLine") or ""),
    }
    return all(checks.values()), checks

def assess_not_readable_view(view):
    """The foreign leg's checks over the Inspector view of another principal's object: notReadable
    with the reason OwnershipError and the class Array, the lead saying not readable from this
    session, nothing of its state shown (no summary, no fields, Observe ID off), and the owner —
    a diagnostic, which reads no contents — an actor. Answers (ok, checks)."""
    refusal = view.get("refusal") or {}
    owner = view.get("owner") or {}
    checks = {
        "state": view.get("state") == "notReadable",
        "refusal": refusal.get("tag") == "notReadable" and refusal.get("reason") == "OwnershipError"
                   and refusal.get("className") == "Array",
        "lead": "not readable from this session" in (view.get("lead") or ""),
        "nothing_shown": not view.get("summary") and not view.get("fieldRows")
                         and (view.get("buttons") or {}).get("Observe ID") is False,
        "owner": owner.get("domain") == "actor" and isinstance(owner.get("actor"), int)
                 and view.get("ownerText") == inspector_owner_sentence(owner),
    }
    return all(checks.values()), checks

SYNTHETIC_INSPECT = {
    "inspect.object": {"ref": 9301, "className": "SyntheticPoint", "printString": "a SyntheticPoint(1 2)",
                       "kind": "value", "identityHash": 77, "hash": 77, "isValue": True, "retired": True,
                       "descriptor": {"version": 2, "fields": ["x", "y", "z"], "equalityKey": ["x"], "domain": 41},
                       "field10": "later"},
    "inspect.fields": [{"name": "x", "className": "SmallInteger", "printString": "1", "readable": True},
                       {"name": "y", "className": "Array", "printString": None, "readable": False, "ref": 9302},
                       {"name": "z", "className": "OrderedCollection", "printString": "an OrderedCollection()",
                        "readable": True, "ref": 9303}],
    "diag.owner": {"domain": "actor", "pid": None, "actor": 3752583578, "referenceFree": False, "field5": 7},
    "inspect.id": {"id": 4242},
}

SYNTHETIC_NOT_READABLE = {"tag": "notReadable", "reason": "AccessSuspended", "className": "Array",
                          "text": "not readable from this session: AccessSuspended: a live grant suspends this access"}

def synthetic_inspect_rendering(cdp):
    """Renders SYNTHETIC_INSPECT through the Inspector's own inspect(), the page's client stubbed
    for the inspector's operations alone — a retired value with a nominal domain, a field the page
    does not know by name in the object and in the owner, a field not readable, Observe ID —, then
    the field not readable from this session (SYNTHETIC_NOT_READABLE), and restores the client."""
    script = """
      (async () => {
        const { client, MtError } = await import('/web/app.js');
        const inspector = document.querySelector('mt-inspector');
        const synthetic = %s;
        const refusal = %s;
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => {
          if (args && args.ref === 9302 && op !== 'diag.owner') {
            return Promise.reject(new MtError(refusal.tag, refusal.text, [], refusal));
          }
          return op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args);
        };
        const view = () => {
          const pairs = (selector) => Object.fromEntries([...inspector.querySelectorAll(selector + ' dd')].map((dd) => [dd.dataset.key, dd.textContent]));
          return { state: inspector.state, heading: inspector.querySelector('.mt-inspector-heading').textContent,
                   lead: inspector.querySelector('.mt-inspector-lead').textContent,
                   kindBadge: (inspector.querySelector('.mt-inspector-kind') || {}).textContent ?? null,
                   summary: pairs('.mt-inspector-summary'), ownerText: inspector.querySelector('.mt-inspector-owner-text').textContent,
                   ownerList: pairs('.mt-inspector-owner-list'),
                   extraRows: [...inspector.querySelectorAll('.mt-inspector-summary dt.mt-table-extra')].map((dt) => dt.textContent),
                   idLine: inspector.querySelector('.mt-inspector-id').textContent,
                   fieldRows: [...inspector.querySelectorAll('.mt-inspector-fields tbody tr')].map((tr) => ({ name: tr.dataset.name, readable: tr.dataset.readable, ref: tr.dataset.ref, cells: [...tr.children].map((td) => td.textContent), button: !!tr.querySelector('button') })),
                   refusal: inspector.refusal };
        };
        try {
          await inspector.inspect(9301);
          const shown = view();
          await inspector.observeId();
          const observed = view();
          await inspector.inspect(9302);
          const notReadable = view();
          await inspector.back();
          const back = view();
          return JSON.stringify({ shown, observed, notReadable, back });
        } finally {
          delete client.request;
        }
      })()
    """ % (json.dumps(SYNTHETIC_INSPECT), json.dumps(SYNTHETIC_NOT_READABLE))
    rendered = json.loads(cdp.evaluate(script, await_promise=True))
    shown, observed, not_readable, back = rendered["shown"], rendered["observed"], rendered["notReadable"], rendered["back"]
    rows = {row["name"]: row for row in shown["fieldRows"]}
    obj = SYNTHETIC_INSPECT["inspect.object"]
    owner = SYNTHETIC_INSPECT["diag.owner"]
    rendered["checks"] = checks = {
        "summary": (shown["state"] == "shown" and shown["kindBadge"] == inspector_kind_label("value")
                    and shown["summary"].get("descriptor") == inspector_descriptor_text(obj["descriptor"])
                    and shown["summary"].get("printString") == obj["printString"]
                    and "yes" in shown["summary"].get("retired", "") and "retired version" in shown["lead"]),
        "unknown_fields": shown["extraRows"] == ["field10"] and shown["summary"].get("field10") == "later"
                          and shown["ownerList"].get("field5") == "7",
        "fields": (rows.get("x", {}).get("cells", [None] * 3)[2] == "1" and not rows.get("x", {}).get("button")
                   and rows.get("y", {}).get("readable") == "false"
                   and rows.get("y", {}).get("cells", [None] * 3)[2] == "not readable from this session"
                   and rows.get("y", {}).get("button") is True and rows.get("z", {}).get("ref") == "9303"),
        "owner": shown["ownerText"] == inspector_owner_sentence(owner),
        "id": "not observed" in shown["idLine"] and observed["idLine"] == "Object ID: 4242",
        "not_readable": (not_readable["state"] == "notReadable" and "not readable from this session (AccessSuspended)" in not_readable["lead"]
                         and not not_readable["summary"] and not not_readable["fieldRows"]
                         and (not_readable["refusal"] or {}).get("className") == "Array"),
        "back": back["state"] == "shown" and back["heading"].startswith("SyntheticPoint (handle 9301)"),
    }
    rendered["ok"] = all(checks.values())
    return rendered

def inspect(page_url, shot_path):
    """--inspect (ADR-021 D.3, D.9; slice WS-E8.3): the Inspector in one tab — see the module
    documentation. A throw-away server (the foreign leg's keeper actor lives on)."""
    summary = {"inspect": {}}
    result = summary["inspect"]
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    stem, ext = os.path.splitext(shot_path)
    foreign_shot = f"{stem}-foreign{ext or '.png'}"
    try:
        result["menu"] = json.loads(cdp.evaluate("JSON.stringify([...document.querySelectorAll('.mt-menu [role=\"tab\"]')].map((b) => b.dataset.view))"))
        empty = json.loads(cdp.evaluate("JSON.stringify({ state: document.querySelector('mt-inspector').state, ref: document.querySelector('mt-inspector').ref })"))

        # 1. a value, through a real click on Inspect it; Observe ID refused for a value
        status, view = inspect_it(cdp, INSPECT_VALUE, "button")
        ok, checks = assess_value_view(view)
        value = {"workspace": status, "object": view["object"], "summary": view["summary"], "fields": view["fieldRows"],
                 "owner": view["owner"], "ownerText": view["ownerText"], "checks": checks}
        click_element(cdp, inspector_button("Observe ID"))
        wait_until(cdp, "document.querySelector('mt-inspector').observedId !== null", 10.0)
        observed = inspect_view(cdp)
        value["observed"] = observed["observed"]
        value["idLine"] = observed["idLine"]
        checks["id_refused"] = ((observed["observed"] or {}).get("tag") == "refused"
                                and "Object ID: none" in (observed["idLine"] or "") and "value" in (observed["idLine"] or ""))
        value["ok"] = ok and checks["id_refused"]
        result["value"] = value

        # 2. an identity object, through Ctrl-I; its fields navigated; Observe ID on request
        status, view = inspect_it(cdp, INSPECT_IDENTITY, "key")
        ok, checks = assess_identity_view(view)
        identity = {"workspace": status, "object": view["object"], "fields": view["fieldRows"], "owner": view["owner"],
                    "checks": checks}
        collection_ref = view["ref"]
        array_ref = int(field_row(view, "array").get("ref") or 0)
        click_element(cdp, "document.querySelector('mt-inspector .mt-inspector-fields tr[data-name=\"array\"] button')")
        navigated = inspector_settled(cdp, ref=array_ref)
        checks["navigated"] = ((navigated["object"] or {}).get("className") == "Array" and navigated["trail"][-2:] == [collection_ref, array_ref]
                               and "3" in ((navigated["object"] or {}).get("printString") or "") and (navigated["buttons"] or {}).get("Back") is True)
        click_element(cdp, inspector_button("Back"))
        returned = inspector_settled(cdp, ref=collection_ref)
        checks["back"] = (returned["object"] or {}).get("className") == "OrderedCollection"
        click_element(cdp, inspector_button("Observe ID"))
        wait_until(cdp, "document.querySelector('mt-inspector').observedId !== null", 10.0)
        observed = inspect_view(cdp)
        again = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         return JSON.stringify(await client.request('inspect.id', { ref: %d })); })()
        """ % collection_ref, await_promise=True))
        observed_id = (observed["observed"] or {}).get("id")
        identity["observed"] = observed_id
        checks["id_on_request"] = (isinstance(observed_id, int) and observed["idLine"] == f"Object ID: {observed_id}"
                                   and again.get("id") == observed_id)
        identity["ok"] = all(checks.values())
        result["identity"] = identity

        # 3. a shared region's object: readable
        status, view = inspect_it(cdp, shared_object_doit(suffix))
        owner = view["owner"] or {}
        shared = {"workspace": status, "object": view["object"], "fields": view["fieldRows"], "owner": owner,
                  "ownerText": view["ownerText"]}
        shared["ok"] = bool(view["state"] == "shown" and (view["object"] or {}).get("className") == "OrderedCollection"
                            and f"#shared{suffix}" in ((view["object"] or {}).get("printString") or "")
                            and all(row.get("readable") == "true" for row in view["fieldRows"])
                            and owner.get("domain") == "shared" and owner.get("pid") is None
                            and view["ownerText"] == inspector_owner_sentence(owner))
        result["shared"] = shared

        # 4. another principal's object: the holder readable, its field not, opened: not readable
        status, view = inspect_it(cdp, foreign_holder_doit(suffix))
        holder_ref = view["ref"]
        held = field_row(view, "held")
        foreign = {"workspace": status, "holder": view["object"], "fields": view["fieldRows"]}
        holder_ok = bool(view["state"] == "shown" and (view["object"] or {}).get("className") == "ToolSessionInspectFixture"
                         and held.get("readable") == "false" and held.get("cells", [None] * 3)[2] == "not readable from this session"
                         and held.get("button") is True and field_row(view, "count").get("cells", [None] * 3)[2] == "1")
        held_ref = int(held.get("ref") or 0)
        click_element(cdp, "document.querySelector('mt-inspector .mt-inspector-fields tr[data-name=\"held\"] button')")
        refused = inspector_settled(cdp, ref=held_ref)
        ok, checks = assess_not_readable_view(refused)
        checks["holder"] = holder_ok
        protocol = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         const tags = {};
                         for (const op of ['inspect.object', 'inspect.fields', 'inspect.id']) {
                           try { await client.request(op, { ref: %d }); tags[op] = 'answered'; }
                           catch (error) { tags[op] = error.tag + ' ' + (error.details.reason || ''); } }
                         return JSON.stringify(tags); })()
        """ % held_ref, await_promise=True))
        checks["protocol"] = all(tag == "notReadable OwnershipError" for tag in protocol.values())
        checks["no_contents"] = f"secret{suffix}" not in json.dumps(refused)
        foreign.update({"refusal": refused["refusal"], "lead": refused["lead"], "owner": refused["owner"],
                        "ownerText": refused["ownerText"], "protocol": protocol, "checks": checks})
        foreign["ok"] = all(checks.values())
        result["foreign"] = foreign
        cdp.evaluate("document.querySelector('mt-inspector').scrollIntoView({block: 'start'})")
        screenshot(cdp, foreign_shot)
        result["foreign_screenshot"] = foreign_shot

        # 5. Release: back to the holder, released, its handle notFound afterwards
        click_element(cdp, inspector_button("Back"))
        inspector_settled(cdp, ref=holder_ref)
        click_element(cdp, inspector_button("Release"))
        wait_until(cdp, "document.querySelector('mt-inspector').state === 'released'", 10.0)
        released = inspect_view(cdp)
        after = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         try { await client.request('inspect.object', { ref: %d }); return JSON.stringify({ tag: 'answered' }); }
                         catch (error) { return JSON.stringify({ tag: error.tag }); } })()
        """ % holder_ref, await_promise=True))
        result["release"] = {"state": released["state"], "lead": released["lead"], "after": after,
                             "ok": released["state"] == "released" and after.get("tag") == "notFound"
                                   and (released["buttons"] or {}).get("Release") is False}

        # 6. rendering: synthetic answers through the component, then the collection again
        result["rendering"] = synthetic_inspect_rendering(cdp)
        cdp.evaluate("document.querySelector('mt-inspector').inspect(%d); 'reopened'" % collection_ref)
        inspector_settled(cdp, ref=collection_ref)

        result["empty_before"] = empty
        result["ok"] = bool(result["state"] == "connected" and result["menu"][-1:] == ["inspector"] and len(result["menu"]) == 6
                            and empty == {"state": "empty", "ref": None}
                            and result["value"]["ok"] and result["identity"]["ok"] and result["shared"]["ok"]
                            and result["foreign"]["ok"] and result["release"]["ok"] and result["rendering"]["ok"])
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    try:
        cdp.evaluate("document.querySelector('.mt-menu [data-view=\"inspector\"]').click()")
        screenshot(cdp, shot_path)
    except Exception:
        pass
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    if summary["browser_problems"]:
        result["ok"] = False
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

def devtools_port_in_use():
    """Whether something listens on the DevTools port already (another check's browser)."""
    try:
        with socket.create_connection(("127.0.0.1", PORT), timeout=1):
            return True
    except OSError:
        return False

def main():
    flags = {"--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit", "--inspect"}
    args = [a for a in sys.argv[1:] if a not in flags]
    if "--two-tabs" in sys.argv[1:]:
        mode = two_tabs
    elif "--actor-cycle" in sys.argv[1:]:
        mode = actor_cycle
    elif "--regions" in sys.argv[1:]:
        mode = regions
    elif "--attempts" in sys.argv[1:]:
        mode = attempts
    elif "--edit" in sys.argv[1:]:
        mode = edit
    elif "--inspect" in sys.argv[1:]:
        mode = inspect
    else:
        mode = single_tab
    page_url, shot_path = args[0], args[1]
    if devtools_port_in_use():
        sys.exit(f"browser_check: port {PORT} is in use (another browser check?); set MT_DEVTOOLS_PORT to a free port")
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
