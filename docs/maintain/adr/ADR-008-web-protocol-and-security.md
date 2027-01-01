# ADR-008: Web protocol and security model

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended")
Date: 2026-10-17
Spec: §28.1 (logical reflection), §28.3 (code modification is a synchronisation boundary),
§28.6.1 (edit classification), §31 (diagnostics are not lifecycle APIs), §30 (external effects)

## Context

Images are headless and provide a web application for interaction (mission statement). The tools
must use the same logical reflection and diagnostics protocols as application code, and the
server is by design a remote-code-execution endpoint for whoever can reach it.

## Decision

- **Server in the corpus.** An HTTP/1.1 + WebSocket (RFC 6455) server written in ManyTalk
  (`corpus/Web-Server`) over `mt-net`'s byte primitives; one logical process per connection; the
  listener is owned by a process in stages 1–2 and becomes an actor in stage 3; sessions live in
  `SharedStorage` from stage 4. Rust serves bytes only.
  *Amended 2026-10-17 (ADR-011 H.5):* the M2 process model is accept-and-spawn — `netAccept` parks the
  server process (B.3); for each connection it spawns `Task execute: [ (ToolSession onHandle: h
  token: t queue: q) run ] snapshotting: #(h t q)`, where the socket handle crosses as a
  SmallInteger, the token as a `String` and the per-session transcript queue as a `SharedQueue`
  reference, so the session is built inside its task; the server records `handle -> (task,
  queue)` in a single-writer `SharedDictionary` and polls each task's `state` to drop finished
  sessions. Transcript output reaches the host device through `transcriptWrite` and comes back to
  the server task through `transcriptTake`, which fans it out to the sessions' queues — the
  in-image listener registry is not needed, and M3's Transcript actor replaces the device round
  trip. The processes tool exposes `diag.processes` (labelled diagnostics) and `lifecycle.self`
  (the session task's own `Future state` and name), never worker identity, record indices or
  another process's priority.*
  *Amended 2026-10-18 (M3, ADR-017 J, WS-E4):* the listener is an actor whose behaviour is the
  `HttpServer`: one turn is one serving slice (accept within 250 ms and spawn, forget finished
  tasks) ending with `serveNext` sent to the actor itself, so `#stop` is served between two
  slices; connection tasks stay `Task`s. The transcript fan-out is the `Transcript` service
  actor's: each session subscribes its own `SharedQueue`; `transcriptTake` and the device round
  trip are retired. A clean stop and the actor inspector join the protocol (implementation notes,
  M3, below).
  *Amendment (D42, slice WS-E9.0, 2026-10-29):* one logical process per connection becomes **two
  processes per tool session**, and a session outlives its connection. The connection task that
  upgrades a tab's first connection becomes the session's **front process** (`session <n>`): it
  serves the socket and every tool that does not read the session's objects — `code.*`, `diag.*`,
  `lifecycle.self`, the transcript, `session.*`, `server.*`, the reattach and the takeover —,
  answering while an evaluation runs. Its **evaluator actor** (`session <n> evaluations`, a
  `ToolEvaluator`) runs the evaluations and holds the inspector's objects and the kept regions in
  its domain: `eval.evaluate`, `inspect.*`, `diag.owner` and `lifecycle.regions` are forwarded to it
  as the request's text, one actor request each, and its turns answer the reply's JSON text, so
  nothing of the session's objects crosses to the front process; a request for the evaluator waits
  for the evaluation before it. A later connection presenting the session's id is handed to the
  front process by the listener actor; a detached session lives for a grace period (a minute) and
  while an evaluation of it runs. The notes "M8, durable tool sessions" below.
- **Binding and authentication.** Bind `127.0.0.1` on a configurable port (default 8765). A
  per-launch random session token (16 bytes of entropy, hex) is printed to the console once, as
  the URL `http://127.0.0.1:PORT/?token=…`; the tool page itself is served only with that query
  parameter (so the page is not reachable without the token, and a reload keeps working because
  the query stays in the address bar), the static assets under `/web/` are public, and the page
  keeps the token in the tab's `sessionStorage` and presents it as `?token=` on the WebSocket
  upgrade, which is checked before any other upgrade validation (403 before 400). After that the
  connection is authenticated for its lifetime. No token, no service. No TLS in the baseline:
  the server binds the loopback address only, and no command, option or primitive can make it
  bind another (accepted 2026-10-18). The `allow_remote` switch the first draft described
  survived only as an internal parameter of `mt-net`'s listen operation that no caller passed;
  it was removed on 2026-10-18 at the administrator's request, so `mt-net` refuses every address
  other than loopback unconditionally (SECURITY.md); remote use returns with the TLS question below.
  (Amended 2026-12-24: `serve` and `mcp` bind loopback alone, as ever. `run`
  may be granted other addresses, whose connections carry no plain byte: the last amendment.)
  (Amended 2026-10-17: the original text carried the token in the URL fragment, which the server
  never sees; moving it to the query lets the server gate the page as well.)
  *Amendment (D42, slice WS-E9.0, 2026-10-29):* besides the token, every tool session has an
  **id** — 16 bytes of operating-system entropy as a `SessionToken`, as the token, compared in
  constant time, never printed, logged or shown —, which the server sends in the first frame of
  each connection (`session.attached`), the page keeps in the tab's `sessionStorage` and presents
  as the `session` query parameter of the upgrade. It is checked only after the token (`403`
  whatever id an upgrade without the right token presents) and grants reattaching to its one
  session, nothing the token does not: a known id reattaches the new socket to its live session — a
  reload keeps the session, its running evaluation and its objects —, a missing, unknown or
  retired id starts a new session, and a socket presenting the id of a session that has a socket
  takes it over, the older one told so (`session.takenOver`) and closed, its page not reconnecting
  by itself. The id lives as long as its session: until its grace period after the last connection
  closed has passed with no evaluation running, until `server.cancelConnection` ends the session, or
  until the server stops. `SECURITY.md` has the paragraph.
- **Protocol.** One WebSocket per browser tab. Requests `{ "id": n, "op": "ns.name", "args":
  {...} }`; replies `{ "id": n, "result": ... }` or `{ "id": n, "error": { "tag": ..., "text":
  ... } }`; server push `{ "event": "ns.name", "data": ... }`. Namespaces separate logical from
  diagnostic operations: `eval.*`, `code.*` (browsing and editing through the §28.3 protocol),
  `lifecycle.*` (processes, actors, regions as the logical lifecycle APIs expose them) versus
  `diag.*` (workers, attempts, grants, ledger, actors and wait chains — labelled diagnostics in
  the UI); `server.*` (since M3: `server.stop`) controls the server itself.
  *Amendment (slice WS-E9.2, 2026-10-30; ADR-022 J row 9, the administrator's decision D43):* the
  namespaces gain the names D37 cut from 0.1 — `diag.workers` (the executor's workers by pool,
  counts only: busy, running a speculative attempt, polling, asleep), `lifecycle.actors` (the actors
  the session holds a handle for as their holders see them, each one row with its current turn's
  pid) with `lifecycle.closeActor { ref }` (§15.7's authorized termination request, through a
  control the session's process is the principal of) and `inspect.elements { ref, from, limit }`
  (an object's indexed elements a page at a time) —, and `diag.processes`' rows gain `workers` and
  `workerParts`: the workers running a process, its speculative attempts and the members of its
  structured operations. The slice also builds ADR-022 N.3's half (the amendment below):
  `diag.levelZero`, the session's Level 0 mode and counts, and restricted Level 0's live speculative
  attempts in `diag.attempts` beside the transactions (`kind` `level0`, the method's `class` and
  `selector`, the `slot`; counted apart), shown under the badge *Level 0*. No operation grants
  anything new: the counts name no worker, an attempt's record names its method and never its
  value, and `lifecycle.closeActor` closes only what the asking process could close itself.
  *Amendment (D42, slice WS-E9.0, 2026-10-29):* the protocol gains three pushes — `session.attached
  { session, number, resumed, evaluating, evaluator, graceMillis }`, the first frame on every
  connection; `session.takenOver { number }`, the last frame of a connection a newer one took over;
  `eval.completed { result | error, purpose }`, the outcome of an evaluation an earlier connection
  of the session started — and two server controls: `server.evaluations` (the sessions' running
  evaluations, for the Processes view's **Cancel…**) and `server.cancelEvaluation { pid }`, which
  cancels one evaluation alone — this session's through the request it made, another session's
  through the listener actor, which hands that session the cancel —, the evaluation's reply then
  the new error tag `evaluationCancelled`. `eval.evaluate` takes an optional `purpose`, which the
  session hands back with an `eval.completed`. The workspace answers no input while an evaluation
  of its session runs (the busy cursor; no Cancel there, the administrator's change to the
  proposal).
  *Amendment (D243, D267, 2026-12-31):* `eval.evaluate` takes `waitAtError`, with which it answers
  `{ waiting }` at an error that leaves a choice, and `eval.choose { number, choice, restart?, sources?,
  handles? }` says how the evaluation goes on. `session.attached` carries `waiting` and the evaluation's
  `purpose` while one waits, the push `eval.waiting { waiting, purpose }` tells a page that came later,
  and two error tags are new,
  `evaluationWaiting` and `evaluationNotWaiting`; every error answered while an evaluation waits carries
  `waiting` too. Only the session that evaluates can choose, and what
  it sends is read as a literal or a handle and never evaluated (ADR-035's notes on it).
- **Assets.** Vanilla HTML, CSS and ES modules; custom elements `<mt-transcript>`,
  `<mt-workspace>`, `<mt-browser>`, `<mt-inspector>`, `<mt-processes>`, `<mt-debugger>`. No
  build step and no external CDN; a strict `Content-Security-Policy` (`default-src 'self';
  connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none'`, plus
  `frame-ancestors 'none'` in the header — the explicit `connect-src` exists because some browsers
  do not count `ws:` under `'self'`), `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`
  and `Referrer-Policy: no-referrer` on tool pages. No shadow DOM, since the CSP forbids inline
  styles.
  Assets are embedded into the image as `ByteArray` values by `mt-boot`; `manytalk serve
  --assets-dir web/` serves from disk during development.
- **Editing.** Method saves go through the ordinary synchronised code-modification protocol;
  class-header edits are classified per §28.6.1 and refused or routed to the new-version workflow.
  Edit/restart in the debugger (later) requires a `DebugAuthority` capability present only in
  development images.

## Consequences

- `SECURITY.md` documents the threat model: loopback only, token, RCE by design.
- The web server is the first real actor and shared-storage user in the corpus.
- No Node toolchain is ever required to build or run the tools.

## Status of the M1 implementation (2026-10-17)

`mt-net` provides the blocking-service pool and primitive table (`netListen`, `netLocalPort`,
`netAccept`, `netRead`, `netWrite`, `netShutdown`, `netClose`, `clockMonotonicMillis`,
`clockWallMillis`, `clockSleepMillis`, `entropyBytes`, `fileRead`); `corpus/Web-Server`
implements HTTP/1.1, RFC 6455 WebSockets, SHA-1, Base64 and JSON in ManyTalk with RFC test
vectors; `corpus/Web-Tools` implements `ToolSession` with the ops `eval.evaluate`,
`transcript.subscribe`/`unsubscribe` and `session.ping`; `web/` holds `<mt-transcript>` and
`<mt-workspace>`, embedded into `corpus/Web-Assets` by `web/embed.py`. `manytalk serve` starts
the server and the browser transcript shows evaluation output (first light of the tools,
2026-10-17). The user guide is `docs/use/web-tools.md`.

## Implementation notes (M1, 2026-10-17)

What landed with `manytalk serve` (work stream E2), and the interim it records:

- **The command.** `manytalk serve [--image <image>] [--port <n>] [--assets-dir <dir>]`
  (`crates/manytalk/src/serve.rs`) opens or builds the image, compiles
  `WebTools serverOn: <port> assetsDir: <dir>` as a doit, runs it in a fresh process, sends
  `start` and `url` to the server inside that process (the server's oop is pinned across the
  sends, `Interpreter::pinned`), prints `serving http://127.0.0.1:<port>/?token=<token>` and a
  hint to standard output, and re-arms the process with `run`, driven without a step budget
  (`Session::run_unbounded`). Nothing about connections or sessions lives in Rust; Rust serves
  no bytes beyond the socket primitives. Ctrl-C ends the process (std has no signal API, and
  there is nothing to flush: the image on disk is untouched). Transcript output is not echoed
  and not buffered while serving (`HostSettings::discard_transcript`): the browser sessions
  receive it through `Transcript addListener:`.
- **Process model (interim).** The interpreter has one logical process at a time and no
  scheduler, so `HttpServer run` is one cooperative process: it polls the listener with a short
  timeout (`pollTimeoutMillis`, 10 ms, while connections are open; `acceptTimeoutMillis`, 1 s,
  otherwise), keeps a table of `ServerConnection`s (socket, time of acceptance, session) and
  gives each one a turn when `NetSocket>>poll:` reports input: a connection without a session is
  served its one request (`handleConnection:`), an upgraded connection's session is stepped one
  message (`ToolSession>>step`); a connection silent for `headTimeoutMillis` (10 s) is dropped,
  and a WebSocket frame whose remainder stalls longer than `frameTimeoutMillis` (10 s) ends its
  connection. Several tabs and reloads work; evaluations run one at a time in the server's
  process, and one that does not return blocks the server. The `onWebSocket:` block now answers
  a session object (`step`, `close`) instead of running the connection to completion; `ToolSession
  run` remains the loop a `Task` per connection will run in M2, and `EchoSession` is the test
  session. This replaces the earlier "one connection to completion" interim; the design of the
  Decision (one logical process per connection, listener and sessions as actors, sessions in
  `SharedStorage`) is unchanged and arrives with M2–M4 (the M2 step is the accept-and-spawn
  model of ADR-011 H.5, see the amendment of the Decision).
- **Token on the page.** The URL carries `?token=` (see the amended Decision); `GET /` and
  `/index.html` answer 403 without it; `/web/*` is public. `SessionToken>>urlForPort:` is the one
  method that spells the token out; `HttpServer>>url` answers it and the CLI prints it.
- **`fileRead` and `--assets-dir`.** The open question of a file-read primitive is resolved:
  `mt_net::Operation::ReadFile` (`fileRead`, external effect, at most 16 MiB) is in the
  primitive tables of `mt-net` and `mt-interp`, documented in `corpus/Web-Server/PRIMITIVES.md`,
  wrapped by `SystemFile class >> read:`. Which paths an image may read is the host's policy: the
  CLI refuses every read unless `--assets-dir` was given and then serves files inside that
  canonical directory only (`HostSettings::file_root`, `resolve_under`). `HttpServer>>assetAt:`
  maps request paths to file names through the generated `WebAssets fileNameFor:`, so only the
  asset table's paths are ever read, on every request — edits to `web/` show on reload without a
  rebuild. `mt-boot` embedding (web/EMBED.md) remains future work.
- **Tests.** `HttpServerTest` covers the token-gated page, public assets, the connection table,
  stepping an upgraded session, dropping silent connections and shutdown over `MemorySocket`s;
  `crates/manytalk/tests/serve.rs` starts the binary with `--port 0`, parses the printed URL,
  checks 403/200/404 with `std::net::TcpStream`, performs the RFC 6455 handshake and the
  `transcript.subscribe` / `eval.evaluate` / `session.ping` / close exchange (the `3 + 4` reply
  contains `7`, the `Transcript show: 'hi'` event arrives before it), opens a second tab while
  the first is connected, checks that standard output holds nothing but the URL and the hint,
  and serves a modified `style.css` from `--assets-dir`.

## Implementation notes (view-only browser, 2026-10-17)

The read half of `<mt-browser>` landed after M1 closed (work stream E3), with the administrator's
decision of 2026-10-17 to build it in the corpus over logical reflection (§28.1) rather than as
a stand-alone file viewer:

- **Operations.** `ToolSession` dispatches the read-only `code.*` operations `code.packages`,
  `code.classes`, `code.class`, `code.protocols` and `code.source` (shapes in
  `docs/use/web-tools.md`), answering `notFound` for an unknown package, class or selector and
  `badRequest` for a missing or mistyped argument. They are built on corpus reflection only:
  `Smalltalk allClasses` / `allClassesDo:` (`Object withAllSubclasses`, so classes declared at
  run time, which no global names, are included under `(unpackaged)`), `ClassDescription >>
  package`, `Behavior >> protocols` / `selectorsInProtocol:` (grouping by `CompiledMethod >>
  category`, `as yet unclassified` for `nil`), `CompiledMethod >> sourceCode` / `primitiveName`,
  `ValueObject class >> valueDescriptor` and `ExceptionEscapeSchema class >> for:`. No editing:
  nothing is compiled or installed, and the editing half (method saves through §28.3,
  class-header edits classified per §28.6.1) remains in milestone M7.
- **Page.** `index.html` gained a main menu (`<nav class="mt-menu" role="tablist">`, page glue in
  `app.js`) with the items Browser (first, selected when the page opens), Workspace (workspace
  and transcript side by side) and Transcript (full width); the selection is kept per tab in
  `sessionStorage` and the menu is keyboard operable as a tablist. `web/mt-browser.js` is the
  fourth module (light DOM, no inline style, no DOM method names on the element); it is routed
  as `/web/mt-browser.js` through `web/embed.py`, so the public asset table has seven paths
  for six files.
- **Prerequisites that landed with it.** Method protocols in the image (ADR-005 bytecode
  version 2: the `CATEGORY` slot), the primitives `behaviorPackage`, `methodCategory`,
  `methodSource`, `methodPrimitiveName`, the implementation of the documented `escapeSchemaFor`,
  pragma argument arrays lowered read-only so `CompiledMethod >> pragmas` is usable from the
  corpus, and `Collection >> sorted:` / `sorted` (a pure merge sort answering a new Array).
- **Verification.** `ToolSessionTest` covers every operation over a `RecordingConnection`
  (happy path and `notFound`), `crates/manytalk/tests/serve.rs` performs one `code.source` and
  one `notFound` round trip over a real socket, and `tools/browser_check.py` drives the menu and
  the browser down to a method source in headless Chrome.

## Implementation notes (M2, one task per connection, 2026-10-17)

The accept-and-spawn model of the amended Decision (ADR-011 H.5) landed with work stream E of
M2; where the code departs from H.5, the departure and its reason:

- **The acceptor and the task.** `HttpServer run` is the acceptor (its process is named `web
  server`): one turn accepts with a short timeout (`netAccept` parks it, ADR-011 B.3), spawns
  `Task execute: [ (ConnectionTask onHandle: h token: t assetsDir: a queueReference: q
  controlReference: c sessionClass: s) run ]` with the six method arguments as the only
  imports (immutable bindings holding a SmallInteger, two Strings or nil, two
  `SharedReference`s and a class — never `self`, a block or a socket object), fans the
  transcript out and forgets finished tasks. The task body is `ConnectionTask` in `Web-Server`
  rather than `ToolSession` itself: the HTTP phase (head wait, routing, upgrade) is the
  server's, the session class is a parameter (`HttpServer sessionClass:` replaces the M1
  `onWebSocket:` block, which could not cross a boundary), and `ToolSession run` is the loop the
  task runs after the upgrade. Routing moved from `HttpServer` into `HttpRequestHandler`, which
  the acceptor's tests and every task share; the task builds its own handler from the token
  text (`SessionToken withText:`), so the acceptor shares no object with a connection.
- **Waits are polls.** A session waits for its next message with `hasInput:` — a `netRead`
  of one poll slice (20 ms) that parks the task — and serves its transcript queue between
  polls; the head wait of a fresh connection is the same poll up to the ten-second head
  timeout. The alternative, a read with no timeout, would hold a thread of the blocking-service
  pool per idle connection (`mt-net` has no readiness primitive; ADR-007 forbids the
  dependency a `poll(2)`/kqueue loop would need), and the server could not wake a parked task
  for transcript text anyway. The pool has four threads (`manytalk`'s `POOL_THREADS`); every
  operation is short, so more waiters than threads queue for at most a slice each.
- **Transcript fan-out** is as H.5 wrote it — `transcriptWrite` to the host device,
  `transcriptTake` (new, `TranscriptStream >> privateTake`, external input; the CLI device
  keeps at most 1 MiB untaken) once per acceptor turn, one `SharedQueue` per connection fed by
  the acceptor and drained by the session — with two details: the session's subscription is a
  cell of a second, two-cell `SharedStorage` per connection (cell 1 the state `#request` /
  `#session`, cell 2 the subscription), written by the task and read by the acceptor, so the
  acceptor offers text to subscribed sessions only; and a full queue drops the piece for that
  session (`ServerConnection >> offerTranscript:` never waits — the acceptor must not block on
  a session that is evaluating). The event therefore follows the evaluation's reply instead of
  preceding it as in M1 (the listener ran synchronously in the writing process); the Rust test
  and the browser check accept either order.
- **The connection table stays process-owned.** H.5 recorded `handle -> (task, queue)` in a
  single-writer `SharedDictionary`, but a `Task` is owner-bound and rejected by shared storage
  (ADR-011 C.5), and only the acceptor reads the table; it is an `OrderedCollection` of
  `ServerConnection` records (handle, task, queue, control reference). `pruneFinished` reads
  each task's observation state and reports a failed task on the Transcript; `shutDown` cancels
  every task (ADR-011 B.4) and closes the listener.
- **The processes tool.** `diag.processes` answers `RuntimeDiagnostics processes` and
  `ledgerCounts` as `{ processes, ledger }`; `lifecycle.self` answers the session's own name and
  priority (H.10). `<mt-processes>` labels the two kinds *lifecycle* and *diagnostics*, marks
  this connection's row, refreshes on demand or every second, and hides `terminal` rows by
  default: the scheduler keeps a settled process in its slot (ADR-011 A.1), so every served
  asset request leaves one, and a long-running server accumulates them (an open point for the
  scheduler: releasing a child's slot after settlement, since the handle carries the outcome).
  *Since M2's close (2026-10-18):* the scheduler forgets a settled child (ADR-011 A.2), so served
  requests no longer accumulate, and every row also carries the process's pool (`pool`, §6.6;
  `default`, or `secondary` under `--secondary-pool N`), at the administrator's request.
- **Verification.** `HttpServerTest` (16 tests: routing, whole connections, the
  `ConnectionTask` over a `MemorySocket`, a real `Task` spawned for a handle no socket answers
  to, the device's take protocol, the fan-out records), `ToolSessionTest` (the fan-out driven
  step by step, `diag.processes`, `lifecycle.self`), `crates/manytalk/tests/serve.rs` (the
  event and the reply in either order; two tabs at once with `diag.processes` listing both
  connection tasks) and `tools/browser_check.py --two-tabs` (the exit criterion of ADR-011 I:
  observed 2026-10-17, the second tab answered after 16 ms while the first tab's evaluation
  took 3.4 s, both tasks listed, `two_tabs.ok` true).

## Implementation notes (M3, the listener actor and the clean stop, WS-E4, 2026-10-18)

ADR-017 J assigned the web server's part of M3 to work stream E4: the listener as an actor, the
clean stop this record's open question asked for, the actor inspector, and the transcript
fan-out through the `Transcript` service. What landed, with the decisions the stream had to make:

- **The listener actor.** `manytalk serve` evaluates `WebTools spawnListenerOn:assetsDir:` in a
  process of its own: the process binds the port — so a port in use fails the command with the
  `NetError` at once — and `HttpServer >> spawnListener` hands the bound listener's handle to a
  new actor named `web server`, whose init turn rebuilds the server from an `HttpListenerSpec`
  (handle, port, token text, assets directory, session class: values only, as ADR-017 E.1 asks of
  spawn arguments). The doit answers `{ reference. url }`; the CLI prints the URL and keeps the
  reference pinned. Every later turn is `serveNext`: one `serveOnce` (accept within
  `acceptTimeoutMillis`, now 250 ms; prune) and the continuation `Actor current send:
  #serveNext`. A slice's `Error` is reported on the Transcript and the chain goes on; a turn that
  ends otherwise would break the chain, and the CLI then exits 1 ("the listener actor stopped
  serving"). Each slice runs in a fresh process named `web server`, which is what the processes
  tool shows instead of the M2 acceptor.
- **The connection table across turns.** A `Task` is owner-bound to the process that created it
  (ADR-011 C.5) — `observation`, `cancel` and `cancellation` are its principal's — and every turn
  is a fresh process (§13.2), so a table of `Task`s would be unusable from the next slice on. The
  record (`ServerConnection`) keeps the task's observation `Future` (isPending, awaitOutcome) and a
  `CancellationCapability` (a bearer capability, §8.11.4) obtained in the spawning turn; the M2
  queue and subscription cell are gone (the control storage has one cell, the state).
- **The clean stop (this record's open question, answered).** `#stop` is a message to the listener
  actor: `stop` marks the server stopped and runs `shutDown` (cancels every connection task through
  its capability, closes the listener); the `serveNext` already queued behind it then closes the
  actor (`Actor currentControl close`). ADR-017 J has `stop` close the actor itself; closing in the
  continuation instead leaves nothing queued to discard, so a clean stop produces no `#discarded`
  report (§15.7 step 5) — the actor still stops itself and closes last (open question 7). The CLI
  drives the executor in slices of 100 ms (`Executor::run_all_until`), and between two slices
  reads the listener's state from the ledger and a flag its standard-input watcher thread sets;
  it sends `#stop` with `Executor::send_to_actor`, and once the actor has terminated it lets the
  cancelled tasks settle (at most 5 s), drains the `Transcript` service and exits 0 with
  `manytalk serve: stopped` on standard error. Ctrl-C still ends the process at once.
- **Which standard input stops the server (decided here).** Watched: a **terminal** (a line `stop`,
  or Ctrl-D), a **pipe or a socket** (a line `stop`, or the end of the input: the supervising
  program closed it or exited). Not watched: `/dev/null`, any other character device, a regular
  file, no standard input — `nohup manytalk serve … &` started from a script or a non-interactive
  shell (Claude Code's included) gets `/dev/null` and keeps serving, as before. The kind is read
  with the standard library only (`IsTerminal`; the unix file type of a duplicate of descriptor 0:
  `is_fifo`, `is_socket`; ADR-007). A background job of an interactive shell has the terminal as
  its input, and reading it from the background would stop the whole process (`SIGTTIN`); std
  cannot tell foreground from background, so the documented way is to start such a job with
  `< /dev/null` (`docs/learn/getting-started.md`, `docs/use/web-tools.md`). No flag was added: the
  redirection says it. The hint under the URL names the stop that applies (`type stop (or press
  Ctrl-D) …`, `send a line stop (or close standard input) …`, or `press Ctrl-C to stop`).
- **`server.stop`** (namespace `server.*`, new): authenticated like every operation — the
  WebSocket was opened with the token — and therefore available to whoever may evaluate. The
  session answers `true` first and then sends `#stop` to the listener's reference, which the
  connection task received among its imports (an `ActorReference` is a protocol object) and handed
  to the session (`listener:`, replacing M2's `transcriptQueue:control:` in the session protocol);
  the reply goes out before the stop cancels this very task. Without a listener (a test's session)
  it answers the error tag `unavailable`. The page offers it as **Stop server…** in the processes
  tool, after a confirmation.
- **The actor inspector.** `diag.actors` and `diag.waitChains` answer `RuntimeDiagnostics actors`
  and `waitChains` (ADR-017 F) as JSON (`docs/use/web-tools.md`); the processes tool's new **Actors**
  section shows the table and the chains, and highlights a chain whose `cycle` is true and the
  rows of the actors on it. Labelled diagnostics: counts and pids, never actor contents (§31.1).
  Both answers are bounded — `{ total, terminated, actors }` and `{ total, cycles, chains }` with
  at most `limit` records (default 50, at most 1000), the live actors and the cycles first —
  because a session's actor records are never freed (ADR-017 open question 4) and the session's
  task renders every answer as JSON: unbounded, a few hundred actors made each refresh cost
  seconds of interpretation. *Since M4 slice 0 (ADR-017 amendment "freeing actor records"):* a
  terminated actor's record is reclaimed once nothing refers to it, so the table holds the actors
  that exist — at most `--ledger-actors` at once —, and `diag.actors` adds `reclaimed` (the records
  reclaimed so far, counted, not listed) and `capacity`; the bound stays, since a session may hold
  thousands of idle actors.
- **Transcript: `transcriptTake` retired (decided here).** Each session subscribes its own
  `SharedQueue` with the `Transcript` service (`Transcript subscribe: queue reference`), which
  offers every piece of output without waiting; the M2 path — the device keeping the text, the
  acceptor taking it once per turn and feeding per-connection queues — has no taker left. Host-side
  output (text the runtime writes to the device without the service) is only the runtime's
  fallback line for an actor without any reporter: since the service is the default reporter that
  is the service itself or an actor spawned before it in the boot phase, too little to keep a take
  protocol for. So the primitive `transcriptTake`, `TranscriptStream >> privateTake`,
  `Host::transcript_take` and the CLI's 1 MiB take buffer are removed; the device is a sink —
  standard output for `run`, the transcript section for `test`, nothing for `serve`.
- **Verification.** `HttpServerTest` (the listener actor on a free loopback port: served in turns
  under its name, `#stop` between slices, terminated, no failure; the table's observation and
  capability), `ToolSessionTest` (the session's subscription, `diag.actors`, `diag.waitChains`,
  `server.stop` with a stand-in listener and without one), `crates/manytalk/tests/serve.rs` (a
  `stop` line and the end of a piped standard input, `server.stop`, `/dev/null` stopping nothing,
  `diag.actors`), `tools/browser_check.py` (the Actors section; `--actor-cycle` creates the
  request cycle of F-34.3-114 from the workspace and checks it highlighted).

## Amendment (ADR-018 K: the region and lease inspector, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed; K) adds two labelled parts to the tools, built by
WS-E5: **ordinary authority state** (`lifecycle.regions`: the session task's own regions, their
registrations and the ordinary grants lent from them, through `OwnedRegion >> grants`, owner only,
§4.16.7's second treatment) and **diagnostics** (`diag.grants`: `RuntimeDiagnostics leases` and
`scopes` and the ledger counts, counts and pids only, bounded like `diag.actors`), shown by a
Regions item of the main menu. The sentence above that sessions live in `SharedStorage` from stage 4
is superseded by M3's listener actor, which owns the connection table; M4 does not move the
sessions. *Slice M4.0* registered the primitives behind those operations (`regionGrants`,
`leasesSnapshot`, `scopesSnapshot`) failing into their method bodies.

## Implementation notes (M4, the region and lease inspector, WS-E5, 2026-10-18)

ADR-018 K and N assigned the inspector to work stream E5 (round 2). What landed, with the
decisions the stream had to make:

- **Two operations.** `lifecycle.regions` (logical: ordinary authority state the session may
  see) answers `{ kept, limit, regions: [{ id, sealed, owner, registrations, grants }] }`;
  `diag.grants { limit }` (labelled diagnostics) answers `{ leases, scopes, ledger }` over
  `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts` (shapes in `docs/use/web-tools.md`). Both
  run in the connection's task like every operation; the page shows them in `<mt-regions>`
  (`web/mt-regions.js`) behind the fifth main-menu item, **Regions**, under the badges
  *lifecycle* and *diagnostics*.
- **Which regions are the session's own (decided here).** Nothing in the corpus enumerates the
  regions a process created, and a primitive that would is WS-A's, so the session keeps every
  `OwnedRegion` an `eval.evaluate` answers (`ToolSession >> keepIfRegion:`), at most 16, the oldest
  dropped, for the connection's lifetime. Its task created them and owns them, so it inspects them
  through the ordinary owner-only protocol — `registeredFootprints` and `OwnedRegion >> grants`,
  §4.16.7's second treatment; a region transferred away answers `owner: false` and nothing else.
- **The session's own leases (a departure from ADR-018 K).** K lists "the leases it holds" under
  lifecycle; a connection task is an independent child, which no plan with requests reaches
  (ADR-013), so it never holds one: the answer has no lease part, and every lease is in
  `diag.grants`. And since a grant lives while the structured operation that lends it runs — the
  lending tab's own evaluation, which keeps that session busy — a session's `lifecycle.regions`
  shows a live grant only in principle; the page says so, and leases are watched from a second
  tab under diagnostics, as K's description of the browser check already does.
- **Diagnostics read generically.** `diag.grants` names the known elements of each record and
  answers any element a later runtime appends as `field<n>` (`count<n>` in the ledger), and any
  value that is not `nil`, a Boolean, a number, a String, a Symbol or an Array of those as its
  class name in angle brackets — never its print string — so WS-A8's allocation leases and their
  fields reach the page without a change of the session and without revealing contents (§31). The
  page renders unknown keys as columns of their own. The holders' and owners' pids are joined with
  the process names `diag.processes` already exposes (`holderName`, `ownerName`). The answer is
  bounded like `diag.actors` (at most `limit` records of each kind, 1 to 1000, default 50, the
  active leases and the open scopes first). K's "range-granted subdivisions" are reported as the
  leases whose coverage is a range (`byCoverage.range`): `RuntimeDiagnostics leases` is per lease.
  `diag.processes` keeps its ten ledger counts; the five of ADR-018 J are `diag.grants`'.
- **The browser check.** `tools/browser_check.py --regions` checks the lifecycle part (a region
  with a subregion and a range kept and described), the generic rendering (synthetic answers with
  unknown fields, rendered through the component's own refresh), and the diagnostic part from a
  second tab: a lease a scope's child holds, then returns while the scope lives, then the scope
  gone after the answer. Plans with borrow requests arrive with WS-F3.6, so until that merge the
  image refuses the lending doit (`InvalidCapture`), the check reports the lease leg unavailable
  (`regions.complete` false) and watches a plain scope instead. Every mode now waits for the tool
  elements to be defined after connecting: with a sixth module the page connected before its last
  modules ran often enough to fail `--actor-cycle`'s first click.
- **Sleeps under `serve` (an observation for the administrator).** `manytalk serve` runs the
  reference executor, whose `clockSleepMillis` ends on a virtual clock that advances only while no
  service operation is pending; a served image nearly always has one (the listener's accept, every
  connection's read poll), so `SystemClock sleepMillis:` evaluated from the workspace, or in a
  child it forks, can wait until the server stops — three scope children parked on `sleep` for
  minutes while the check was built. The tests and the check hold on the monotonic clock instead.
  Not changed here (the executor and the clock are WS-A's): timers on the real clock under
  `serve`, or a virtual clock that catches up with the real one while services are pending, is a
  question for the administrator.
  *Answered (WS-K3, 2026-10-18; ADR-011 "Fix notes (WS-K3, M4)"):* `manytalk serve` and
  `manytalk run` sleep on the monotonic clock, so a sleep in a served image lasts its duration
  while the listener waits for connections; the virtual clock stays `manytalk test`'s. After a
  clean stop, a task an evaluation left sleeping is abandoned when the grace period ends.
- **Verification.** `ToolSessionTest` (five more tests: a kept region described with both
  registrations, the bound on kept regions, this process's open scope listed with its owner and
  gone after its exit, the bound on the records, unknown record elements read generically),
  `HttpServerTest` (the ninth asset path), `crates/manytalk/tests/serve.rs` (`lifecycle.regions`
  over a real socket, `diag.grants` from a second socket listing the first one's scope) and
  `tools/browser_check.py --regions`.

## Open questions

At the acceptance review (2026-10-18):

- ~~Releasing a settled child's scheduler slot (the processes tool and the server's memory grow
  by one record per served request until then).~~ *Answered in M2:* the scheduler forgets a
  settled child (ADR-011 A.2).
- Passing the network error kind into the image (for example `<primitive: #name error: code>`).
  *Kept open* until a tool needs to tell network errors apart.
- Optional TLS or Unix-socket binding for remote development scenarios (not baseline). *Kept
  open:* decided when remote development is requested, together with any binding beyond the
  loopback address.
- ~~A clean stop from the terminal (today Ctrl-C ends the process; a `session.stop` operation or a
  stdin watcher would let `HttpServer stop` run `shutDown`).~~ *Answered in M3 (WS-E4, notes
  above):* the listener is an actor; a `stop` line or the end of a watched standard input (a
  terminal, a pipe or a socket — never `/dev/null`) and the `server.stop` operation send it
  `#stop`, which runs `shutDown`; `manytalk serve` exits 0.

## Note (2026-10-19): compiler warnings in `eval.evaluate` (slice A13)

An `eval.evaluate` result and its `evaluationFailed` error carry `"warnings"`, an Array of
Strings, when the compiler warns about the source (ADR-013 amendment "boundary-capture warnings"):
`ToolSession` asks `Compiler warningsFor:` before it evaluates, and `MtError` carries the
warnings of an error reply. Absent when there are none; no other operation changes, and no new
data leaves the image beyond the compiler's own messages about the client's source. The
`evaluationFailed` text is now the exception's class name and message text
(`ToolSession >> failureText:`) rather than `description`, which for most exceptions is the class
name alone.

## Amendment (ADR-019 N: the provisional attempts view, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) adds `diag.attempts` to the diagnostics namespace: it answers `RuntimeDiagnostics
attempts` — the live attempts with their pid, process name, retries, state, wait kind and log sizes;
counts and pids, never contents — and `<mt-processes>` gains a section *Provisional attempts* under
the badge *diagnostics*, rendered generically like `diag.grants` (ADR-018 K). `lifecycle.*` shows no
attempt and, from M6, no transaction-local grant (§4.16.7's second treatment). `lifecycle.regions`
lists shared regions and `diag.waitChains` shows `#access` edges (ADR-019 J.9, I.4).
`tools/browser_check.py --attempts` checks the view against a throw-away server.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* the corpus side's
entry, `RuntimeDiagnostics class >> attempts` over the primitive `attemptsSnapshot`, registered
failing into its body until WS-T1.3; the protocol's operations and the view are WS-E6's.
*Built in slice WS-E6.1 (2026-10-21):* `diag.attempts`, the *Provisional attempts* section, the
processes' mark and the access edges; the notes below. Shared regions under `lifecycle.regions`
follow in WS-E6.2, after WS-A9.4.
*Built in slice WS-E6.2 (2026-10-21):* shared regions under `lifecycle.regions` — each region of
the answer carries its `kind`, a shared one whether the session's task manages it — and their
leases among the rest in `diag.grants`; the notes "M5, shared regions in the region inspector"
below.

## Implementation notes (M5, the provisional attempts view, WS-E6.1, 2026-10-21)

ADR-019 N and R assigned the view to work stream E6; slice E6.1 builds it over WS-T1.3's
`RuntimeDiagnostics attempts` and processes' mark and WS-A9.2/A9.2b's access edges, in
`corpus/Web-Tools`, `web/` and `tools/browser_check.py`. It adds no primitive and changes no
runtime file. What landed, with the decisions the stream had to make:

- **`diag.attempts { limit }`** (namespace `diag.*`; §31, §4.16.7) answers one snapshot of
  `RuntimeDiagnostics attempts` — every live transaction of a process the scheduler holds, oldest
  first, up to the snapshot's own bound of 1024 — as `{ total, byState, retries, attempts }`:
  at most `limit` records (1 to 1000, default 50, `badRequest` otherwise, like `diag.actors` and
  `diag.grants`) in the snapshot's order, each `{ pid, name, retries, state, waitKind, reads,
  redo, undo }`; `total`, the tally by state and the summed retries count them all (shapes in
  `docs/use/web-tools.md`). **Decided here:** the session asks the whole snapshot once and bounds what
  it renders, rather than passing its limit to `RuntimeDiagnostics attempts:`, so that the totals
  and the records come from one moment — two snapshots taken apart may disagree — at the cost of
  building at most 1024 small records in the runtime; the totals stop at that bound. The records
  are read generically, through the same `describeRecord:named:` and `jsonValue:` as
  `diag.grants` (`ToolSession class >> attemptFieldNames`), so the transaction-local grants M6
  appends arrive as `field9` and as a column of their own without a change of the session or the
  page.
- **Lifecycle shows no attempt** (§4.16.7's second treatment, ADR-019 N): `lifecycle.self` stays
  `{ name, priority }`, `lifecycle.regions` the ordinary authority state of the kept regions, and
  there is no lifecycle operation for attempts; a transaction in progress is provisional state,
  answered only under `diag.*`. A test holds an attempt and checks all three.
- **`diag.processes`** passes the processes' eighth element on as `inTransaction` (a Boolean,
  `false` for a record without it); the page shows it as the **Transaction** column, the mark
  `attempt`.
- **The page.** `<mt-processes>` gains the section *Provisional attempts* (badge *diagnostics*)
  between the processes table and the Actors section, with a totals line ("2 live transactions:
  1 parked, 1 retrying; 1 attempt discarded so far") and the table rendered by `mt-regions.js`'s
  generic helpers (`columnsFor`, `formatValue`, `tableOf`, now exported), which `mt-processes.js`
  imports — one renderer for every generically read diagnostic record, no new asset path. The
  wait chains name the processes of an edge outside an actor's turn with the names of the
  processes table, and an access edge reads "process 17 'w' waits for access to a shared storage
  on process 15 'b', which holds a grant suspending it or is queued ahead of it" — for a
  transaction at its retry point, which `diag.attempts` lists `retrying`, "…, a transaction at its
  retry point, waits for access to a shared storage that a grant held by process 15 'b'
  suspends". A cycle's processes and attempts are highlighted with it, as its actors were.
- **What the runtime's records leave open for the view** (reported, not changed: the primitives
  are WS-T1's and WS-A9's): an access edge does not tell a holder of a suspending grant from the
  access queued ahead of it in the storage's FIFO (`AccessDependency::Holders` against `Behind`
  in `mt_authority::grants`), so the sentence names both possibilities; and it names one holder
  when several grants suspend the access (the first that waits itself, else the first), so a
  chain follows one of them. `attemptsSnapshot` answers what the view needs; it does not list a
  process another worker runs at that moment, which only the parallel executor shows.
- **The browser check** (`tools/browser_check.py --attempts`, a throw-away server) holds an
  attempt in one tab with a `ScheduleScript`, finds it from the second tab under *Provisional
  attempts* and marked in the processes table, and releases it from the second tab's workspace
  (`Checkpoint reach:` the checkpoint the script orders first); renders synthetic answers through
  the component; and sets up a transaction waiting at its retry point under a read-only borrow
  whose holder waits for it, so that the wait chains show the access edge in a cycle, before
  releasing that too. Each doit gives up after a minute and releases its hold itself. The check's
  DevTools port is now `MT_DEVTOOLS_PORT` (default 9333), and every mode refuses to start while
  something listens there, so that a check never drives or closes another check's browser.
- **Verification.** `ToolSessionTest` (33 tests, 5 new, one changed: the processes' row has eight
  keys) under both executors, over 300 seeds of each and under `MANYTALK_GC_STRESS`;
  `crates/manytalk/tests/serve.rs` (a held attempt from a second socket); `tools/browser_check.py`
  single, `--two-tabs`, `--actor-cycle`, `--regions` and `--attempts` against a throw-away
  server.

## Implementation notes (M5, shared regions in the region inspector, WS-E6.2, 2026-10-21)

ADR-019 J.9 and N assigned shared regions in the inspector to work stream E6; slice E6.2 builds
them over WS-A9.4's `SharedRegion` (`control`, `descriptor` through it, `registeredFootprints`,
`grants` over `regionGrants`), in `corpus/Web-Tools`, `web/` and `tools/browser_check.py`. It adds
no primitive and changes no runtime file. What landed, with the decisions the stream had to make:

- **The answer.** `lifecycle.regions` keeps its shape `{ kept, limit, regions }`; every region
  gains `kind`, `owned` or `shared`, and a shared region answers `{ id, kind, sealed, managed,
  registrations, grants }` where an owned one answers `owner` (shapes in `docs/use/web-tools.md`).
  **Decided here:** the two kinds share one list, newest first, and the bound of 16
  (`keptRegionsLimit`), so that what a session keeps stays bounded whatever its kind; a shared
  region answers `managed` rather than `owner` — §4.14.5 gives it a manager, the principal holding
  its management capability, and no owner —; `sealed` stays, always `false`, so that the page reads
  both kinds alike.
- **Which shared regions, seen how.** The session keeps every `SharedRegion` an evaluation answers,
  as it keeps an `OwnedRegion`: one its task created, and one another process created and handed
  over (through a global, as a future's value) — a `SharedRegion` is a boundary-shareable
  capability. Whether the task manages it is whether `control` answers it the `RegionControl`
  (`OwnershipError` otherwise; ADR-019 J.1). For a managed region the session reads through that
  capability the id (`control descriptor`), the registrations and `SharedRegion >> grants` — the
  ordinary grants the manager lends, as for an owned region (ADR-018 K's ordinary treatment,
  §4.16.7's second treatment); for a region it only holds it answers what any holder may know —
  the kind, never sealed, not managed — and `null` for id, registrations and grants. Region 0 has
  no `SharedRegion` (ADR-019 J.8) and no value names it, so it is never kept. No record carries an
  attempt, a tentative allocation into a shared region or, from M6, a transaction-local grant: a
  test holds a transaction that allocated into a kept region and wrote one of its objects, and the
  region's record is its ordinary state.
- **`diag.grants`** is unchanged: a lease over a shared region's subregion, range or whole region
  is a lease record like any other, read generically, with the coverage an owned region's would
  have (`subtree`, `range`, `union`).
- **The page.** `<mt-regions>` groups the lifecycle part by kind — *Owned regions*, then *Shared
  regions*, each with sentences saying what such a region is and who may allocate into it, read
  and write it, register and lend it —, one card per region; a region of a kind the page does not
  know gets a group of its own. A shared card says whether this connection's task manages the
  region; one managed elsewhere is muted and names no id. The Leases section says that a lease over
  a shared region is listed among the rest. Light DOM, no new asset path.
- **What the runtime's records leave open for the view** (reported, not changed: the primitives
  are WS-A9's): a lease record (`RuntimeDiagnostics leases`) names neither the region it covers
  nor whether that region is shared, so `diag.grants` cannot mark a shared region's lease (the page
  says so); and a holder that does not manage a shared region cannot learn its id —
  `SharedRegion >> descriptor` goes through `control` —, although a descriptor grants nothing
  (§4.11.2), so the page shows a held region without one. Neither stops the view; a region element
  in the lease record, or a descriptor any holder may read, would be WS-A9's.
- **A live grant under lifecycle.** As for owned regions (the M4 notes), a grant lives while the
  structured operation lending it runs, and only the manager lends a shared region: that operation
  is the managing tab's own evaluation, during which its session answers nothing. *Amendment (D42,
  slice WS-E9.0, 2026-10-29): since slice WS-E9.0 the evaluation runs in a turn of the session's
  evaluator actor, and the session's front process answers every other operation meanwhile;
  `lifecycle.regions` — which reads the kept regions, the evaluator's — still waits for the lending
  evaluation, so the check below keeps taking the description from inside the doit.* The protocol
  therefore shows a shared region's live grant only in principle — `ToolSessionTest` shows it,
  the test's process, the manager, asking its session for the description between the lending
  fork and the join —, and
  the browser check takes the lifecycle description from inside the lending doit:
  `ToolSession >> regionsDescription` run by the manager's task while the child holds, answered as
  JSON, its grant matched with the lease the second tab finds under diagnostics, and that answer
  rendered through the first tab's view.
- **The browser check** (`tools/browser_check.py --regions`, a throw-away server) renders
  synthetic regions of both kinds and of an unknown one, and gains the shared leg
  (`regions.shared`): a `SharedRegion` created, allocated into, registered (a subregion and a
  range) and bound to a global in the first tab and found among the shared regions apart from the
  owned one; the global evaluated in the second tab and the region found managed elsewhere; the
  subregion lent from the first tab, the lease in the second tab's diagnostics, the grant in the
  description the lending doit took, rendered, and nothing lent after the return. The global and
  the region outlive the check: shared regions do not retire in M5.
- **Verification.** `ToolSessionTest` (38 tests, 5 new — a managed shared region kept beside an
  owned one with its grant while a scope's child borrows its subregion, a held one, the shared
  bound, nothing of a held transaction, a read-only lease over a shared range in `diag.grants` —,
  one changed: an owned region's `kind`) under both executors, over 300 seeds of each, and the new
  tests under `MANYTALK_GC_STRESS=7` in debug builds of both executors;
  `crates/manytalk/tests/serve.rs` (a managed shared region on one socket, a held one on a
  second); `tools/browser_check.py` single, `--two-tabs`, `--actor-cycle`, `--regions` with its
  shared leg and `--attempts` against a throw-away server.

## Amendment (ADR-020 I.8, N: families in the diagnostics, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record: `diag.attempts` gains the families and ADR-020 N.1's fields, and
`diag.grants` the `#transactionLocal` mark (I.8); `lifecycle.*` still shows no attempt, member or
transaction-local grant (N.2).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* nothing of the protocol. A process's wait kind can be `#turn` (`WaitReason::Turn`), which no
process enters before WS-F4.1; N.1's fields and the families in the provisional attempts view arrive
with WS-F4 and WS-E7.1 (`browser_check.py --attempts`' family leg).
*Built in slice WS-E7.1 (2026-10-22; ADR-020 "Implementation notes (WS-E7.1)"):* N.1's fields in
`RuntimeDiagnostics attempts`, the families as a tree in `diag.attempts` and `<mt-processes>`,
`diag.grants`' `transaction`, and `browser_check.py --attempts`' family leg; the notes "M6,
families in the provisional attempts view" below.

## Implementation notes (M6, families in the provisional attempts view, WS-E7.1, 2026-10-22)

ADR-020 N.2 and S assigned the view to work stream E7. Slice E7.1 builds it over WS-F4.1's
families and its own N.1 fields of `attemptsSnapshot`, in `corpus/Web-Tools`, `web/` and
`tools/browser_check.py`; the runtime side is in ADR-020's notes. The protocol keeps its
operations, and its answers gain fields:

- **`diag.attempts`** answers `{ total, byState, retries, families, members, byMember, attempts }`.
  Each record is `{ pid, name, retries, state, waitKind, reads, redo, undo, grants, layers, parent,
  position, mode, member, outcome, reexecutions, family, depth }`. ADR-019 N's eight come first;
  then the transaction-local grants the process holds and its open `atomicNested:` layers; then a
  family member's parent pid, position, mode (`head`, `candidate`), state (`running`, `complete`,
  `awaitingTurn`, `reexecuting`, `abandoning`), candidate outcome and re-executions, `null` for an
  outer attempt; then the family of a parent's record, `{ owner, positions, frontier, succeeded,
  failed, cancelled, invalidations, reexecutions, window, unstarted, doomed, members }`, `null`
  otherwise; and the record's depth in the tree. **Decided here:** the session answers the tree,
  not only the data for one. The records come in tree order (`ToolSession >> treeOf:`): each
  record whose parent is not listed, followed by its family's members in position order, depth
  first. Each family names the pids of its listed members. `limit` cuts that order, so a client
  needs no second pass and two clients draw the same tree. The family entry is read under
  `familyFieldNames` and the rest generically, as before: an element a later runtime appends
  arrives as `field18`.
- **`diag.grants`** names a lease record's seventh element `transaction`: the age of a
  transaction-local lease's transaction, `null` for an ordinary lease (ADR-020 I.8; WS-A10.2
  appended it, `field7` until now). The Regions view gives it a column.
- **Lifecycle unchanged** (§4.16.7's second treatment): `lifecycle.self` and `lifecycle.regions`
  show no member and no transaction-local grant. A test holds a family whose operation holds a
  transaction-local grant of a kept shared region's footprint, and `lifecycle.regions`, asked by
  the region's manager, lists the ordinary grant alone.
- **The page.** *Provisional attempts* (badge *diagnostics*) gains **Member**, **Layers** and
  **Local grants** columns, and draws each family as a row under its parent's row, followed by its
  members indented one level per family. A member carries a badge for its mode, and a complete
  member's outcome carries the badge *provisional* (§20.12.1): it is established in logical
  order, after which the member leaves the list and the family's row counts it. The totals line
  adds the families and the members by state. There is no new asset path; `web/embed.py` re-embeds
  the changed files.
- **Names are copies.** `RuntimeDiagnostics attempts` and `processes` answer a `String` name as a
  copy, which holds nothing of the process it describes (ADR-020's notes, departure 7). The page is
  unaffected.
- **The browser check** (`--attempts`, a throw-away server) gains `attempts.families_rendering`, a
  synthetic tree with a candidate member, and `attempts.families`: a transaction held after its
  first member's establishment, its second member complete and waiting for its turn with a
  transaction-local grant, listed from the second tab as a tree and released from that tab's
  workspace. Before WS-F4.2 every member is the head, so a live candidate's marking is left to M6's
  final browser checks.


## Amendment (ADR-021: the editing half, the inspector, the inspectors completed, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the **editing half** of the browser is built — the `code.*`
operations `code.save`, `code.removeMethod`, `code.classify`, `code.defineClass`,
`code.removeClass`, `code.definePackage`, `code.removePackage`, `code.export`, `code.subscribe` and
`code.unsubscribe` with the event `code.changed` (ADR-021 D.1, C.7), every one through the
`PackageManager` actor (C.1), every refusal before effect (D.2), method saves through §28.3's path
and class-header edits classified per §28.6.1 (C.4) with the new-version workflow (C.5) —;
`<mt-inspector>` with `inspect.object`, `inspect.fields`, `inspect.elements` (without paging, D37
question 6), `inspect.id` (the numeric ID on request only, §2.5) and `inspect.release`, and the
diagnostic `diag.owner` (D.3); `diag.collections` and `server.cancelConnection` (D.5, D.7); the
editor a `<textarea>` (D.4; D37 question 1) and **no `<mt-debugger>`** in 0.1 — the error-report
viewer instead: the logical stack of a failed evaluation and callbacks' unhandled reports in the
Transcript under `serve` (D.5; D37 question 2) —; `manytalk serve --open` and `--sources-dir`, the
opt-in grant of one directory under which the image rewrites the Tonel files of the packages it
loaded or defined through `mt-net`'s `fileWrite` (D.6, G.4; D37 question 9); the security model
unchanged (D.8). `diag.workers`, `lifecycle.actors` and `lifecycle.closeActor` are cut from 0.1 to a
0.1.x release (D37, question 6).

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* `ToolSession`
dispatches the eighteen new operation names to the error tag `unavailable` (`ToolSession class >>
unavailableOperations`), so a page or a test that calls one early gets `unavailable` rather than
`unknownOperation`; `ToolSessionTest >> testM7OperationsAreUnavailableUntilTheirSlices` checks it,
and that the cut names stay `unknownOperation`. `Compiler compile:in:classified:` over the new
primitive `compilerCompile` (B.1) is what WS-E8.1's save compiles through, so the editing half
depends on M7.0 alone. Nothing of `web/` changed. *Built in slice WS-E8.3 (2026-10-26):* the
inspector — `eval.evaluate`'s `object` handle, the session's table of inspected objects,
`inspect.object`, `inspect.fields`, `inspect.id`, `inspect.release` and `diag.owner`,
`<mt-inspector>` as the sixth menu item and the workspace's Inspect it —; `inspect.elements` stays
`unavailable`, cut from 0.1. The notes "M7, the inspector" below. *Built in slice WS-E8.2
(2026-10-27):* the editing half's class and package editing — `code.classify`, `code.defineClass`,
`code.removeClass`, `code.definePackage` and `code.removePackage`, each one `PackageManager apply:`,
the class pane with Save classifying first and Create new version, New class…, New package…,
Remove…, retired classes listed and shown read-only, the generated method derived, the editor's
Inspect it, `code.save`'s warnings, every class and package change written under `--sources-dir` —;
the editing half complete, `inspect.elements` the one name left `unavailable`. The notes "M7, the
editing half's classes and packages" below. *Shipped in slice WS-E9.2 (2026-10-30; ADR-022 J row
9):* the four names D37 cut — `diag.workers`, `lifecycle.actors`, `lifecycle.closeActor` and
`inspect.elements`' paging —, `unavailableOperations` empty, and the browser check's `--cancel` leg.
The notes "M8, the 0.1.x cuts and the Workers column" below.

## Implementation notes (M7, the editing half's method half and `--open`, WS-E8.1, 2026-10-24)

ADR-021 D.1, D.4, D.6 (`--open`) and D.9 assigned the editing browser to work stream E8; slice
E8.1 builds its **method half** over M7.0's `compilerCompile`, in `corpus/Web-Tools`, `web/`,
`tools/browser_check.py`, `crates/manytalk/src/serve.rs` and the docs. It adds no primitive and
changes no runtime file. What landed, with the decisions the stream had to make:

- **The operations.** `code.save { class, side, source, category?, epoch? }` → `{ selector,
  category, epoch, warnings }`; `code.removeMethod { class, side, selector }` → `{ epoch }`;
  `code.export { name } | { package }` → `{ tonel, files: [{ path, tonel }] }`; `code.subscribe` /
  `code.unsubscribe` → `true` with the `code.changed { kind, class, side, selector, epoch }` event
  (shapes in `docs/use/web-tools.md`). The names are removed from `ToolSession class >>
  unavailableOperations`; the thirteen of E8.2–E8.4 stay (`StagedConformanceTest >>
  testToolsReachNoOtherProcessContext` and `ToolSessionTest >>
  testM7OperationsAreUnavailableUntilTheirSlices` assert the inspector's and
  `server.cancelConnection`'s stay `unavailable`, the cut three `unknownOperation`).
- **The direct path, and the seam to `PackageManager`.** C8.1 (`PackageManager`) had not merged
  into this branch when E8.1 was built, so `code.save` and `code.removeMethod` take the direct path
  C.2 names — compile through `Compiler compile:in:classified:`, the staleness check, install
  through `Behavior >> addSelector:withMethod:` / `removeSelector:` (each individually atomic,
  §28.3). When C8.1 merges, `save:` and `removeMethod:` switch to `PackageManager apply:` (one
  method each); the seam is those two dispatch methods. **For E8.2:** make that switch and reuse
  `isStale:for:selector:`, `replyCompileFailed:`, `replyRefused:`, `replyStale:` as they are.
- **The staleness check (C.2, decided here).** `code.source` now answers `epoch` beside the source
  (the code-modification epoch read before the method), and the session remembers the method object
  it answered or installed under its key (`noteMethod:of:selector:epoch:`, at most 1024, oldest
  dropped). A save with an epoch older than the current epoch is `stale` when the installed method
  is not the one the session last saw for that selector; the refusal answers the epoch now, with
  which a second save overwrites. Without a remembered record, any change since the epoch is stale.
- **The errors before effect (D.2).** `compileFailed { line, column, text }` parses the compiler's
  `L:C:` message (`parsePosition:`; `null` positions when it carries none); `refused { reason,
  properties }` names the refusing exception's class and the selector (`ProtectedSemanticsError`;
  `TransactionEffectError` — no served path reaches a dispatch inside a transaction, so the test
  drives `step` inside one). `code.save`'s `warnings` is always empty: the compiler has no
  boundary-capture warnings for a *method* form until WS-B6 switches `compile:in:classified:` to
  `MethodCompiler`.
- **The change events (C.7).** The session owns a second `SharedQueue` (`changeQueue`, 256),
  subscribed with `SystemChangeNotifier` and drained by the transcript's pump, so every subscribed
  tab sees another tab's save. `<mt-browser>` refreshes exactly what changed (`refreshPlan`, tested
  without a browser): the protocol list for a method change of the shown class and side, the whole
  tree for a class or package change, the source pane reloaded, marked "changed elsewhere" or
  "removed".
- **The Tonel export.** `code.export` renders the corpus file form from reflection
  (`tonelOfClass:`, `tonelOfMethod:of:`, `definitionOf:`): the comment, the header, every own
  method under its category (the class side first), and a package's extension methods on other
  classes as `<Class>.extension.st`. `crates/manytalk/tests/export.rs` reads the text back with the
  Rust Tonel reader and asserts it equals the corpus file's reading.
- **The editor and `--open`.** The source pane is a `<textarea>` (D.4): Tab inserts a tab,
  Ctrl/Cmd-S saves, Ctrl/Cmd-D/P evaluate; Save, Revert, a Protocol field, the compile error marked
  under it, the warnings as the workspace lists them; **New method…**, **Remove method…**, **Export
  as Tonel** in the lists' tool bars. No inline script or style, no new asset path, the CSP
  unchanged. `manytalk serve --open` (G.4) launches the default browser on the printed URL through
  `/usr/bin/open` after the `serving …` line, off by default (`should_open`, unit-tested without
  launching); a launch failure is a note on standard error. `cli.rs`'s `--open` parsing and help go
  to the integrator as a separate commit.

- **A pre-existing defect the real-socket legs meet — as reported by the slice; the cause was the
  frame decoder, see the integrator's correction below.**
  Over a real WebSocket, a `code.*` reply (and some `eval.evaluate` replies) intermittently crashes
  its connection with a `1002`/`WebSocketError` close and no reply. The minimal repro is
  `eval.evaluate` of a class name concatenated with two String literals
  (`SomeClass name asString, ' does not define ', 'neverThere'`); a String *literal* of the same
  content never crashes, and `Json render:` of the string is correct headlessly (the two frames are
  byte-identical). It reproduces on this binary's runtime — **byte-identical to `main`** (E8.1
  changed no non-test Rust) —, with `main`'s own `Json` (a byte-wise renderer tried during the
  diagnosis was reverted), across the C8.0 and B6.1 layouts,
  in **release and debug** (no `SharedHeap::set_slot` panic, so a read-side stale pointer, not a
  store the guard catches), and flips under `MANYTALK_GC_STRESS`: a GC memory-safety defect of the
  string send path (a primitive reading a *moveable* String's or ByteArray's bytes across a
  collection; literals are pinned, hence safe). There is no corpus workaround. The protocol logic is
  fully covered by `ToolSessionTest` over `RecordingConnection` (which does not frame);
  `crates/manytalk/tests/serve.rs`'s save/stale round trip is written and `#[ignore]`d pending the
  fix, and the `--edit` browser leg's Chrome run meets the same defect on the steps that send longer
  or error replies. WS-A / the administrator should fix the primitive; then the serve test runs with
  `-- --ignored` and the `--edit` leg passes unchanged.
  *Integrator's correction at the merge (2026-10-24):* not a runtime defect. A size sweep over a
  real socket failed at a request of exactly 127 bytes and nowhere else, on main and before C8.0:
  `WebSocketFrame class >> readFrom:timeout:` replaced `length` by the 16-bit extended length and
  then tested `length = 127` to find the 64-bit form (present since M1). The class name in the repro
  made the request 127 bytes long; the varying digits of epochs made it look intermittent. Fixed on
  main (4293e1b, the second test reads the 7-bit field; `WebSocketFrameTest >>
  testSixteenBitLengthsAtTheBoundaries`); `serve.rs`'s round trip is no longer ignored.
- **Verification.** `ToolSessionTest` over `RecordingConnection` (8 new tests), `JsonTest` (1 new, a
  long non-ASCII round trip), `crates/manytalk/tests/export.rs` (2 tests over `run --eval`),
  `tools/tests/test_browser_check.py` (10 new: the refresh plan, the compile-error marker, the saved
  sources) and `tools/browser_check.py --edit`. `ToolSessionEditFixture` and
  `ToolSessionValueFixture` are the classes the editing tests change.

*Switched by slice WS-C8.1 (2026-10-24; ADR-021 "Implementation notes of slice C8.1"):* the seam of
E8.1 is closed — `ToolSession >> save:id:` and `removeMethod:id:` are one `PackageManager apply:`
each (a `MethodSave`, a `MethodRemoval`), so the browser's method changes go through the one writer
of ADR-021 C.1. The reply shapes and error tags are unchanged; the manager's `CodeChangeRefusal`
maps onto them in `reply:refusal:` (`replyCompileFailed:text:`, `replyStale:epoch:`), and a request
the manager cannot be asked — inside a transaction — is still `refused { reason, properties }`
through `replyRefused:error:selector:`. The staleness check moved into the manager's turn: a save is
stale when the method's last change, which `SystemChangeNotifier lastChangeEpochOf:side:selector:`
answers for every change announced before the question (the manager's and the direct path's), is
later than the save's `epoch`; `stale`'s `epoch` is that change's epoch. The session's own records
(`noteMethod:of:selector:epoch:`, `isStale:for:selector:`, `methodRecordOf:selector:`,
`methodKey:selector:`, `methodRecordsLimit`, the instance variables `methodsRead` and `readOrder`)
are removed with it; `code.source` still answers the epoch the page sends back. `ToolSessionTest`'s
eight editing tests pass unchanged under both executors.

## Implementation notes (M7, the inspector, WS-E8.3, 2026-10-26)

ADR-021 D.3 and D.9 assigned the inspector to work stream E8; slice E8.3 builds it over WS-A11.1's
`IdentityObject >> objectId` and `RuntimeDiagnostics ownerOf:`, in `corpus/Web-Tools`, `web/`,
`tools/browser_check.py` and the docs. It adds no primitive and changes no runtime file. What
landed, with the decisions the stream had to make (shapes in `docs/use/web-tools.md`, the departures
from D.3 and D.9 in ADR-021's notes of the slice):

- **The handle.** `eval.evaluate` answers, beside `printString` and `className`, `object`: the
  handle of its value among the session's *inspected objects*, for a value with state — every value
  but a SmallInteger and a Character, the runtime's immediates, and `nil`, `true` and `false`
  (`ToolSession >> hasState:`). The handle is added after the `printString` is computed, so a
  failed evaluation keeps nothing; `describe:` carries it and `evaluate:id:` is unchanged.
- **The table** (`handleFor:`, the instance variables `inspected` and `lastHandle`, modelled on
  `keptRegions`): at most `inspectedObjectsLimit` (64) objects, the least recently handed out
  released beyond it. **Decided here:** a handle is a number the session issues — counting up from
  1, never handed out again in the session — rather than a slot of the table, so that a released or
  dropped handle answers `notFound` and never names another object; an object handed out again
  keeps its handle (found by identity, so no object's `=` runs) and becomes the most recently
  handed out. The table is part of the session, a root of its task: a kept object stays alive until
  `inspect.release`, the bound or the end of the connection. A reconnection is a new session.
  *Amendment (D42, slice WS-E9.0, 2026-10-29): a reconnection presenting the session's id reattaches
  to its session, whose evaluator actor holds the table in its domain, so the handles stay valid
  across a reload; only a new session's handles start afresh, and the table lives until the session
  ends.*
- **The operations** (lifecycle, read under the task's own authority through §28.1's reflection):
  `inspect.object { ref }` → `{ ref, className, printString, kind, identityHash, hash, isValue,
  retired, descriptor? }`; `inspect.fields { ref }` → `[{ name, className, printString, readable,
  ref? }]`; `inspect.id { ref }` → `{ id }`, on request only (§2.5), `refused { reason:
  MessageNotUnderstood, properties: [objectId] }` for a value; `inspect.release { ref }` → `true`;
  and the diagnostic `diag.owner { ref }` → `{ domain, pid, actor, referenceFree }`, read
  generically. `inspect.elements` stays in `unavailableOperations`: cut from 0.1 (D37, question 6).
- **Not readable** (§28.2). An object the task may not read answers `notReadable { reason,
  className }` — `reason` `OwnershipError`, or `AccessSuspended` while a live grant suspends the
  access —, never its contents. **Decided here:** the session decides it with one barrier-checked
  read of one slot (`readFailureOf:`): the first named instance variable, else the first indexed
  slot, never following the reference it answers. A runtime-protected object — a future, a process,
  a shared region, compiled code — refuses that slot read to every reader (its slots are its
  protocol's) and describes itself through its protocol, so an indexed object whose slot read is
  refused counts as not readable only when its `printString` is refused too; a value is readable by
  every execution. `inspect.id` refuses such an object as well, so the inspector reserves no ID for
  another principal's object; `diag.owner` answers, reading no contents. A field whose value the
  task may not read is listed `readable: false`, `printString: null`, with its class and handle.
- **Kinds and retirement.** `kind` is `class` for a class or metaclass, `protocol` for an object of
  ADR-011 C.5's protocol classes (`ToolSession class >> protocolClassNames`, mirroring
  `mt_authority::boundary::BoundaryKinds`'s list), `value` for a value, `identity` otherwise.
  `retired` is C.5's rule, `(Smalltalk at: name ifAbsent: [ nil ]) ~~ class`, on the instance side
  of the object's class. The descriptor's `domain` is a privileged domain's name or a nominal
  domain's number: the `version` is the layout version, 1 for every class today, so the domain is
  what tells two versions of a class apart.
- **The page.** `<mt-inspector>` (`web/mt-inspector.js`, embedded through `web/embed.py`: one more
  module of the same media type, no new kind of asset) is the sixth menu item, **Inspector**, with
  the sections *Object* and *Fields* under the badge *lifecycle* and *Owner* under *diagnostics*;
  the tool bar's **Observe ID** asks `inspect.id` (no ID is shown unasked), **Release** gives the
  handle back, **Back** follows the trail of opened fields. The workspace's **Inspect it** (a button
  and Ctrl/Cmd-I) dispatches an `mt-inspect` event with the result's handle and selects the view.
  Light DOM, no inline script or style, the CSP unchanged. `HttpServerTest` counts ten request
  paths.
- **The browser check** (`tools/browser_check.py --inspect`, a throw-away server): a value and an
  identity object opened through Inspect it (a click and Ctrl-I), their fields, hashes and kinds,
  the navigation and Back, Observe ID on request and refused for a value, a shared region's object
  readable, another principal's object — the retained alias of a unit a keeper actor of
  `ToolSessionInspectFixture` took — not readable, Release, and synthetic answers rendered through
  the component; `tools/tests/test_browser_check.py` checks the pure parts (the page's wording,
  mirrored and compared with `mt-inspector.js`, the doits, the assessments).
- **`--attempts`' family check, made robust** (B6.3's finding): it asserted the second member's
  mode, `candidate` under the default window, which was a scheduling race — a member still running
  at the first establishment is promoted to the head at its turn (ADR-020 J.3). The doit's script
  now forces ADR-020 K.2's order (the first member held until the second has arrived at
  `#childCompleted`, under a window above 0, as `ToolSessionTest`'s family test does), and the leg
  waits for the state it asserts, under a bound, with the reason in its summary. Before: 4 of 12
  runs passed; after: 18 of 18 (ADR-021's notes of the slice).
- **Verification.** `ToolSessionTest` (61 tests, 12 new) and `StagedConformanceTest` under both
  executors, over parallel seeds 1..100 and under `MANYTALK_GC_STRESS=17` in debug builds of both;
  `crates/manytalk/tests/serve.rs` (one `inspect.object` round trip, the handle unknown to a second
  socket's session) in debug and release; `tools/tests/test_browser_check.py` (11 new); every
  `tools/browser_check.py` leg against a throw-away server, `--attempts` and `--inspect` also under
  load.

## Implementation notes (M7, the diagnostics, the server's cancel, the error-report viewer and `--sources-dir`, WS-E8.4, 2026-10-27)

ADR-021 D.5–D.8 assigned the rest of the processes tool, the error-report viewer and the sources
directory to slice E8.4 (`corpus/Web-Server`, `corpus/Web-Tools`, `web/`, `crates/mt-net`,
`crates/manytalk/src/serve.rs` and `host.rs`; the shapes in `docs/use/web-tools.md`; the departures in
ADR-021's "Implementation notes of slice E8.4"). What landed:

- **The controls.** `server.cancelConnection { pid }` → `true`, refused `ownConnection` (the asking
  session's own task), `notFound`, `unavailable` (no listener) or `badRequest`. The listener actor
  cancels the connection task through the `CancellationCapability` its table holds
  (`HttpServer >> cancelConnection:`), the capability `server.stop` already used for every task;
  the task records its pid in its control cell when its session starts, so the listener finds it
  by the pid `diag.processes` shows. The cancelled task's evaluation ends with the cancellation,
  its socket closes, its tab reconnects. It is a `server.*` control, not a debug authority: no
  operation reads the cancelled process's stack or objects (§28.2). The Processes view offers
  **Cancel…** on the other connections' rows only, after a confirmation.
- **The diagnostics.** `diag.collections` → `RuntimeDiagnostics collections` under its names
  (`count`, `totalMillis`, `maxMillis`, `lastLiveWords`, `lastRootsVisited`), shown in a
  **Collections** section under the *diagnostics* badge; `diag.grants`' lease records name
  `regionKind` and `regionId` (a domain kind and a diagnostic id, never an address), shown in a
  **Region** column of the Regions view.
- **The error-report viewer (no debugger, D37 question 2).** `evaluationFailed` carries `stack`, the
  logical stack of the session's own process at the signal — `[{ className, selector, isBlock }]`
  from `signalerContext` through `sender`, at most 64 frames, the session's machinery cut off; no
  values, no addresses —, listed under the workspace's status line. Under `manytalk serve` the
  host's `report_unhandled` queues a callback's unhandled-error report and `serve` hands it to the
  `Transcript` service between two slices, so it appears in every subscribed tab's Transcript;
  `run` and `test` keep standard error, and a report still queued at the stop goes there too.
- **`--sources-dir <dir>` and `fileWrite`.** The second granted directory after `--assets-dir`,
  and the only one the image may write: `mt-net`'s new `fileWrite` (`SystemFile write:contents:`;
  an external effect, refused inside a transaction before effect; at most 16 MiB; a temporary
  file renamed over the target) writes exactly the Tonel files of a package directory one level
  under the canonical directory — `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st`,
  `<Package>/package.st` —, no `..`, no symbolic link out of it, nothing without the flag
  (`mt_net::sources`, `HostSettings::writable_file`). The `SourcesWriter` actor rewrites the
  class's files after every successful `code.save` and `code.removeMethod`, in place, for the
  packages `PackageManager` knows; the reply names the files written, and a file not written is
  a warning that never undoes the image's change. The page's assets, the CSP and the token flow
  are unchanged: no new asset path, no inline script or style.

**The threat model (D.8).** `--sources-dir` is opt-in and names the one directory the image may
write; a token holder, who already controls the image by evaluating code (RCE by design), can
write the Tonel files of that directory and no other file. The cancel, the stack, the collections
and the Transcript report add no privilege: the cancel uses a capability the server already holds
for `server.stop` and reads nothing of the cancelled process, the stack is the asking session's
own, the counters are counts, and the reports were printed on the terminal before. `SECURITY.md`'s
paragraph is WS-H1.2's (ADR-021 "Implementation notes of slice E8.4", "For E8.2, D7.2 and H1.2").

## Implementation notes (M7, the editing half's classes and packages, WS-E8.2, 2026-10-27)

ADR-021 D.1, D.2, D.6 and D.9 assigned the rest of the editing browser to slice E8.2, over WS-C8.2's
class definition, classifier and new-version workflow in `PackageManager` (`corpus/Web-Tools`,
`web/`, `tools/browser_check.py`, `tools/tests/test_browser_check.py`,
`crates/manytalk/tests/serve.rs` and the docs; the shapes in `docs/use/web-tools.md`, the departures in
ADR-021's "Implementation notes of slice E8.2"). It adds no primitive and changes no runtime file
and no file of `PackageManager`. What landed:

- **The operations**, each one `PackageManager apply:` (the one writer, ADR-021 C.1), every refusal
  before effect on D.1's tags through `reply:refusal:`: `code.classify { definition, package?,
  class? }` → `{ kind, properties, newVersionPossible, subclasses, text }` (the manager's
  classifier as a dry run; `class` the class the header edits, so a header naming another is the
  rename it is); `code.defineClass { package, definition, comment?, newVersion?, methods? }` → `{
  name, kind, version, epoch, change, package }` — a `ClassSave` for a name bound to no class (a new
  class with its methods) or with `newVersion` (a new version), a `ClassUpdate` for a header of a
  bound name without it (the header change in place, refused with its `classification` when it is
  not ordinary) —; `code.removeClass { name }` → `{ epoch }`; `code.definePackage { name, requires?,
  comment? }` and `code.removePackage { name }` → `{ name, epoch }`. The five names leave
  `unavailableOperations`, which keeps `inspect.elements` alone.
- **The read side for versions.** `code.classes` answers `retired` (ADR-021 C.5's rule, the one the
  inspector applies) and `version` (`PackageManager versionOf:`, asked only for a name the image
  links more than once: a predecessor stays linked) for every class, and `identityHash` for a
  retired one, by which `code.class`, `code.protocols` and `code.source` reach it; `code.class`
  answers `retired` and `version`; `code.packages` lists the registry's packages, a run-time one
  without a class included, and no longer a package removed with its classes; `code.source` answers
  `generated` for the class side's `initializeDeclaredBindings` the header generates (ADR-021 F.1),
  which `code.save` and `code.removeMethod` refuse to change; a package's `code.export` leaves out
  retired versions, which have no file of their own.
- **`code.save`'s warnings** are the saved method's boundary-capture warnings (`MethodCompiler
  warningsFor:in:`'s analysis, worded as `eval.evaluate` words its own), computed only for a source
  with a block literal, and over the boundary declarations of the selectors the method sends alone —
  `BoundaryRules tableFromImage` reads every method of the image, a tenth of a second in a release
  build and minutes under a debug build's collector stress; the analysis asks its table for those
  selectors only, so the warnings are the same.
- **The page.** `<mt-browser>`'s class pane — the header and the comment, editable, Save
  classifying first (an ordinary change applied in place, a descriptor-changing one shown with its
  properties and Create new version or the reason there is none, the subclasses named, a refused
  one with its reason; `classificationView`, pure and mirrored by the check) —; New class… (the
  package's header template), New package… (a pane: name, requirements, comment), Remove… for a
  package and for a class, after a confirmation; retired classes listed with their version and the
  mark, shown read-only; the generated method shown derived; Ctrl/Cmd-I in the method editor as the
  workspace's Inspect it. Another tab's class or package change refreshes the lists and reloads the
  shown class unless its pane holds unsaved text, which is marked and kept (`refreshPlan`'s `tree`,
  `class`, `classMark`, `classRemoved`). Light DOM, no inline script or style, no new asset path,
  the CSP unchanged; `web/embed.py` re-embedded the changed files.
- **`--sources-dir`.** The session asks the `SourcesWriter` after every class and package change —
  `syncClass:categories:` after a definition, a header change and a new version, `syncPackage:`
  after a package definition, `classRemoved:package:` and `packageRemoved:` after the removals —,
  merging its answer into the reply as a method's save does (`askSourcesWriter:with:into:`); a class
  moved to another package warns that its old file stays.
- **The browser check.** `--edit` is D.9's leg whole (`edit.complete` true): a package and a value
  class defined from the page, the method half on that class with a second tab seeing every change,
  the derived method, the header classified and refused in place, the new version created, the old
  class listed retired and read-only, two descriptor versions in `inspect.object`, the export, the
  class and the package removed; the pure parts in `tools/tests/test_browser_check.py`.

**Security (D.8).** Unchanged: class and package editing is what evaluation already grants to the
token holder (RCE by design), every change goes through the one writer and refuses before effect,
and under `--sources-dir` the writes stay the Tonel files of one directory (a removal deletes
nothing). No new surface, no new asset, the CSP and the token flow as they were.

## Amendment (ADR-022: `diag.levelZero`, Level 0 attempts in the tools, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: the diagnostics namespace gains
`diag.levelZero`, the provisional-attempts view (`diag.attempts`) lists Level 0 attempts with the
badge *Level 0*, and `tools/browser_check.py --attempts` gains the leg `attempts.level0` (N.3; slice
E9.2); no operation grants anything new, and `lifecycle.*` is unchanged.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the readers
`diag.levelZero` will answer — `RuntimeDiagnostics levelZero` (the record of the session's mode and
counts, every count 0 before WS-L1.1) and `levelZeroMode` —; `manytalk serve --level0` accepted, a
served image inheriting the session's flag (A.1). No tool operation changed.

*Built in slice WS-E9.2 (2026-10-30; the notes "M8, the 0.1.x cuts and the Workers column"):*
`diag.levelZero` over `RuntimeDiagnostics levelZero`, the Level 0 attempts' records in
`diag.attempts` (WS-L1.2's four elements named, counted apart), the badge *Level 0* beside
*diagnostics* with the session's counts and each attempt's row marked in the Kind column, and
`--attempts`' Level 0 steps.

## Amendment (D42, slice WS-E9.0, 2026-10-29): durable tool sessions

The administrator's decision D42 (2026-10-29; ADR-022 L.4 as amended, the roadmap's D42 row) amends
this record after the administrator found that a long evaluation left a tab's tools unresponsive
while its menu still switched views, and that a reload started a new session and left the old one
unreachable — its evaluation's result going to a closed socket, the workspace's text, the browser's
selection and the inspector's objects lost. Their words: "I follow your proposals regarding the
Browser changes with one change: the workspace should not get the cancel button, but stay unreactive
with a cursor icon indicating this. The cancel button should appear in the process tab, similar to
ending another connection." Built by slice WS-E9.0; the amendment notes in the Decision and in the
M5 and M7 notes above mark the sentences it reverses ("A reconnection is a new session", "during
which its session answers nothing"). The listener's own row (one actor row with its current turn's
pid) is WS-E9.2's.

## Implementation notes (M8, durable tool sessions, WS-E9.0, 2026-10-29)

Slice WS-E9.0 builds D42 in `corpus/Web-Server`, `corpus/Web-Tools`, `web/`,
`tools/browser_check.py`, `crates/manytalk/tests/serve.rs` and the documents (the shapes in
`docs/use/web-tools.md`, the departures in ADR-022's notes of the slice). It adds no primitive and
changes no runtime file. What landed, with the decisions the stream had to make:

- **The session id and the listener's table.** The connection table is also the table of the
  sessions: a record whose task runs a session holds its id (a `SessionToken`), its number and the
  reference of its request queue (`ServerConnection >> beSession:number:queue:`). A connection
  task that completed an upgrade asks the listener `attach:handle:queue:token:` with the id the page
  presented (`HttpRequestHandler >> presentedSession`, the upgrade's `session` query parameter, read
  after the token check), its handle, a fresh queue's reference and a fresh `SessionToken`; the
  listener compares the presented id with every live session's, each in constant time and without
  stopping at the first match (`sessionPresenting:`), hands a matching live session the socket — a
  `SessionRequest` `#attach`, a value, on its queue, never waiting (`#busy` when the queue is full)
  — and answers `#attached`, or makes the asking task's record a new session under the next number,
  which it answers. **Decided here:** the listener, the table's one writer, is also the one place an
  id is looked up and the one producer of every session's queue, so a hand-over and a retirement
  never race: `retireSession:` (a session's grace period ended) and `cancelConnection:` forget the
  id before anything else, and an id forgotten attaches nothing — a page presenting it starts a new
  session.
- **Two processes per session; the split's line** (`ToolSession class >> evaluatorOperations`). The
  task that became a new session names itself `session <n>`, records its pid and runs the
  `ToolSession` as the session's front process (`serveAs:token:queue:control:`), which spawns the
  session's evaluator actor `session <n> evaluations`, a `ToolEvaluator` — a `ToolSession` without
  a connection, whose `answer:` handles one forwarded request in a turn and answers the reply's JSON
  text. `eval.evaluate`, `inspect.object`, `inspect.fields`, `inspect.id`, `inspect.release`,
  `inspect.elements`, `diag.owner` and `lifecycle.regions` go to the evaluator; everything else is
  the front process's. **Decided here — the evaluator is an actor** rather than a plain process
  whose evaluations run as structured children (D42's example): a structured child's own regions
  retire with it (`OwnedRegion create` in a child makes a region of the child's domain, and a
  `SharedRegion` it creates is managed by the child), so the Regions view's kept regions and a
  shared region's management would end with each evaluation; a turn's regions and allocations are
  its actor's (ADR-017 A.3), so what an evaluation answered — an object, a region it owns, a shared
  region it manages — stays the session's after the turn, and a cancelled turn ends alone, the actor
  and its other objects going on (ADR-017 D.2). The mailbox serialises the evaluator's requests in
  their order, which is D42's "requests for the second wait for it". A side effect the page shows:
  an evaluated object's owner is the evaluator actor (`diag.owner`: `actor`, the evaluator's
  reference hash) where it was the connection task.
- **The detached session and the grace period.** The front process's loop (`serveSlice`) pushes the
  transcript and code changes, delivers the evaluator's answers in the order of the requests, takes
  the listener's requests and handles one message per poll slice. When its connection ends it
  detaches, keeping its subscriptions, and waits for a reattach for `detachedGraceMillis` (60 000
  ms) and while an evaluation runs, then the grace period again; then it retires — asks the listener
  to forget its id, closes what was handed over meanwhile, closes its evaluator, ends. An evaluation
  answered while no connection that asked for it is attached is kept and pushed as `eval.completed`
  on the next connection; an earlier connection's other answers are dropped. **Decided here:** the
  session decides its own retirement, asking the listener, rather than the listener timing it out —
  only the session knows whether its evaluation runs —, and a connection handed over in the moment
  between the listener's answer and the session's end is closed, so its page starts a new session.
  A session that ends — retired, its task cancelled (`server.cancelConnection`, the server's stop)
  — closes its evaluator and its connection in `finish`, the connection with a close frame (status
  1000) where the task's `ensure:` used to drop the socket without one; the pages reconnect either
  way, and `serve.rs`' clean-stop and cancel tests accept the close frame and no other.
- **The takeover.** An `#attach` while attached pushes `session.takenOver { number }` on the older
  connection, closes it and adopts the newer one; the older page's client enters the state
  `takenOver`, does not reconnect, and offers **Take it back** (connect presenting the id: a
  takeover the other way) and **New session** (forget the id: a session of its own).
- **The cancel** (`server.cancelEvaluation { pid }`, the Processes view's **Cancel…** on an
  evaluation's row, own included). The evaluator's turn records its pid in the control cell's third
  cell while an evaluation runs (`ToolEvaluator >> evaluate:id:`, cleared by an `ensure:`). The
  front process cancels its own evaluation through the actor request it made, a `Task` owner-bound
  to it (ADR-011 C.5); another session's through the listener (`HttpServer >> cancelEvaluation:`),
  which finds the session by that cell and hands it a `SessionRequest` `#cancelEvaluation`, so the
  session cancels its own request — no session holds another's capability, and the listener holds no
  evaluation's capability either. The evaluation's reply is `evaluationCancelled`.
  `server.evaluations` lists the turns the sessions' evaluator actors run now (read from
  `RuntimeDiagnostics actors`, an evaluator being named after its session), which may for a moment
  be an inspector request's turn, whose cancel the session then refuses (`notFound`).
- **The page.** `app.js` keeps the id in `sessionStorage` (`manytalk.session`; the client's
  `session` getter leaves it out), presents it when it connects, keeps an evaluation's request
  pending across a closed socket (its outcome comes as `eval.completed`, which also reaches a
  reloaded page's workspace), allows one evaluation at a time per session (`client.evaluating`), and
  closes a connection that brings no `session.attached` within five seconds. The workspace and the
  inspector do not react while an evaluation of their session runs — buttons disabled, the editor
  read-only, `pointer-events: none` inside and `cursor: wait` over them —, with no Cancel there.
  The workspace's text and selection (`manytalk.workspace`), the browser's selection
  (`manytalk.browser`) and the inspector's handle and trail (`manytalk.inspector`, reopened once no
  evaluation runs) are kept in `sessionStorage`. The Processes view marks evaluation rows and their
  **Cancel…**, and the rows of other sessions' front processes keep theirs
  (`server.cancelConnection`).
- **Security** (`SECURITY.md`'s paragraph). The id grants reattaching to its one session — which the
  token already grants — and is valid only with the token; it is never printed, logged or shown, and
  no diagnostic answers it. The CSP, the token flow, the loopback binding and the assets' paths are
  unchanged; no new asset, and the served bytes are still the files', `web/embed.py` now cutting a
  file of more than 8192 bytes into literals that `WebAssets class >> join:` puts back together
  (`web/EMBED.md`; ADR-022's notes of the slice, departure 9).
- **Verification.** `ToolSessionTest` (6 new: a request answered while the evaluation runs, a
  reattach with the evaluation running and its result after it, the grace period's end and its
  extension by an evaluation, a takeover, the own cancel leaving the session and the inspector's
  other objects, another session's cancel through the listener and the session's side of it) and
  `HttpServerTest` (4 new: the table's attach, new and retire, the hand-over of a cancel, the id
  checked only after the token, `SessionRequest` a value) under both executors and the
  fault-injection build; `crates/manytalk/tests/serve.rs` (one new test over real sockets; every
  connection's first frame read as `session.attached`; the names `session <n>`); the browser checks
  `--reload`, `--busy`, `--cancel-evaluation` and `--takeover`, and every earlier leg adapted to
  the session names and to the evaluator as an evaluated object's owner and a scope's owner.

## Amendment (ADR-022 J row 7, slice WS-E9.1, 2026-10-30): implementors and senders

ADR-022's hand-over row 7 (decided as tabled by the administrator, D40 question 7) gives the browser
a method menu over a selector index that `PackageManager`, the one writer of code modification,
maintains. The `code.*` namespace gains two read-only operations, answered by a session's front
process (they read no object of the session; ADR-008's split as amended by D42):

| Operation | Arguments | Answers |
|---|---|---|
| `code.implementors` | `{ selector, from?, limit? }` | `{ selector, kind, note, total, from, limit, methods: [{ class, side, selector, package, protocol }] }` — the classes bound to their names whose instance side or class side defines the selector in its own method dictionary, sorted by class and side (`PackageManager implementorsOf:`, the manager's index, exact when it answers) |
| `code.senders` | `{ selector, from?, limit? }` | the same shape — the methods whose literal frame or one of their blocks' holds the selector, sorted by class, side and selector (`PackageManager sendersOf:`, the index's methods walked in the manager's turn) |

Both are logical reflection (§28.1): every row is the browser's address of a method, its package
and protocol read through `Behavior` and `CompiledMethod` as the other `code.*` operations read
them; nothing is compiled, installed or granted. They are bounded and paged — at most `limit` rows
(100 when absent, 1 to 1000) from the 1-based position `from` on, `total` counting all —, `kind`
names a selector the compiler sends by `sendSpecial` (`special`) or compiles inline (`inlined`),
whose sends no literal frame shows, with the browser's `note`; `badRequest` for a missing or empty
selector or a mistyped `from` or `limit`, `refused` inside a transaction (the manager's request is
refused before effect, ADR-019 H.4). The page's **Method ▾** and a selector's context menu open
them in a list that browses each method (`docs/use/web-tools.md`, "The browser"). No new asset kind,
no new tag, the CSP unchanged. The shapes are in `docs/use/web-tools.md`'s protocol, the index's
design in ADR-022's notes of slice E9.1.

## Implementation notes (M8, the 0.1.x cuts and the Workers column, WS-E9.2, 2026-10-30)

Slice WS-E9.2 (ADR-022 J row 9 and L.5 as amended by the administrator's decision D43) ships the
names D37 cut from 0.1 and the processes tool's Workers column, in `corpus/Web-Tools`, `web/`,
`tools/browser_check.py` with `tools/browser_legs.py`, and a small runtime change (the shapes in
`docs/use/web-tools.md`, the account in ADR-022's notes of the slice). What landed, with the decisions
the stream had to make:

- **`diag.workers`** answers `RuntimeDiagnostics workers` (a new diagnostic primitive,
  `workersSnapshot`): the executor, its worker threads, the busy ones, those running a speculative
  attempt, the idle ones polling for work and asleep, and the same per pool. **Decided here:** a
  worker is busy while it publishes a run (below) — the asking session's own worker always —,
  idle otherwise; the spinning and sleeping counts are the scheduler's idle bookkeeping. Counts
  only: §31 lets a diagnostic expose physical workers, and this one answers them by number, never
  which worker runs what (ADR-006 hook 10 stands; `SECURITY.md`'s "no worker identity" too).
- **The Workers column** (D43). Each worker publishes the process it runs — one word per worker
  on its own cache line, written relaxed at a run's start and end by the executor and read by the
  diagnostics only, a speculative attempt's shell under its owner's pid and marked —, and
  `RuntimeDiagnostics processes`' records gain `workers` and `workerParts { running, attempts,
  members }`: the worker running the process, those running its attempts, and those running a
  member of its structured operations at any depth, read through the ledger's structured ancestry
  (a fork's parent is its scope's owner, an invocation's its operation's). **Decided here:** the
  count is inclusive — an evaluation's row counts its members' workers and each member's row its
  own —, so the column answers the administrator's question ("how many workers are active for this
  process") rather than partitioning the busy workers, which the line above the table counts. And
  the snapshot names a process another worker runs: under the parallel executor it is read while
  the world is stopped for a moment whenever another worker runs anything, each running worker
  publishing its process's object and steps as it parks, where before the slice such a row showed
  neither name nor steps (its worker holds the process). The caller's own row comes first, so that
  `ConnectionTask class >> activeProcessPid`, which finds it by its name, meets it before any
  namesake now that other running rows have names.
- **`lifecycle.actors` and `lifecycle.closeActor`** (ADR-021 D.7; E9.0's note). The session lists
  the actors it holds a handle for: its evaluator actor (whose control its front process holds,
  as the evaluator's spawner), the listener actor, the sources writer, and the actors its
  evaluations answered — an `ActorControl` (kept with its reference, taken in the evaluating
  process, the control's principal) or an `ActorReference`, at most 16 —, each with the pid of the
  turn it runs now, so that the listener and each evaluator are one row whose turn changes (the
  administrator's complaint in D42). **Decided here:** the close goes through the control only when
  the asking process is its principal (`ActorControl >> close`, ADR-017 E.2) — and a durable
  session's evaluations run in turns of its evaluator, each a fresh process, so an actor an earlier
  evaluation spawned is listed but not closable from the page: its evaluator keeps the control,
  hands the front process the reference through a queue (`ToolEvaluator >> shareActorsThrough:`),
  and the row says why. Making a later turn of the spawning turn's actor speak for such a control
  would be a change of ADR-017's authorization rule, not of the tools (ADR-022's notes of the
  slice). The session's own evaluator is not offered either (it closes with its session; Cancel…
  cancels its evaluation), nor the listener (Stop server…).
- **`inspect.elements { ref, from, limit }`** pages an object's indexed elements through
  `basicSize` and `basicAt:` under the session's authority, at most 256 a request (D.3), 64 by
  default, each described as a field; a protocol object answers none.
- **`diag.levelZero` and the Level 0 attempts** (ADR-022 N.1, N.3; the amendment of
  2026-10-29). `diag.levelZero` answers `RuntimeDiagnostics levelZero` under its names — the mode
  (`restricted` under `serve --level0`, `disabled` otherwise), the candidate sends, the attempts
  issued, accepted and dropped with the drops by cause, the observations that helped or waited, the
  rewinds, the predictor's suppressions, the attempts live —, counts only. `diag.attempts` names
  the four elements a Level 0 attempt's record appends to a transaction's seventeen (`kind`,
  `class`, `selector`, `slot`) and counts those records apart (`level0`, `level0ByState`).
  **Decided here:** a transaction's record keeps no `kind`, and `byState` counts the transactions
  alone, so that no tally mixes a transaction's states with an attempt's; `total` stays every
  record. The page's *Provisional attempts* carries the badge *Level 0* beside *diagnostics* while
  the mode is `restricted`, a line of the session's counts, and a **Kind** column marking each
  attempt's row *Level 0* with its method and slot.
- **Verification.** `ToolSessionTest` (8 new, 2 adapted) under both executors; the browser checks
  `--cancel` (another session's task cancelled from the Processes view, its tab reconnecting to a
  new session) and `--workers` (the column under `serve --parallel`, which `tools/browser_legs.py`
  starts for that leg), `--inspect`'s pages and `--attempts`' Level 0 steps (its server under
  `serve --level0`: an attempt held at its completion listed from a second tab), beside every
  earlier leg.

## Implementation notes (the busy actor's test under `--parallel`, WS-K16, 2026-11-12)

Slice WS-K16 (on main 79938907; ADR-032 G.4's prerequisite) examines the intermittent failure of
`ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` that WS-P8.5 recorded (ADR-031's notes
of the slice, `RESULTS.md`): "Expected 43628 but was 43630", the turn's pid the actor's record
answered against the `lifecycle.actors` row's.

- **Reproduced** on main's release build with `manytalk test --filter
  'ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles' --parallel --workers 15 --seeds
  1..3000`: four sweeps, one failing seed each (1722, 293, 154 and 585), always off by two —
  4 runs in 12 000, about one in 3 000. Under the reference executor all 3 000 seeds pass.
- **The cause: the test's assumption, not a race of the runtime or the tools.** After `Actor
  spawn:` the test sent `waitOn:` and took the first active turn the actor's record showed for
  that message's turn. A scratch copy of the test recording the actor's record at each step
  showed, at the failing seeds (360, 2761 and 134 of three further sweeps), the same sequence:
  after the evaluation answered, the init turn active (pid P, nothing queued, no turn ended);
  after the send, `waitOn:` queued behind it; the test's read naming P; then P + 2 active (P + 1
  the future's process), nothing queued, one turn ended — and the row, read later, naming P + 2.
  Read together, the record and the row never disagreed. Nothing promises the order the test
  assumed: `actorSpawn` starts the init turn and answers the control (ADR-017 E.1), "messages
  accepted before the init turn ends queue behind it", and turns start in acceptance order
  (Foundation §15.3); a send returns once accepted (§15.1). So when the evaluation answers, the
  init turn may still run, and under the parallel executor it now and then still did when the
  test read; the reference executor ran it to its end at the evaluation's yield points at every
  seed tried.
- **The fix, in the test** (`corpus/Web-Tools`; no runtime or tool code changed). The schedule
  script also holds the actor's first arrival at the runtime's checkpoint `#actorTurnEnded` — its
  init turn's end (ADR-018 I's occurrence binding) — until the test has sent `waitOn:` and arrived
  at `#toolBusyActorQueued`; meanwhile the record must show the init turn active with the message
  queued and no turn ended, and `lifecycle.actors` names that turn. The test then waits for a
  record with an active turn and nothing queued — the message's turn, which runs until the close
  — and takes the pid from that record; it asserts one turn ended, a pid other than the init
  turn's, and the row's pid equal to it. No assertion was loosened and no sleep added. The window
  is now in every run: with the old wait in its place the test fails at every seed of 1..100
  under both executors (the record it takes counts no ended turn).
- **The same pattern elsewhere**: none in `Web-Tools` or `Web-Server`. The tests that compare a
  turn's or a process's pid with a diagnostic read it after a condition the pid's own turn sets:
  `testListsADurableSessionsActorsAndTheTurnsTheyRun` and
  `testADurableSessionAnswersWhileItsEvaluationRuns` (the pid the evaluator's turn writes into the
  control cell while it runs, held at a checkpoint), `testListsWaitChainsAsDiagnostics` (the
  fixture's cell its `waitOn:` turn sets),
  `testListsTheActorsItsEvaluationsAnswerAndClosesAnIdleOne` (the init turn's end awaited),
  `testWaitChainsShowAWaitingAccessAndItsCycle`, `testListsAnAttemptWaitingForAccessAtItsRetryPoint`
  and `HttpServerTest>>testCancelsAConnectionThroughTheTable` (named processes parked on a known
  wait). Outside these packages `ActorReclamationTest >> spawnBusyNamed:until:` waits for any
  active turn, which the init turn satisfies, but reads no pid: the actor is kept busy either
  way.
- **Verification** (the slice's commit, the same release build): the command above, three sweeps
  of 3 000 seeds, no failure (9 000 runs; about 35 s a sweep, where main's took 25 s: the held
  init turn); the test under the reference executor over 3 000 seeds, and under `--level0` and
  `--level0=broad` over 300 seeds of each executor; `Web-Tools` and `Web-Server` (194 tests) under
  both executors.

## Amendment (ADR-035 C.4, D.5; D119; slice WS-MC1a, 2026-11-20): the MCP workspaces

The image gains an MCP endpoint (`corpus/Mcp-Server`), whose workspaces are durable tool sessions
of this record's two processes (D42) with the role `mcp`. A workspace's front process runs a
`ToolSession` made a workspace (`beWorkspace:named:`) over an in-image channel (`McpChannel`, two
`SharedQueue`s of request and reply texts) instead of a WebSocket: it is named `session <n> mcp
<name>` — the session row the Processes view shows with the role word `mcp` and the workspace's
name —, its evaluator `session <n> evaluations` as a tab's; `session.attached` gains `role` (`tab`
or `mcp`). Its number is the listener's next (`HttpServer >> reserveSessionNumber`) when tabs share
the image, so a tab and a workspace never share a number. A workspace is the endpoint's, not a
connection of the listener: its row offers no `server.cancelConnection`, and its evaluation is
cancelled through its own session's request, as a tab's is. The handle naming a workspace (`w` and
16 hex digits of operating-system entropy) is a name, not a capability (ADR-035 C.4). The read-only
profile (`--mcp-tools read`, D.5) lists and answers browsing, the transcript, `image_info` and the
diagnostics alone. No route, token or header changes here: `/mcp`, its token of its own, the
`Host` and `Origin` checks are WS-MC3's.

## Amendment (ADR-035 C.5, D.3; slice WS-MC3, 2026-11-21): `/mcp`, two tokens, `Host`, `Origin`

- **The route.** Under `manytalk serve --mcp` the listener serves `POST /mcp` (and `DELETE /mcp`,
  which ends a legacy session) beside the page and `/ws`: the image's MCP endpoint over Streamable
  HTTP. Each request is a connection task, as every request is (one request per connection,
  `Connection: close`); the task hands the message to the endpoint's inbox and waits for the reply,
  a JSON object or an event stream (`text/event-stream`, `X-Accel-Buffering: no`). `GET /mcp` is
  `405`; without `--mcp` there is no `/mcp`. The route's values cross into the listener actor and
  every connection task as one value, `HttpMcpRoute` (the MCP token's text, the inbox's reference,
  the exchange class), a field of `HttpListenerSpec`.
- **Two tokens** (the administrator's decision D119, question 9). The page's token stays as this
  record has it: printed once on the serving line, presented as `?token=` by the page and the `/ws`
  upgrade — and, with `--token-file`, written with the URL to that file. Under `--mcp` the server
  has a second, the **MCP token**: 16 bytes of operating-system entropy, made afresh at every start,
  presented only as `Authorization: Bearer <token>` on `/mcp`, compared in constant time, written
  alone to `--mcp-token-file` (by default `~/.manytalk/tokens/<port>.mcp.token`) and never printed.
  Each opens its own routes alone: the page's token on `/mcp` is a wrong token, `401` with
  `WWW-Authenticate: Bearer`; the MCP token on the page or `/ws` is `403`, as any wrong token there.
  Both tokens are made by `manytalk serve`, apart from the image's body, and handed to the image
  (ADR-035 J.9), so that a supervisor can later hold them across a restart.
- **`Host` on every request** — the page, the assets, `/ws` and `/mcp` —: it must name
  `127.0.0.1:<port>` or `localhost:<port>` (the name in any case), else `403` once the head is
  read, before the token and before any body; **`Origin`** on `/ws` and `/mcp`: present and not
  the server's own (`http://127.0.0.1:<port>`, `http://localhost:<port>`), `403` before the token.
  On `/mcp` the MCP token and the method are checked before the body is read too, and a body above
  1 MiB with the token is `413`. A page that DNS rebinding pointed at the loopback fails before any
  token is read; the token still decides.
- **The read-only profile** (`--mcp-tools read`, D.5) is, over HTTP with the MCP token of its own,
  a boundary for an agent that never sees the page's token: no request on `/mcp` evaluates,
  changes code or cancels.

Unchanged: the loopback binding, the page's token flow, the one task per connection, the bound of
a body (1 MiB), the security headers of every ordinary response. The protocol, the process model
and what the slice verified are ADR-035's implementation notes of slice WS-MC3.

## Amendment (ADR-035 J.6, J.7, J.9; D122; slice WS-RJ1, 2026-11-24): the listener and tokens across a restart in place

Only what WS-RJ1 needs; supervision is WS-RJ2's. `rewind_image` (J.7) rebuilds the image and
serves a new one in the same `manytalk mcp` process, the stdio channel kept: the MCP session needs
no token and none is made. With `--web-port`, the old image's listener stops with its image and the
new image binds the same port again with a **new page token**, written afresh to `--token-file`
(mode 0600) — a tab reconnects with the new URL, and between the two a local process could bind the
port: J.6's held listener (the parent binding once, handing it to each child) is WS-RJ2's. Under
`serve --project --mcp` the listener and both tokens are the server's for its whole life, so
`rewind_image` is refused there with the fix (restart the server; its start recovers a session a
crash left), until WS-RJ2 holds the listener and the tokens across a restart. The change journal
keeps no token: a line holds a workspace's handle (a name, C.4) and the session's id, never the
page's or the MCP token, and its directory is owner-only (SECURITY.md).

## Amendment (ADR-035 K.3; D140; slice WS-MV1, 2026-11-24): `changes.subscribe`

A tab subscribes to the image's ordered stream of code changes:
`changes.subscribe { since?, life? }` → `{ seq, life }`, the seq `SystemChangeNotifier` published
last and the stream's life (the run of the image; a since of another life is replayed as a gap and
the whole ring); with `since` the notifier first replays from its ring of 1 024 records what came
after it, a gap first for what the ring no longer holds, in the same turn as the subscription. The
session pushes each record as
`changes.changed { kind, class, side, selector, epoch, seq, package, origin, workspace, time }`
(`origin` the writer in the change journal's words, `time` when the change was made) and each gap —
a full queue, a `since` older than the ring, a change no record announced — as
`changes.gap { lost }`, after which the page reloads its views and checks its open editors (WS-MV2).
`changes.unsubscribe` → `true`; the end of the session withdraws the subscription and, since the
tab's dependent registrations end with it, releases them in the dependency registry.
`code.subscribe` stays for an older page. The security model is unchanged: the stream carries what
`code.changed` carried, plus who made a change (a session's number, a workspace's handle) and its
package, to a holder of the page token, who already has full control of the image. The shapes are in
`docs/use/web-tools.md`.

## Amendment (ADR-035 K.2, K.3; D140; slice WS-MV2, 2026-11-24): the views, the bases, the activity

The page's **views** register what they show: `changes.watch { view, items }` →
`{ view, seq, count }` replaces the named view's registrations (`items` the aspects
`{ kind, class?, side?, selector?, package? }`), the view a dependent of its own in the registry
(the tab's session number and the view), whose notices the session pushes as `changes.changed` with
`view` and `aspect` and whose gaps as `changes.gap { view, lost, dropped? }`; a tab's own changes
reach none of its views. The stream of WS-MV1's amendment stays whole — the page's Changes view
reads it —, with `changes.list { limit? }` (the ring newest first) and `changes.versions { seq }` (a
record's two sources). `changes.marks` answers what the MCP workspaces' registrations name, by owner
word. The editors' **bases**: `code.save` and `code.defineClass` take `absent: true` for a New pane,
refused `stale { exists: true }` when the target exists, and `code.defineClass` takes
`base: { definition, comment, state }` — `state` the class's deciding parts `code.class` answers —,
refused `stale { definition, comment, state }` when the class changed since (the deciding parts and
the comment compared in `PackageManager`'s turn) and `stale { removed: true }` when it was removed;
`code.source` answers `retired`. Since the slice's review a new version of a class, its removal and
its definition under the name make a save of any of its methods on an earlier epoch stale.
`activity.subscribe` / `activity.unsubscribe` → `true` subscribe the session to the **listener's
activity**, pushed as `activity { kind, session, role, name, time }` — sessions and MCP workspaces
opened and closed, evaluations and test runs started, ended and cancelled — or
`{ kind: gap, lost }`. The security model is unchanged: everything here reaches a holder of the page
token, who has full control of the image already; the marks name a workspace's handle and what its
registrations name, never the model's text, and the activity a session's number, its role and a
workspace's name, never an evaluation's source or result. The shapes are in `docs/use/web-tools.md`.

## Amendment (ADR-035 J.6, J.9; D122 J5 (b); slice WS-RJ2, 2026-11-24): the listener and tokens a supervisor holds

`manytalk serve --project --mcp` is a **supervisor** with a child process of the same binary that
serves the image (ADR-035 J.6). The parent **binds 127.0.0.1:`<port>` once and keeps it**, makes
both tokens once, writes their files once — before the serving line, once the first child serves —
and keeps them across every restart of its child; it hands the tokens and the port to each child
through the pipe pair to it, never on a command line or in the environment.

- **The private hop.** Each child binds a listener of its own on 127.0.0.1 at a free port — bound
  by the host, adopted into `mt-net`'s handle table (`ServicePool::adopt_listener`) and served by
  the image through its handle (`McpHttp serveOn:listenerHandle:…`, `HttpServer >>
  adoptListenerHandle:`) —; the parent accepts every connection on the held port and copies its
  bytes to and from a connection to the child's port, a half-close passed on. The image's `Host`
  and `Origin` rules and its URL name the held port, which is the one a browser or Claude Code
  connects to, so they read as before; a request a client sends straight to the private port is
  refused by the same rules, and its tokens are the same.
- **The handshake** (as fixed after the slice's review, M1). Each child has two secrets of 16 bytes
  of operating-system entropy as hex, fresh for each child and handed to it through the pipe: the
  parent's and the child's greeting. On every connection the adopted listener accepts, `mt-net`
  first reads the parent's secret (within a second, compared in constant time) and only then
  writes the greeting, before the image reads anything; a connection that sends anything else is
  closed unanswered. The check is off the serial accept (as fixed after the re-check): a
  connection whose secret is there passes at once, any other waits among at most 64 pending ones,
  looked at without blocking and dropped after its second, the oldest first when the set is full,
  so that a process that connects and sends nothing delays no genuine connection. The parent forwards **nothing** until it has read the greeting and compared
  it in constant time. So no local process that connects to the private port learns the greeting,
  and one that binds a dead child's private port — or, on Windows, takes it with `SO_REUSEADDR` —
  receives at most that dead child's parent secret, which opens nothing, and never a client's
  request or its tokens; the parent also stops routing to a child before it kills it and when it
  stops it. The first version wrote the greeting to every connection, so that any local process
  could learn it and replay it from a port it took after a child's death.
- **What a restart keeps and what it does not.** The URL, the page's token and the MCP token stay:
  a tab reconnects to the same URL (a new session, D42), and Claude Code's next request reaches the
  new image with the same `Authorization`. A legacy MCP session (`Mcp-Session-Id`) is the image's
  and ends with it: its next request is `404`, after which a client starts a new session, as the
  2025-11-25 revision has it. A `POST /mcp` whose child died before a byte of its response came back
  is answered by the parent with JSON-RPC's own shapes (a tool error, tag `restarted`), its status
  `200` — or, when its event stream had begun, as the stream's last event —, and only when the
  request carries the MCP token and names the held port in `Host` (and `Origin`, if any), as the
  image would check it (D.3); nothing else is answered by the parent, and no page is served by it.
- **Signals and stops** as before: a `stop` line, the end of a watched standard input and the
  page's **Stop server…** stop the image cleanly and then the parent, which removes both files;
  `SIGHUP`, `SIGINT` and `SIGTERM` remove them and end the parent as D134 has it, and the child
  ends at once with it.

`manytalk mcp --web-port` is not supervised this way: its listener is the child's, and a restart
binds the port again with a new page token in `--token-file`, as WS-RJ1's rewind does (its
amendment above); the MCP session over stdio has no token. Unchanged: the loopback binding of every
listener, the tokens' making and checking, `Host` and `Origin`, the bound of a body. The process
model, the watchdog and the tests are ADR-035's implementation notes of slice WS-RJ2.

## Amendment (ADR-T01 F row H4; slice tessera-hood-connect, 2026-12-01): outgoing connections, loopback only

The image makes **outgoing** TCP connections too, under the rule that binds its listeners: to
`127.0.0.1` only. `netConnect` (`NetSocket class >> connectToPort:timeoutMillis:`) takes a port, 1
to 65535, and nothing else, so the image has no way to name another host; `mt-net`'s connect
operation refuses every address other than loopback with `RemoteBindingRefused`, as its listen
does, and no command, option or primitive allows one. It exists for TESSERA's replicas, which run
as processes on one machine and talk over loopback (ADR-T01, milestone TM3).

- **The connection** is the one an accepted connection is: the same handle table, the same reads,
  writes, shutdown, close and hand-over, held by the process that connected (slice WS-MV3b's
  holders), so that no other process of the image can use it.
- **A refusal is an answer.** A granted port nothing listens on, or an attempt the listener
  resets, answers `nil`, and so does an attempt not made within the caller's time limit or,
  without one, the operating system's own; any other failure signals `NetError`. The messages
  name no address, as every `mt-net` message.
- **A port must be granted** (TESSERA's decision T32, 2026-12-01; slice tessera-hood-grant,
  which amends this amendment). Before any attempt the host admits a port only when one of the
  image's own open listeners is bound to it — whichever of its processes bound it, from the
  `netListen` until its close; one closed since no longer counts, since another program may bind
  its port the next moment — or when the process was started with `manytalk run --connect <port>`
  (repeatable: a node's peers, a caller's server). Every other port fails the primitive, and
  `NetSocket` signals `NetError` naming the rule — never `nil`, which says "try again". A grant
  names a port, never an address; `test`, `serve`, `mcp` and every other command grant none.
- **What it adds to the threat model** (SECURITY.md): code that runs in the image — an evaluation
  is remote code execution by design — reaches the image's own listeners and the loopback ports
  its process was started with, and is refused every other local service and every other host.
  Slice tessera-hood-connect built the primitive without a grant, so that code in the image
  reached any service on the machine's loopback, as a local process can; T32 closed that. A
  service on a granted port that trusts every local connection trusts the image's too.

Unchanged: the loopback binding of every listener, the tokens, `Host` and `Origin`, the bounds of a
request. The rest is ADR-T01's implementation notes of slices tessera-hood-connect and
tessera-hood-grant.

## Amendment (ADR-T01 F rows H7 and H8; slice tessera-carrier, 2026-12-24): secured connections and pending places, still loopback only

A connection of the image can carry TLS 1.3. Nothing else about where it may come from or go to
changes: every listener and every outgoing connection stays on `127.0.0.1`, and no command, option or
primitive of this slice allows another address (T70's addresses are a slice of their own). `serve` and
`mcp` neither secure a connection nor set a rule for pending places; their traffic is what it was.

- **What securing is for.** The carrier keeps a connection's bytes secret and whole and gives both
  ends one binding. It says nothing about who the other end is: its certificate proves nothing
  (TESSERA §6.5.4, edition 16 R9.4). An image that needs to know proves it over the binding, inside
  the connection. So a secured connection is no substitute for the token of `serve`, and the open
  question of TLS for remote development stays open: a browser needs a certificate it can judge.
- **One way in.** `netSecure` gives a carrier to a connection of which no byte was read or written,
  once, as the initiator or the responder. From then on no operation reads or writes a plain byte of
  it: reads and writes wait for the handshake's end, and after a failure both fail.
- **Pending places beside the admission** (WS-RJ3). Both bound what a stranger who reaches the port
  can hold. They stay two rules, and a listener is held to one of them:

  | | the admission of `serve` | the pending places (`netPending`) |
  |---|---|---|
  | waits for | the head of an HTTP request, which the pool reads itself | the image's word that the connection has opened (`netOpened`) |
  | the image sees the connection | after it | from its acceptance on |
  | when full | closes the oldest | accepts none; the next wait in the listener's backlog |
  | the bound | by the process's descriptors | the image's: places and a deadline, one rule a process |

  What they share is the accept loop and its gate in `mt-net`'s pool. Closing the oldest would let a
  stranger who only connects push out a peer that opens honestly, which TESSERA's §6.5.4 gives the
  whole of its deadline.
- **What it adds to the threat model** (SECURITY.md): `rustls` now reads bytes that whoever connects to
  a secured listener sends. Its errors end the connection they arose on and no other.

The rest is ADR-T01's implementation notes of slice 7c.

## Amendment (ADR-T01 F row H8; slice tessera-network, 2026-12-24): what may listen where

`manytalk run` can be told of addresses beyond loopback, one by one (TESSERA's decision T70). This
amends the two amendments above, "loopback only", for `run` alone.

| | listens on | connects to |
|---|---|---|
| `serve`, `mcp`, `test` and every other command | `127.0.0.1` | its own loopback listeners |
| `run` | `127.0.0.1`, and each `--listen <address>:<port>` | its own loopback listeners, each `--connect <port>` on loopback, and each `--connect <address>:<port>` |

- **A grant is an address with a port, written out.** The address is a literal IPv4 or IPv6 one, the
  IPv6 one in brackets. No name is resolved, since a name says who answers it today and the grant is
  to say where the bytes go. Refused are also what stands for several machines or for all addresses
  of one (`0.0.0.0`, `::`, multicast, broadcast), a zone index, an IPv4 address mapped into IPv6, and
  port 0. Each ends the command with exit status 2 and one sentence before the image loads. The
  address is compared and not its text, so two spellings of one address are one grant.
- **`mt-net` keeps the rule, and not the image.** The pool holds the grants (`Reach`) from the
  process's start. It refuses every other address before it binds anything or sends a packet, and no
  primitive changes the grants.
- **No plain byte leaves loopback.** A connection of which either end is not a loopback address takes
  nothing but a carrier: until `netSecure`, a read, a write and a shutdown fail and close it, and its
  peer has received nothing. That is decided when the connection enters the handle table, from its two
  addresses, for those the image made and those it accepted alike. So an error in the image's code
  can lose a connection, but cannot send anything in the clear.
- **What it does not say.** The carrier does not tell who the other end is, as before. An address
  gives nobody a role: whoever reaches the port may try, and TESSERA's opening decides over the
  channel's binding (TESSERA §6.5.3, §6.5.4). The pending places bound what the others hold.
- **`serve` and `mcp` stay on loopback.** What they offer is the whole image, to whoever holds one
  token: evaluation, code, files. A browser that came from another machine would need a certificate it
  can judge, and the token, the `Host` and the `Origin` checks were designed for a page on the same
  machine. TESSERA needs neither command beyond loopback: its processes are `run`'s. The open question
  of TLS for remote development stays open.
- **Every system asks in its own way** when a program first listens on a network address (the macOS
  and the Windows firewall). ManyTalk changes no setting of either.

`netConnectBegin` came with it: a connection that is begun and answered at once, since a peer beyond
loopback may take a round trip to answer, or never answer. The rest is ADR-T01's implementation notes
of slice 7l.

## Note (2027-01-01): a page that outlives its server

A page that was open when its server ended and another one was started on the same port tried its old token for ever. It can't
learn from the browser why a WebSocket was not opened. After such a failure it asks for `/web/style.css`, which has been public
from the beginning and carries no token. If that is answered and the next WebSocket fails too, the page asks once for itself, `GET
/?token=…` with its token, and `403` is the answer of another start. The page then stops, and its evaluation's request is given up, so that the
workspace can be used to select and copy. Any other answer leaves it trying: a page that took its own server for another one, because
only the WebSocket failed, would give up an evaluation that still runs.

The request with the token is the one that loads the page, to the address that the page came from and that the WebSocket carries
the token to at every try. The token that it puts on the browser's console, as a failed request, is one that opens nothing. Considered and left out:

- **The server tells the page the new token, or an address to go to.** Whoever reaches the port could ask the same. The token is
  shown once, to the person who started the server, and that stays so.
- **The page goes on in place with the new token.** The image is a new one: objects, regions and epochs are gone, and a class that
  was defined in the image alone does not exist. The page that the new address opens begins as every page does.

The new address is pasted by the person, and the page opens exactly this one in a tab of its own, if it is `http:`, holds a token and names
`127.0.0.1` and this page's port; nothing keeps it in the old page. It never puts an address together from its own. The
browser gives the new tab a copy of the old one's `sessionStorage`, so the workspace's text and the dead session's id come along, and that id starts a new
session, as an unknown one does.

## Note (2027-01-01): the page is at home at 127.0.0.1

`GET /` with the right token and the `Host` `localhost:<port>` is answered `307` to `http://127.0.0.1:<port>/` with the same token. The
server listens at `127.0.0.1` alone, and a browser asks `[::1]` first for `localhost`. A page that stayed there presented its token, at every
reconnection and reload, to whatever program listened at `[::1]` by then, and the token opens the image for as long as the server runs.

- **The server does it, not the page.** So none of the page's scripts runs at `localhost`, and nothing is kept in that origin's storage.
- **Nothing is weakened.** The `Host` and the token are checked first, and the answers to a wrong token, `403` without an address, are as before. The
  token goes back in the `Location` header to the one who has just presented it, under `no-store` and `no-referrer`; the body doesn't hold it. `307`
  and not `308`, which a browser may keep.
- **`/ws`, `/web/` and `/mcp` take either name** as before, for clients that are no page.
- **What remains.** The first request goes to `localhost`, if that is what somebody typed. A program that listened at `[::1]` already gets that
  token. ManyTalk prints `127.0.0.1` and opens nothing else.
- **A forwarded port that is there at `[::1]` alone no longer works.** `ssh -L P:127.0.0.1:P` listens at both addresses of the reader's
  computer; where another program of theirs has `127.0.0.1:P` already, it gets `[::1]:P` alone. There `localhost` worked and is sent on to that
  other program now, with the token. Nothing here promises tunnels; whoever makes one takes a port that is free, and opens `127.0.0.1`.
