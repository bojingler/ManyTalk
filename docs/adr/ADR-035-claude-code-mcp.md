# ADR-035: Claude Code with a running image, for application development: an MCP endpoint in the image over stdio (`manytalk mcp`) and Streamable HTTP (`manytalk serve --mcp`), one handler mapped onto the web tools' operations; application projects with a sources root of their own, which write-back alone reaches; a Claude Code plugin with skills, its documentation and its evals

Status: Proposed (2026-11-19). Written at the administrator's request of 2026-11-19 (Context);
documents only, no code changed. Its questions to the administrator are open (the end of the
record).
Date: 2026-11-19
Spec: §28.1, §28.2, §28.3, §28.6, §30.1, §31; §9 to §20 for the skills. ADR-005, -007, -008,
-009, -011, -012, -013, -014, -017, -021, -024; the administrator's decisions D2, D6, D37, D42,
D43.

## Context

**The administrator's words, verbatim.**

- 2026-11-19 14:20: "What would be needed to have a claude code session directly with a running
  image?" Two ways were proposed — a bridge script, and the Model Context Protocol (MCP) in the
  image itself —, MCP in the image recommended, with a design record first.
- 14:34: "Yes, please draft the MCP approach. Please note that this is not intended to cover work
  on MayTalk, but to provide an interface for application development (though I will also use it
  to test ManyTalk that way). So this also requires a dedicated documentation (including setup)
  and likely also a ManyTalk skill set to be used with other claude sessions doing application
  development, telling them how to make use of the dedicated ManyTalk features and functions."

**What ManyTalk has** (each with its source).

- *The web tools' protocol* ([web-tools.md](../web-tools.md), "Protocol"; ADR-008, ADR-021 D): JSON
  requests `{ id, op, args }` over one WebSocket per tab, dispatched by
  `ToolSession >> dispatch:args:id:` — evaluation (`eval.evaluate`, with the compiler's warnings and
  a failure's logical stack), browsing and editing (`code.*`, every change one
  `PackageManager apply:`, the one writer of ADR-021 C.1), the inspector (`inspect.*`,
  `diag.owner`), the diagnostics (`diag.*`, labelled §31 observations), the lifecycle views
  (`lifecycle.*`) and the server's controls (`server.*`). Error tags: `badRequest`,
  `unknownOperation`, `evaluationFailed`, `evaluationCancelled`, `compileFailed`, `stale`,
  `refused`, `notFound`, `notReadable`, `unavailable`, `ownConnection`.
