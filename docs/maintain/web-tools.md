# The web tools: developing and verifying them

For whoever changes the page, its protocol or its server. What the tools are for stands in [Web tools](../use/web-tools.md),
how they work in parts [10](../understand/architecture/web-tools-and-mcp.md),
[11](../understand/architecture/web-server-and-sessions.md) and [12](../understand/architecture/web-protocol.md) of the
architecture. This page is a record as well: it names slices, decisions and dates.

- [Developing the page](#developing-the-page) · [Editing the corpus in the browser](#editing-the-corpus-in-the-browser) ·
  [Adding a tool](#adding-a-tool)
- [Verifying](#verifying) · [Verifying in a real browser](#verifying-in-a-real-browser) · [The pictures](#the-pictures)
- [Known limits](#known-limits) · [Dated notes](#dated-notes) · [Records](#records): what came with which slice and decision

## Developing the page

The page, its scripts and its style sheet live in `web/` ([its files](../../web/README.md)). They are embedded into the image
as the class-side methods of `WebAssets` (`corpus/Web-Assets/WebAssets.class.st`), which `python3 web/embed.py` generates;
`--check` verifies that the generated file is current, and [`web/EMBED.md`](../../web/EMBED.md) explains the format.
Rebuilding the image after every edit is slow, so

```sh
target/release/manytalk serve --assets-dir web/
```

serves the files of that directory instead. Edit and reload.

- `HttpRequestHandler >> assetAt:` maps the request's path to a file name through `WebAssets fileNameFor:`, so only the paths
  of the asset table are ever read, and a request can't name a file. It reads the file with `SystemFile read:` at every
  request.
- `SystemFile read:` is the primitive `fileRead` of `mt-net`. The host grants it the canonical `--assets-dir` directory,
  beside the one of `--sources-dir` or the project's, and refuses every other path and every read without a grant
  (`crates/manytalk/src/host.rs`).

When the page is finished, run `python3 web/embed.py`, rebuild the image, and commit the regenerated `WebAssets.class.st`
together with `web/`.

## Editing the corpus in the browser

With the working copy that the image was built from, the browser's changes go into its files
([how](../understand/architecture/web-server-and-sessions.md#writing-the-sources)):

```sh
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk serve --image build/kernel.mtimage --sources-dir corpus/
# … define packages and classes, save headers and methods, make new versions in the browser:
#   git diff corpus/ shows each change …
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk verify corpus build/kernel.mtimage
```

## Adding a tool

1. **Operation.** Add the `op` to `ToolSession >> dispatch:args:id:` in its namespace ([the
   namespaces](../understand/architecture/web-protocol.md#one-connection)): anything that an application could not observe
   through the logical APIs is a `diag.*` operation and is shown as such. Answer through `reply:result:` or
   `replyError:tag:text:`; push events with `pushEvent:data:`. A result must be what `Json render:` can write: `Dictionary`
   with String keys, `Array`, `OrderedCollection`, `String`, `Symbol`, `Integer`, `Float`, Booleans, `nil`.

   The operation runs in the session's front process, or, when it reads what the session's evaluations answered, in a turn of
   the evaluator: add it to `ToolSession class >> evaluatorOperations` then. It may park and allocate, and it must not reach
   for another session's objects; there is no path to them. Add a test to `ToolSessionTest` over a `RecordingConnection`.
2. **Element.** Write `web/mt-<name>.js`: `import { client } from './app.js'`, and a class extending `HTMLElement` that
   builds light DOM in `connectedCallback`, calls `client.request(op, args)`, a promise, and subscribes with
   `client.events.on(eventName, handler)`, and with `client.events.on('client.state', …)` for reconnections; then
   `customElements.define`. No inline styles: add classes to `web/style.css`. No method of the class may carry the name of a
   DOM method.
3. **Page.** In `web/index.html` add `<mt-<name>>` inside a `<section class="mt-view" data-view="<name>">`, a matching
   `<button role="tab" data-view="<name>">` in the main menu, and `<script type="module" src="/web/mt-<name>.js">` after `app.js`.
4. **Routing.** Add a row to `ROUTES` in `web/embed.py`, run it, and rebuild the image. `HttpServerTest` checks that the
   embedded assets are served.
5. **Documentation.** The tab in [Web tools](../use/web-tools.md#the-tabs), its operations in [the
   protocol](../understand/architecture/web-protocol.md), its file in `web/README.md` and `web/EMBED.md`, and `ToolSession`'s
   class comment, with the specification's sections and the conformance IDs that the operation implements.

## Verifying

```sh
target/release/manytalk serve --port 0 < /dev/null &  # prints serving http://127.0.0.1:PORT/?token=TOKEN
curl -i http://127.0.0.1:PORT/                       # HTTP/1.1 403 Forbidden
curl -i "http://127.0.0.1:PORT/?token=TOKEN"         # HTTP/1.1 200 OK, text/html, the security headers
curl -i http://127.0.0.1:PORT/web/app.js             # HTTP/1.1 200 OK, text/javascript
curl -i http://127.0.0.1:PORT/ws                     # HTTP/1.1 403 Forbidden
curl -i http://127.0.0.1:PORT/nope                   # HTTP/1.1 404 Not Found
kill %1                                              # standard input is /dev/null: only a signal stops it
```

### The protocol over real sockets

`cargo test -p manytalk --test serve` starts the binary with `--port 0` and:

- performs the requests above, the RFC 6455 handshake and a first exchange of requests and replies over
  a plain `TcpStream` (the `transcript.output` event and the reply in either order);
- opens a second tab while the first is connected;
- checks that nothing but the URL and the hint reached standard output;
- serves a modified `style.css` from `--assets-dir`;
- and — the exit criterion of ADR-011 I for the web stream — runs a long evaluation on one WebSocket
  while a short one on a second is answered at once, asks `diag.processes` from the second and finds
  both `connection <n>` tasks and the listener's `web server` turn listed.

Since M3 it also checks the actor inspector (`diag.actors` lists the `Transcript` service, the
`SystemChangeNotifier` and the `web server` listener with the totals, `reclaimed` and `capacity`
among them since M4 slice 0, and `diag.waitChains` the listener's accept as an unknown edge).

It checks the three clean stops too: a line `stop` and the end of standard input when it is a pipe,
and the `server.stop` operation from a WebSocket with standard input at `/dev/null`, which on its
own stops nothing — each time the open WebSocket is closed, the port refuses connections afterwards,
`manytalk serve: stopped` is on standard error and the exit status is 0.

Since M4 it checks the region and lease inspector too: `lifecycle.regions` describes the region one
WebSocket's evaluation answered (its kind, both registrations, nothing lent) — and since M5 a shared
region beside it, managed, and on a second WebSocket a shared region a future created, held without
managing it, with no id. `diag.grants`, asked from a second WebSocket while the first one's
evaluation holds a task scope open, lists that scope with the first connection's task as its owner
and one unsettled member — and no longer once the evaluation has answered.

Since M5 it checks the provisional attempts: while one WebSocket's evaluation holds a transaction at
a checkpoint inside its body (a `ScheduleScript` orders a second checkpoint before it),
`diag.attempts` from a second WebSocket lists it parked with its read and its buffered write,
`diag.processes` marks its process `inTransaction` and `lifecycle.self` shows nothing of it; the
second WebSocket's own evaluation arrives at the second checkpoint, the first evaluation answers
`'committed 1'`, and the attempt is gone.

Since M7 it saves a method and refuses a stale save (WS-E8.1), and checks the inspector (WS-E8.3):
`/web/mt-inspector.js` is served, `eval.evaluate` of `3/4` answers the value's handle under
`object`, `inspect.object` describes it on the same WebSocket (kind, class, hashes, descriptor, no
object ID unasked), and a second WebSocket — a session of its own — answers `notFound` for that
handle.

`tools/browser_check.py --two-tabs` does the same through the page and also checks that every row is
in the `default` pool.

### The suites inside the image

`manytalk test --filter Web` runs the SUnit suites of `Web-Server` and `Web-Tools` inside the image
(use the release binary; the SHA-1 and asset tests are slow under a debug interpreter). Among them:

- the `ConnectionTask` over a `MemorySocket`;
- a real `Task` spawned by `HttpServer accepted:` for a handle no socket answers to (it ends on the
  network failure and `pruneFinished` forgets it; `shutDown` cancels it through the capability the
  table keeps);
- the listener actor bound to a free loopback port and stopped (`HttpServerTest >>
  testListenerActorServesUntilStopped`);
- the session's transcript subscription with the `Transcript` service, `diag.actors`,
  `diag.waitChains` and `server.stop` (`ToolSessionTest`);
- since M5 `diag.attempts` — an attempt held at a checkpoint listed with its fields and its process
  marked, the bound with the oldest transaction first, nothing of it under `lifecycle.*` — and the
  access edges of `diag.waitChains`: a task waiting in `awaitAt:put:` under a child's read-only
  borrow, and a transaction waiting at its retry point, each a known edge to the borrower, the cycle
  the borrower closes by waiting for the waiter answered first;
- and the shared regions under `lifecycle.regions` (ADR-019 J.9): one the session's task created,
  kept beside an owned region and described as its manager sees it, the grant listed while a scope's
  child borrows its subregion; one another process created, described as any holder sees it; the
  bound both kinds share; nothing of a transaction held over a shared region's objects; and
  `diag.grants` listing a read-only lease over a shared region's range with its holder;
- since M6 the families (ADR-020 N): a fork's transaction holding its collection's owner after the
  first member's establishment, `diag.attempts` answers the owner's attempt with its family and, one
  level deeper right after it, the second member complete with a candidate success and waiting on
  `turn`, marked by `diag.processes`. `diag.grants` lists the operation's transaction-local grant
  with its transaction's age, which `lifecycle.regions`, asked by the shared region's manager, does
  not list beside the fork's ordinary grant; and the tree order of synthetic records, nested
  families and a member whose parent is not listed among them;
- since M7 the inspector (ADR-021 D.3, `ToolSessionTest`):
  - `eval.evaluate`'s handle for a value with state only, `inspect.object` of a value with its
    descriptor and of an identity object, the navigation through its fields' handles, the four
    kinds;
  - `inspect.id` on request only and refused for a value, `inspect.release` with `notFound`
    afterwards, the bound of 64 with handles never reused;
  - another principal's object — the retained alias of a unit a keeper actor of
    `ToolSessionInspectFixture` took — `notReadable` with `OwnershipError` and none of its contents
    in a reply, a lent object `notReadable` with `AccessSuspended` while its borrow lasts, a shared
    region's object readable;
  - `retired` for an instance of a value class whose name was bound to a new version, and
    `diag.owner`'s record.

`StagedConformanceTest >> testToolsReachNoOtherProcessContext` (row `R-21.1-08`) asserts the
`notReadable` answers over a session of its own.

### The cancel, the callback's error and the development loop

Since slice WS-E8.4 `serve.rs` also checks, over real sockets:

- the cancel of another tab (`a_tab_cancels_another_tabs_long_evaluation_and_that_tab_reconnects`):
  the second WebSocket finds the first one's session in `diag.processes` — since slice WS-E9.0 its
  front process `session <n>` while its evaluator's turn runs a long loop —, is refused
  `ownConnection` for its own task and `notFound` for a pid no connection has, cancels the first,
  whose socket closes without an answer and whose evaluation leaves no turn behind, and a new
  WebSocket — the reconnect — evaluates at once;
- a callback's unhandled error on the Transcript
  (`an_unhandled_callback_error_reaches_the_transcript_not_standard_error`): the report arrives as a
  `transcript.output` event and not on standard error;
- and the development loop
  (`a_save_under_the_sources_directory_rewrites_the_class_file_for_build_and_verify`).

The development loop takes a scratch copy of `corpus/` with a fixture class declaring a `#variable`
type, `local`, `dynamic` and `once` class variables and an `#exportDescriber`, an image built from
it and served with `--sources-dir` on the copy.

The class's export reads back through the Tonel reader exactly as the file does, a save into it and
one into `ToolSessionEditFixture` rewrite each file to the expected bytes — the new chunk after the
last one, the header kept —, writes outside the directory and of other file names are refused, and
`manytalk build` and `manytalk verify` from the copy pass, the rebuilt image running both saved
methods.

In the image, `HttpServerTest >> testCancelsAConnectionThroughTheTable` cancels a real connection
task through the table, and `ToolSessionTest` checks `diag.collections`, the lease records' names,
the stack's shape, the cancel's refusals and the writes after a save and a removal with their
warnings.

`SourcesWriterTest` checks the writer's in-place edits over a recording file access (a method's
chunk added, replaced and removed, a method moved between a class file and an extension file, a
missing file rendered whole, a refused write reported, `fileWrite` refused inside a transaction and
without a grant).

### Class and package editing

Since slice WS-E8.2 `serve.rs` checks the class and package editing over real sockets under
`--sources-dir`
(`a_class_is_defined_versioned_and_removed_and_its_files_written_under_the_sources_directory`), on a
scratch copy of `corpus/`:

- a package defined and its `package.st` written;
- a value class defined with a method and its file written whole;
- the header with a field added classified descriptor-changing with a new version possible and
  refused in place with its classification;
- the new version made — version 2, a method of its own, the file rewritten —, `code.classes`
  listing version 2 bound and version 1 retired;
- a second class defined and removed with the warning naming its file;
- a watcher seeing the five change events in order;
- the files read back by the Rust Tonel reader, the class file as the image's own export reads, and
  `manytalk build` and `manytalk verify` from the copy passing, the rebuilt image running the new
  version.

In the image `ToolSessionTest` checks:

- `code.classify` of every kind and its refusals;
- a package and a value class defined with its methods;
- a header changed in place, refused with its classification and unchanged;
- a new version with the retired one listed, reached by its identity hash and read-only, its
  instances marked retired with their own descriptor;
- a class with subclasses refused a new version and a removal naming them;
- every refusal before effect, a removal leaving the class listed retired;
- a package defined, refused while it has a class and removed;
- the sources writer's files after every class and package change;
- `code.save`'s boundary-capture warnings, the generated method answered derived and refused;
- and the class and package kinds of `code.changed` in order.

### Durable sessions, the cuts and Level 0

Since slice WS-E9.0 (the administrator's decision D42) every connection's first frame is
`session.attached`, which `serve.rs` reads with the upgrade, and `serve.rs` checks durable sessions
over real sockets (`a_reload_reattaches_to_its_session_and_a_newer_tab_takes_it_over`):

- a new session's id, number and evaluator;
- a request answered at once while the session's evaluation runs;
- the socket closed and a new one presenting the id reattached — resumed, the evaluation running —,
  the evaluation's outcome pushed as `eval.completed` with its purpose, the inspector's handle still
  answered;
- a third socket presenting the id taking the session over, the second receiving `session.takenOver`
  and closed;
- the next evaluation cancelled through `server.cancelEvaluation` and answering
  `evaluationCancelled` while the session goes on;
- an unknown id starting a new session with an id of its own;
- neither the token nor the id on standard error.

In the image `ToolSessionTest` checks a durable session driven by the test, which plays the listener
(`testADurableSessionAnswersWhileItsEvaluationRuns`, `testAReloadReattachesWhileAnEvaluationRuns`,
`testADetachedSessionLivesForItsGracePeriodAndWhileItEvaluates`,
`testANewerConnectionTakesTheSessionOver`, `testACancelOfTheEvaluationLeavesTheSessionAndItsObjects`
and `testCancelsAnotherSessionsEvaluationThroughTheListener`).

`HttpServerTest` checks the listener's side
(`testAttachesAPresentedSessionAndStartsANewOneOtherwise`,
`testHandsACancelOfAnEvaluationToItsSession`, `testAnUpgradePresentsItsSessionOnlyWithTheToken` — a
wrong token is still `403`, whatever id is presented — and `testASessionRequestIsAValue`).

Since slice WS-E9.2 `ToolSessionTest` checks the cuts, the Workers column and restricted Level 0 in
the tools: `testAnswersTheWorkersAsCountsOnly`, `testCountsTheWorkersOfAParallelCollect` (under both
executors), `testListsTheActorsItsEvaluationsAnswerAndClosesAnIdleOne`,
`testClosesABusyActorWhoseTurnThenSettles`, `testListsADurableSessionsActorsAndTheTurnsTheyRun`,
`testPagesTheIndexedElements`, `testAnswersLevelZeroAsCountsOnly` (with `--level0` and without) and
`testCountsTheLevelZeroAttemptsApart`.

## Verifying in a real browser

`tools/browser_check.py` drives the page in headless Google Chrome through the DevTools protocol
(standard library only, macOS path to Chrome in the script):

```sh
target/release/manytalk serve --port 8788 > build/serve.log 2>&1 < /dev/null &
python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=…' build/first-light.png
python3 tools/browser_check.py --two-tabs 'http://127.0.0.1:8788/?token=…' build/two-tabs.png
python3 tools/browser_check.py --actor-cycle 'http://127.0.0.1:8788/?token=…' build/actor-cycle.png
python3 tools/browser_check.py --regions 'http://127.0.0.1:8788/?token=…' build/regions.png
python3 tools/browser_check.py --edit 'http://127.0.0.1:8788/?token=…' build/edit.png
python3 tools/browser_check.py --inspect 'http://127.0.0.1:8788/?token=…' build/inspect.png
python3 tools/browser_check.py --menus 'http://127.0.0.1:8788/?token=…' build/menus.png
python3 tools/browser_check.py --reload 'http://127.0.0.1:8788/?token=…' build/reload.png
python3 tools/browser_check.py --busy 'http://127.0.0.1:8788/?token=…' build/busy.png
python3 tools/browser_check.py --cancel-evaluation 'http://127.0.0.1:8788/?token=…' build/cancel-evaluation.png
python3 tools/browser_check.py --takeover 'http://127.0.0.1:8788/?token=…' build/takeover.png
python3 tools/browser_check.py --cancel 'http://127.0.0.1:8788/?token=…' build/cancel.png
python3 tools/browser_check.py --system 'http://127.0.0.1:8788/?token=…' build/system.png
python3 tools/browser_check.py --wait 'http://127.0.0.1:8788/?token=…' build/wait.png
python3 tools/browser_check.py --removing 'http://127.0.0.1:8788/?token=…' build/removing.png
python3 tools/browser_check.py --renaming 'http://127.0.0.1:8788/?token=…' build/renaming.png
kill %1
# the Workers column's leg wants the parallel executor (D43), the default; --parallel names it here:
target/release/manytalk serve --parallel --port 8789 > build/serve-parallel.log 2>&1 < /dev/null &
python3 tools/browser_check.py --workers 'http://127.0.0.1:8789/?token=…' build/workers.png
kill %1
# the attempts leg's Level 0 step wants restricted Level 0 (ADR-022 N.3); its other steps run
# under the flag too:
target/release/manytalk serve --level0 --port 8789 > build/serve-level0.log 2>&1 < /dev/null &
python3 tools/browser_check.py --attempts 'http://127.0.0.1:8789/?token=…' build/attempts.png
kill %1
# the disk leg wants a server granted a scratch sources directory holding a copy of
# ToolSessionEditFixture's file, named to the check as MT_DISK_DIR (browser_legs.py makes both;
# slice WS-MV5):
mkdir -p build/disk-sources/Web-Tools
cp corpus/Web-Tools/ToolSessionEditFixture.class.st build/disk-sources/Web-Tools/
target/release/manytalk serve --sources-dir build/disk-sources --port 8789 > build/serve-disk.log 2>&1 < /dev/null &
MT_DISK_DIR=build/disk-sources python3 tools/browser_check.py --disk 'http://127.0.0.1:8789/?token=…' build/disk.png
kill %1
# these two start servers of their own besides, one on the port of the server they are given:
MT_MANYTALK=target/release/manytalk MT_IMAGE=build/kernel.mtimage python3 tools/browser_check.py --restart 'http://127.0.0.1:8788/?token=…' build/restart.png
MT_MANYTALK=$PWD/target/release/manytalk python3 tools/browser_check.py --agent 'http://127.0.0.1:8788/?token=…' build/agent.png
python3 tools/browser_check.py --localhost 'http://127.0.0.1:8788/?token=…' build/localhost.png
```

Every mode waits, once the page reports connected, until every tool element is defined: the modules
load beside the WebSocket, each asset one request to the image's server, so a page can connect
before its last module has run. Chrome's DevTools port is 9333 unless `MT_DEVTOOLS_PORT` names
another; the check refuses to start while something listens there already — another check's browser
—, so that it never drives or closes a browser it did not start.

A doit that holds something open in a served image waits on the monotonic clock with yields (`[
SystemClock monotonicMillis < until ] whileTrue: [ Processor yield ]`): written while a sleep in a
served image could last until the server stopped, it works on either clock, and since WS-K3
`SystemClock sleepMillis:` would serve as well ([dated notes](#dated-notes)).

The protocol-level tests cannot see a page that connects but renders nothing: the transcript
component once shadowed the DOM's `append` with its own text method, so its output element was never
attached, and only this check caught it.

### The single-tab check

The single-tab check waits for the connection, records that the Browser is the selected menu item,
and then:

- switches to the Workspace view with a real click on the menu item, evaluates through the workspace
  component and through a real click on "Do it", waits for the transcript pane to show the output;
- opens the Processes view with real clicks on the menu item and on **Refresh** and checks the
  Actors section (the `Transcript`, `SystemChangeNotifier` and `web server` actors are listed, the
  wait chains list is there, and the totals line counts the reclaimed actors and names the capacity,
  M4 slice 0; `actors.ok`);
- clicks the Browser menu item, selects `Kernel-Numbers`, `Integer`, `arithmetic` and `+` through
  clicks on the list items and checks that the source pane shows the class definition and then the
  method source;
- since slice WS-MV3b opens the Approvals view with a real click on its menu item and checks that
  nothing waits — the list says so, the banner is hidden and the menu item has no count, since slice
  WS-MV7 no standing grant listed (`approvals.ok`; a plain `serve` asks no approval);
- collects console errors, exceptions and log entries, and saves a screenshot.

### The two-tab check

The two-tab check opens two tabs on the same server, starts a busy loop of a few seconds in the
first through the workspace without waiting for it, evaluates `6 * 7` in the second while the first
is still busy, and opens the Processes view in the second with real clicks on the menu item and on
**Refresh**.

It checks that both sessions' front processes (`session <n>`, one marked as this connection; since
slice WS-E9.0), the first tab's evaluation — the turn of its evaluator actor, with a **Cancel…** of
another session's evaluation — and the listener's `web server` turn are listed before the first
evaluation finishes; its summary's `two_tabs.ok` says whether every check held (observed 2026-10-17:
the second tab answered after 16 ms while the first took 3.4 s; observed again with the listener
actor on 2026-10-18: 57 ms against 3.6 s).

### The actor-cycle check

The actor-cycle check (`--actor-cycle`) evaluates in the workspace a doit that spawns two actors of
the test fixture `ActorTestRecorder` and starts the request cycle of F-34.3-114 between them
(§15.9.1), then refreshes the Processes view until `diag.waitChains` reports it, and checks that the
chain is marked a cycle and highlighted together with both actors' rows (`actor_cycle.ok`; the
screenshot shows the Actors section). The two actors stay deadlocked for the server's lifetime: run
it against a throw-away server only.

### The regions check

The regions check (`--regions`, ADR-018 K) opens two tabs. The first evaluates a doit answering a
region with a registered subregion and range and finds it under *lifecycle* in its own Regions view
(`build/regions-lifecycle.png`).

The view then renders synthetic answers — an allocation lease and a grant carrying fields the page
does not know by name — through its own refresh with the page's client stubbed for those two
operations, and the check finds every row and the unknown fields as columns.

Then the first tab starts a doit that lends a subregion exclusively to a scope's child (`fork:under:
(BorrowRequest exclusive: footprint)`), which holds the lease for three seconds, returns it and
lives three more, and the second tab finds the lease under *diagnostics* with its holder and the
scope with its owner (the screenshot), the lease gone while the scope lives, and both gone after the
answer.

Plans with borrow requests arrived with ADR-018's round 2 (WS-F3.6), under which the lending doit
answers `'lent and returned'` on both executors; an image before it refuses the doit (`refused:
InvalidCapture`), and the check says so (`regions.complete` false, `regions.lease.reason`) and
watches a plain scope whose child holds instead.

Since M5 the synthetic answers include a shared region its connection manages, lending one grant,
one it only holds and a region of a kind the page does not know, each found in its kind's group, and
a shared-region leg follows (ADR-019 J.9, `regions.shared`):

- the first tab evaluates a doit that creates a `SharedRegion`, allocates two objects into it,
  registers a subregion and a range and binds the region to a global `SharedRegionCheck<n>`, and
  finds it under *lifecycle* among the shared regions, apart from the owned one — managed, with its
  id and both registrations, nothing lent (`build/regions-shared.png`);
- the second tab evaluates the global and keeps the same region as any holder sees it, managed
  elsewhere, without id (`build/regions-shared-held.png`);
- then the first tab lends the subregion exclusively to a scope's child for four seconds, and the
  second tab finds the lease under *diagnostics* with its holder (`build/regions-shared-lease.png`).

The lending tab's session answers no request while its evaluation runs, so the doit itself takes the
session's lifecycle description of the region while the child holds — `ToolSession >>
regionsDescription` in the manager's task, which is what `lifecycle.regions` answers — and answers
it as JSON. The check finds the grant there with the holder pid the diagnostics showed, renders that
answer through the first tab's view, the grant row in the shared region's card
(`build/regions-shared-lent.png`), and refreshes for real once the lease has returned, nothing lent.

The global stays bound and shared regions do not retire in M5: a throw-away server. `regions.ok`
summarises the checks that ran.

### The attempts check

The attempts check (`--attempts`, ADR-019 N and I.4) opens two tabs too. The first starts a doit
that installs a `ScheduleScript` and runs a transaction, in a future named `attempt <n>`, whose body
writes a `SharedStorage` cell and arrives at a checkpoint the script holds until a second checkpoint
has been arrived at.

The second tab refreshes its Processes view until the attempt is listed under *Provisional attempts*
(badge *diagnostics*: parked on the checkpoint, no retry, one read, one buffered write) and its row
in the processes table is marked, the two connection tasks not, while `lifecycle.self` and
`lifecycle.regions` answer nothing of it (the screenshot). Then the second tab releases the hold
from its own workspace (`Checkpoint reach:` the second checkpoint), the first doit answers
`'committed 1'`, and the attempt and the mark are gone.

The view then renders synthetic answers through its own refresh — attempts in every state, one with
a field the page does not know by name, and a cycle through an access edge — and the check finds the
rows, the unknown field as a column, the totals line, the edges' sentences and the highlights.

Last, the first tab lends a `SharedStorage` read-only to a task scope's child named `holder <n>` and
runs, in a task named `waiter <n>`, a transaction whose `awaitAt:put:` the borrow suspends, so it
waits at its retry point; the holder is handed the waiter's observation and waits for it.

The second tab finds the waiter listed `retrying` on `access`, its access edge to the holder in a
chain marked a cycle and highlighted with both processes and the attempt
(`build/attempts-access.png`), and releases the doit through a checkpoint; the doit cancels the
waiter at its retry point and answers `'#cancelled, cell 0'`, and chain and attempt are gone. Each
doit gives up after a minute and releases its hold itself.

Since M6 a family leg follows (ADR-020 N.2, `attempts.families`): the view renders a synthetic tree
— a family with a head and a candidate member, both complete and provisional, a nested family under
a member, a re-executing member and one whose parent is not listed — and checks the rows' order,
depths, badges and the family rows (`attempts.families_rendering`).

Then the first tab runs a transaction whose collection lends each of its three members a fresh
`SharedStorage`, the third admitting a nested collection of its own, and is held after the first
member's establishment.

Under the server's speculation window (ADR-020 J.2; 16 by default) the later members have run ahead
as candidates by then — the doit's script holds the first member until the second has completed
(ADR-020 K.2's forced order; since slice WS-E8.3: unforced, a second member still running at the
first establishment was promoted to the head at its turn, J.3, and the leg failed on its mode
whenever the scheduler ran it late, in 8 of 12 runs measured), and the leg waits for that state, up
to 45 s, recording the reason when it does not come.

The second tab finds the owner's row, the family's row (three positions, one established, the
window, none left unstarted) and the members' rows indented under it — the second a *candidate*,
complete with a candidate success marked *provisional* and waiting on `turn`, the third a
*candidate* awaiting its turn at its nested admission, each one's transaction-local grant counted —,
the members marked in the processes table, their grants in `diag.grants` with their transaction's
age, nothing under `lifecycle.*` (`build/attempts-family.png`).

It releases the hold from its workspace (`'committed 60'`) and finds the family gone.

Under `--speculation-window 0` (M6a's serial readiness) the leg expects the second member as the
head and the third not started. `attempts.ok` summarises the checks, `attempts.complete` says
whether the access leg could be set up.

### The inspect check

The inspect check (`--inspect`, ADR-021 D.3, D.9; slice WS-E8.3) uses one tab; the Inspector is the
eighth menu item:

- a real click on **Inspect it** opens `3/4` there — kind value, its hash equal to its identity
  hash, its descriptor's line, its two fields, the owner section under *diagnostics* saying a value
  has no owner, no object ID — and **Observe ID** shows the refusal for a value;
- Ctrl-I opens an OrderedCollection — kind identity, its three fields, the internal Array's
  **Inspect** opening the Array and **Back** returning —, and Observe ID shows the numeric ID, the
  one `inspect.id` answers again;
- a collection a future allocated into a SharedRegion is readable, its owner the shared domain;
- a holder (`ToolSessionInspectFixture`) of the retained alias of a unit a keeper actor took lists
  that field as not readable from this session, and opening it shows the object not readable
  (`OwnershipError`, class Array), nothing of its state, Observe ID off, the owner an actor, while
  `inspect.object`, `inspect.fields` and `inspect.id` through the page's client answer `notReadable`
  and nothing of the unit reaches the page (`build/inspect-foreign.png`);
- Back to the holder and **Release** leave its handle `notFound`;
- and the view renders synthetic answers — a retired value with a nominal domain, fields the page
  does not know by name, a field not readable, an observed ID, an object not readable through
  `AccessSuspended` — with the page's client stubbed for the inspector's operations.

`inspect.ok` summarises; a console problem fails it. The keeper actor lives on: a throw-away server.

### The edit check

The edit check (`--edit`, ADR-021 D.1, D.4, D.9; slices WS-E8.1 and WS-E8.2) uses two tabs and real
clicks throughout.

**Packages.** New package… defines `BrowserCheck<n>` (its requirements prefilled), which the second
tab's list gains from its view's notice (the `code.changed` event before slice WS-MV2). Since slice
WS-K45 Edit package… opens the pane on its record, saves a requirement and a comment, shows the
manager's refusal of an unknown requirement, and compares a save over the second tab's change of the
comment (the compare view of kind `package`; Take theirs, Put mine back and the save over theirs).

Since slice WS-K45b it reads a clean pane again on the second tab's change, brings typed text back
after the package was left, and keeps the text of a stale save over a package the second tab removed
(Keep mine, Take theirs and Merge, a round each).

**A class and its divider.** New class… opens the package's header template, and a value class
`BrowserPoint<n>` with the field `x` and a comment is saved, which the second tab's list gains too.
The class pane's divider (slice WS-K9) is checked with the viewport 1000 pixels high so that every
move has room:

- a separator, horizontal, a tab stop controlling the header, its cursor `row-resize`, neither pane
  with a grip;
- a drag through input events puts the boundary where the pointer goes, the focus staying in the
  header;
- Shift+Tab from the comment reaches the divider, and Up, Enter, Enter again, End and Home move it,
  then a last drag — each move assessed: the header's and the comment's heights changed in opposite
  directions, the header where `divider_split` puts it, each pane within its minimum, the class bar
  where it was, the ARIA value following.

**Methods.**

- New method…'s template;
- Ctrl-I on `3/4` in the editor opening the Inspector;
- a method that does not compile marked at its line and column;
- a method saved into the protocol `accessing` and re-read through `code.source` with its epoch —
  the editor without a grip, 150 pixels taller in a window 150 pixels taller and back, the edit bar
  as high as before, right under it and as far from the window's bottom, and every text area's grip
  as the style sheet means it, the package pane's comment the only one with a grip;
- the second tab's protocols and selectors gaining it;
- a change saved from the second tab reloaded and marked "changed elsewhere" in the first.

**The method menu** (since slice WS-E9.1, `edit.references`):

- a method sending the saved method's selector from a block and a class-side method of it saved;
- a click on **Method ▾** showing the menu with its entries (Implementors and Senders, and since
  slice WS-E10.1 New method… and Remove method…, which the leg chooses there as it chooses New
  package…, New class…, Export as Tonel and the removals in the other menus) and the focus on the
  first;
- Implementors listing the instance side and the class side and a click on the class side's line
  browsing it;
- Down on the button, Down and Enter choosing Senders, which lists the sending method found through
  its block's literals, Enter in the list browsing it;
- then a right click on `PackageManager >> printOn:` opening the menu as the selector's context
  menu, Implementors answering a page of 100 with More, More the rest, a line of another package
  browsed there (`build/edit-references.png`) and Close.

**Several writers** (since slice WS-MV2, `edit.writers`; ADR-035 K.3):

- unsaved text in the first tab over the second tab's save opens the compare view — base, theirs and
  yours, who changed it named, the editor's text kept, the image theirs (`build/edit-compare.png`);
- Take theirs and Put mine back, Keep mine over another change with theirs left in view;
- a save refused stale (the view's registrations dropped, so that it hears nothing) opening the
  compare view and Merge saving the merge;
- a synthetic gap registering the view again, the Protocol field counting as unsaved text;
- a New method pane's text kept across a reload of its page and its save refused once the other tab
  made the method (the base absent);
- the gap — the first tab's connection closed while the second floods the class's protocols with 300
  added and removed methods and changes the method, its reconnection and its `changes.gap` comparing
  the unsaved text with the newer version;
- the Changes view listing the second tab's save with who made it and its difference, Follow opening
  the method the followed writer saves and, of a burst of three saves, the last;
- a workspace's registration (made by an evaluation) marking the method in the selectors list, the
  Processes view's Activity having heard the second tab's evaluation;
- and, since the slice's review, a new version of a class of the run's made by the second tab under
  unsaved text in a method of it compared and a removal of that class under a modified class pane
  compared, theirs removed.

**Derived methods, classification, versions and removals.**

- Remove method… taking the saved method from both tabs;
- the second tab opens `ClassSideFormsFixture class >> initializeDeclaredBindings`, shown derived
  and read-only, the method menu offered for it too;
- an instance of the class kept by the workspace's Inspect it;
- the class pane shown again with the divider's split kept (`edit.panes` summarises the panes);
- the class pane's header gains the field `y` and Save classifies it — descriptor-changing
  (`fields`), never applied, Create new version offered (`build/edit-classify.png`; the protocol's
  own refusal of the header change, with its classification, checked through the page's client);
- the page renders synthetic classifications of every kind through its own `renderClassification`,
  compared with the check's mirror of `classificationView`;
- Create new version makes version 2, listed beside version 1 marked retired
  (`build/edit-version.png`);
- the retired version opens read-only;
- `inspect.object` shows the two descriptor versions — the old instance retired with the field `x`,
  a new one with `x` and `y`, their nominal domains apart;
- Export as Tonel of the class and of the package (one file, the bound version's;
  `build/edit-export.png`);
- Remove class…, both versions then listed retired, and Remove package…, the package gone from both
  tabs.

`edit.ok` summarises and `edit.complete` is true (D.9's leg whole); a console problem fails it. An
instance and the retired classes stay: a throw-away server.

### The disk check

The disk check (`--disk`) needs a server with `--sources-dir` and the directory in `MT_DISK_DIR`; `tools/browser_legs.py` makes both. What it
does with a method, a package and a file that can't be written is in the tool's own text. Its last part (`header`; D274) changes two
files at once: one calls `ceiling` `limit`, the other leaves out a variable that has a value. The dialog asks for the one and then for the other (`asked`,
`<name>-question.png`; `values`). Both cancelled, by the button and by Escape, nothing is loaded and both stay listed (`cancel`). Yes and Cancel load the one
alone: its values are under the new name, and the method of the class below has it in the image and in its file (`yes`). Then Remove loads the
other (`removed`). A variable without values goes unasked (`unasked`), and No leads to the question about the values (`no`).

### The removing check

The removing check (`--removing`; D274) uses one tab and a class with three objects, one of them of a class below it. Both classes have a
method that uses the variable `limit`, and two objects have a value in it. Save without `limit` asks: the sentence, both methods with their
sources, Remove and Cancel, the focus on Cancel (`removing.asked`, the picture). Cancel, Escape and an edit of the header close it, and
the class and the header stay as they are (`cancel`, `escape`, `edited`). Remove with one method corrected is refused, the question
says what doesn't compile, and what was written stays (`refused`); with both it saves, and the status line says how many objects of each class
have lost the variable (`removed`). A variable that holds `nil` everywhere goes without a question (`unasked`), a new one says so
(`added`), and another order says that every value stays (`moved`).

Then comes what happens while the question is open (`meanwhile`), with another such class. What was written into a method is there after Escape and
after an edit of the header, and the question says so (`escape`, `edited`, `kept`). Each of the next steps presses Remove, which changes nothing:
nobody answers, and the question stays (`cut`); a third object has a value, and the question has the new number (`more`); `fee` was saved
by somebody else, and theirs stands beneath (`theirs`, `<name>-theirs.png`; `taken`); a new method uses the variable and is there too (`method`). At 400
pixels the field can be written in, and Ctrl-S there goes to Remove without pressing it (`narrow`, `<name>-narrow.png`). At last all three
methods are saved, the header has the focus (`saved`), and nothing is kept any more (`fresh`).

### The renaming check

The renaming check (`--renaming`; D274) writes `limit` in the place of `ceiling` in such a class. Save asks whether it is the new name, and names
the methods that get it (`renaming.asked`, the picture). Cancel changes nothing (`cancel`). Yes keeps the values, and both sources have the new name (`yes`).
No leads to the question about the values, with Cancel (`no_cancel`) and Remove (`no`). Two variables that go and three that come are one question
with a choice for each, and none is made beforehand: Save can't be pressed yet (`several`, `<name>-several.png`, and `several_cancel`). A name that
is chosen twice leaves the other variable open again (`several_twice`), which then is removed (`several_saved`). A method with an argument of the new name is shown with the reason, and saved corrected (`corrected`).

### The menus check

The menus check (`--menus`, slice WS-E10.1) uses one tab and a package of its own with three classes
— a shape and a class beside it under `IdentityObject`, a circle under the shape — and three
methods, two of the circle's in the protocol `geometry`, one naming the shape from its frame, and
one of the class beside naming it from a block.

**The menus.** Each list's ▾ button, a real click, shows its menu (role `menu`, the button's
`aria-haspopup` and `aria-expanded`) with its entries in order, each enabled exactly as the check's
mirror of the page's `menuEnabled` says for the selection, the focus on the first; a disabled entry
clicked leaves the menu open and the selection as it was; Escape closes it, the focus back on the
button.

Down on **Protocol ▾** opens it on its first entry, Up on **Class ▾** on its last, a letter moves to
the entry it begins, a click outside closes it, Shift+F10 on the classes list opens **Class ▾** at
the selected class and Escape gives the focus back to the list, and the right button on a protocol
selects it and opens its menu there.

**Find class…**, on the class side: the dialog in the page (`window.prompt` watched and never
called), `OC` typed listing `OrderedCollection` of `Kernel-Collections` (`build/menus-find.png`),
Down to it and Enter browsing it in its package with the side kept and the focus on the classes
list, a lowercase part of the circle's name finding it first.

**Hierarchy**: the rows the check's mirror of `classTree` gives for `code.classes`' answer —
`IdentityObject` greyed with its package and not selectable, the shape and the class beside under
it, the circle under the shape — with the class menu open over them (`build/menus-hierarchy.png`),
and a reload keeping the view and the selection.

**Class references** of the shape: the class beside's `shapes` and the circle's `area`
(`build/menus-references.png`), the same on the class side, a line browsing its method.

**New protocol…** on the class beside: the dialog's hint that Tonel stores no empty protocol,
`drafts` listed empty, selected and kept in `sessionStorage` (`build/menus-protocol.png`), New
method…'s template taking it and its Save making it the image's, no longer kept; an empty `scratch`
added with **Add** and removed by **Remove protocol…** at once, without a confirmation.

**Remove protocol…** of the circle's `geometry`: the confirmation naming its 2 methods, both gone;
of `ClassSideFormsFixture class`'s `class initialization`: refused before any removal, the refusal
in the status line and every method kept. `menus.ok` summarises; a console problem fails it; what
the leg made is removed again.

### The durable sessions' checks

Durable sessions (since slice WS-E9.0, the administrator's decision D42) have four legs, each with a
throw-away server of its own in the release gate; none of them reads or prints a session id
(`session_state` says whether the tab keeps one).

**The reload check** (`--reload`) selects Integer >> + in the browser, opens an OrderedCollection in
the Inspector, types two lines into the workspace and starts the second, an evaluation that holds
six seconds, and reloads the page while it runs: the session attaches again — resumed, the same
number and evaluator —, the workspace is busy with its text restored, the browser shows Integer >> +
again, the evaluation's answer appears in the workspace's status line afterwards and the workspace
reacts again, and the Inspector reopens the object under its handle (`reload.ok`).

**The busy check** (`--busy`) starts an evaluation that holds eight seconds and finds the workspace
busy — marked busy, its editor read-only, its buttons disabled, the element under the pointer the
workspace itself with the cursor `wait` —, a real click on Do it and typed text changing nothing,
the browser answering (a class shown), the processes view answering with the tab's own evaluation
listed and its Cancel…, the Inspector busy too, and the workspace reacting again with the answer
(`busy.ok`).

**The cancel check** (`--cancel-evaluation`) uses two tabs. The first:

- keeps an object in its Inspector and starts an evaluation that would hold two minutes, cancels it
  with a real click on Cancel… in its own Processes view (the confirmation accepted: "this tab's
  evaluation") — its workspace says the evaluation was cancelled and reacts, its session goes on,
  the object still inspectable, `3 + 4` answering 7 —,
- starts another, which the second tab's Processes view lists as session 1's evaluation and cancels
  — the first tab's workspace says so, its session goes on, `6 * 7` answering 42 —
- and finds no evaluation left listed (`cancel_evaluation.ok`).

**The takeover check** (`--takeover`) opens the page again from a tab with a user gesture
(`window.open`, which copies the tab's `sessionStorage` as Chrome's Duplicate tab does): the new tab
reattaches to the session with the workspace's text, the first shows its notice and stays taken
over, not reconnecting by itself, while the new tab answers; **Take it back** in the first tab takes
the session back, the new tab then taken over, and **New session** there gives it a session of its
own while the first keeps its (`takeover.ok`).

### The legs of slice WS-E9.2

Since slice WS-E9.2 (ADR-022 J row 9; the administrator's decision D43) two more legs, and one more
step of `--inspect`.

**The cancel check** (`--cancel`; the leg D37 cut from 0.1) uses two tabs: the first starts an
evaluation that would hold two minutes, and the second tab's Processes view lists the first's front
process, `session <n>`, with its **Cancel…**, clicks it (the confirmation accepted and read: "Cancel
session <n>?") — `server.cancelConnection` —: the first tab's session ends, its evaluation with it —
its workspace says so —, the tab reconnects to a new session, which answers `3 + 4` with 7, and the
second tab's session goes on and lists `session <n>` no more (`cancel.ok`).

**The workers check** (`--workers`) wants a server under the parallel executor (`manytalk serve
--parallel`; `tools/browser_legs.py` starts this leg's server so, `SERVER_OPTIONS`): the first tab
evaluates a `parallelCollect:` over one member fewer than the server's workers, each member naming
itself `workers check <i>` and busy for eight seconds. The second tab's Processes view is read until
one reading holds every check:

- the line "Workers: B of T busy" over the parallel executor;
- the **Workers** column after **Steps**;
- the evaluation's row (`session <n> evaluations`, waiting on its operation) counting as many
  workers as members run, its parts the members alone, its cell's title saying so;
- every running member listed with its name and steps and one worker of its own;
- and busy above the evaluation's count.

Then the screenshot; the evaluation answers (`workers.ok`; `workers.complete` false, with its note,
against a server under the reference executor).

**The inspect check's sixth step** pages the indexed elements of `(1 to: 150) asArray` — the first
page 1–64, **Next** 65–128, **Next** 129–150 (the end, Next off), **Previous** 65–128, each through
a real click — and opens the `OrderedCollection` at index 1 of `{ OrderedCollection new. 7 }`
through its **Inspect** (`inspect.elements`).

**The attempts check** (`--attempts`) gains a fifth step, `attempts.level0_rendering` (ADR-022 N.3):
the view renders stubbed `diag.attempts` and `diag.levelZero` answers of a session under `--level0`
— a transaction and two speculative attempts, the session's counts — and the check finds the badge
*Level 0* beside *diagnostics*, the line of the session's counts, the totals line with the
transaction and the two Level 0 attempts apart, and each attempt's row marked *Level 0* in the
**Kind** column with its method (`Class>>selector`) and slot, no field shown as unknown.

Then the same session without the flag: no badge, no line, the transaction alone; and since slice
WS-K12 a third stubbed session, under `broad`: its badge and the line opening "Broader Level 0
(serve --level0=broad):".

Its sixth step, `attempts.level0`, wants a server under Level 0 (`manytalk serve --level0`, or
`--level0=broad` since slice WS-K12; `tools/browser_legs.py` starts the attempts leg's server under
`--level0`, `SERVER_OPTIONS`, and every other step of the leg runs under the flag too). The first
tab starts a doit whose future, named `level0 <n>`, sends `Level0Fixture sumTo: 1000`, its attempt
held at its completion (`#level0Completed`, a `ScheduleScript` bound to the owner's name) until a
second checkpoint has been arrived at.

The second tab refreshes until the attempt is listed `issued` with its owner waiting on `level0`,
and finds its record — the owner's pid and name, the method's class and selector, its slot, the
counts 0 —, its row marked *Level 0*, the badge beside *diagnostics*, the session's counts (an
attempt issued, one live) and the totals line counting it, while `lifecycle.self` and
`lifecycle.regions` answer nothing of it (`build/attempts-level0.png`).

It releases the hold from its own workspace, the doit answers `'answered 500500'` and the record is
gone. Against a server without the flag the step is skipped with its reason and `attempts.complete`
is false.

### The wait check

The wait check (`--wait`; D243, D267) uses two tabs, real clicks and real keys. It begins without the box: the request
holds `source` and `purpose` alone, no answer tells of a wait, and the workspace shows the failure and nothing else. Then,
with **Wait at errors**:

- each choice: a number and a text typed in, the Inspector's object, restarts with no, one and two arguments, the message
  sent again, giving up, which ends in the same words as without the box; an entry that is refused beside its field,
  while the wait goes on and no control has moved;
- two waits in one evaluation, in the same place; **Print it** and **Inspect it**, the second across a reload, which shows
  the wait again, and both after another tab had the session and where the error came while the page was away;
- an evaluation that runs on after the choice, busy as ever; a connection that is lost during the wait, for a moment, for
  longer than the image waits, and together with the reply to a choice;
- somebody who types as the evaluation ends, or presses Return twice: the text in the editor stays, and so does the
  class editor in the Browser;
- the next key: Tab after a value leads to the button that sends it, Shift-Tab and Return after the end replace
  nothing and can be undone, Ctrl-D works on the status line, and a screen reader is given the end once;
- twenty waits, an error of 20,000 characters, markup in a program's texts, loans, a double click, an empty entry and an
  object that the session has dropped;
- the ends without a choice: the time, set to 2 seconds, seen in the Workspace, from another view and by a page whose
  workspace loads only after the end; and a cancel from the second tab;
- the missing method, written in the Browser while the evaluation waits, with what **Do it**, the Browser's own evaluation,
  the Inspector and the Regions view say meanwhile, and the notice that leads back;
- the keyboard alone: the box, the choices in their order, a value sent with Return, the focus on the status line;
- the look: at 1,280 and at 400 pixels every control within reach, nothing moving while the time runs, no request sent
  meanwhile, and four screenshots, light and dark (`build/wait-light-1280.png` and its like).

`wait.ok` summarises. The leg writes a method and changes the limit for a while: a throw-away server.

### The restart check

The restart check (`--restart`) has an evaluation running in the Workspace and a class typed in the Browser that was never
saved. It stops the server, sees that the page only waits, and starts another server on the same port. Then:

- the page says that ManyTalk was started again, and tries no further connection;
- the Workspace reacts again, its text can be selected, and its status line says that the evaluation ended with its server;
  the typed class is there, and **Save** says why it can't be saved;
- what ManyTalk did not print, such as a script, a foreign host or half an address, the old address and one of another port
  are each answered with what to do, leave the field empty and open nothing;
- the line that the new server printed opens a fresh page in a tab of its own, with a new session that evaluates and the
  Workspace's text, while the old page stays as it is.

### The localhost check

The localhost check (`--localhost`) opens the page at `http://localhost:<port>/`. It is at `127.0.0.1` before it connects:
the address bar holds that address with the token, and the page's only WebSocket goes there. A wrong token, or none, is
refused and led nowhere. Then another program takes `[::1]` at the same port. The page connects again and is loaded again,
and that program is asked nothing, though a browser does ask it first for `localhost`, which a second tab shows. Where
nothing can listen at `[::1]` this step is skipped, and the check says so on standard error and in its summary.

### The agent check

The agent check (`--agent`) makes a project in a temporary directory, serves it with `--mcp`, and works in it as a tab and,
over HTTP, as an agent. It reads every view for the name of the agent's workspace, *Claude, workspace \<n\>*: the row of its
process and of its running evaluation, a change, the mark of what it read, and a question for the user's approval; its handle
is in none of them, and the question says how long ago the other change was. A second server then serves the project
read-only: its page says who writes and what to do, also at a refused save, without a word of MCP, and, when the first server
has stopped, that it can save. Last, the page's words for each description that a writer gives of itself are compared with
the check's.

### The System check

The System check (`--system`, slice WS-E10.2) opens the System view with a real click on its menu
item and checks that the menu reaches it from the keyboard too (ArrowRight from the Inspector). It
reads five of the sections, each under the badge *diagnostics*:

- the options in effect (the executor, the seed, the copy threads in force, the compaction setting,
  the heap's ceiling with its MiB);
- the heap now (live, threshold and touched words with their MiB, the pauses in ms and their share
  in per cent);
- the count-up's steps as `diag.system` lists them;
- the counts — Level 0's part shown exactly under a Level 0 form;
- and the tunables' rows with their values in force.

**Collect garbage**, pressed for real, adds a collection and shows its pause and the heap before and
after; **Collect garbage, compacting** adds a compaction (under `--gc-compact never` the check finds
it disabled with its reason).

Then the tunables through their rows, each value typed and **Apply** clicked:

- the copy threads to 2 and back (where a seed must repeat, the row's reason and its Apply
  disabled), 0 refused with the page's error and the value in force unchanged;
- the compaction setting to `always` — `compactions` reporting it — and back to `auto`;
- and `never`, either accepted — the compacting button then disabled with its reason — and set back,
  or refused with the image's reason in the row.

The view settings — auto-refresh on, its interval 5 s, the count-up's section hidden — survive a
reload of the tab. Screenshots of the view (`build/system.png`) and of its tunables
(`build/system-tunables.png`); `system.ok` summarises the checks.

## The pictures

The pictures of [Web tools](../use/web-tools.md) lie in `docs/use/images/web-tools/`. They are taken from a headless Chrome
in its dark scheme at twice the resolution, of a small project with one package, `Bank`. Take one again when its tab has
changed what it shows, and say in its alternative text what it shows.

## Known limits

Of the browser, observed in a real browser session:

- its four lists are about ten rows tall, so long packages (`Kernel-Exceptions` had 25 classes then) need scrolling (2026-10-17);
- of the same day, that the binary selectors (`+`, `-`, `*`, …) carry no accessible name, does not hold any more: Chrome's
  accessibility tree names each as an option of the list (2027-01-01).

Of class editing (WS-E8.2):

- a class changes its package only by its header's `#package` key;
- a class defined together with methods, or a new version with methods of its own, is the protocol's (`code.defineClass`'s
  `methods`). The page defines a class and then adds its methods one by one.

Of the sources writer: it replaces files and deletes none, and it writes the browser's operations alone, never what an
evaluation compiled and installed ([writing the
sources](../understand/architecture/web-server-and-sessions.md#writing-the-sources)).

## Dated notes

- **Two tabs at once** (the exit criterion of ADR-011 I). 2026-10-17: the second tab answered after 16 ms while the first
  took 3.4 s (ADR-008's record). 2026-10-18, with the listener actor: 57 ms against 3.6 s.
- **Find class…** (WS-E10.1): a query takes about 55 ms over 585 classes in a release build. The names are read in place,
  character by character.
- **The family leg of the attempts check** (WS-E8.3): unforced, it failed in 8 of 12 runs measured, which is why its script
  holds the first member until the second has completed.
- **One process per tab, until WS-E9.0.** An evaluation ran inside the connection's task, so one that did not return held up
  every tool of its own tab, and no other tab. The administrator had noticed besides that the pids of the processes change
  from turn to turn, and decided D42: durable sessions of two processes.
- **Sleeping in a served image, until WS-K3.** `SystemClock sleepMillis:` was measured on the virtual clock of
  `manytalk test`, which advances only while no service operation is pending. A served image nearly always has one, so a
  sleep lasted until the server stopped (ADR-011's notes "WS-K3").
- **Grips, until WS-K9.** Every text area had a grip, and those of the panes that grow with the window resized nothing: a
  growing flex item's height is its share of the space, which the height that a grip sets does not change (ADR-021's notes of
  the slice). The class pane got its divider, and only the package pane's comment, a form field, kept a grip.
- **Buttons, until WS-E10.1.** New method…, Remove method… and the exports were buttons of the lists' tool bars; since then
  they are in the lists' menus.
- **A lease's region, since WS-A11.1.** Before it, a lease's record did not name the region that it covers.
- **The words live after a collection, since 0.4:** counted exactly by the parallel copy (ADR-032 C.3; WS-R1P.1).
- **The System view** was the administrator's request of 2026-11-19, and the choice of its two tunables, the copy threads and
  the compaction, is of the same day.
- **Completeness.** M7's tools were complete with the slices WS-E8.1 to WS-E8.4, M8's with WS-E9.0 to WS-E9.2 (ADR-022 J rows
  7 and 9, L.4, L.5). What the administrator had cut from 0.1 (D37, question 6) shipped with M8's release: `diag.workers`,
  `lifecycle.actors` with `lifecycle.closeActor`, `inspect.elements`, and the leg `--cancel` of `tools/browser_check.py`.

## Records

What came with which slice, and where it is decided. A later change stands in the same row.

| What | Slices | Decided in |
|---|---|---|
| The page, its token, the routes | M3; WS-MC3 (the `Host` and `Origin` rules, the MCP token), WS-MC3b (bodies, signals, token files), WS-MV3b (a socket's holder) | ADR-008; ADR-035 D.3; D134 |
| The listener actor, the transcript's fan-out | M3 | ADR-017 J, ADR-014 §5, ADR-011 H.5 |
| Durable sessions of two processes | WS-E9.0 | D42; ADR-008 as amended |
| The browser: methods | M7, WS-E8.1; WS-B6.3 (compiled in the image), WS-C8.1 (the one writer) | ADR-021 D.1, D.4, C.2, C.7; §28.3 |
| The browser: classes and packages | WS-E8.2; WS-K42, WS-K45 and WS-K45b (Edit package…), WS-K43 and WS-K44 (retired references, a class side that overrides) | ADR-021 C.3–C.7, D.1, D.2, D.6; D37 question 12; §28.6 |
| Implementors and Senders | WS-E9.1; WS-K90 (the `ifNil:` family inlined) | ADR-022 J row 7 |
| The lists' menus, Find class…, Class references, the hierarchy, protocols | WS-E10.1; WS-K43 (references to removed classes) | ADR-021 D |
| The class pane's divider | WS-K9 | ADR-021's notes |
| Several writers: the change stream, views that register, the compare view, Changes, Follow, the activity | WS-MV1, WS-MV2 | ADR-035 K.3; D140 |
| The Approvals view | WS-MV3b | ADR-035 K.4 item 6 as amended; D142 |
| Don't ask again, and the standing grants | WS-MV7, WS-MV8 | ADR-035 K.4; D144, D145, D146 |
| The workspace: warnings, the stack, Inspect it | slice A13; WS-E8.4; WS-E8.3 | ADR-021 D.5; D37 question 2 (no debugger) |
| One name for an agent's workspace, and a page after a new start of its server | after 0.11.0 | ADR-008's and ADR-035's notes of 2027-01-01 |
| Wait at errors | | D243, D267; ADR-035's notes on a waiting evaluation; §§5.5, 18 |
| A cancelled evaluation that does not end | WS-LIM | ADR-035's notes of the slice; §8.3 |
| The reports of errors on the Transcript | WS-E8.4 | ADR-021 D.5 |
| The Inspector | WS-E8.3; WS-E9.2 (indexed elements) | ADR-021 D.3; §§2.1, 2.5, 28.1, 28.2, 31 |
| Processes: actors, wait chains, stopping the server | M3 | ADR-017 J |
| Processes: collections, cancelling another tab's session | WS-E8.4; WS-E11 (by trigger and pause) | ADR-021 D.5, D.7, E.1; ADR-032 E |
| Processes: provisional attempts | M5; M6 (families) | ADR-019 N; ADR-020 N.2 |
| Processes: Workers, the session's actors, Level 0's attempts | WS-E9.2; WS-L1.2, WS-L2.1, WS-K12, WS-K13 (`--level0=broad`) | D43; ADR-021 D.7; ADR-022 J row 9, N.1, N.3; ADR-028 R.1, O.4; ADR-029 K row 10 |
| Processes: the local domain's columns | WS-Y4 | ADR-037; D193 |
| Regions | M4; M5 (shared regions); WS-A11.1 and WS-E8.4 (a lease's region) | ADR-018 K; ADR-019 J.9; ADR-021 D.7 |
| The System view | WS-E10.2; WS-E11 (triggers, pauses, the idle trigger, transactions, the JIT), WS-LS2 (low space), WS-Y4 (the young space), WS-M2 (the method cache) | ADR-032 B, D.4, D.5, E; ADR-034 B; ADR-036; ADR-037; D193 (6) |
| The sources writer | WS-E8.4; WS-MC5 (a file read back before it is written) | ADR-021 D.6, D.8 |
| Under a project | WS-AP1 | ADR-035 B.4, B.5; D119 |
| Files changed on disk, a second process | WS-MV5; WS-MV10 (taking writing over); WS-K45b (a file back at its base) | ADR-035 K.7, K.8; D140 |
| MCP workspaces, the endpoint at `/mcp` | WS-MC1a; WS-MC3, WS-MC3b | ADR-035 C.4, C.5, D.3 |
| Tests in the running image | WS-MC2; a failed assertion in a child | ADR-035 E.3; D245 |