- *A durable session of two processes per tab* (D42; ADR-008's amendment): a front process answers
  every operation that does not read the session's objects at once; an evaluator actor runs the
  evaluations and holds the inspected objects (64 at most, the oldest dropped) and the kept
  regions; an evaluation is cancelled through the request that started it
  (`server.cancelEvaluation`).
- *The server* (`corpus/Web-Server`): HTTP/1.1 on 127.0.0.1 only, one request per connection
  (`Connection: close`), `GET` alone (`405` for any other method), bodies up to 1 MiB, the
  per-launch token as the page's and the upgrade's `?token=` query, checked first. No request's
  `Host` or `Origin` header is checked today. The listener is an actor (ADR-017 J); Rust serves
  bytes only.
- *The sources* (D2; ADR-021 D.6, D.8): `manytalk build <corpus-dir>` reads one root — every
  package directory under it, ordered by `#requires`, a requirement outside the root an error
  (`mt_syntax::tonel::read_corpus`). `serve --sources-dir <dir>` grants one directory, and the
  `SourcesWriter` actor rewrites, after every browser change, the Tonel files of every package
  `PackageManager` knows, creating a missing package directory one level deep. The image records
  no package's origin. A running image is never saved (ADR-021 A7; an M10 item).
- *Tests*: `manytalk test` starts a fresh process per test and seed from the host
  (`crates/manytalk/src/test.rs`); in the image, `TestRunner isolated` runs each test as the fork
  of a `TaskScope` of its own and records its outcome as data (`corpus/SUnit`), with no selection
  by package or selector and no time limit.
- *Dependencies* (ADR-007): the tooling crates are std only unless a record says otherwise.
- *Work in progress*: WS-E10.1 adds the browser's menus, `code.findClass`, `code.references` and
  the class hierarchy; WS-E10.2 adds the System reporter, `diag.system` and
  `system.collectGarbage` — both in `ToolSession` now.

**The protocol** (the Model Context Protocol, read on 2026-11-19; sources at the end).

- *Two eras.* Revision **2026-07-28** (the current, "modern") is stateless: no `initialize`
  handshake, no protocol session, no `Mcp-Session-Id`; every request carries its protocol version,
  client capabilities and client identity in `_meta`; servers **MUST** implement `server/discover`
  (supported versions, capabilities, identity, optional `instructions`); an unsupported version is
  answered with `UnsupportedProtocolVersionError` (`-32022`) listing the supported ones. Revisions
  up to **2025-11-25** ("legacy") open with `initialize`/`notifications/initialized` and may keep
  an HTTP session. A **dual-era** server MAY serve both: modern `_meta` selects stateless service,
  an `initialize` selects legacy semantics for the stdio process or the HTTP session.
- *stdio.* The client starts the server; newline-delimited JSON-RPC messages without embedded
  newlines; nothing but MCP messages on standard output; standard error for logging. Shutdown: the
  client closes standard input, the server **SHOULD** exit, then the client forces it. Cancellation
  by `notifications/cancelled { requestId }`. After an unexpected exit the client **SHOULD**
  restart the server.
- *Streamable HTTP* (modern). One endpoint path, `POST` only (`GET` and `DELETE` answered `405`);
  each request answered with one JSON object or an SSE stream scoped to it (its progress
  notifications, then the response); headers `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name`
  required and checked against the body (`400`, `HeaderMismatch` `-32020`); **closing the response
  stream is the request's cancellation**; no resumable streams; long-lived change notifications
  only through `subscriptions/listen`. Legacy differs: `Mcp-Session-Id`, a `GET` stream, and a
  disconnect that is not a cancellation.
- *Security* ("Security & Endpoint"): servers **MUST** validate `Origin` on every connection
  against DNS rebinding (`403` for a present, invalid one), **SHOULD** bind 127.0.0.1 when local
  and **SHOULD** authenticate every connection. The OAuth-based authorization of the HTTP
  transports is **OPTIONAL**; stdio implementations take credentials from the environment
  instead; a bearer token travels in `Authorization`, never in a query, and an invalid one is
  answered `401`.
- *Tools*: a name (1 to 128 of `A-Z a-z 0-9 _ - .`), a description, a JSON Schema for input and
  optionally for output, `annotations` (`title`, `readOnlyHint`, `destructiveHint`,
  `idempotentHint`, `openWorldHint`), which clients **MUST** treat as untrusted unless the server
  is. Results carry `content` (text, images, resource links) and optionally `structuredContent`;
  a protocol error is a JSON-RPC error, a tool's failure a result with `isError: true` that the
  model reads to correct itself. Servers **SHOULD** list tools in a deterministic order. State
  across calls lives in explicit handles passed as arguments ("Stateful Tools").
- *Resources* (URI-addressed, read with `resources/read`, templates), *prompts* (templated
  messages a user picks), *progress* (`notifications/progress` for a request that carried a
  `progressToken`, its `progress` increasing), *logging* (deprecated in 2026-07-28: stderr or
  OpenTelemetry instead), the *Tasks* extension (long jobs polled by handle) and *MCP Apps* (UI)
  exist; this record uses the first three only (E).

**The client** (Claude Code's documentation, read on 2026-11-19).

- *Runtimes*: v1 on the MCP TypeScript SDK 1.x (legacy revisions) and v2 on SDK 2.0, which adds
  2026-07-28 for HTTP, stdio and connector servers; which one a session uses depends on its
  version and flags (`MCP_SDK_GENERATION`). WebSocket servers (`"type": "ws"`) stay on v1.
- *Configuration*: `claude mcp add` for stdio (`-- <command> [args]`, `--env`) and HTTP
  (`--transport http <url>`, `--header`); scopes local, project (`.mcp.json`, committed) and user;
  `${VAR}` and `${VAR:-default}` expanded in `command`, `args`, `env`, `url` and `headers`; a
  `headersHelper` command whose JSON output becomes headers, run on every connection and again after
  a `401` or `403`; `CLAUDE_PROJECT_DIR` set for stdio servers.
- *Plugins*: `.claude-plugin/plugin.json` (`name`, `version`, `userConfig` with `sensitive` values,
  `${user_config.KEY}` substituted in MCP server configuration), `skills/<name>/SKILL.md`,
  `.mcp.json` at the plugin root, `${CLAUDE_PLUGIN_ROOT}`, `${CLAUDE_PLUGIN_DATA}` and
  `${CLAUDE_PROJECT_DIR}`; a plugin's tools are named `mcp__plugin_<plugin>_<server>__<tool>`; a
  marketplace is a directory with `.claude-plugin/marketplace.json`, added from a local path with
  `claude plugin marketplace add <path>` and read **in place**, a plugin installed with
  `claude plugin install <plugin>@<marketplace>` at user, project or local scope;
  `claude plugin validate` checks manifests; a plugin name may not begin with `claude-`.
- *Skills*: `SKILL.md` with YAML front matter (`name`, `description`, `when_to_use`,
  `allowed-tools`, `disable-model-invocation`, …), descriptions always in context (cut at 1 536
  characters with `when_to_use`), bodies loaded when used and best kept under 500 lines, supporting
  files read on demand; a plugin's skills are invoked as `/<plugin>:<skill>`.
- *Permissions*: rules `mcp__<server>__<tool>` or `mcp__<server>__*`; `readOnlyHint` lets Claude
  Code run read-only calls in parallel, and `readOnlyHint` or `idempotentHint` lets it repeat a call
  pending when an HTTP connection dropped — no annotation skips a permission prompt.
- *Limits*: a call still running after two minutes moves to a background task; `MCP_TOOL_TIMEOUT`
  and a per-server `timeout` bound a call, an idle timeout of 30 minutes (stdio) or 5 (HTTP)
  applies; results over 25 000 tokens or 50 000 characters are saved to a file the model reads on
  demand (`_meta["anthropic/maxResultSizeChars"]` raises the threshold per tool, up to 500 000);
  server instructions and upfront tool descriptions are cut at 4 096 characters; tool definitions
  load on demand through tool search.
- *Stopping a stdio server*: on macOS and Linux `SIGINT`, then `SIGTERM` 100 ms later, then
  `SIGKILL` 400 ms after that; on Windows standard input closed, then the process tree ended 300 ms
  later. A stdio server that exits mid-session is marked failed (**Reconnect** in `/mcp` starts it
  again); a dropped HTTP server is retried five times with backoff.
- *Plugin evals*: `claude plugin eval` runs cases (`evals/<case>/prompt.md` and graders: regex,
  `tool_used`, `tool_order`, `file_exists`, judged rubrics) as real model calls on the user's
  account, with MCP tools answered from mock files unless real servers are allowed, `--json`,
  `--threshold`, `--max-cost-usd`, exit status 1 below the threshold.

## Decision

### A. The purpose, the user, and what the record leaves out (item 1)

**A.1 The user.** A developer building an application in ManyTalk with Claude Code — the
*application developer* — and the administrator, testing ManyTalk as one. Claude Code works in a
live image of the application: it browses the classes, evaluates and inspects, changes the
application's code and has the change written to its Tonel files, runs the tests in the image and
from the files, and reads the diagnostics — the web tools' operations, offered as MCP tools.

**A.2 Not ManyTalk's own development.** The two differ in what they change and who keeps them
true:

| | ManyTalk's own development | Application development (this record) |
|---|---|---|
| What changes | the kernel's corpus, the crates, the specification, the ADRs | the application's Tonel packages alone |
| The image | built from a checkout of the repository | the release's kernel and the application, built from both roots (B.3) |
| What may be written | the kernel's working copy (`serve --sources-dir corpus/`) | the application's sources root; the kernel never (B.5) |
| The checks | `scripts/check.sh` and the gates | the application's tests: live (`run_tests`) and fresh (`manytalk test --project`) |
| Where an agent learns the rules | the repository's development guide | the plugin's skills (H.4) and [the new guide](#g-the-documentation-item-7) |

**A.3 The administrator's testing** is an application developer's work: an application of the
administrator's, findings reported against ManyTalk. `serve --mcp --sources-dir corpus/` is not
refused — `--sources-dir` stays the browser's grant —, but neither the plugin nor the skills
support it, and the guarantee that the kernel is never written holds under `--project` alone.

**A.4 What the record leaves out.** The integration of ManyTalk's own development; any binding
beyond 127.0.0.1, TLS and OAuth (ADR-008's open question stands); a debugger (no `DebugAuthority`:
no stepping, no other process's context, §28.2); saving a running image (M10); loading an
application into a running kernel (parcels, M10; B.6); more than one application per image; the MCP
features this record sets aside (E.7, E.8, E.11): prompts, logging, sampling, elicitation, roots,
subscriptions, the Tasks extension and MCP Apps.

### B. Where an application's code lives (item 2)

**B.1 The gap.** An application today has two places to go, both wrong. Its packages put into
`corpus/` beside the kernel's make the kernel's working copy the application's. Its packages kept
in a directory of their own cannot be built — `build` reads one root, and a package that requires
`Kernel-Objects` from outside it is an error —, and `serve --sources-dir` pointed at that
directory would write a kernel class's file into it: a save of a method of `Integer` renders
`Kernel-Numbers/Integer.class.st` there, the package directory created one level deep. The image
cannot tell the application's packages from the kernel's.

**B.2 An application project** is a directory with a file `project.st` at its root, in the STON
form `package.st` has, which `mt-syntax` reads:

```
Project {
	#name : 'Shapes',
	#sources : 'src',
	#comment : 'Points and their kin.'
}
```

`#sources` names the sources root (default `src`), under which each package is a directory with its
`package.st` and its class and extension files, exactly as in `corpus/`. The packages are standard
Tonel and say nothing new: their `#requires` name the kernel's packages as the kernel's packages
name each other. Nothing else is required. A project's `.gitignore` names `build/`, where its image
goes. The form is familiar: Iceberg's `.project` names its source directory the same way. The
kernel is the corpus the binary finds as `run` finds it (ADR-021 G.1's order: `corpus/` in the
working directory, else next to the executable), or the one `--kernel <dir>` names.

**B.3 The build reads several roots.** `manytalk build <root>… -o <image>` reads every root's
packages and orders them all by their requirements; a package name in two roots is an error, as a
name defined twice is today. `--project <dir>` stands for the kernel's root, then the project's
sources root, with the image `<dir>/build/<name>.mtimage`; `verify`, `test`, `run`, `serve`,
`lint` and `mcp` take it too. The image's corpus hash covers both roots, so `verify --project`
proves both. Nothing in the image format, the bytecode or the runtime layout changes, and the boot
runs the application's class-side `initialize` methods as it runs the kernel's (ADR-009, ADR-014).

**B.4 The image knows the application's packages.** The host reads the package names under the
project's sources root at start and hands them, with the grant, to the image
(`WebTools spawnListenerOn:assetsDir:sourcesDir:` gains the set; the spelling is the slice's). A
package defined at run time under a project joins the set, since it has no other root. No package
record and no image changes.

**B.5 Write-back reaches the application's files, never the kernel's.** Under a project the grant
is the project's sources root, confined by the host as `--sources-dir` is today (the class,
extension and `package.st` files of a package directory one level below; `mt_net::sources`), and
the writer writes only packages of the application's set. A change whose file would be a kernel
package's is **refused before effect** (ADR-021 D.2's rule), with the fix in its text:

- a method of a kernel class saved outside an extension category of an application package — "file
  it under `*Shapes`", the Tonel convention by which the method lands in
  `src/Shapes/Integer.extension.st`;
- a class defined into, moved into or removed from a kernel package (ADR-021 C.6 refuses
  `Kernel-*`, `System` and `SUnit` already; under a project every package of the kernel's root);
- a kernel class's header changed, or a new version of a kernel class.

The rule binds every tool under `--project`, the browser's included, so that one image never has
two rules. Without `--project` nothing changes: `--sources-dir` writes what it wrote.

**B.6 Parcels.** This record takes from M10's parcels (the roadmap's "parcels loaded as transfer
units", §4.17 to §4.20) a named set of packages with requirements, kept apart from the kernel, whose
origin the image knows. It waits for them for loading an application into a running image without
a rebuild, unloading it, versioned dependencies between applications, a binary form, and several
applications in one image. Until then an application's image is built from both roots — and built
afresh at every start of `manytalk mcp` (C.3).

### C. The transports (item 3)

**C.1 Both, over one handler.** The image's **MCP endpoint** is corpus code — a new package,
`Mcp-Server` (the names here are the slices'), over the existing `Json` — that reads and answers
JSON-RPC 2.0 messages whatever carries them. Two carriers:

- **stdio, as `manytalk mcp --project <dir>`**: Claude Code starts the image and owns it. The
  plugin's default (H.3): no port, no token, nothing to start by hand.
- **Streamable HTTP at `/mcp` in `manytalk serve --mcp`**: Claude Code attaches to a running
  image, which a browser tab may share — the developer watches the agent's changes in the browser,
  its evaluation in the Processes view (C.4), its output in the Transcript.

Either alone leaves a case out: stdio cannot share an image with the browser, HTTP needs a server
started by hand and a token delivered. The handler is one, so the second carrier costs its carrier
alone. stdio comes first (I).

**C.2 Both eras of the protocol.** The endpoint is dual-era: it serves 2026-07-28 statelessly,
implements `server/discover` (supported versions `2026-07-28` and `2025-11-25`, the capabilities
`tools` and `resources`, `serverInfo` `{ name: "manytalk", version: <release> }`, the
`instructions` of E.9), answers an unsupported version with `UnsupportedProtocolVersionError`, and
serves a legacy client that opens with `initialize` by the revision it negotiates (2025-11-25, and
2025-06-18 if asked), for the stdio process or, over HTTP, without minting an `Mcp-Session-Id`
(which a legacy server MAY omit). Claude Code's v2 runtime speaks the modern revision, its v1
runtime and most other clients the legacy one; since the endpoint keeps no per-connection state
anyway (C.4), the legacy half is `initialize`, `notifications/initialized`, `ping` and the
cancellation rule of C.5.

**C.3 stdio: lifecycle and process model.**

- *Start.* `manytalk mcp --project <dir> [runtime options]` builds the image afresh from both roots
  into `<dir>/build/` (B.3; the kernel's build takes under a second on the release machine, the
  application's adds its own), loads it, grants the project's sources root (B.5) and starts the
  endpoint. The build's messages go to standard error: standard output carries MCP messages alone,
  one per line. Without a `project.st` the command serves the kernel image with no write grant, and
  `image_info` says so; it never fails for want of a project.
- *The channel.* The host reads standard input in its watcher thread — the thread that watches for
  `stop` under `serve` — and hands each line, between two executor slices, to the endpoint's queue,
  as it hands the reports of unhandled errors to the `Transcript` service today; the endpoint writes
  each outgoing message through a write primitive the host grants under `manytalk mcp` alone and
  puts on standard output. Rust moves lines; parsing, dispatch and every rule are corpus code
  (ADR-008's "Rust serves bytes only").
- *Output.* Transcript output goes to the endpoint's buffer (E.5) and to standard error, never to
  standard output. The token, which stdio does not need, is printed nowhere.
- *Stop.* The end of standard input is a clean stop: the running evaluation cancelled, the session
  closed, the `Transcript` service drained, exit 0. A signal ends the process at once — on macOS
  Claude Code's `SIGINT`, `SIGTERM` 100 ms later and `SIGKILL` 400 ms after that; on Windows the
  process tree ended 300 ms after standard input closes. Nothing a clean stop keeps is lost: the
  image is never saved (A7), and every file the writer wrote is whole, since `fileWrite` writes a
  temporary file and renames it over the target (ADR-021 D.8): a file is old or new, never half.
- *A crash* is a stop without the drain: Claude Code marks the server failed, and **Reconnect** in
  `/mcp` starts a fresh image from the files. What lived only in the image — objects, handles,
  changes made by evaluation and not written (F.3) — is gone; every written change is in the files.
- *The browser on the same image* (optional): `--web-port <n> --token-file <file>` also starts the
  listener, so the developer can open the tools on the agent's image; the URL with its token goes
  to the file alone (D.3), and standard error names the file.
- *Windows.* The same: `manytalk.exe` is a native executable and needs no `cmd /c`; standard input
  is a pipe the host's thread reads; the 300 ms stop above.

**C.4 The MCP session.** Each endpoint has one MCP session — one per `manytalk mcp` process, one per
served image —, a **durable tool session** (D42's two processes) whose connection is an in-image
channel instead of a WebSocket. Its front process answers browsing and diagnostics at once; its
evaluator actor runs evaluations and test runs and holds the inspected objects, so a long
evaluation delays the next `evaluate` or `inspect` alone. It is listed in the Processes view as
`session <n>` with the role `mcp`, so a browser tab sees it and can cancel its evaluation
(`server.cancelEvaluation`). Each tool call is one `ToolSession` operation (E.1). The inspected
objects' handles are the explicit state MCP's "Stateful Tools" asks for: arguments and results,
never connection state. Several clients attached to one served image share its session; a stdio
process has one client.

**C.5 Streamable HTTP: lifecycle and process model.**

- *Start.* `manytalk serve --mcp [--project <dir>] [--token-file <file>]`: the listener routes
  `POST /mcp` beside the page and `/ws`, and the MCP session starts with the server.
- *An exchange.* Each `POST` is a connection task, as every request is today (one request per
  connection, `Connection: close`). It checks the request (D.3) and the protocol headers
  (`MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name` against the body: `400` and `HeaderMismatch`),
  hands the message to the MCP session through the listener — as `attach:` hands a socket to a
  durable session —, and waits for the reply on a queue of its own while it polls its socket. It
  answers `application/json`, or `text/event-stream` (its progress notifications, then the
  response; `X-Accel-Buffering: no`) when the request carried a `progressToken`. A notification is
  answered `202`. `GET` and `DELETE` on `/mcp` are answered `405`; `subscriptions/listen` is not
  offered in the first slices (the tool set is fixed for a release; E.7).
- *Cancellation.* Under the modern revision a response stream the client closed cancels that
  request (its socket read ends); under the legacy one only `notifications/cancelled` does, as its
  revision says a disconnect is not a cancellation.
- *Stop.* A `stop` line, the end of a watched standard input or **Stop server…** ends the MCP
  session with the server; Claude Code retries five times, then marks the server failed. A restart
  rotates the token, which the client's helper reads again (D.3).
- *A crash* loses the image's state, as for the browser; the files keep every written change.
- *Windows.* As `serve` today (ADR-024).

### D. Security (item 4; ADR-008's amendment)

**D.1 The threat model holds.** Whoever reaches an endpoint controls the image: evaluation is
remote code execution by design (ADR-008; `SECURITY.md`). An agent may evaluate anything. MCP adds
no privilege beyond a browser tab's — and under a project the application's write grant (B.5).

**D.2 stdio** needs no credential: its channel is the pipes of the process that started the image
(MCP's authorization page: stdio takes its credentials from the environment, here none). The image
binds no port unless `--web-port` asks.

**D.3 HTTP.**

- *Binding*: 127.0.0.1 alone, unchanged; `/mcp` exists only under `--mcp`.
- *The token*: the server's one per-launch token (`SessionToken`), presented as
  `Authorization: Bearer <token>` — never in a query or a URL —, compared in constant time; a
  missing or wrong one is answered `401` with `WWW-Authenticate: Bearer`, MCP's status, before
  anything else about the request is read (the `Host` check apart). One token for the page, `/ws`
  and `/mcp`: a second token would grant nothing the first does not, since either evaluates
  anything.
- *Its delivery*: `--token-file <file>` writes the token, and the page's URL, to the file — created
  afresh, readable by its user alone (mode 0600 on POSIX; on Windows a file in the project, under
  the user's profile, inherits its owner-only ACL, which the slice verifies) — and removes it at a
  clean stop. Claude Code's `headersHelper` runs `manytalk mcp header --token-file <file>`, which
  prints `{"Authorization": "Bearer …"}`: the token is in no configuration file and no log, read
  again on every connection and after a `401`, so a restarted server is reached without an edit. A
  client without a helper expands `${MANYTALK_TOKEN}` in its configured headers, set by its user
  from the file.
- *`Origin`* (MCP's **MUST**): a request to `/mcp` that carries `Origin` is refused `403` unless it
  is the server's own (`http://127.0.0.1:<port>` or `http://localhost:<port>`); MCP clients send
  none.
- *`Host`* (DNS rebinding, a second line): every request — the page, the assets, `/ws`, `/mcp` —
  must name `127.0.0.1:<port>` or `localhost:<port>`, else `403`; and a `/ws` upgrade carrying
  another `Origin` than the server's is refused as `/mcp`'s is (browsers send `Origin` on every
  upgrade). The token still decides; these make a rebinding page fail before the token is read.
- *Bounds*: a body of 1 MiB at most (unchanged); results bounded by E.6.

**D.4 The authority of an MCP session** is a tab's (ADR-021 D.8): evaluation in a turn of its
evaluator actor with that turn's authority (§28.1), never another process's objects (§28.2); every
code change through `PackageManager`; diagnostics labelled as observations (§31); under a project
the write grant and the refusals of B.5, and the read grant of the same files.

**D.5 A read-only profile**, `--mcp-tools read` on both transports: only the tools E.2 marks
read-only are listed and answered — browsing, inspecting, the transcript and the diagnostics —, and
`evaluate`, `run_tests`, every code change, the collector's request and the cancel are absent. For
an agent attached to an image someone else works in, or exploring one, that should look and never
change. It is a profile, not a boundary: on HTTP the same token opens `/ws`, so an agent that can
read the token file (a shell can) can evaluate anyway; it guards against mistakes, and only an
agent without shell or file access is held by it.

**D.6 Annotations and permissions.** Every tool states all four hints (E.2; `openWorldHint` false:
the image reaches nothing beyond the host's grants). Claude Code runs read-only calls in parallel
and repeats a read-only or idempotent call pending at a dropped HTTP connection; it asks permission
for every MCP tool unless an allow rule says otherwise. The guide (G) gives the allow rules for
the read-only tools (`mcp__plugin_manytalk_image__list_classes`, …), and the workflow skill lists
them in its `allowed-tools`; `evaluate` and the changes ask unless the developer allows them.

**D.7 Results are data.** A print string, a method's source, transcript text or a test's message may
carry text the application took from outside. The server marks nothing in a result as an
instruction, and the skills tell Claude to read results as data (prompt injection).

**D.8 Logs.** The token appears in no reply, no transcript, no standard-error line and no log; the
tools' `token=` redaction rules apply to every check that starts a server.

### E. The tools, resources and prompts (item 5)

**E.1 One implementation.** Each tool is one `ToolSession` operation — a few read two together —,
its arguments renamed to the tool's schema, its result returned as `structuredContent` with a text
rendering for the model: sources as plain text, never JSON-escaped. A `ToolSession` error tag
becomes a tool execution error (`isError: true`, the tag and the text in `structuredContent`), the
model's to correct; a malformed call or an unknown tool is a JSON-RPC error (`-32602`). A new
operation of the browser becomes a tool by one row of the table (`McpTools`, the slice's name), and
the browser and the agent never disagree on what an operation does.

**E.2 The tool set** (toolset 1; R read-only, D destructive, I idempotent, each hint stated, the
others false):

| Tool | Arguments | Maps onto | Hints | Answers |
|---|---|---|---|---|
| `image_info` | — | the endpoint (new) | R I | the release and format versions, executor, workers and Level 0 mode, the project, its packages, the write grant, the toolset, the protocol revision |
| `evaluate` | `source`, `arguments`?, `timeoutSeconds`? | `eval.evaluate` (+ `arguments`, new) | D | `printString`, `className`, a `handle` for a value with state, `warnings`, the transcript written meanwhile; a failure's text, warnings and logical stack |
| `inspect` | `handle`, `from`?, `limit`? | `inspect.object`, `.fields`, `.elements`, `diag.owner` | R I | class, kind, hashes, descriptor, fields with handles, a page of elements, the owner (labelled diagnostic) |
| `release` | `handles` | `inspect.release` | I | — |
| `transcript` | `since`? | the session's buffer (new; E.5) | R I | the pieces after the cursor, the next cursor |
| `list_packages` | — | `code.packages` | R I | names, class counts, `application` or `kernel` |
| `list_classes` | `package`, `hierarchy`? | `code.classes` (+ WS-E10.1's hierarchy) | R I | the classes with superclass, kind, version, retired |
| `find_class` | `pattern`, `limit`? | `code.findClass` (WS-E10.1) | R I | classes with their packages |
| `describe_class` | `class`, `identityHash`? | `code.class`, `code.protocols` (both sides) | R I | the Tonel header, comment, descriptor or schema, protocols with selectors |
| `method_source` | `class`, `side`, `selector` | `code.source` | R I | source, category, primitive, pragmas, `epoch` |
| `implementors`, `senders` | `selector`, `from`?, `limit`? | `code.implementors`, `code.senders` | R I | methods, with the special and inlined selectors' note |
| `class_references` | `class` | `code.references` (WS-E10.1) | R I | the methods referring to the class |
| `export_tonel` | `class` or `package` | `code.export` | R I | the Tonel text and its files |
| `classify_class` | `definition`, `package`?, `class`? | `code.classify` | R I | the change's kind and deciding properties (§28.6.1) |
| `save_method` | `class`, `side`, `source`, `category`?, `epoch`? | `code.save` | D I | selector, epoch, warnings, the files `written` |
| `remove_method` | `class`, `side`, `selector` | `code.removeMethod` | D I | epoch, the files `written` |
| `define_class` | `package`, `definition`, `comment`?, `newVersion`?, `methods`? | `code.defineClass` | D | name, kind, version, the change, written |
| `remove_class` | `class` | `code.removeClass` | D I | epoch, the file to delete by hand |
| `define_package`, `remove_package` | `name`, `requires`?, `comment`? | `code.definePackage`, `code.removePackage` | D | name, epoch, written |
| `run_tests` | `package`?, `class`?, `selector`?, `timeoutSeconds`? | `test.run` (new; E.3) | — | counts and each test's outcome, message and stack |
| `diagnostics` | `view`, `limit`? | `diag.processes`, `.workers`, `.actors`, `.waitChains`, `.attempts`, `.levelZero`, `.grants`, `.collections`, `.system` (WS-E10.2), `lifecycle.regions`, `lifecycle.actors`, `server.evaluations` | R I | the view's records, the diagnostic views labelled as §31 observations |
| `cancel_evaluation` | `pid` | `server.cancelEvaluation` | I | — |
| `collect_garbage` | `compacting`? | `system.collectGarbage` (WS-E10.2) | I | the pause, the heap before and after |

Left out: `server.stop` and `server.cancelConnection` (the server is not the agent's to stop),
`inspect.id` (an evaluation with `arguments` answers `objectId` and reserves the ID, §2.5, as the
inspector's request does), the transcript's and the change events' subscriptions (E.5, E.7).
`evaluate`'s `arguments` are handles whose objects are the arguments of a block the source is,
`[:shape | shape area]`, valued in the evaluator: the standard form (D6), no new syntax; a new
optional argument of `eval.evaluate`.

**E.3 Tests in the running image** — a new operation,
`test.run { package?, class?, selector?, timeoutMillis? }`, in the evaluator's turn, so that it is
cancelled as an evaluation is. It runs the selected `TestCase` methods with `TestRunner isolated`
(each the fork of its own `TaskScope`, its outcome recorded as data), each under a time limit (10 s
by default, `manytalk test`'s under `--parallel`), and answers
`{ passed, failed, errors, skipped, tests: [{ name, outcome, message, stack, millis }] }`, at most a
thousand tests listed. It differs from `manytalk test` on purpose: the live image with the session's
changes, the session's executor, sleeps on the monotonic clock, no seeds; a test that leaves an
actor or global state behind leaves it in the live image. The authority before a commit stays
`manytalk test --project` (F.2). `TestRunner` gains the selection by package and selector and the
limit (a parked test parks the runner today). Useful to the browser too, as a Tests view later; not
in this record.

**E.4 Long evaluations, cancellation and progress.**

- *A limit of its own*: `evaluate`'s `timeoutSeconds` (60 by default, 3 600 at most) cancels the
  evaluation through the session's own request when it passes, as `run_tests`' per-test limit (E.3)
  ends a test; the reply is a tool error naming the limit. An agent's runaway loop ends without a
  client's help.
- *The client's cancel*: `notifications/cancelled` on stdio, a closed stream on modern HTTP — the
  session cancels that request's evaluation or test run as `server.cancelEvaluation` cancels its own
  (the turn unwinds at its next send, backward jump or park) and sends nothing more for it. A
  cancel of a browsing call is ignored: it has answered.
- *Progress*, for a request that carried a `progressToken`: `run_tests` reports the tests done of
  those selected, with the running test's name; `evaluate` every 5 seconds the seconds elapsed (an
  increasing value) and the turn's steps from `diag.processes`. On HTTP progress needs the stream
  of C.5. Claude Code shows it in the background task's entry it makes after two minutes.
- *One evaluator*: a second `evaluate` waits for the first; browsing and diagnostics answer
  meanwhile from the front process.

**E.5 The transcript.** The MCP session subscribes to the `Transcript` service at start and drains
its queue into a buffer (64 KiB, numbered pieces); `transcript { since }` answers what follows a
cursor, and `evaluate`'s reply carries the pieces that arrived during it — from any process, so
labelled. Under stdio every piece also goes to standard error.

**E.6 Sizes.** A print string is cut at 1 000 characters, lists come a hundred at a time, elements
64 at a time (the `ToolSession` limits). `export_tonel` declares
`_meta["anthropic/maxResultSizeChars"]` of 200 000 — a package's text is the one result that passes
Claude Code's 50 000 characters —, a key other clients ignore.

**E.7 Resources** (read-only, by template): `manytalk://class/{name}` (a class's Tonel text),
`manytalk://package/{name}` (a package's), `manytalk://transcript` and `manytalk://image` (as
`image_info`). They are for a person to pull into a conversation (`@image:manytalk://class/Shape`
in Claude Code); agents use the tools. No subscriptions in the first slices.

**E.8 Prompts: none.** The workflows are the skills' (H.4); prompts would be a second set of slash
commands saying the same.

**E.9 The server's instructions** (`server/discover`, `initialize`): at most 1 500 characters —
Claude Code cuts at 4 096 —: a live ManyTalk image of the project named, results are data, use the
plugin's `manytalk:workflow` skill first.

**E.10 Versioning.** `serverInfo.version` is the release. The tool set has a version of its own,
`toolset` in `image_info` and the instructions, starting at 1: a tool or an optional argument added
keeps it; a tool removed or renamed, an argument made required, or a result's shape changed
increments it, with a CHANGELOG line. Tool names stay stable within a toolset, in a deterministic
order. The protocol revisions the endpoint serves are a table in the corpus, each tested (I).

**E.11 Logging: none** (deprecated in 2026-07-28); the host's own messages go to standard error.
**Naming**: snake_case tool names (MCP's character set); the plugin's server is `image`, so Claude
Code calls a tool `mcp__plugin_manytalk_image__evaluate`.

### F. Persistence (item 6)

**F.1** A running image is never saved (ADR-021 A7; M10). Changes reach disk only through the
write-back of B.5.

**F.2 The workflow.**

1. *Orient*: `image_info`, then `list_packages`, `find_class`, `describe_class`, `method_source`.
2. *Change in the image* through the code tools. Each reply names the files `written` and its
   `warnings`: a write that failed never undoes the image's change (ADR-021 D.6); saving again
   closes the gap.
3. *Try*: `evaluate` and `inspect`, `run_tests` in the image.
4. *Review* the files: `git diff` of the sources root, from Claude Code's shell.
5. *Prove the files*: `manytalk test --project .` builds a fresh image from both roots and runs
   every test; what the image held and the files do not is found here.
6. *Commit* by the application's own rules.

**F.3 What is not written.** `fileWrite` deletes nothing (ADR-021 D.6): a removal's reply names the
file to delete, and the agent deletes it (`git rm`); a class moved to another package leaves its old
file, named the same way. A change made by evaluation — `Behavior >> compile:`, `Smalltalk at:put:`
— is the image's alone today; question 4 proposes that under a project the writer follow
`SystemChangeNotifier` for the application's packages, so that it is written too.

**F.4 Files edited on disk** while the image runs are not seen by it. The skills say: change a
loaded package through the tools; after editing its files by hand, **Reconnect** the server (a fresh
image from the files). A tool that takes edited files into the running image is question 5.

**F.5 A stop or a crash** loses the in-image state alone (C.3, C.5); the next start is a fresh image
from the files.

### G. The documentation (item 7)

A new page, `docs/claude-code.md`, **Developing applications with Claude Code**:

1. *What it is and what it is not* (A).
2. *Setup on macOS*: ManyTalk from the release archive — a build from a checkout through the archive
   `scripts/package.sh` makes, whose layout puts the kernel's corpus beside the binary —, `manytalk`
   on `PATH` (the README's symlink); Claude Code installed;
   `claude plugin marketplace add <archive>/claude-code` and
   `claude plugin install manytalk@manytalk --scope project` in the application's repository; a
   project (`project.st`, `src/<Package>/package.st`, a test package, `.gitignore` with `build/`);
   `claude` started in the project, `/mcp` showing the plugin's server connected; the first
   session's walk-through.
3. *Setup on Windows*: the same in PowerShell with `manytalk.exe` (the README's SmartScreen and
   Smart App Control notes), and the 300 ms stop.
4. *Attaching to a running image*: `manytalk serve --project . --mcp --token-file build/mcp.token`,
   the project's `.mcp.json` entry with its `headersHelper`, the browser beside.
5. *The workflow* (F).
6. *The tools and resources*: the table, generated from the image (H.5).
7. *Security and permissions*: D, the allow rules, the read-only profile.
8. *Troubleshooting*: a server marked failed (its standard error, `/mcp`), an image older than its
   files (Reconnect), write warnings, a `401` after a restart, a port in use, a call moved to the
   background, a result saved to a file, Windows' stop.
9. *Testing ManyTalk this way*: the administrator's use; findings reported against ManyTalk.

The same change set updates the README (the documents' list, the archive's contents),
`getting-started.md` (a pointer after section 7), `docs/cli.md` (`mcp` and its options,
`--project`, `--kernel`, `--mcp`, `--mcp-tools`, `--token-file`, `--web-port`, by its rule),
`docs/web-tools.md` (`test.run`, `/mcp`, the `Host` and `Origin` checks, the session's `mcp`
role), `SECURITY.md` (D), the glossary (application project, MCP endpoint, toolset) and
`docs/development.md` (the repository map's `claude-code/`, the streams' files).

### H. The skill set: a Claude Code plugin shipped with ManyTalk (item 8)

**H.1 Where it lives.** In the repository, `claude-code/` is a marketplace:
`claude-code/.claude-plugin/marketplace.json` (the marketplace `manytalk`, one entry) and the plugin
`claude-code/plugins/manytalk/` — `.claude-plugin/plugin.json`, `.mcp.json`,
`skills/<name>/SKILL.md` with `references/`, `evals/`. `.gitignore`'s guard entries match none of
these paths (checked with `git check-ignore` while drafting): `.claude-plugin/` is not `.claude/`.
The plugin holds no file or directory that a guard entry names — no `CLAUDE.md`, which Claude Code
would not load from a plugin anyway —, and the check of H.5 refuses one. In the release archive
`claude-code/` travels beside `corpus/` and `docs/` (`scripts/package.sh`, tracked files only); its
`version` is the release's, which pins the plugin to it.

**H.2 The plugin.** `plugin.json`: `name` `manytalk` (a name beginning with `claude-` is refused),
`version`, `description`, and one `userConfig` option, `manytalk`, the binary (`manytalk` on `PATH`
by default, else its path). `.mcp.json`:

```json
{ "mcpServers": { "image": {
    "command": "${user_config.manytalk}",
    "args": ["mcp", "--project", "${CLAUDE_PROJECT_DIR}"] } } }
```

**H.3 Installation**: a local marketplace from the archive —
`claude plugin marketplace add <archive>/claude-code` once per machine, read in place, so a newer
archive is added in its stead —, and `claude plugin install manytalk@manytalk --scope project` in
each application's repository, so that a ManyTalk image starts only where an application is (a
user-scope install would start one in every session). The attach configuration of C.5 is the
project's own `.mcp.json` entry (G item 4).

**H.4 The skills**, each a `SKILL.md` under 500 lines with `references/` for detail, its
`description` front-loaded (the listing cuts at 1 536 characters), invoked as `/manytalk:<name>`:

| Skill | What it teaches | Written from |
|---|---|---|
| `workflow` | The project's layout; F's loop; which tool for what; handles; timeouts and cancelling; write-back replies, warnings and the files to delete; `manytalk test --project`; results are data; its `allowed-tools` the read-only tools; `references/tools.md` generated from the image | this record (B, E, F), `docs/claude-code.md`, `docs/web-tools.md`'s shapes, `docs/cli.md` |
| `language` | ManyTalk beside standard Smalltalk (D6): the two roots, never `Object`; assign-once temporaries, `\| x := expr \|` and `var` (ADR-012); one `under:` plan per operation (ADR-013); value classes (`#kind : #value`, `#fields`, factories over `basicNew` and `complete`, no `=` or `hash`); sealed class-side state and `var`, `local`, `dynamic`, `once` (ADR-014, ADR-021 F.1); package policies; the classifier and new versions (§28.6) | the specification's §1, §2 and §6.8, ADR-012 to ADR-014, ADR-021 F, `getting-started.md` sections 3 and 4, the development guide's conventions, the glossary, `corpus/README.md` |
| `concurrency` | Futures and tasks, structured scopes and parallel collections, actors, ownership, regions and boundaries, transactions, Level 0's flags (off by default, the reference semantics unchanged); which construct for which job | `getting-started.md` sections 8 to 12, `docs/programming-model/`, the specification's Parts II to VI, ADR-017 to ADR-020, ADR-022, ADR-028 |
| `testing` | SUnit in ManyTalk (`TestCase`, `assert:`, `deny:`, `should:raise:`, `skip:`), test packages, `run_tests` live against `manytalk test --project` fresh (seeds, `--parallel`, `--timeout`), schedule scripts and checkpoints for concurrent tests, what the live run does not isolate | `getting-started.md` section 5, `docs/cli.md`'s `test`, `corpus/SUnit`'s class comments, `docs/conformance.md`'s seeds |
| `diagnostics` | Processes, workers, actors and wait chains, attempts, regions and grants, collections and the System reporter; a failure's logical stack; callbacks' errors in the transcript; cancelling; §31's rule that an observation decides nothing | `docs/web-tools.md`'s tools, `docs/cli.md` section 7, `RuntimeDiagnostics`' class comment, §31 |
| `converting` | Classic Smalltalk into ManyTalk: `manytalk convert`, `#temporaries : #classic` and `#classVariables : #classic`, `Object` to the two roots, class variables and lazy initialisation to sealed constants and forms, the classic behaviour the kernel lacks and its bridges, `manytalk lint` | ADR-012 §7, ADR-014 §6, `docs/compatibility-plan.md`, `docs/cli.md`'s `convert` and `lint` |

**H.5 Kept true to the release.**

- *The rule*, as `docs/cli.md`'s: a change that adds, removes or changes a tool, its arguments or
  results, a project option, or a language rule a skill states updates the skills and
  `docs/claude-code.md` in the same change.
- *The check*, `tools/plugin_check.py` (standard library only), in `scripts/check.sh` beside the
  lint of the corpus, since it needs the binary: the manifests read and their versions are the
  workspace's; every tool a skill or the guide names is in the image's table, which
  `manytalk mcp --list-tools` prints from a fresh image, and `references/tools.md` is that table's
  rendering; every Smalltalk example a skill marks to run evaluates under `manytalk run --eval` to
  the result it shows, and every Tonel example reads; the front matter is complete, a description
  within the listing's cut, a body under 500 lines, no file or directory a guard entry names; the
  server's instructions within E.9's bound; `claude plugin validate --strict` where `claude` is
  installed, reported skipped elsewhere.
- *The evals*, `claude-code/plugins/manytalk/evals/`: a case per skill and per rule that matters —
  the right skill fires, `save_method` comes before `run_tests` (`tool_order`), code is never
  compiled through `evaluate`, a kernel method is filed under the application's extension category,
  the files are proved with `manytalk test --project` —, with the tools answered from mock files
  (`evals/mocks/image/<tool>.md`) and a few cases against a real server on a scratch project. They
  are real model calls on the administrator's account: not in `check.sh`, but an optional step of
  the release gate (`--with-plugin-evals`: `--threshold`, `--max-cost-usd`, `--no-publish`,
  `--json`) and a run after a skill changes (question 10).

### I. The slices, the order and the machines (item 9)

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-AP1 | Application projects: `project.st`, `build` over several roots, `--project` and `--kernel` for `build`, `verify`, `test`, `run`, `serve`, `lint`; the application's package set; the writer's confinement and B.5's refusals; `docs/cli.md`, `SECURITY.md` | M | WS-E10.1 (it changes the `code.*` path) | Release machine |
| WS-MC1 | The MCP endpoint and stdio: `Mcp-Server` (JSON-RPC, both eras, `server/discover`, the tool table over a durable session's in-image channel, resources, instructions, progress, cancellation, the transcript's buffer, the read-only profile); `manytalk mcp` (the host's lines, standard error, the stops), `--list-tools`, `--web-port`; `eval.evaluate`'s `arguments`; corpus tests over a recording channel and `crates/manytalk/tests/mcp.rs` over real pipes in both eras; a session with Claude Code | L | WS-AP1, WS-E10.1, WS-E10.2 | Release machine |
| WS-MC2 | Tests in the running image: `test.run`, `TestRunner`'s selection and limit, `run_tests` with progress | S to M | WS-MC1 | Release machine |
| WS-MC3 | Streamable HTTP: `POST /mcp`, the protocol headers, the bearer token, `Host` and `Origin` on every route, `--mcp`, `--mcp-tools`, `--token-file`, `manytalk mcp header`, SSE replies, the modern cancel; `tests/serve.rs`' legs, the browser checks green under the `Host` rule | M | WS-MC1 | Release machine |
| WS-CC1 | The plugin: the marketplace, `plugin.json`, `.mcp.json`, the six skills with references, the evals with mocks, `tools/plugin_check.py` with its tests in `check.sh`, `scripts/package.sh` carrying `claude-code/` | M to L | WS-MC1 (drafted beside it), WS-MC2 | Release machine; Claude Code with the administrator's credentials for the eval runs |
| WS-CC2 | The documentation of G, walked through from the archive on the release machine | S to M | WS-MC3, WS-CC1 | Release machine |
| WS-MC4 | Windows: the host's lines on Windows' pipes, the 300 ms stop, the plugin from the zip with `manytalk.exe`, the attach mode, G's Windows half walked through | S | WS-CC2 | The administrator's Windows machine, about two hours, told a day ahead |

About L to XL in all (M, L, S to M, M, M to L, S to M, S). Streams: WS-AP1 is stream B's
(`mt-syntax`, the build) with small changes to stream E's writer and the integrator's
`session.rs`; WS-MC1 to WS-MC4 stream E's (`corpus/Web-*`, `Mcp-Server`, `mt-net`'s host side); the
plugin and the guide stream H's.

**The order and the current work.** WS-E10.1 changes `ToolSession`'s `code.*` part and adds
`code.findClass`, `code.references` and the hierarchy; WS-E10.2 adds `diag.system` and
`system.collectGarbage`. The MCP slices map onto them, so WS-MC1 starts after both have merged;
it adds to `ToolSession` only `eval.evaluate`'s optional `arguments` and the session's `mcp` role,
and WS-MC2 one operation, each a small change rebased on theirs. None of the slices touches `web/`
but for the role's word in the Processes view, so `WebAssets` is regenerated at most once. Nothing
here touches the heap, the scheduler or the formats: the slices can run beside stream R's rounds,
and need no timing. The release is a minor version of its own, the integrator's, its gate gaining
the plugin's check (in `check.sh`) and the optional eval step.

## Consequences

- An application developer gets Claude Code in a live image of the application: browse, evaluate,
  inspect, change with every change written to the application's files, test live and from the
  files, read the diagnostics — the web tools' operations, one implementation, for the browser and
  the agent alike.
- Applications get a place of their own: a project, its sources root, an image built from the
  kernel's root and its own; the kernel is a dependency, never written under a project.
- New surface: the `mcp` command, `serve --mcp` and `/mcp`, with a bearer token and `Host` and
  `Origin` checks that harden the page and `/ws` as well. The write grant stays one directory.
- No dependency is added (ADR-007): JSON-RPC in the corpus over `Json`, the host moving lines. No
  change to the image format, the bytecode or the runtime layout.
- Costs: the endpoint follows MCP's revisions (two eras now, a twelve-month deprecation window by
  MCP's policy); the skills are kept true by a rule and a check; the evals cost model calls.
- Under `serve --mcp` the browser and the agent share an image: the developer sees the agent's
  session among the processes, its changes in the browser, and can cancel its evaluation.

## Amendments to earlier records (applied by the slices named)

- **ADR-008** (WS-MC1, WS-MC3): the `/mcp` route and the MCP session as a durable session with the
  role `mcp`; `Authorization: Bearer` for `/mcp`; `Host` checked on every request and `Origin` on
  `/mcp` and `/ws`; `--token-file`; the read-only profile.
- **ADR-009** (WS-AP1): the build reads several roots, ordered together by requirements.
- **ADR-021** D.6 and D.8 (WS-AP1): under a project the grant is the application's sources root,
  the writer confined to the application's packages, B.5's refusals; G.1 (WS-CC1): the archive
  carries `claude-code/`.
- **ADR-007** (WS-MC1): a note that the endpoint adds no dependency.
- `docs/cli.md`, `docs/web-tools.md`, `SECURITY.md`, `docs/development.md`, the glossary, the
  README, `getting-started.md` and the CHANGELOG with each slice (G).

## Questions for the administrator (item 10)

1. **The transports** (C.1): both, over one handler in the image, stdio first, HTTP second.
   *Recommended: yes.* stdio alone serves the agent and leaves the shared image with the browser
   out; HTTP alone needs a server started by hand and a token delivered for every session.
2. **Both eras of MCP** (C.2): the modern revision 2026-07-28 and, through `initialize`, the legacy
   2025-11-25. *Recommended: yes*, the legacy half dropped once Claude Code's v1 runtime and the
   other clients in use no longer need it. Otherwise the modern alone, which shuts out every
   client on the v1 runtime.
3. **Application projects** (B): `project.st` with a sources root, `build` over several roots,
   the application's package set, write-back confined to it, and a kernel package's change refused
   before effect under a project — a kernel class's method filed under an extension category of the
   application instead. *Recommended: yes.* Otherwise (a) a manifest listing the application's
   packages by name, which says what the directory already says; or (b) the kernel's corpus copied
   beside the application's packages, which makes every application a fork of the kernel.
4. **Changes made by evaluation** (F.3): under a project the writer follows `SystemChangeNotifier`
   for the application's packages, so that a method compiled by `evaluate` is written too.
   *Recommended: yes* — an agent will compile through evaluation however the skills ask, and an
   unwritten change is found only by `manytalk test --project`. Otherwise evaluation's changes stay
   the image's, as the browser's workspace's do today.
5. **Files edited on disk** (F.4): a later tool, `load_sources`, that reads changed files of the
   application into the running image through `PackageManager`. *Recommended: not now* —
   **Reconnect** gives a fresh image from the files; decided after the first applications.
6. **The token over HTTP** (D.3): a token file written at start, read by a `headersHelper`
   (`manytalk mcp header`), the token rotated at every start. *Recommended: yes.* Otherwise a fixed
   token kept in the user's environment, which outlives restarts and so weakens ADR-008's rotation;
   OAuth is out of place on a loopback server.
7. **The read-only profile** (D.5), `--mcp-tools read`. *Recommended: yes*, as a guard against
   mistakes, not a boundary: it is a filter on the table.
8. **One MCP session per endpoint** (C.4), shared by the clients of one served image. *Recommended:
   yes.* Otherwise a session per client, which modern MCP cannot name (no protocol session, the
   client's self-reported identity unverified).
9. **The plugin** (H.1 to H.4): `claude-code/` as a marketplace in the repository and the archive,
   the plugin `manytalk` with the server `image`, a project-scope install, and the six skills.
   *Recommended: yes.*
10. **The evals** (H.5): the plugin's check in `check.sh`; `claude plugin eval` an optional step of
    the release gate and a run after a skill changes, on the administrator's credentials, with a
    cost ceiling the administrator sets. *Recommended: yes.* Otherwise no evals, and the skills held
    by the check alone.
11. **The order and the release** (I): after WS-E10.1 and WS-E10.2, beside stream R's rounds, a
    minor release of its own; the administrator's Windows machine for about two hours for WS-MC4,
    told a day ahead. *Recommended: yes.*

## What the record does not settle

- *Claude Code beyond its documents*: whether progress notifications keep a call's idle timeout
  open, and how the v2 runtime probes a dual-era stdio server — read by WS-MC1 and WS-MC3 with a
  real Claude Code.
- *A durable session without a listener*: whether `ToolSession`'s served mode runs over an in-image
  channel with no listener actor (stdio), or needs a listener-less mode — WS-MC1's to verify.
- *`TestRunner`'s deadline*: whether its await can take one, or a timer cancels the test's task.
- *A project image's build time* at every start of `manytalk mcp`, for a large application: the
  kernel's is under a second; an application's is to be read.
- *Removing files*: `fileWrite` deletes none, so a removal stays a hand step (F.3).
- *MCP's later features*: the Tasks extension for long runs, `subscriptions/listen` for changes,
  MCP Apps for the browser's views inline; and MCP's next revisions.
- *Several applications in one image, loading without a rebuild*: parcels (M10; B.6).

## Sources (read on 2026-11-19)

The Model Context Protocol, revision 2026-07-28, and the legacy revision's transports:

- the specification: <https://modelcontextprotocol.io/specification/2026-07-28/index>
- its key changes: <https://modelcontextprotocol.io/specification/2026-07-28/changelog>
- versioning and compatibility:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning>
- discovery: <https://modelcontextprotocol.io/specification/2026-07-28/server/discover>
- stdio: <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio>
- Streamable HTTP:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http>
- authorization:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/index>
- tools: <https://modelcontextprotocol.io/specification/2026-07-28/server/tools>
- progress: <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/progress>
- cancellation:
  <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/cancellation>
- the legacy transports (sessions, the `GET` stream):
  <https://modelcontextprotocol.io/specification/2025-11-25/basic/transports>

Claude Code:

- MCP — adding servers, scopes, `.mcp.json` and its expansion, `headersHelper`, plugin-provided
  servers, the runtimes, limits, annotations, tool search, stopping a stdio server:
  <https://code.claude.com/docs/en/mcp>
- permissions (MCP rules): <https://code.claude.com/docs/en/permissions>
- skills: <https://code.claude.com/docs/en/skills>
- the plugin manifest: <https://code.claude.com/docs/en/plugins-reference>
- marketplaces: <https://code.claude.com/docs/en/plugin-marketplaces>
- plugin commands: <https://code.claude.com/docs/en/plugins/cli-reference>
- plugin evals: <https://code.claude.com/docs/en/plugin-evals>
